#!/usr/bin/env node
// Combines per-architecture MSIX packages into one .msixbundle.
//
//   node scripts/bundle-msix.mjs --input src-tauri/target/msix
//
// Expected inputs are packages produced by package-msix.mjs for the same app
// and version: FolderSorter_<version>_<arch>.msix. The bundle is unsigned;
// the Microsoft Store signs it during certification. Upload either the
// individual .msix packages for each architecture or this .msixbundle.

import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  rmSync,
  statSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { parseArgs } from "node:util";
import {
  ARCHES,
  appVersionFromCargo,
  findMakeAppx,
  formatError,
  runMakeAppx,
  storeVersionFromSemver,
  targetDir,
  validateMsixVersion,
} from "./msix-tools.mjs";

const help = `Usage: node scripts/bundle-msix.mjs [options]

Combines per-architecture MSIX packages into one unsigned .msixbundle.

Options:
  --input <dir>        Directory with FolderSorter_<version>_<arch>.msix files
                       (default: src-tauri/target/msix)
  --out <file>         Output .msixbundle path
                       (default: <input>/<Name>_<version>_<arches>.msixbundle)
  --version <x.y.z.0>  Package version (default: derived from Cargo.toml)
  --makeappx <path>    Path to makeappx.exe (default: Windows SDK auto-detect)
  -h, --help           Show this help`;

const PACKAGE_PATTERN = /^(.+)_(\d+\.\d+\.\d+\.\d+)_(x64|arm64|x86)\.msix$/i;

function main() {
  const { values } = parseArgs({
    options: {
      input: { type: "string" },
      out: { type: "string" },
      version: { type: "string" },
      makeappx: { type: "string" },
      help: { type: "boolean", short: "h" },
    },
    allowPositionals: false,
  });

  if (values.help) {
    console.log(help);
    return;
  }
  if (process.platform !== "win32") {
    throw new Error("MSIX bundling needs Windows and the Windows SDK makeappx.exe.");
  }

  const version = values.version
    ? validateMsixVersion(values.version)
    : storeVersionFromSemver(appVersionFromCargo());
  const inputDir = resolve(values.input ?? join(targetDir, "msix"));
  if (!existsSync(inputDir) || !statSync(inputDir).isDirectory()) {
    throw new Error(`Input directory not found: ${inputDir}`);
  }

  const packages = [];
  const ignored = [];
  for (const entry of readdirSync(inputDir, { withFileTypes: true })) {
    if (!entry.isFile() || !entry.name.toLowerCase().endsWith(".msix")) continue;
    const match = PACKAGE_PATTERN.exec(entry.name);
    if (!match || match[2] !== version) {
      ignored.push(entry.name);
      continue;
    }
    packages.push({
      name: match[1],
      version: match[2],
      arch: match[3].toLowerCase(),
      file: entry.name,
      path: join(inputDir, entry.name),
    });
  }
  if (ignored.length > 0) {
    console.warn(`Ignoring .msix files that do not match version ${version}: ${ignored.join(", ")}`);
  }
  if (packages.length === 0) {
    throw new Error(
      `No FolderSorter_<version>_<arch>.msix packages for version ${version} found in ${inputDir}. ` +
        "Run scripts/package-msix.mjs first.",
    );
  }

  const names = new Set(packages.map((entry) => entry.name));
  if (names.size > 1) {
    throw new Error(
      `Packages in ${inputDir} use different app names: ${[...names].sort().join(", ")}`,
    );
  }
  const archSeen = new Set();
  for (const entry of packages) {
    if (archSeen.has(entry.arch)) {
      throw new Error(`Duplicate ${entry.arch} package for version ${version} in ${inputDir}.`);
    }
    archSeen.add(entry.arch);
  }
  packages.sort((left, right) => ARCHES[left.arch].order - ARCHES[right.arch].order);

  const name = packages[0].name;
  const arches = packages.map((entry) => entry.arch);
  if (packages.length === 1) {
    console.warn(
      `Only one architecture (${arches[0]}) found; a bundle with a single package adds no benefit.`,
    );
  }

  const outFile = resolve(
    values.out ?? join(inputDir, `${name}_${version}_${arches.join("_")}.msixbundle`),
  );
  const outDir = dirname(outFile);
  mkdirSync(outDir, { recursive: true });

  const makeappx = findMakeAppx(values.makeappx);
  const stageDir = mkdtempSync(join(tmpdir(), "foldersorter-msixbundle-"));
  try {
    for (const entry of packages) {
      copyFileSync(entry.path, join(stageDir, entry.file));
    }
    console.log(`Bundling ${name} ${version} (${arches.join(", ")})`);
    console.log(`  makeappx: ${makeappx}`);
    runMakeAppx(makeappx, ["bundle", "/d", stageDir, "/bv", version, "/p", outFile, "/o"]);
  } finally {
    rmSync(stageDir, { recursive: true, force: true });
  }

  const sizeMb = (statSync(outFile).size / (1024 * 1024)).toFixed(2);
  console.log(`\nCreated ${outFile} (${sizeMb} MB)`);
}

try {
  main();
} catch (error) {
  console.error(`\nError: ${formatError(error)}`);
  process.exitCode = 1;
}

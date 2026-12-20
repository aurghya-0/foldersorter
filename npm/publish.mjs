#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const npmDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(npmDir, "..");
const DEFAULT_SCOPE = "@aurghyadip";

const targets = [
  {
    target: "x86_64-pc-windows-msvc",
    platform: "win32",
    arch: "x64",
    // Windows on ARM runs the x64 binary under emulation. Remove "arm64"
    // once a native aarch64-pc-windows-msvc build is published.
    cpus: ["x64", "arm64"],
    binary: "foldersorter.exe",
  },
  {
    target: "x86_64-unknown-linux-gnu",
    platform: "linux",
    arch: "x64",
    binary: "foldersorter",
  },
  {
    target: "aarch64-unknown-linux-gnu",
    platform: "linux",
    arch: "arm64",
    binary: "foldersorter",
  },
  {
    target: "x86_64-apple-darwin",
    platform: "darwin",
    arch: "x64",
    binary: "foldersorter",
  },
  {
    target: "aarch64-apple-darwin",
    platform: "darwin",
    arch: "arm64",
    binary: "foldersorter",
  },
];

function usage() {
  console.log(`Usage: node npm/publish.mjs --binaries <DIR> [options]

Stages the npm packages in dist/npm and publishes them (platform packages
first, then the main foldersorter package).

Options:
  --binaries <DIR>  Directory containing the prebuilt binaries.
  --scope <SCOPE>   npm scope for the packages (default: ${DEFAULT_SCOPE}).
  --version <VER>   Override the version from Cargo.toml.
  --stage-only      Only assemble the packages; do not run npm publish.
  --dry-run         Run npm publish --dry-run for each package.
  --provenance      Publish with npm provenance (requires GitHub OIDC in CI).
  --allow-missing   Publish the platforms that are present instead of failing.
  -h, --help        Show this help.

Binary layout accepted under <DIR> (first match wins):
  <DIR>/<target>/foldersorter[.exe]
  <DIR>/foldersorter-<target>/foldersorter[.exe]
  <DIR>/foldersorter-<target>[.exe]
`);
}

function fail(message) {
  console.error(`error: ${message}`);
  process.exit(1);
}

function parseArgs(argv) {
  const args = {
    binaries: null,
    scope: DEFAULT_SCOPE,
    version: null,
    stageOnly: false,
    dryRun: false,
    provenance: false,
    allowMissing: false,
  };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    switch (arg) {
      case "--binaries":
        args.binaries = argv[index + 1];
        index += 1;
        break;
      case "--scope":
        args.scope = argv[index + 1] ?? "";
        index += 1;
        break;
      case "--version":
        args.version = argv[index + 1];
        index += 1;
        break;
      case "--stage-only":
        args.stageOnly = true;
        break;
      case "--dry-run":
        args.dryRun = true;
        break;
      case "--provenance":
        args.provenance = true;
        break;
      case "--allow-missing":
        args.allowMissing = true;
        break;
      case "-h":
      case "--help":
        usage();
        process.exit(0);
        break;
      default:
        fail(`unknown argument: ${arg}`);
    }
  }
  if (!args.binaries) {
    usage();
    fail("--binaries <DIR> is required");
  }
  return args;
}

function cargoVersion() {
  const text = readFileSync(path.join(repoRoot, "Cargo.toml"), "utf8");
  const match = text.match(/^version\s*=\s*"([^"]+)"/m);
  if (!match) {
    fail("could not read the version from Cargo.toml");
  }
  return match[1];
}

function normalizeScope(value) {
  const trimmed = (value ?? "")
    .trim()
    .replace(/^@/, "")
    .replace(/\/+$/, "");
  return trimmed ? `@${trimmed}` : "";
}

function writeJson(file, value) {
  writeFileSync(file, `${JSON.stringify(value, null, 2)}\n`);
}

function resolveBinary(binaries, target, binary) {
  const extension = path.extname(binary);
  const candidates = [
    path.join(binaries, target, binary),
    path.join(binaries, `foldersorter-${target}`, binary),
    path.join(binaries, `foldersorter-${target}${extension}`),
  ];
  return candidates.find((candidate) => existsSync(candidate)) ?? null;
}

function runNpm(args, cwd) {
  // npm is a .cmd shim on Windows, so it has to go through the shell there.
  // Keep the command as a single string to avoid Node's DEP0190 warning.
  const result =
    process.platform === "win32"
      ? spawnSync(["npm", ...args].join(" "), {
          cwd,
          stdio: "inherit",
          shell: true,
        })
      : spawnSync("npm", args, { cwd, stdio: "inherit" });
  if (result.error) {
    fail(result.error.message);
  }
  if (result.status !== 0) {
    fail(`npm ${args[0]} failed with exit code ${result.status}`);
  }
}

const args = parseArgs(process.argv.slice(2));
const binaries = path.resolve(args.binaries);
if (!existsSync(binaries)) {
  fail(`binary directory not found: ${binaries}`);
}

const version = args.version ?? cargoVersion();
const scope = normalizeScope(args.scope);
const mainPackageName = scope ? `${scope}/foldersorter` : "foldersorter";
const stageRoot = path.join(repoRoot, "dist", "npm");
rmSync(stageRoot, { recursive: true, force: true });

const repository = {
  type: "git",
  url: "git+https://github.com/aurghya-0/foldersorter.git",
};
const homepage = "https://github.com/aurghya-0/foldersorter";
const bugs = { url: "https://github.com/aurghya-0/foldersorter/issues" };

const staged = [];
const missing = [];

for (const item of targets) {
  const key = `${item.platform}-${item.arch}`;
  const name = `${mainPackageName}-${key}`;
  const source = resolveBinary(binaries, item.target, item.binary);
  if (!source) {
    missing.push(`${item.target} (${name})`);
    continue;
  }

  const directory = path.join(stageRoot, `foldersorter-${key}`);
  const binDirectory = path.join(directory, "bin");
  mkdirSync(binDirectory, { recursive: true });
  const destination = path.join(binDirectory, item.binary);
  copyFileSync(source, destination);
  if (item.platform !== "win32") {
    chmodSync(destination, 0o755);
  }

  writeJson(path.join(directory, "package.json"), {
    name,
    version,
    description: `FolderSorter binary for ${item.platform} ${item.arch}`,
    license: "MIT",
    repository,
    homepage,
    bugs,
    os: [item.platform],
    cpu: item.cpus ?? [item.arch],
    files: ["bin"],
    preferUnplugged: true,
  });
  copyFileSync(path.join(repoRoot, "LICENSE"), path.join(directory, "LICENSE"));
  writeFileSync(
    path.join(directory, "README.md"),
    `# ${name}\n\nPlatform binary for [${mainPackageName}](https://www.npmjs.com/package/${mainPackageName}).\n\nInstall \`${mainPackageName}\` instead of this package.\n`,
  );

  staged.push({ name, directory });
}

if (missing.length > 0) {
  if (!args.allowMissing) {
    console.error("Missing binaries for:");
    for (const item of missing) {
      console.error(`  - ${item}`);
    }
    fail("build or download the missing binaries, or pass --allow-missing");
  }
  console.warn("warning: publishing without binaries for:");
  for (const item of missing) {
    console.warn(`  - ${item}`);
  }
}

if (staged.length === 0) {
  fail("no platform binaries were found");
}

const mainDirectory = path.join(stageRoot, "foldersorter");
const mainBinDirectory = path.join(mainDirectory, "bin");
mkdirSync(mainBinDirectory, { recursive: true });
const launcher = path.join(mainBinDirectory, "foldersorter.js");
copyFileSync(path.join(npmDir, "launcher.js"), launcher);
if (process.platform !== "win32") {
  chmodSync(launcher, 0o755);
}

const optionalDependencies = Object.fromEntries(
  staged.map((item) => [item.name, version]),
);
writeJson(path.join(mainDirectory, "package.json"), {
  name: mainPackageName,
  version,
  description:
    "Organizes a folder into month/year and file type folders (native binary)",
  license: "MIT",
  repository,
  homepage,
  bugs,
  bin: {
    foldersorter: "bin/foldersorter.js",
    fsrtr: "bin/foldersorter.js",
  },
  files: ["bin"],
  engines: { node: ">=16" },
  optionalDependencies,
  keywords: ["foldersorter", "file-organizer", "cli", "rust"],
});
copyFileSync(path.join(repoRoot, "README.md"), path.join(mainDirectory, "README.md"));
copyFileSync(path.join(repoRoot, "LICENSE"), path.join(mainDirectory, "LICENSE"));
staged.push({ name: mainPackageName, directory: mainDirectory });

console.log(`Staged ${staged.length} package(s) for version ${version}:`);
for (const item of staged) {
  console.log(`  ${item.name}  ${path.relative(repoRoot, item.directory)}`);
}

if (args.stageOnly) {
  console.log("\nStage only: nothing was published.");
  process.exit(0);
}

for (const item of staged) {
  console.log(`\nPublishing ${item.name}@${version}...`);
  const npmArgs = ["publish", "--access", "public"];
  if (args.dryRun) {
    npmArgs.push("--dry-run");
  }
  if (args.provenance) {
    npmArgs.push("--provenance");
  }
  runNpm(npmArgs, item.directory);
}

console.log(`\nPublished ${staged.length} package(s) at version ${version}.`);

#!/usr/bin/env node
// Builds an unsigned MSIX package for Microsoft Store submission.
//
//   node scripts/package-msix.mjs --target aarch64-pc-windows-msvc
//   node scripts/package-msix.mjs --arch x64
//
// Build the executable first with
//   npm run tauri build -- --no-bundle --target <triple>
// Partner Center signs Store packages during certification, so no local
// certificate is required. See README.md for the submission workflow.

import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { iconPng } from "./icon-art.mjs";
import {
  ARCHES,
  appDir,
  appVersionFromCargo,
  archForTarget,
  executableName,
  findMakeAppx,
  findMakePri,
  formatError,
  hostArch,
  productName,
  runMakeAppx,
  runTool,
  storeVersionFromSemver,
  targetDir,
  validateMsixVersion,
} from "./msix-tools.mjs";

const help = `Usage: node scripts/package-msix.mjs [options]

Packages the built FolderSorter desktop executable as an unsigned MSIX.

Options:
  --target <triple>    Rust target triple (x86_64-pc-windows-msvc,
                       aarch64-pc-windows-msvc, i686-pc-windows-msvc)
  --arch <arch>        MSIX architecture (x64, arm64, x86); defaults to the
                       host architecture. Pass either --target or --arch.
  --exe <path>         Path to foldersorter-desktop.exe (defaults to the
                       release output for the selected target)
  --version <x.y.z.0>  Override the Store package version (defaults to a
                       Store-valid version derived from src-tauri/Cargo.toml)
  --identity <path>    Identity JSON file (default: msix/identity.json)
  --out-dir <path>     Output directory (default: src-tauri/target/msix)
  --makeappx <path>    Path to makeappx.exe (default: Windows SDK auto-detect)
  --makepri <path>     Path to makepri.exe (default: Windows SDK auto-detect)
  -h, --help           Show this help

Identity values from msix/identity.json can be overridden with the environment
variables MSIX_IDENTITY_NAME, MSIX_PUBLISHER, MSIX_PUBLISHER_DISPLAY_NAME and
MSIX_DISPLAY_NAME.`;

// Asset variants Microsoft Learn recommends for Store MSIX packages:
// StoreLogo, the medium tile, and the small tile with target sizes and
// alternate (unplated) forms. The unqualified file is the 100% (scale-100)
// default referenced by AppxManifest.xml; the qualified variants are indexed
// into resources.pri by MakePri. Icons are drawn at build time by icon-art.mjs.
const SCALES = [125, 150, 175, 200, 400];
const LOGO_BASES = [
  ["StoreLogo", 50],
  ["Square150x150Logo", 150],
  ["Square44x44Logo", 44],
];
const TARGET_SIZES = [16, 24, 32, 48, 256];
const ALTERNATE_FORMS = ["", "_altform-unplated", "_altform-lightunplated"];

function resolveArch(values) {
  if (values.arch && values.target) {
    throw new Error("Pass either --arch or --target, not both.");
  }
  if (values.target) {
    const arch = archForTarget(values.target);
    if (!arch) {
      const supported = Object.values(ARCHES)
        .map((entry) => entry.rust)
        .join(", ");
      throw new Error(`Unsupported Rust target "${values.target}". Supported: ${supported}.`);
    }
    return arch;
  }
  const arch = values.arch ?? hostArch();
  if (!arch || !ARCHES[arch]) {
    throw new Error(
      `Unsupported architecture "${arch ?? "unknown"}". Use one of: ${Object.keys(ARCHES).join(", ")}.`,
    );
  }
  return arch;
}

function loadIdentity(identityPath) {
  const configPath = identityPath ? resolve(identityPath) : join(appDir, "msix", "identity.json");
  if (!existsSync(configPath)) {
    throw new Error(`Identity config not found: ${configPath}`);
  }
  let raw;
  try {
    raw = JSON.parse(readFileSync(configPath, "utf8"));
  } catch (error) {
    throw new Error(`Could not parse ${configPath}: ${formatError(error)}`);
  }
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) {
    throw new Error(`${configPath} must contain a JSON object.`);
  }

  const pick = (fileKey, envKey, fallback) => {
    const fromEnv = process.env[envKey]?.trim();
    if (fromEnv) return fromEnv;
    const fromFile = typeof raw[fileKey] === "string" ? raw[fileKey].trim() : "";
    if (fromFile) return fromFile;
    if (fallback !== undefined) return fallback;
    throw new Error(`${configPath} is missing "${fileKey}" (or set ${envKey}).`);
  };

  return {
    identityName: pick("identityName", "MSIX_IDENTITY_NAME"),
    publisher: pick("publisher", "MSIX_PUBLISHER"),
    publisherDisplayName: pick(
      "publisherDisplayName",
      "MSIX_PUBLISHER_DISPLAY_NAME",
    ),
    displayName: pick("displayName", "MSIX_DISPLAY_NAME", productName()),
  };
}

function validateIdentity(identity) {
  if (!/^[A-Za-z0-9.-]{3,50}$/.test(identity.identityName)) {
    throw new Error(
      `Identity name "${identity.identityName}" must be 3-50 characters of letters, digits, periods or dashes.`,
    );
  }
  if (!/^CN=.+/.test(identity.publisher)) {
    throw new Error(
      `Publisher "${identity.publisher}" must be the full distinguished name from Partner Center (starting with "CN=").`,
    );
  }
  if (identity.publisherDisplayName.length > 256) {
    throw new Error("Publisher display name must be 256 characters or fewer.");
  }
  if (identity.displayName.length > 256) {
    throw new Error("Display name must be 256 characters or fewer.");
  }
}

function warnIfPlaceholders(identity) {
  const values = [
    identity.identityName,
    identity.publisher,
    identity.publisherDisplayName,
    identity.displayName,
  ];
  if (values.some((value) => /TODO[- ]REPLACE/i.test(value))) {
    console.warn(
      [
        "",
        "WARNING: msix/identity.json still has placeholder identity values.",
        "This package is fine for local testing and bundling, but Partner Center will reject it.",
        "Replace identityName, publisher and publisherDisplayName with the values from",
        "Partner Center > your app > Product management > Product identity (or set the",
        "MSIX_* environment variables / repository variables).",
        "",
      ].join("\n"),
    );
  }
}

function readPeMachine(filePath) {
  const buffer = readFileSync(filePath);
  if (buffer.length < 0x40 || buffer.toString("ascii", 0, 2) !== "MZ") {
    return null;
  }
  const peOffset = buffer.readUInt32LE(0x3c);
  if (
    peOffset + 6 > buffer.length ||
    buffer.toString("ascii", peOffset, peOffset + 4) !== "PE\0\0"
  ) {
    return null;
  }
  return buffer.readUInt16LE(peOffset + 4);
}

function describeMachine(machine) {
  for (const [arch, entry] of Object.entries(ARCHES)) {
    if (entry.peMachine === machine) return `${arch} (${entry.rust})`;
  }
  return machine === null ? "not a Windows PE executable" : `PE machine 0x${machine.toString(16)}`;
}

function resolveExecutable(explicitPath, arch) {
  const archInfo = ARCHES[arch];
  const targetPath = join(targetDir, archInfo.rust, "release", executableName);
  const hostPath = join(targetDir, "release", executableName);

  let candidate;
  if (explicitPath) {
    candidate = resolve(explicitPath);
    if (!existsSync(candidate) || !statSync(candidate).isFile()) {
      throw new Error(`--exe file not found: ${candidate}`);
    }
  } else if (existsSync(targetPath)) {
    candidate = targetPath;
  } else if (existsSync(hostPath)) {
    candidate = hostPath;
  } else {
    throw new Error(
      [
        `Could not find ${executableName} for ${archInfo.rust}.`,
        `Build it first: npm run tauri build -- --no-bundle --target ${archInfo.rust}`,
      ].join(" "),
    );
  }

  const machine = readPeMachine(candidate);
  if (machine !== archInfo.peMachine) {
    throw new Error(
      [
        `${candidate} is ${describeMachine(machine)}, but ${arch} needs an executable for ${archInfo.rust}.`,
        `Build it with: npm run tauri build -- --no-bundle --target ${archInfo.rust}`,
      ].join(" "),
    );
  }
  return candidate;
}

function escapeXml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&apos;");
}

function renderManifest(identity, version, arch) {
  const templatePath = join(appDir, "msix", "AppxManifest.xml");
  let manifest = readFileSync(templatePath, "utf8");
  const tokens = {
    IDENTITY_NAME: identity.identityName,
    PUBLISHER: identity.publisher,
    VERSION: version,
    ARCH: ARCHES[arch].msix,
    PUBLISHER_DISPLAY_NAME: identity.publisherDisplayName,
    DISPLAY_NAME: identity.displayName,
    EXECUTABLE_NAME: executableName,
  };
  for (const [token, value] of Object.entries(tokens)) {
    manifest = manifest.replaceAll(`{{${token}}}`, escapeXml(value));
  }
  const leftover = /\{\{[A-Z][A-Z0-9_]*\}\}/.exec(manifest);
  if (leftover) {
    throw new Error(`Unresolved manifest token ${leftover[0]} in msix/AppxManifest.xml.`);
  }
  return manifest;
}

function writeAssets(assetsDir) {
  mkdirSync(assetsDir, { recursive: true });
  for (const [name, baseSize] of LOGO_BASES) {
    writeFileSync(join(assetsDir, `${name}.png`), iconPng(baseSize));
    for (const scale of SCALES) {
      const size = Math.round((baseSize * scale) / 100);
      writeFileSync(join(assetsDir, `${name}.scale-${scale}.png`), iconPng(size));
    }
  }
  for (const targetSize of TARGET_SIZES) {
    for (const suffix of ALTERNATE_FORMS) {
      writeFileSync(
        join(assetsDir, `Square44x44Logo.targetsize-${targetSize}${suffix}.png`),
        iconPng(targetSize),
      );
    }
  }
}

// MakePri indexes the scale/targetsize variants into resources.pri so the
// Windows shell can pick the right asset. The config file itself is removed
// before packing.
function writeResourceIndex(stageDir, makepri) {
  const configPath = join(stageDir, "priconfig.xml");
  const outputPath = join(stageDir, "resources.pri");
  runTool(makepri, ["createconfig", "/cf", configPath, "/dq", "en-US", "/o"], {
    capture: true,
  });
  // The default config emits autoResourcePackage entries (Language/Scale/
  // DXFeatureLevel), which makes MakePri split the scale variants into separate
  // resources.scale-*.pri satellite files. A single-package Store app does not
  // need resource packs, so drop that block to keep everything in one index.
  const config = readFileSync(configPath, "utf8");
  writeFileSync(
    configPath,
    config.replace(/\s*<packaging>[\s\S]*?<\/packaging>/g, ""),
    "utf8",
  );
  runTool(
    makepri,
    ["new", "/pr", stageDir, "/cf", configPath, "/of", outputPath, "/o"],
    { capture: true },
  );
  rmSync(configPath, { force: true });
}

function main() {
  const { values } = parseArgs({
    options: {
      arch: { type: "string" },
      target: { type: "string" },
      exe: { type: "string" },
      version: { type: "string" },
      identity: { type: "string" },
      "out-dir": { type: "string" },
      makeappx: { type: "string" },
      makepri: { type: "string" },
      help: { type: "boolean", short: "h" },
    },
    allowPositionals: false,
  });

  if (values.help) {
    console.log(help);
    return;
  }
  if (process.platform !== "win32") {
    throw new Error("MSIX packaging needs Windows, the Windows SDK makeappx.exe and a Windows build.");
  }

  const arch = resolveArch(values);
  const archInfo = ARCHES[arch];
  const identity = loadIdentity(values.identity);
  validateIdentity(identity);
  warnIfPlaceholders(identity);

  const version = values.version
    ? validateMsixVersion(values.version)
    : storeVersionFromSemver(appVersionFromCargo());
  const exePath = resolveExecutable(values.exe, arch);
  const makeappx = findMakeAppx(values.makeappx);
  const makepri = findMakePri(values.makepri);

  const outDir = resolve(values["out-dir"] ?? join(targetDir, "msix"));
  const outFile = join(outDir, `${productName()}_${version}_${archInfo.msix}.msix`);
  const stageDir = join(outDir, `.stage-${archInfo.msix}`);

  mkdirSync(outDir, { recursive: true });
  rmSync(stageDir, { recursive: true, force: true });
  mkdirSync(stageDir, { recursive: true });

  console.log(`Packaging ${productName()} ${version} (${archInfo.msix})`);
  console.log(`  executable: ${exePath}`);
  console.log(`  identity:   ${identity.identityName}`);
  console.log(`  makeappx:   ${makeappx}`);
  console.log(`  makepri:    ${makepri}`);

  try {
    writeFileSync(
      join(stageDir, "AppxManifest.xml"),
      renderManifest(identity, version, arch),
      "utf8",
    );
    writeAssets(join(stageDir, "Assets"));
    copyFileSync(exePath, join(stageDir, executableName));
    writeResourceIndex(stageDir, makepri);
    runMakeAppx(makeappx, ["pack", "/d", stageDir, "/p", outFile, "/o"]);
  } catch (error) {
    console.error(`Staging directory kept for inspection: ${stageDir}`);
    throw error;
  }
  rmSync(stageDir, { recursive: true, force: true });

  const sizeMb = (statSync(outFile).size / (1024 * 1024)).toFixed(2);
  console.log(`\nCreated ${outFile} (${sizeMb} MB)`);
}

try {
  main();
} catch (error) {
  console.error(`\nError: ${formatError(error)}`);
  process.exitCode = 1;
}

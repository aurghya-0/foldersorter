// Shared helpers for the MSIX packaging scripts.

import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { basename, delimiter, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));

export const appDir = resolve(here, "..");
export const targetDir = join(appDir, "src-tauri", "target");
export const executableName = "foldersorter-desktop.exe";

/** Supported package architectures: MSIX name, Rust target triple, PE machine. */
export const ARCHES = {
  x64: { msix: "x64", rust: "x86_64-pc-windows-msvc", peMachine: 0x8664, order: 0 },
  arm64: { msix: "arm64", rust: "aarch64-pc-windows-msvc", peMachine: 0xaa64, order: 1 },
  x86: { msix: "x86", rust: "i686-pc-windows-msvc", peMachine: 0x014c, order: 2 },
};

export function archForTarget(triple) {
  const entry = Object.entries(ARCHES).find(([, arch]) => arch.rust === triple);
  return entry ? entry[0] : null;
}

export function hostArch() {
  if (process.arch === "x64") return "x64";
  if (process.arch === "arm64") return "arm64";
  if (process.arch === "ia32") return "x86";
  return null;
}

export function appVersionFromCargo() {
  const cargoToml = readFileSync(join(appDir, "src-tauri", "Cargo.toml"), "utf8");
  const match = /^version\s*=\s*"([^"]+)"/m.exec(cargoToml);
  if (!match) {
    throw new Error("Could not read the package version from src-tauri/Cargo.toml.");
  }
  return match[1];
}

export function productName() {
  try {
    const config = JSON.parse(
      readFileSync(join(appDir, "src-tauri", "tauri.conf.json"), "utf8"),
    );
    if (typeof config.productName === "string" && config.productName.trim()) {
      return config.productName.trim();
    }
  } catch {
    // Fall through to the default name.
  }
  return "FolderSorter";
}

/**
 * Converts the app's semantic version into a Store-valid four-part package
 * version.
 *
 * Microsoft Store requires the first section to be nonzero and reserves the
 * fourth section (it must be 0 when packaging). Offsetting the major section
 * by one keeps 0.x app versions valid and keeps ordering monotonic across a
 * later 1.0 release: 0.1.3 -> 1.1.3.0, 0.1.4 -> 1.1.4.0, 1.0.0 -> 2.0.0.0.
 */
export function storeVersionFromSemver(semver) {
  const match = /^(\d+)\.(\d+)\.(\d+)(?:[-+].*)?$/.exec(semver.trim());
  if (!match) {
    throw new Error(
      `Cannot convert app version "${semver}" to an MSIX version; expected MAJOR.MINOR.PATCH.`,
    );
  }
  const [major, minor, patch] = match.slice(1, 4).map(Number);
  return validateMsixVersion(`${major + 1}.${minor}.${patch}.0`);
}

export function validateMsixVersion(version) {
  const parts = String(version).trim().split(".");
  if (parts.length !== 4 || parts.some((part) => !/^\d+$/.test(part))) {
    throw new Error(
      `MSIX version "${version}" must have four numeric sections (major.minor.build.revision).`,
    );
  }
  const numbers = parts.map(Number);
  if (numbers.some((number) => number > 65535)) {
    throw new Error(`MSIX version "${version}" sections must be between 0 and 65535.`);
  }
  if (numbers[0] === 0) {
    throw new Error(
      `MSIX version "${version}" is rejected by the Microsoft Store: the first section cannot be 0.`,
    );
  }
  if (numbers[3] !== 0) {
    throw new Error(
      `MSIX version "${version}" must leave the fourth section at 0; the Microsoft Store reserves it.`,
    );
  }
  return numbers.join(".");
}

function compareVersionsDesc(a, b) {
  const left = a.split(".").map(Number);
  const right = b.split(".").map(Number);
  const length = Math.max(left.length, right.length);
  for (let index = 0; index < length; index += 1) {
    const difference = (right[index] ?? 0) - (left[index] ?? 0);
    if (difference !== 0) {
      return difference;
    }
  }
  return b.localeCompare(a);
}

function existingFile(candidate) {
  return candidate && existsSync(candidate) ? candidate : null;
}

function findSdkTool(toolName, explicitPath, envName, envKey) {
  if (explicitPath) {
    const resolved = resolve(explicitPath);
    if (!existsSync(resolved)) {
      throw new Error(`${toolName} not found at --${envKey} path: ${resolved}`);
    }
    return resolved;
  }

  const fromEnv = process.env[envName]?.trim();
  if (fromEnv) {
    const resolved = resolve(fromEnv);
    if (!existsSync(resolved)) {
      throw new Error(`${toolName} not found at ${envName} path: ${resolved}`);
    }
    return resolved;
  }

  const roots = [
    process.env["ProgramFiles(x86)"],
    process.env.ProgramFiles,
    "C:\\Program Files (x86)",
    "C:\\Program Files",
  ].filter((root, index, all) => root && all.indexOf(root) === index);

  const hostPreference =
    process.arch === "arm64"
      ? ["arm64", "x64", "x86"]
      : process.arch === "ia32"
        ? ["x86", "x64", "arm64"]
        : ["x64", "arm64", "x86"];

  for (const root of roots) {
    const binRoot = join(root, "Windows Kits", "10", "bin");
    if (!existsSync(binRoot)) continue;
    const versions = readdirSync(binRoot, { withFileTypes: true })
      .filter((entry) => entry.isDirectory() && /^\d+(?:\.\d+)+$/.test(entry.name))
      .map((entry) => entry.name)
      .sort(compareVersionsDesc);
    for (const version of versions) {
      for (const arch of hostPreference) {
        const candidate = existingFile(join(binRoot, version, arch, toolName));
        if (candidate) return candidate;
      }
    }
  }

  for (const directory of (process.env.PATH ?? "").split(delimiter)) {
    if (!directory) continue;
    const candidate = existingFile(join(directory, toolName));
    if (candidate) return candidate;
  }

  throw new Error(
    `Could not find ${toolName}. Install the Windows SDK (or Visual Studio with the Windows SDK/MSIX tools), ` +
      `or pass --${envKey} <path> (or set ${envName}).`,
  );
}

/** Locates makeappx.exe from an explicit path/MAKEAPPX, the Windows SDK or PATH. */
export function findMakeAppx(explicitPath) {
  return findSdkTool("makeappx.exe", explicitPath, "MAKEAPPX", "makeappx");
}

/** Locates makepri.exe from an explicit path/MAKEPRI, the Windows SDK or PATH. */
export function findMakePri(explicitPath) {
  return findSdkTool("makepri.exe", explicitPath, "MAKEPRI", "makepri");
}

export function runTool(toolPath, args, { capture = false } = {}) {
  const result = spawnSync(toolPath, args, {
    encoding: "utf8",
    stdio: capture ? "pipe" : "inherit",
  });
  if (result.error) {
    throw result.error;
  }
  if (result.status !== 0) {
    if (capture) {
      if (result.stdout?.trim()) console.error(result.stdout.trim());
      if (result.stderr?.trim()) console.error(result.stderr.trim());
    }
    throw new Error(
      `${basename(toolPath)} ${args[0]} failed with exit code ${result.status ?? "unknown"}.`,
    );
  }
  return result;
}

export function runMakeAppx(makeappx, args) {
  runTool(makeappx, args);
}

export function formatError(error) {
  return error instanceof Error ? error.message : String(error);
}

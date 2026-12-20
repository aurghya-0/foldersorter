#!/usr/bin/env node
"use strict";

const fs = require("node:fs");
const path = require("node:path");
const { spawnSync } = require("node:child_process");

const mainPackage = require("../package.json");
const platformKey = `${process.platform}-${process.arch}`;
const supportedPlatforms = new Set([
  "win32-x64",
  "win32-arm64", // Windows on ARM runs the x64 binary under emulation.
  "linux-x64",
  "linux-arm64",
  "darwin-x64",
  "darwin-arm64",
]);

if (!supportedPlatforms.has(platformKey)) {
  console.error(`foldersorter does not support ${platformKey}.`);
  console.error(
    "Install it with cargo, winget, Homebrew, apt or snap instead.",
  );
  process.exit(1);
}

// @scope/foldersorter -> @scope/foldersorter-win32-x64
const packageName =
  platformKey === "win32-arm64"
    ? `${mainPackage.name}-win32-x64`
    : `${mainPackage.name}-${platformKey}`;

let packageJson;
try {
  packageJson = require.resolve(`${packageName}/package.json`);
} catch {
  console.error(`The ${packageName} package is missing.`);
  console.error("Reinstall with: npm install foldersorter");
  process.exit(1);
}

const binary = path.join(
  path.dirname(packageJson),
  "bin",
  process.platform === "win32" ? "foldersorter.exe" : "foldersorter",
);
if (!fs.existsSync(binary)) {
  console.error(`The foldersorter binary is missing at ${binary}.`);
  process.exit(1);
}

// npm tarballs normally keep the executable bit, but make sure the binary is
// runnable even if the package was published from a platform that cannot set
// Unix permissions.
if (process.platform !== "win32") {
  try {
    fs.chmodSync(binary, 0o755);
  } catch {
    // Not fatal: spawning will report a permission error if it matters.
  }
}

const result = spawnSync(binary, process.argv.slice(2), { stdio: "inherit" });
if (result.error) {
  console.error(result.error.message);
  process.exit(1);
}
process.exit(result.status === null ? 1 : result.status);

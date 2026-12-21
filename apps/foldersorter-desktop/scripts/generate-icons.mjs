// Draws the app icon and writes every format the Tauri bundler asks for.
//
//   node scripts/generate-icons.mjs
//
// The icon is generated rather than stored as a source image so the repo does
// not need a binary design file. Replace src-tauri/icons/* with your own art
// (or run `npx @tauri-apps/cli icon path/to/icon.png`) whenever you like.
// The pixel artwork lives in icon-art.mjs, shared with package-msix.mjs.

import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { iconPng } from "./icon-art.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const outputDir = join(here, "..", "src-tauri", "icons");

function buildIco(images) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(images.length, 4);

  const entries = [];
  let offset = 6 + images.length * 16;
  for (const image of images) {
    const entry = Buffer.alloc(16);
    entry[0] = image.size >= 256 ? 0 : image.size;
    entry[1] = image.size >= 256 ? 0 : image.size;
    entry.writeUInt16LE(1, 4);
    entry.writeUInt16LE(32, 6);
    entry.writeUInt32LE(image.png.length, 8);
    entry.writeUInt32LE(offset, 12);
    offset += image.png.length;
    entries.push(entry);
  }

  return Buffer.concat([header, ...entries, ...images.map((image) => image.png)]);
}

function buildIcns(images) {
  const body = images.map(({ type, png }) => {
    const head = Buffer.alloc(8);
    head.write(type, 0, 4, "ascii");
    head.writeUInt32BE(png.length + 8, 4);
    return Buffer.concat([head, png]);
  });
  const head = Buffer.alloc(8);
  head.write("icns", 0, 4, "ascii");
  head.writeUInt32BE(body.reduce((total, item) => total + item.length, 8), 4);
  return Buffer.concat([head, ...body]);
}

mkdirSync(outputDir, { recursive: true });

const pngTargets = [
  ["32x32.png", 32],
  ["128x128.png", 128],
  ["128x128@2x.png", 256],
  ["icon.png", 512],
];
for (const [name, size] of pngTargets) {
  writeFileSync(join(outputDir, name), iconPng(size));
}

// The sidebar header shows the mark too, so it ships with the frontend assets.
writeFileSync(join(here, "..", "public", "icon.png"), iconPng(128));

writeFileSync(
  join(outputDir, "icon.ico"),
  buildIco([16, 24, 32, 48, 64, 128, 256].map((size) => ({ size, png: iconPng(size) }))),
);

writeFileSync(
  join(outputDir, "icon.icns"),
  buildIcns([
    { type: "icp4", png: iconPng(16) },
    { type: "icp5", png: iconPng(32) },
    { type: "icp6", png: iconPng(64) },
    { type: "ic07", png: iconPng(128) },
    { type: "ic08", png: iconPng(256) },
    { type: "ic09", png: iconPng(512) },
    { type: "ic10", png: iconPng(1024) },
    { type: "ic11", png: iconPng(32) },
    { type: "ic12", png: iconPng(64) },
    { type: "ic13", png: iconPng(256) },
    { type: "ic14", png: iconPng(512) },
  ]),
);

console.log(`Wrote icons to ${outputDir}`);

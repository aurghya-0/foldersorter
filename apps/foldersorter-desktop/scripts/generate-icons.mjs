// Draws the app icon and writes every format the Tauri bundler asks for.
//
//   node scripts/generate-icons.mjs
//
// The icon is generated rather than stored as a source image so the repo does
// not need a binary design file. Replace src-tauri/icons/* with your own art
// (or run `npx @tauri-apps/cli icon path/to/icon.png`) whenever you like.

import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { deflateSync } from "node:zlib";

const here = dirname(fileURLToPath(import.meta.url));
const outputDir = join(here, "..", "src-tauri", "icons");
const SIZE = 1024;

const clamp01 = (value) => (value < 0 ? 0 : value > 1 ? 1 : value);

/** Signed distance to a rounded rectangle, in pixels. */
function roundRectDistance(px, py, x0, y0, x1, y1, radius) {
  const centerX = (x0 + x1) / 2;
  const centerY = (y0 + y1) / 2;
  const halfWidth = (x1 - x0) / 2 - radius;
  const halfHeight = (y1 - y0) / 2 - radius;
  const qx = Math.abs(px - centerX) - halfWidth;
  const qy = Math.abs(py - centerY) - halfHeight;
  const outside = Math.hypot(Math.max(qx, 0), Math.max(qy, 0));
  const inside = Math.min(Math.max(qx, qy), 0);
  return outside + inside - radius;
}

function triangleDistance(px, py, a, b, c) {
  // Positive inside the triangle, negative outside; only the sign matters.
  const edge = (p, q) => (q[0] - p[0]) * (py - p[1]) - (q[1] - p[1]) * (px - p[0]);
  const d1 = edge(a, b);
  const d2 = edge(b, c);
  const d3 = edge(c, a);
  const inside = (d1 >= 0 && d2 >= 0 && d3 >= 0) || (d1 <= 0 && d2 <= 0 && d3 <= 0);
  return inside ? 1 : -1;
}

function mix(from, to, t) {
  return [
    from[0] + (to[0] - from[0]) * t,
    from[1] + (to[1] - from[1]) * t,
    from[2] + (to[2] - from[2]) * t,
  ];
}

const pixels = new Uint8Array(SIZE * SIZE * 4);

function paint(x, y, coverage, color, alpha = 1) {
  const amount = coverage * alpha;
  if (amount <= 0) {
    return;
  }
  const index = (y * SIZE + x) * 4;
  pixels[index] = pixels[index] * (1 - amount) + color[0] * amount;
  pixels[index + 1] = pixels[index + 1] * (1 - amount) + color[1] * amount;
  pixels[index + 2] = pixels[index + 2] * (1 - amount) + color[2] * amount;
  pixels[index + 3] = Math.min(255, pixels[index + 3] * (1 - amount) + 255 * amount);
}

function fill(distance, color) {
  for (let y = 0; y < SIZE; y += 1) {
    for (let x = 0; x < SIZE; x += 1) {
      const coverage = clamp01(0.5 - distance(x + 0.5, y + 0.5));
      if (coverage > 0) {
        paint(x, y, coverage, typeof color === "function" ? color(x, y) : color);
      }
    }
  }
}

// Background: rounded square with a blue-to-teal gradient.
fill(
  (x, y) => roundRectDistance(x, y, 40, 40, SIZE - 40, SIZE - 40, 216),
  (x, y) => mix([37, 99, 235], [13, 148, 136], clamp01((x / SIZE) * 0.55 + (y / SIZE) * 0.45)),
);

// Folder tab, then the folder body on top of it.
fill((x, y) => roundRectDistance(x, y, 168, 286, 540, 470, 46), [234, 179, 8]);
fill(
  (x, y) => roundRectDistance(x, y, 168, 392, 856, 800, 58),
  (x, y) => mix([251, 191, 36], [245, 158, 11], clamp01((y - 392) / 408)),
);

// Down arrow: files dropping into the folder.
fill((x, y) => roundRectDistance(x, y, 478, 486, 546, 660, 22), [255, 255, 255], 0.96);
fill((x, y) => (triangleDistance(x, y, [408, 632], [616, 632], [512, 764]) > 0 ? -1 : 1), [255, 255, 255], 0.96);

function resize(source, sourceSize, targetSize) {
  const target = new Uint8Array(targetSize * targetSize * 4);
  for (let y = 0; y < targetSize; y += 1) {
    const y0 = Math.floor((y * sourceSize) / targetSize);
    const y1 = Math.max(y0 + 1, Math.floor(((y + 1) * sourceSize) / targetSize));
    for (let x = 0; x < targetSize; x += 1) {
      const x0 = Math.floor((x * sourceSize) / targetSize);
      const x1 = Math.max(x0 + 1, Math.floor(((x + 1) * sourceSize) / targetSize));
      let red = 0;
      let green = 0;
      let blue = 0;
      let alpha = 0;
      let count = 0;
      for (let sy = y0; sy < y1; sy += 1) {
        for (let sx = x0; sx < x1; sx += 1) {
          const index = (sy * sourceSize + sx) * 4;
          red += source[index];
          green += source[index + 1];
          blue += source[index + 2];
          alpha += source[index + 3];
          count += 1;
        }
      }
      const index = (y * targetSize + x) * 4;
      target[index] = Math.round(red / count);
      target[index + 1] = Math.round(green / count);
      target[index + 2] = Math.round(blue / count);
      target[index + 3] = Math.round(alpha / count);
    }
  }
  return target;
}

const crcTable = (() => {
  const table = new Uint32Array(256);
  for (let index = 0; index < 256; index += 1) {
    let value = index;
    for (let bit = 0; bit < 8; bit += 1) {
      value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1;
    }
    table[index] = value >>> 0;
  }
  return table;
})();

function crc32(buffer) {
  let crc = 0xffffffff;
  for (const byte of buffer) {
    crc = crcTable[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length, 0);
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body), 0);
  return Buffer.concat([length, body, crc]);
}

function encodePng(rgba, size) {
  const stride = size * 4;
  const raw = Buffer.alloc((stride + 1) * size);
  for (let y = 0; y < size; y += 1) {
    raw[y * (stride + 1)] = 0;
    Buffer.from(rgba.buffer, rgba.byteOffset + y * stride, stride).copy(
      raw,
      y * (stride + 1) + 1,
    );
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(size, 0);
  header.writeUInt32BE(size, 4);
  header[8] = 8; // bit depth
  header[9] = 6; // truecolour with alpha
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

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

const cache = new Map();
function pngFor(size) {
  if (!cache.has(size)) {
    cache.set(size, encodePng(size === SIZE ? pixels : resize(pixels, SIZE, size), size));
  }
  return cache.get(size);
}

mkdirSync(outputDir, { recursive: true });

const pngTargets = [
  ["32x32.png", 32],
  ["128x128.png", 128],
  ["128x128@2x.png", 256],
  ["icon.png", 512],
];
for (const [name, size] of pngTargets) {
  writeFileSync(join(outputDir, name), pngFor(size));
}

// The sidebar header shows the mark too, so it ships with the frontend assets.
writeFileSync(join(here, "..", "public", "icon.png"), pngFor(128));

writeFileSync(
  join(outputDir, "icon.ico"),
  buildIco([16, 24, 32, 48, 64, 128, 256].map((size) => ({ size, png: pngFor(size) }))),
);

writeFileSync(
  join(outputDir, "icon.icns"),
  buildIcns([
    { type: "icp4", png: pngFor(16) },
    { type: "icp5", png: pngFor(32) },
    { type: "icp6", png: pngFor(64) },
    { type: "ic07", png: pngFor(128) },
    { type: "ic08", png: pngFor(256) },
    { type: "ic09", png: pngFor(512) },
    { type: "ic10", png: pngFor(1024) },
    { type: "ic11", png: pngFor(32) },
    { type: "ic12", png: pngFor(64) },
    { type: "ic13", png: pngFor(256) },
    { type: "ic14", png: pngFor(512) },
  ]),
);

console.log(`Wrote icons to ${outputDir}`);

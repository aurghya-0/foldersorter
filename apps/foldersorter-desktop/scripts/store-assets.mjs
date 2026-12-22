// Generates Microsoft Store listing artwork from the shared app mark:
//   store-assets/tile-300x300.png    (300x300 Store tile icon)
//   store-assets/hero-1920x1080.png  (16:9 hero / super hero art)
//
// Listing screenshots are captured separately from the built Tauri app.
// Usage: node scripts/store-assets.mjs
// Set BROWSER_PATH to an Edge/Chrome executable if it is not in a standard location.

import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { iconPng } from "./icon-art.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const OUT = join(ROOT, "store-assets");

const HERO_HTML = `<!doctype html>
<html>
<head>
<meta charset="utf-8">
<title>FolderSorter Store Hero</title>
<style>
  * { box-sizing: border-box; }
  html, body { margin: 0; padding: 0; width: 1920px; height: 1080px; overflow: hidden; background: #06101e; }
  .stage {
    position: relative;
    width: 1920px;
    height: 1080px;
    overflow: hidden;
    background:
      radial-gradient(900px 700px at 17% 10%, rgba(37, 99, 235, .50), transparent 70%),
      radial-gradient(920px 800px at 88% 88%, rgba(13, 148, 136, .44), transparent 70%),
      radial-gradient(720px 560px at 52% 45%, rgba(56, 189, 248, .17), transparent 72%),
      linear-gradient(135deg, #0c1a33 0%, #081324 48%, #05101a 100%);
  }
  .dots {
    position: absolute; inset: 0;
    background-image: radial-gradient(rgba(255, 255, 255, .11) 1.5px, transparent 1.6px);
    background-size: 37px 37px;
    -webkit-mask-image: radial-gradient(ellipse 78% 82% at 50% 47%, rgba(0, 0, 0, .95), transparent 76%);
    mask-image: radial-gradient(ellipse 78% 82% at 50% 47%, rgba(0, 0, 0, .95), transparent 76%);
    opacity: .65;
  }
  .ring {
    position: absolute; left: 960px; top: 490px; border-radius: 50%;
    transform: translate(-50%, -50%);
    border: 1.5px solid rgba(255, 255, 255, .055);
  }
  .ring.r1 { width: 590px; height: 590px; border-color: rgba(125, 211, 252, .12); }
  .ring.r2 { width: 740px; height: 740px; }
  .ring.r3 { width: 910px; height: 910px; border-color: rgba(255, 255, 255, .04); }
  .ring.r4 { width: 1090px; height: 1090px; border-color: rgba(255, 255, 255, .025); }

  .brand-glow {
    position: absolute; left: 960px; top: 490px; width: 820px; height: 700px;
    transform: translate(-50%, -50%);
    background: radial-gradient(closest-side, rgba(56, 189, 248, .30), rgba(37, 99, 235, .12) 55%, transparent 100%);
  }
  .brand {
    position: absolute; left: 735px; top: 265px; width: 450px; height: 450px;
    filter: drop-shadow(0 38px 64px rgba(0, 0, 0, .55)) drop-shadow(0 0 56px rgba(56, 189, 248, .32));
  }

  .tile {
    position: absolute;
    display: grid;
    place-items: center;
    border-radius: 29%;
    background: linear-gradient(145deg, rgba(255, 255, 255, .16), rgba(255, 255, 255, .045));
    border: 1.5px solid rgba(255, 255, 255, .18);
    box-shadow:
      0 28px 56px rgba(0, 0, 0, .38),
      inset 0 1.5px 0 rgba(255, 255, 255, .24),
      inset 0 -1px 0 rgba(255, 255, 255, .05);
  }
  .tile::before {
    content: "";
    position: absolute;
    inset: 24%;
    border-radius: 50%;
    background: var(--c1);
    filter: blur(30px);
    opacity: .34;
  }
  .glyph {
    position: relative;
    width: 60%;
    height: 60%;
    border-radius: 26%;
    display: grid;
    place-items: center;
    background: linear-gradient(145deg, var(--c1), var(--c2));
    box-shadow:
      0 14px 28px var(--glow),
      inset 0 2px 0 rgba(255, 255, 255, .38),
      inset 0 -2px 0 rgba(0, 0, 0, .14);
  }
  .glyph svg {
    width: 60%;
    height: 60%;
    fill: none;
    stroke: #fff;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
    filter: drop-shadow(0 2px 3px rgba(0, 0, 0, .22));
  }

  .images { --c1: #f58bb9; --c2: #dc4f8d; --glow: rgba(240, 122, 176, .45); }
  .documents { --c1: #7cb4ff; --c2: #2f6fe0; --glow: rgba(91, 155, 248, .45); }
  .videos { --c1: #bfa8ff; --c2: #7b5be6; --glow: rgba(167, 139, 250, .45); }
  .audio { --c1: #fbd06e; --c2: #df991b; --glow: rgba(245, 185, 66, .45); }
  .archives { --c1: #fdad63; --c2: #e76d15; --glow: rgba(251, 146, 60, .45); }
  .code { --c1: #6fd2fb; --c2: #0b9fd8; --glow: rgba(56, 189, 248, .45); }

  /* Scattered, not-yet-sorted files on the left */
  .s1 { left: 118px; top: 172px; width: 150px; height: 150px; transform: rotate(-14deg); }
  .s2 { left: 392px; top: 148px; width: 128px; height: 128px; transform: rotate(9deg); }
  .s3 { left: 92px; top: 452px; width: 158px; height: 158px; transform: rotate(8deg); }
  .s4 { left: 398px; top: 412px; width: 130px; height: 130px; transform: rotate(-8deg); }
  .s5 { left: 196px; top: 662px; width: 138px; height: 138px; transform: rotate(-15deg); }
  .s6 { left: 468px; top: 636px; width: 122px; height: 122px; transform: rotate(13deg); }

  /* Neatly grouped rows on the right */
  .grid {
    position: absolute;
    left: 1372px;
    top: 248px;
    display: grid;
    grid-template-columns: repeat(2, 142px);
    grid-template-rows: repeat(3, 142px);
    gap: 22px;
  }
  .grid .tile { position: relative; border-radius: 30px; }

  .vignette {
    position: absolute; inset: 0;
    background:
      linear-gradient(to bottom, transparent 70%, rgba(2, 7, 15, .42) 100%),
      radial-gradient(ellipse 85% 85% at 50% 45%, transparent 58%, rgba(2, 6, 14, .5) 100%);
  }
</style>
</head>
<body>
<div class="stage">
  <div class="dots"></div>

  <div class="ring r4"></div>
  <div class="ring r3"></div>
  <div class="ring r2"></div>
  <div class="ring r1"></div>

  <div class="brand-glow"></div>
  <img class="brand" src="icon.png" alt="">

  <!-- scattered files -->
  <div class="tile images s1">
    <div class="glyph">
      <svg viewBox="0 0 24 24"><rect x="3" y="5" width="18" height="14" rx="3"/><circle cx="8.5" cy="10" r="1.5"/><path d="m5 17 4.2-4.2 3.4 3.4 2.7-2.7L20 18"/></svg>
    </div>
  </div>
  <div class="tile documents s2">
    <div class="glyph">
      <svg viewBox="0 0 24 24"><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/><path d="M9 13h6"/><path d="M9 17h4"/></svg>
    </div>
  </div>
  <div class="tile videos s3">
    <div class="glyph">
      <svg viewBox="0 0 24 24"><rect x="3" y="5" width="18" height="14" rx="4"/><path d="M10 9.2 15.2 12 10 14.8z" fill="#fff" stroke="none"/></svg>
    </div>
  </div>
  <div class="tile audio s4">
    <div class="glyph">
      <svg viewBox="0 0 24 24"><path d="M9 18V5l11-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="17" cy="16" r="3"/></svg>
    </div>
  </div>
  <div class="tile archives s5">
    <div class="glyph">
      <svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="5" rx="2"/><path d="M5 9v9a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9"/><path d="M10 13h4"/></svg>
    </div>
  </div>
  <div class="tile code s6">
    <div class="glyph">
      <svg viewBox="0 0 24 24"><path d="m8 8-4 4 4 4"/><path d="m16 8 4 4-4 4"/><path d="m13.5 6-3 12"/></svg>
    </div>
  </div>

  <!-- organised category grid -->
  <div class="grid">
    <div class="tile images">
      <div class="glyph">
        <svg viewBox="0 0 24 24"><rect x="3" y="5" width="18" height="14" rx="3"/><circle cx="8.5" cy="10" r="1.5"/><path d="m5 17 4.2-4.2 3.4 3.4 2.7-2.7L20 18"/></svg>
      </div>
    </div>
    <div class="tile documents">
      <div class="glyph">
        <svg viewBox="0 0 24 24"><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/><path d="M9 13h6"/><path d="M9 17h4"/></svg>
      </div>
    </div>
    <div class="tile videos">
      <div class="glyph">
        <svg viewBox="0 0 24 24"><rect x="3" y="5" width="18" height="14" rx="4"/><path d="M10 9.2 15.2 12 10 14.8z" fill="#fff" stroke="none"/></svg>
      </div>
    </div>
    <div class="tile audio">
      <div class="glyph">
        <svg viewBox="0 0 24 24"><path d="M9 18V5l11-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="17" cy="16" r="3"/></svg>
      </div>
    </div>
    <div class="tile archives">
      <div class="glyph">
        <svg viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="5" rx="2"/><path d="M5 9v9a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V9"/><path d="M10 13h4"/></svg>
      </div>
    </div>
    <div class="tile code">
      <div class="glyph">
        <svg viewBox="0 0 24 24"><path d="m8 8-4 4 4 4"/><path d="m16 8 4 4-4 4"/><path d="m13.5 6-3 12"/></svg>
      </div>
    </div>
  </div>

  <div class="vignette"></div>
</div>
</body>
</html>`;

function findBrowser() {
  const candidates = [
    process.env.BROWSER_PATH,
    "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe",
    "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
    "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
    "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "/usr/bin/microsoft-edge",
  ].filter(Boolean);
  return candidates.find((candidate) => existsSync(candidate)) ?? null;
}

mkdirSync(OUT, { recursive: true });

const tilePath = join(OUT, "tile-300x300.png");
writeFileSync(tilePath, iconPng(300));
console.log(`wrote ${tilePath} (300x300)`);

const browser = findBrowser();
if (!browser) {
  throw new Error(
    "Could not find Edge or Chrome. Set BROWSER_PATH to a Chromium-based browser executable.",
  );
}

const temp = mkdtempSync(join(tmpdir(), "foldersorter-store-"));
try {
  writeFileSync(join(temp, "icon.png"), iconPng(1024));
  writeFileSync(join(temp, "hero.html"), HERO_HTML);

  const heroPath = join(OUT, "hero-1920x1080.png");
  rmSync(heroPath, { force: true });
  const result = spawnSync(
    browser,
    [
      "--headless=new",
      "--disable-gpu",
      "--hide-scrollbars",
      "--force-device-scale-factor=1",
      "--window-size=1920,1080",
      `--user-data-dir=${join(temp, "profile")}`,
      `--screenshot=${heroPath}`,
      pathToFileURL(join(temp, "hero.html")).href,
    ],
    { encoding: "utf8" },
  );
  if (result.error) {
    throw result.error;
  }
  if (result.status !== 0) {
    throw new Error(`Browser exited with status ${result.status}: ${(result.stderr || "").trim()}`);
  }
  if (!existsSync(heroPath)) {
    throw new Error(`Browser did not write ${heroPath}`);
  }
  console.log(`wrote ${heroPath} (1920x1080)`);
} finally {
  rmSync(temp, { recursive: true, force: true });
}

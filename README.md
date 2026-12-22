<p align="center">
  <img src="assets/logo.png" alt="FolderSorter logo" width="120">
</p>

<h1 align="center">FolderSorter</h1>

<p align="center">
  <a href="https://github.com/aurghya-0/foldersorter/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/aurghya-0/foldersorter?style=flat-square"></a>
  <a href="https://github.com/aurghya-0/foldersorter/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/aurghya-0/foldersorter/actions/workflows/ci.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/github/license/aurghya-0/foldersorter?style=flat-square"></a>
  <a href="https://apps.microsoft.com/detail/9PJG25TF89VM"><img alt="Microsoft Store" src="https://img.shields.io/badge/Microsoft%20Store-FolderSorter-0067b8?style=flat-square&logo=microsoft"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-2f81f7?style=flat-square">
</p>

<p align="center">
  A cross-platform command-line tool written in Rust that organizes a folder by
  <b>month/year</b> and <b>file type</b>.<br>
  Every item lands in <code>YYYY-MM/&lt;Category&gt;/&lt;item&gt;</code>, using its modification
  month by default (configurable with <code>--date</code>) or the latest content date for folders.
</p>

<p align="center">
  <img src="assets/screenshot.png" alt="FolderSorter dry-run preview" width="720">
</p>

## Features

- **One command** turns a messy folder into a `YYYY-MM/<Category>/` structure.
- **Interactive mode** shows how much space each file category uses and asks before acting.
- **Preview first** - `--show-tree` prints the planned moves, `--dry-run` moves nothing.
- **Replayable plans** - save a plan as JSON and apply it later.
- **Undo** - every run is journaled and reversible, including deduplicated files.
- **Duplicate handling** - rename, skip, or dedupe identical files (verified by SHA-256).
- **Date sources** - modified, created, or EXIF capture date.
- **Configurable** - ignore patterns, custom extension mappings, and command defaults.
- **Cross-platform** - the same binary runs on Linux, macOS, and Windows.

## Installation

| Platform | Channels |
| --- | --- |
| 🐧 Linux | [apt](#linux-debianubuntu) · [npm](#any-platform-with-nodejs) · [release archive](#prebuilt-archives) |
| 🍎 macOS | [Homebrew](#macos) · [npm](#any-platform-with-nodejs) · [release archive](#prebuilt-archives) |
| 🪟 Windows | [Microsoft Store](#windows) · [CLI zip](#windows) · [npm](#any-platform-with-nodejs) |

All packages install both `foldersorter` and the short alias `fsrtr`
(for example `fsrtr sort .` or `fsrtr i .`).

### Linux (Debian/Ubuntu)

The apt repository is hosted at <https://aurghya-0.github.io/foldersorter/> and
signed with the FolderSorter archive key (fingerprint
`E3DC F44F 0E3E B399 BBBC F9D6 3B40 27E8 142F 3A5B`):

```sh
curl -fsSL https://aurghya-0.github.io/foldersorter/foldersorter-archive-keyring.gpg \
  | sudo tee /usr/share/keyrings/foldersorter-archive-keyring.gpg > /dev/null
echo "deb [signed-by=/usr/share/keyrings/foldersorter-archive-keyring.gpg] https://aurghya-0.github.io/foldersorter stable main" \
  | sudo tee /etc/apt/sources.list.d/foldersorter.list
sudo apt update
sudo apt install foldersorter
```

`amd64` and `arm64` packages are available. See
[packaging/README.md](packaging/README.md) for the repository layout and how
packages are published.

### macOS

Homebrew:

```sh
brew tap aurghya-0/tap
brew install foldersorter
```

Or install the formula directly from a clone:
`brew install --formula ./packaging/homebrew/foldersorter.rb`.
MacPorts users can find a `Portfile` in `packaging/macports/`.

### Windows

**Microsoft Store** - the desktop app is available at
<https://apps.microsoft.com/detail/9PJG25TF89VM>.

**Command line** - download `foldersorter-x86_64-pc-windows-msvc.zip` from the
[latest release](https://github.com/aurghya-0/foldersorter/releases/latest),
extract it, and add the folder to `PATH`:

```powershell
Invoke-WebRequest https://github.com/aurghya-0/foldersorter/releases/latest/download/foldersorter-x86_64-pc-windows-msvc.zip -OutFile foldersorter.zip
Expand-Archive foldersorter.zip -DestinationPath "$env:LOCALAPPDATA\Programs\FolderSorter" -Force
```

The zip contains `foldersorter.exe` and `fsrtr.exe`. Windows on ARM runs the
x64 build under emulation.

### Any platform with Node.js

```sh
npm install -g @aurghyadip/foldersorter
# or without installing:
npx @aurghyadip/foldersorter sort .
```

Requires Node.js 16 or newer. See [npm/README.md](npm/README.md) for details.

### Prebuilt archives

Every [release](https://github.com/aurghya-0/foldersorter/releases) attaches
single-binary archives:

| Target | Archive |
| --- | --- |
| `x86_64-unknown-linux-gnu` | `foldersorter-x86_64-unknown-linux-gnu.tar.gz` |
| `aarch64-unknown-linux-gnu` | `foldersorter-aarch64-unknown-linux-gnu.tar.gz` |
| `x86_64-apple-darwin` | `foldersorter-x86_64-apple-darwin.tar.gz` |
| `aarch64-apple-darwin` | `foldersorter-aarch64-apple-darwin.tar.gz` |
| `x86_64-pc-windows-msvc` | `foldersorter-x86_64-pc-windows-msvc.zip` |

For example, on Linux:

```sh
curl -fsSL https://github.com/aurghya-0/foldersorter/releases/latest/download/foldersorter-x86_64-unknown-linux-gnu.tar.gz | tar xz
sudo install -m755 foldersorter-x86_64-unknown-linux-gnu/foldersorter /usr/local/bin/
sudo ln -sf foldersorter /usr/local/bin/fsrtr
```

### From source

```sh
git clone https://github.com/aurghya-0/foldersorter
cd foldersorter
cargo build --release   # needs a recent Rust toolchain (edition 2024)
cargo test
```

The binary is `target/release/foldersorter.exe` on Windows and
`target/release/foldersorter` on macOS and Linux. Packages create the `fsrtr`
alias; for a manual install, create it yourself, e.g.
`ln -s foldersorter ~/.local/bin/fsrtr` (or copy the binary to `fsrtr.exe` on Windows).

## Usage

After installing, `foldersorter` and `fsrtr` are interchangeable.

One command:

```sh
foldersorter sort <PATH>                          # sort in place
foldersorter sort <PATH> --show-tree              # print the planned tree, then sort
foldersorter sort <PATH> --dry-run                # print the planned tree, move nothing
foldersorter sort <PATH> --dest <DIR>             # sort into a different folder
foldersorter sort <PATH> --date exif              # modified | created | exif
foldersorter sort <PATH> --duplicates skip        # rename | skip | dedupe
foldersorter sort <PATH> --plan-out plan.json     # save the plan as JSON
foldersorter sort <PATH> --json                   # machine-readable output
foldersorter apply plan.json [--dry-run] [--json] # apply a saved plan
foldersorter undo [last] [--dry-run] [--json]     # undo the most recent run
foldersorter usage [PATH] [--json]                # space used per file category
```

Interactive mode (run with no arguments, or `foldersorter interactive [PATH]`, alias `foldersorter i [PATH]`):

```sh
foldersorter
foldersorter interactive <PATH> --dest <DIR>
foldersorter i <PATH> --dest <DIR> --date created --duplicates dedupe
```

Interactive mode asks for the folder, shows how much space each file category uses
(the same breakdown as `foldersorter usage`), shows the planned counts, and lets you:

- show the tree preview, then confirm and sort
- show the tree preview only
- sort immediately without preview
- cancel

Terminal output is colorized (cyan accents, dim secondary text, green/red status marks) and
automatically falls back to plain text when output is piped or redirected.

## What the result looks like

```
Downloads/
├── 2026-12/
│   ├── Documents/
│   │   └── report.pdf
│   ├── Images/
│   │   └── photo.png
│   ├── Setup Files/
│   │   └── app-setup.exe
│   ├── Documents Folder/
│   │   └── ProjectDocs/
│   └── Apps Folder/
│       └── ToolApp/
```

## Plans and automation

- `--plan-out plan.json` writes the planned moves, duplicates, and skipped duplicates before
  execution (works with `--dry-run` too).
- `foldersorter apply plan.json` replays a saved plan. It refuses to overwrite a destination that
  appeared after planning, and re-verifies identical content before removing a duplicate.
- `--json` on `sort`, `apply`, and `undo` prints JSON instead of styled text (especially useful
  with `--dry-run` for automation).

## Space usage

`foldersorter usage [PATH]` walks the folder once and reports how much space each file category
occupies, including files inside already-organized month folders. Ignored names are skipped and
symlinks are not followed. `--json` emits the same data for automation, and interactive mode shows
the breakdown before the action menu.

## Undo journal

Every applied sort or plan run is recorded in `~/.config/foldersorter/journal.json` (override the
config directory with `FOLDERSORTER_CONFIG_DIR`). Undo moves files back, removes now-empty
month/category folders, and restores deduplicated files from the trash.

```sh
foldersorter undo           # same as: foldersorter undo last
foldersorter undo 2         # second most recent undoable run (1 = newest)
foldersorter undo --dry-run # preview restore without changing files
```

If an original path is occupied or a moved item was removed, those entries stay in the journal so
you can fix the conflict and run undo again.

## Duplicate handling

When the destination already contains a file with the same name, FolderSorter compares both files
by SHA-256 hash and applies `--duplicates` (default `rename`):

| Policy   | Identical content                                   | Different content      |
| -------- | --------------------------------------------------- | ---------------------- |
| `rename` | keep both as `name (1).ext`                         | rename and move it     |
| `skip`   | leave the incoming file in place                    | rename and move it     |
| `dedupe` | move the incoming file to `~/.config/foldersorter/trash/<run-id>/` | rename and move it |

Deduplicated files stay recoverable with `foldersorter undo` until you delete the trash directory.
Directory name conflicts always use `name (1)`.

## Date sources

`--date modified | created | exif` chooses the date used for the month folder (default `modified`).
`created` falls back to modified time where the platform or filesystem does not expose a creation
time. `exif` reads DateTimeOriginal / DateTimeDigitized / DateTime from JPEG, TIFF, HEIC/HEIF, and
WebP photos, falling back to modified time when no EXIF date is present.

## Configuration

Create `~/.config/foldersorter/config.toml` (override the directory with `FOLDERSORTER_CONFIG_DIR`):

```toml
ignore = ["*.tmp"]       # extends the built-in ignore list
ignore_defaults = true   # false disables the built-in list

[extensions]
"foo" = "Images"

[defaults]
date = "modified"      # modified | created | exif
duplicates = "rename"  # rename | skip | dedupe
show_tree = false
dry_run = false
```

- `ignore_defaults` and `ignore` must appear before the first `[table]` header. Built-in ignores
  are `.DS_Store`, `Thumbs.db`, `desktop.ini`, `.git`, `.hg`, `.svn`, `node_modules`,
  `__pycache__`, `.venv`, and `target`; set `ignore_defaults = false` to turn them off.
- Ignore patterns support `*` and `?`, match entry names case-insensitively at every depth, and
  are also skipped while classifying folders and calculating space usage.
- `[extensions]` maps extensions (without the dot) to Documents, Images, Videos, Audio, Setup Files,
  Apps, Archives, Code, or Other. Custom mappings take priority over built-in rules.
- `[defaults]` sets command defaults. CLI flags override them; use `--no-show-tree` or
  `--no-dry-run` to disable a boolean enabled in config.

## Classification

Files are classified by extension:

| Category      | Examples                                                              |
| ------------- | --------------------------------------------------------------------- |
| Documents     | pdf, doc, docx, txt, rtf, md, xls, xlsx, csv, ppt, pptx, epub         |
| Images        | jpg, jpeg, png, gif, bmp, webp, svg, tif, tiff, heic, psd             |
| Videos        | mp4, mkv, avi, mov, wmv, flv, webm, m4v, mpeg                         |
| Audio         | mp3, wav, flac, aac, ogg, m4a, wma, opus                              |
| Setup Files   | msi, msix, appx*, setup/install-named exe, deb, rpm, pkg, dmg, snap, flatpakref |
| Apps          | exe, appref-ms, appimage, apk, dll, ocx, sys, drv, so, `.app` bundles |
| Archives      | zip, rar, 7z, tar, gz, bz2, xz, zst, cab                              |
| Code          | rs, py, js, ts, swift, html, css, sh, ps1, bat, sql, yaml, toml, json |
| Other         | everything else                                                       |

Folders are moved as a unit and classified by their contents:

- `Setup Files Folder` / `Apps Folder` when the folder directly contains an installer or executable
  (including Unix executable files without an extension, detected from file permissions)
- `Documents Folder`, `Images Folder`, etc. when at least 80% of the files inside (recursively) are one type
- `Mixed Folder` otherwise
- `Empty Folder` when it contains no files

macOS `.app` bundles are treated as apps and sorted into `Apps/`.

Notes:

- Month-year folders already present at the source root with organized category subfolders are skipped
  on in-place runs, so repeated runs are safe and only move new loose items.
- Name conflicts default to adding ` (1)`, ` (2)`, ... before the extension (or after the folder
  name); see Duplicate handling for `skip` and `dedupe`.
- Moves fall back to copy + delete when a rename crosses drives or volumes, preserving copied file
  timestamps and recreating symlinks as links (relative targets are resolved first) instead of
  following them.

## Desktop app

A Tauri + Svelte desktop UI lives in
[apps/foldersorter-desktop](apps/foldersorter-desktop/README.md) and is
available from the [Microsoft Store](https://apps.microsoft.com/detail/9PJG25TF89VM).

## Publishing

- **Linux**: apt (`.deb`) - see [packaging/README.md](packaging/README.md)
- **macOS**: Homebrew and MacPorts - see [packaging/README.md](packaging/README.md)
- **Windows**: winget - see [winget/README.md](winget/README.md)
- **Linux**: snap - see [snap/snapcraft.yaml](snap/snapcraft.yaml)
- **Any platform with Node.js**: npm - see [npm/README.md](npm/README.md)
- **Windows desktop app (Microsoft Store MSIX)**: see
  [apps/foldersorter-desktop/README.md](apps/foldersorter-desktop/README.md)

## License

[MIT](LICENSE)

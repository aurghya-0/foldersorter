# FolderSorter

A cross-platform command-line tool written in Rust for Windows, macOS, and Linux that organizes a folder by **month/year** and **file type**.
Each item lands in `YYYY-MM/<Category>/<item>`, using its modification month by default
(configurable with `--date`) or the latest content date (folders).

![FolderSorter dry-run preview](assets/screenshot.png)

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

## Install

Debian/Ubuntu (apt):

```sh
curl -fsSL https://aurghya-0.github.io/foldersorter/foldersorter-archive-keyring.gpg \
  | sudo tee /usr/share/keyrings/foldersorter-archive-keyring.gpg > /dev/null
echo "deb [signed-by=/usr/share/keyrings/foldersorter-archive-keyring.gpg] https://aurghya-0.github.io/foldersorter stable main" \
  | sudo tee /etc/apt/sources.list.d/foldersorter.list
sudo apt update
sudo apt install foldersorter
```

Other channels (winget, Homebrew, MacPorts, snap, npm) are covered in
[packaging/README.md](packaging/README.md).

## Usage

Installed packages expose both `foldersorter` and the short alias `fsrtr`
(for example `fsrtr sort .` or `fsrtr i .`).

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

For manual installs from source, create the same alias yourself, e.g.
`ln -s foldersorter ~/.local/bin/fsrtr` (or copy the binary to `fsrtr.exe` on Windows).

Interactive mode asks for the folder, shows how much space each file category uses
(the same breakdown as `foldersorter usage`), shows the planned counts, and lets you:

- show the tree preview, then confirm and sort
- show the tree preview only
- sort immediately without preview
- cancel

Terminal output is colorized (cyan accents, dim secondary text, green/red status marks) and
automatically falls back to plain text when output is piped or redirected.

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

## Build

```sh
cargo build --release
cargo test
```

The binary is `target/release/foldersorter.exe` on Windows and
`target/release/foldersorter` on macOS and Linux.

## Publishing

- **Windows**: winget — see [winget/README.md](winget/README.md)
- **macOS**: Homebrew and MacPorts — see [packaging/README.md](packaging/README.md)
- **Linux**: apt (`.deb`) and snap — see [packaging/README.md](packaging/README.md)
- **Any platform with Node.js**: npm (native binary via optional packages) — see [npm/README.md](npm/README.md)
- **Windows desktop app (Microsoft Store MSIX)**: see [apps/foldersorter-desktop/README.md](apps/foldersorter-desktop/README.md)

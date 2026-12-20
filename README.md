# FolderSorter

A cross-platform command-line tool written in Rust for Windows, macOS, and Linux that organizes a folder by **month/year** and **file type**.
Each item lands in `YYYY-MM/<Category>/<item>`, using its modification month (files) or latest content
modification month (folders).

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

## Usage

Installed packages expose both `foldersorter` and the short alias `fsrtr`
(for example `fsrtr sort .` or `fsrtr i .`).

One command:

```sh
foldersorter sort <PATH>               # sort in place
foldersorter sort <PATH> --show-tree   # print the planned tree, then sort
foldersorter sort <PATH> --dry-run     # print the planned tree, move nothing
foldersorter sort <PATH> --dest <DIR>  # sort into a different folder
```

Interactive mode (run with no arguments, or `foldersorter interactive [PATH]`, alias `foldersorter i [PATH]`):

```sh
foldersorter
foldersorter interactive <PATH> --dest <DIR>
foldersorter i <PATH> --dest <DIR>
```

For manual installs from source, create the same alias yourself, e.g.
`ln -s foldersorter ~/.local/bin/fsrtr` (or copy the binary to `fsrtr.exe` on Windows).

Interactive mode asks for the folder, shows the planned counts, and lets you:

- show the tree preview, then confirm and sort
- show the tree preview only
- sort immediately without preview
- cancel

Terminal output is colorized (cyan accents, dim secondary text, green/red status marks) and
automatically falls back to plain text when output is piped or redirected.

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
- Name conflicts are resolved by adding ` (1)`, ` (2)`, ... before the extension (or after the folder name).
- Moves fall back to copy + delete when a rename crosses drives or volumes.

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

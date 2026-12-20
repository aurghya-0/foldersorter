# Publishing FolderSorter to winget

winget supports single-binary CLI tools as `portable` installers, so no MSI or installer wrapper
is required.

## 1. Build the release binary

```powershell
cargo build --release --locked
```

The executable is `target\release\foldersorter.exe`.

## 2. Publish a release

Push a version tag (for example `v0.1.0`). The
[Release workflow](../.github/workflows/release.yml) builds every platform's
binary and attaches `foldersorter.exe` (plus `.zip` and `.tar.gz` archives) to
the GitHub release. The direct download URL is then:

```
https://github.com/aurghya-0/foldersorter/releases/download/v0.1.0/foldersorter.exe
```

## 3. Generate the manifests

Install [wingetcreate](https://github.com/microsoft/winget-create):

```powershell
winget install Microsoft.WingetCreate
```

Create the manifests from the release URL:

```powershell
wingetcreate new https://github.com/aurghya-0/foldersorter/releases/download/v0.1.0/foldersorter.exe
```

When prompted, use values such as:

| Field               | Value                                |
| ------------------- | ------------------------------------ |
| PackageIdentifier   | `<Publisher>.FolderSorter`           |
| PackageVersion      | `0.1.0`                              |
| InstallerType       | `portable`                           |
| Commands            | `foldersorter`, `fsrtr`              |
| License             | MIT                                  |
| ShortDescription    | Organizes folders into month/year and file type folders |

`Commands` lets winget's portable installer expose both `foldersorter` and the
short alias `fsrtr`.

`wingetcreate` writes `manifests\<first-letter>\<Publisher>\FolderSorter\<Version>\` containing:

- `<Publisher>.FolderSorter.yaml`
- `<Publisher>.FolderSorter.installer.yaml`
- `<Publisher>.FolderSorter.locale.en-US.yaml`

## 4. Validate and submit

```powershell
winget validate manifests\<first-letter>\<Publisher>\FolderSorter\<Version>
winget install --manifest manifests\<first-letter>\<Publisher>\FolderSorter\<Version>
wingetcreate submit manifests\<first-letter>\<Publisher>\FolderSorter\<Version>
```

For later versions:

```powershell
wingetcreate update <Publisher>.FolderSorter --version 0.1.1 --urls <new-release-url> --submit
```

`wingetcreate submit` opens a pull request against
[microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs); the package becomes installable via
`winget install <Publisher>.FolderSorter` once it is merged.

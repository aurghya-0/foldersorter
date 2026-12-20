# Publishing FolderSorter to winget

FolderSorter is published to winget as **`AurghyadipKundu.FolderSorter`**. The
manifests live in [`manifests/`](manifests) and use the Windows release zip as
`InstallerType: zip` with `NestedInstallerType: portable`. The zip contains
`foldersorter.exe` and `fsrtr.exe`, which winget exposes as the `foldersorter`
and `fsrtr` command aliases.

## Current submission

- PackageIdentifier: `AurghyadipKundu.FolderSorter`
- Version: `0.1.0`
- Pull request: https://github.com/microsoft/winget-pkgs/pull/512081
- Installer: `foldersorter-x86_64-pc-windows-msvc.zip` from the `v0.1.0` release

Once the pull request is merged, install with:

```powershell
winget install AurghyadipKundu.FolderSorter
```

## Publishing a new version

1. Bump `version` in `Cargo.toml` and push the matching tag (for example
   `v0.1.1`). The
   [Release workflow](../.github/workflows/release.yml) builds every platform
   and attaches these assets to the GitHub release:
   - `foldersorter-x86_64-pc-windows-msvc.zip` (contains `foldersorter.exe`,
     `fsrtr.exe`, `README.md`, `LICENSE`)
   - raw `foldersorter.exe` and `.tar.gz` archives for Linux and macOS
2. Update the three manifests in [`manifests/`](manifests):
   - set `PackageVersion` in all three files
   - set `InstallerUrl` and `InstallerSha256` in
     `AurghyadipKundu.FolderSorter.installer.yaml`:

     ```powershell
     (Get-FileHash .\foldersorter-x86_64-pc-windows-msvc.zip -Algorithm SHA256).Hash
     ```

   Keep the `NestedInstallerFiles` entries so both commands remain available.
3. Validate locally:

   ```powershell
   winget validate --manifest winget\manifests
   ```

   If local manifest installs are enabled
   (`winget settings --enable LocalManifestFiles` as administrator), test with:

   ```powershell
   winget install --manifest winget\manifests
   ```

4. Submit a pull request to
   [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs):

   ```powershell
   winget install Microsoft.WingetCreate
   wingetcreate submit -p "New package: AurghyadipKundu.FolderSorter version 0.1.1" winget\manifests
   ```

   For updates to an existing package, `wingetcreate update` can also generate
   the version bump and submission:

   ```powershell
   wingetcreate update AurghyadipKundu.FolderSorter --version 0.1.1 --urls <release-zip-url> --submit
   ```

   After the winget-pkgs automation and moderator checks pass, the new version
   becomes available through `winget install` / `winget upgrade`.

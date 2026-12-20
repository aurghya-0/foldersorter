# npm packages

FolderSorter is published to npm as a small Node launcher plus one optional
package per platform. npm installs only the package matching the user's
operating system and CPU, and the launcher runs the native Rust binary. No
install scripts are involved.

| Package                        | `os`    | `cpu`   | Binary                   |
| ------------------------------ | ------- | ------- | ------------------------ |
| `foldersorter`                 | any     | any     | launcher (`bin/foldersorter.js`) |
| `foldersorter-win32-x64`        | `win32` | `x64`, `arm64` | `foldersorter.exe` |
| `foldersorter-linux-x64`        | `linux` | `x64`   | `foldersorter`           |
| `foldersorter-linux-arm64`      | `linux` | `arm64` | `foldersorter`           |
| `foldersorter-darwin-x64`       | `darwin`| `x64`   | `foldersorter`           |
| `foldersorter-darwin-arm64`     | `darwin`| `arm64` | `foldersorter`           |

Users need Node.js 16 or newer:

```sh
npm install -g foldersorter
foldersorter sort .
# or without installing:
npx foldersorter sort .
```

## Publishing from GitHub Actions

`.github/workflows/release.yml` publishes npm packages after the GitHub
release job. On a `v*` tag it downloads the release binaries, unpacks them and
runs:

```sh
node npm/publish.mjs --binaries dist/binaries --provenance
```

Provenance uses GitHub OIDC, so the job needs `id-token: write` (already set)
and the repository must be public.

### One-time setup

1. Create an npm account or log in, and make sure the `foldersorter` name is
   available:

   ```sh
   npm login
   npm view foldersorter version   # 404 means the name is free
   ```

2. Create an npm automation token (or a granular token with publish access to
   the `foldersorter` packages) and add it to the repository secrets as
   `NPM_TOKEN`.

The first release creates the packages on npm. Later releases need the same
token.

## Publishing manually

The script is also usable outside CI:

```sh
# Put the binaries in a directory, for example by unpacking release archives:
#   dist/binaries/<target>/foldersorter[.exe]
#   dist/binaries/foldersorter-<target>/foldersorter[.exe]
#   dist/binaries/foldersorter-<target>[.exe]
node npm/publish.mjs --binaries dist/binaries --dry-run   # pack, do not publish
node npm/publish.mjs --binaries dist/binaries             # publish for real
```

`--stage-only` assembles the packages under `dist/npm/` without publishing.
`--allow-missing` publishes only the platforms that are present (useful for
testing, not for real releases). The version comes from `Cargo.toml` unless
`--version` is passed.

The script publishes the platform packages first and the main `foldersorter`
package last, so its `optionalDependencies` resolve.

## Caveats

- npm is not a system package manager; users need Node.js and npm.
- Windows on ARM installs the x64 package and runs it under Windows
  emulation until a native ARM64 Windows build exists.
- Linux binaries are glibc builds. Older distributions may need musl static
  builds.
- macOS binaries should still be signed and notarized for Gatekeeper.
- The main package name is hardcoded in `npm/launcher.js`; update both files if
  it ever needs to change.

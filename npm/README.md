# npm packages

FolderSorter is published to npm as a small Node launcher plus one optional
package per platform. npm installs only the package matching the user's
operating system and CPU, and the launcher runs the native Rust binary. No
install scripts are involved.

The scope defaults to `@aurghyadip` and can be changed with `--scope`.

| Package                             | `os`    | `cpu`   | Binary                   |
| ----------------------------------- | ------- | ------- | ------------------------ |
| `@aurghyadip/foldersorter`          | any     | any     | launcher (`bin/foldersorter.js`) |
| `@aurghyadip/foldersorter-win32-x64` | `win32` | `x64`, `arm64` | `foldersorter.exe` |
| `@aurghyadip/foldersorter-linux-x64` | `linux` | `x64`   | `foldersorter`           |
| `@aurghyadip/foldersorter-linux-arm64` | `linux` | `arm64` | `foldersorter`         |
| `@aurghyadip/foldersorter-darwin-x64` | `darwin`| `x64`   | `foldersorter`           |
| `@aurghyadip/foldersorter-darwin-arm64` | `darwin`| `arm64` | `foldersorter`         |

Users need Node.js 16 or newer:

```sh
npm install -g @aurghyadip/foldersorter
foldersorter sort .
# or without installing:
npx @aurghyadip/foldersorter sort .
```

## Publishing from GitHub Actions

`.github/workflows/release.yml` publishes npm packages after the GitHub
release job. On a `v*` tag it downloads the release binaries, unpacks them and
runs:

```sh
node npm/publish.mjs --binaries dist/binaries --scope "@aurghyadip" --provenance
```

The job uses **npm Trusted Publishing** through GitHub OIDC: no npm token is
stored in GitHub. It needs `id-token: write` (already set), a public repository,
and npm 11.5 or newer (the workflow installs the latest npm).

### One-time setup

1. Create an npm account, verify your email, and confirm the `foldersorter`
   name is available:

   ```sh
   npm login
   npm view @aurghyadip/foldersorter version   # 404 means the name is free
   ```

2. Trusted publishing is configured per existing package. For the very first
   publish, publish all packages once from your machine with an interactive
   login (npm asks for 2FA when needed; no long-lived token is stored in
   GitHub):

   ```sh
   # Unpack the release binaries into dist/binaries first (see below).
   npm login
   node npm/publish.mjs --binaries dist/binaries --scope "@aurghyadip"
   ```

   If the current version has no binaries yet, unpack the previous release's
   assets and add `--version <that version>`.

3. Configure GitHub Actions as a trusted publisher for every package. Either
   use the npm website (package → Settings → Trusted publishing → GitHub
   Actions, owner `aurghya-0`, repository `foldersorter`, workflow
   `release.yml`) or the CLI:

   ```sh
   for package in \
     @aurghyadip/foldersorter-win32-x64 \
     @aurghyadip/foldersorter-linux-x64 \
     @aurghyadip/foldersorter-linux-arm64 \
     @aurghyadip/foldersorter-darwin-x64 \
     @aurghyadip/foldersorter-darwin-arm64 \
     @aurghyadip/foldersorter; do
     npm trust github "$package" \
       --file release.yml \
       --repo aurghya-0/foldersorter \
       --allow-publish
   done
   ```

   Verify with `npm trust list @aurghyadip/foldersorter`.

4. Revoke any long-lived npm tokens you created earlier. The release workflow
   no longer uses `NPM_TOKEN`.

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
- The scope defaults to `@aurghyadip` in `npm/publish.mjs`; pass `--scope` to
  change it. The launcher derives the platform package names from its own
  `package.json`, so no template changes are needed.

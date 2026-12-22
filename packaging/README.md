# Packaging and publishing FolderSorter

FolderSorter builds from one Rust codebase on Windows, macOS, and Linux. Every
install channel exposes both `foldersorter` and the short alias `fsrtr`. All
deep platform details and step-by-step publishing instructions are in the files
listed below.

| Platform | Channel   | Files |
| -------- | --------- | ----- |
| Windows  | winget    | [winget/README.md](../winget/README.md) |
| macOS    | Homebrew  | [homebrew/foldersorter.rb](homebrew/foldersorter.rb) |
| macOS    | MacPorts  | [macports/Portfile](macports/Portfile) |
| Linux    | apt       | [debian/build-deb.sh](debian/build-deb.sh) |
| Linux    | snap      | [snap/snapcraft.yaml](../snap/snapcraft.yaml) |
| Any      | npm       | [npm/README.md](../npm/README.md) |

## 0. Tag a release first

All channels need a tagged release. Push a version tag matching `Cargo.toml`
(for example `git tag v0.1.0 && git push origin v0.1.0`) so the source tarball
and any platform binaries are available under:

```
https://github.com/aurghya-0/foldersorter/releases/tag/v0.1.0
```

The version is a single value: bump `version` in `Cargo.toml`, update
`packaging/homebrew/foldersorter.rb`, `packaging/macports/Portfile`,
`snap/snapcraft.yaml`, and re-tag. Build a release binary on each platform
(`cargo build --release --locked`).

---

## macOS: Homebrew

The formula builds from the GitHub source archive with Homebrew's Rust support,
so it works on both macOS and Linuxbrew. It installs `foldersorter` plus an
`fsrtr` symlink in the same bin directory.

1. For a new release, update the `url` tag in
   `packaging/homebrew/foldersorter.rb` and replace `sha256` with the source
   tarball digest (`v0.1.0` is already filled):

     ```sh
     curl -L -s https://github.com/aurghya-0/foldersorter/archive/refs/tags/v0.1.0.tar.gz | shasum -a 256
     ```
2. Test locally:

   ```sh
   brew install --formula ./packaging/homebrew/foldersorter.rb
   brew test foldersorter
   ```
3. Publish through a tap: create a repo named `homebrew-tap`, copy the formula
   to `Formula/foldersorter.rb`, and users install with:

   ```sh
   brew tap aurghya-0/tap
   brew install foldersorter
   ```

For later versions update the `url` tag and `sha256`, or regenerate the
skeleton with `brew create --rust <tarball-url>`.

## macOS: MacPorts

The port uses the standard `cargo` and `github` PortGroups and installs both
`foldersorter` and the `fsrtr` symlink.

1. For a new release, update the version/tag in
   `packaging/macports/Portfile` and replace the source archive checksums
   (`v0.1.0` is already filled) with the values from the tagged release
   tarball:

     ```sh
     curl -L -O https://github.com/aurghya-0/foldersorter/archive/refs/tags/v0.1.0.tar.gz
     shasum -a 256 v0.1.0.tar.gz
     openssl dgst -rmd160 v0.1.0.tar.gz
     wc -c v0.1.0.tar.gz
     ```
2. The `cargo.crates` block is already generated from `Cargo.lock` (name,
   version, sha256 for every crate). When dependencies change, regenerate it
   with `cargo2port` or the helper described in the MacPorts `rust` PortGroup:

   ```sh
   egrep -e '^(name|version|checksum) = ' Cargo.lock \
     | perl -pe 's/^(?:name|version|checksum) = "(.+)"/$1/' \
     | paste - - - | awk '{printf "    %-36s %-38s %s \\\n", $1, $2, $3}'
   ```

   Remove the trailing ` \` from the final line after pasting.
3. Test in a local ports tree (`sysutils/foldersorter/Portfile`):

   ```sh
   port lint -N -t sysutils/foldersorter
   sudo port install sysutils/foldersorter
   ```
4. Submit the port by opening a pull request against
   [macports/macports-ports](https://github.com/macports/macports-ports) under
   `sysutils/foldersorter/Portfile`.

## Linux: apt (.deb)

Packages are published to the apt repository at
<https://aurghya-0.github.io/foldersorter/> (GitHub Pages, served from the
`gh-pages` branch).

### Install

```sh
curl -fsSL https://aurghya-0.github.io/foldersorter/foldersorter-archive-keyring.gpg \
  | sudo tee /usr/share/keyrings/foldersorter-archive-keyring.gpg > /dev/null
echo "deb [signed-by=/usr/share/keyrings/foldersorter-archive-keyring.gpg] https://aurghya-0.github.io/foldersorter stable main" \
  | sudo tee /etc/apt/sources.list.d/foldersorter.list
sudo apt update
sudo apt install foldersorter
```

The repository is signed with the FolderSorter APT Repository key
(fingerprint `E3DC F44F 0E3E B399 BBBC F9D6 3B40 27E8 142F 3A5B`), available on
the site as `foldersorter-archive-keyring.gpg` and `.asc`.

### Build the package

On Debian or Ubuntu:

```sh
bash packaging/debian/build-deb.sh
```

This builds `target/release/foldersorter` and writes
`dist/foldersorter_<version>_<arch>.deb` containing `/usr/bin/foldersorter`,
the `/usr/bin/fsrtr` symlink, and documentation under
`/usr/share/doc/foldersorter/`. Override `VERSION`, `ARCH`, `MAINTAINER`,
`BINARY` (package a prebuilt Linux binary), or `OUTPUT_DIR` from the environment
if needed.

Install it directly:

```sh
sudo apt install ./dist/foldersorter_0.1.3_amd64.deb
```

### Publish to the repository

`.github/workflows/apt.yml` builds `amd64` and `arm64` packages and updates the
repository whenever a GitHub release is published, or when run manually:

```sh
gh workflow run apt.yml
```

The workflow signs the repository with the `APT_GPG_PRIVATE_KEY` repository
secret and pushes the result to `gh-pages`; GitHub Pages then serves it.

To update the repository locally, check out `gh-pages` and run:

```sh
APT_GPG_KEY_ID=E3DCF44F0E3EB399BBBCF9D63B4027E8142F3A5B \
  bash packaging/debian/update-repo.sh <gh-pages-checkout> dist/*.deb
```

`update-repo.sh` keeps existing packages in `pool/main`, regenerates the
`Packages` indexes for every architecture present, and (when `APT_GPG_KEY_ID` is
set) writes `InRelease`, `Release.gpg`, and the public keyring. Without a key it
generates an unsigned repository, which is only useful for testing.

The private signing key must stay out of the repository: it is stored as the
`APT_GPG_PRIVATE_KEY` GitHub Actions secret, with a backup at
`~/.config/foldersorter/apt-signing-key.asc` on the maintainer machine
(`apt-gnupg/` next to it is the GnuPG home directory holding the key).

A Launchpad PPA is an alternative if you prefer Ubuntu's build service.

## Linux: snap

The snap uses the `rust` plugin and strict confinement with the `home` and
`removable-media` plugs. It exposes both the `foldersorter` and `fsrtr` commands.

1. Update `version` in `snap/snapcraft.yaml` when releasing.
2. From the repository root, build and test locally:

   ```sh
   snapcraft pack
   sudo snap install --dangerous foldersorter_0.1.0_*.snap
   foldersorter --version
   ```

   `snapcraft pack` builds for the host architecture; use a Launchpad remote
   build or `snapcraft --remote` to build both `amd64` and `arm64`.
3. Register the name once and publish:

   ```sh
   snapcraft login
   snapcraft register foldersorter   # first release only
   snapcraft upload --release=stable foldersorter_0.1.0_amd64.snap
   ```

Strict confinement's `home` plug allows access to non-hidden files in the
user's home plus mounted removable media. If users need to sort hidden files
or arbitrary system paths, switch `confinement` to `classic` (classic snaps
require store review) or request a `personal-files` interface.

## Windows: winget

See [winget/README.md](../winget/README.md) for generating portable manifests
with `wingetcreate` and submitting them to `microsoft/winget-pkgs`.

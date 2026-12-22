#!/usr/bin/env bash
# Build a Debian/Ubuntu package (.deb) for FolderSorter.
#
# Run on Debian or Ubuntu:
#   bash packaging/debian/build-deb.sh
#
# Environment overrides:
#   VERSION=0.1.0                     package version (defaults to Cargo.toml)
#   ARCH=amd64                        Debian architecture (defaults to dpkg --print-architecture)
#   MAINTAINER="Name <email>"         control file Maintainer field
#   OUTPUT_DIR=dist                   output directory, relative to the repo root
#   SKIP_BUILD=1                      reuse an existing target/release/foldersorter
#   BINARY=/path/to/foldersorter      package a prebuilt Linux binary instead of building

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="${VERSION:-$(awk -F'"' '/^version = / { print $2; exit }' "$ROOT_DIR/Cargo.toml")}"
ARCH="${ARCH:-$(dpkg --print-architecture)}"
MAINTAINER="${MAINTAINER:-FolderSorter Maintainers <maintainers@example.com>}"
OUTPUT_DIR="${OUTPUT_DIR:-$ROOT_DIR/dist}"
if [[ "$OUTPUT_DIR" != /* ]]; then
  OUTPUT_DIR="$ROOT_DIR/$OUTPUT_DIR"
fi

if [[ "${SKIP_BUILD:-0}" != "1" && -z "${BINARY:-}" ]]; then
  cargo build --release --locked --manifest-path "$ROOT_DIR/Cargo.toml"
fi

BINARY="${BINARY:-$ROOT_DIR/target/release/foldersorter}"
if [[ ! -x "$BINARY" ]]; then
  echo "error: release binary not found at $BINARY" >&2
  exit 1
fi

STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

install -Dm755 "$BINARY" "$STAGE/usr/bin/foldersorter"
ln -s foldersorter "$STAGE/usr/bin/fsrtr"
install -Dm644 "$ROOT_DIR/README.md" "$STAGE/usr/share/doc/foldersorter/README.md"
install -Dm644 "$ROOT_DIR/LICENSE" "$STAGE/usr/share/doc/foldersorter/copyright"

mkdir -p "$STAGE/DEBIAN"
INSTALLED_SIZE="$(du -sk "$STAGE" | cut -f1)"

cat > "$STAGE/DEBIAN/control" <<EOF
Package: foldersorter
Version: $VERSION
Section: utils
Priority: optional
Architecture: $ARCH
Maintainer: $MAINTAINER
Installed-Size: $INSTALLED_SIZE
Depends: libc6
Description: Organize folders by month/year and file type
 FolderSorter moves files and folders into YYYY-MM/<Category> folders using
 each item's modification month and type. It supports one-command sorting,
 an interactive guided mode, tree previews, and dry runs.
EOF

mkdir -p "$OUTPUT_DIR"
DEB_FILE="$OUTPUT_DIR/foldersorter_${VERSION}_${ARCH}.deb"
dpkg-deb --root-owner-group --build "$STAGE" "$DEB_FILE"
echo "Built $DEB_FILE"

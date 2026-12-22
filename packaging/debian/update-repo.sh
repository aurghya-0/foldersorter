#!/usr/bin/env bash
# Build or refresh the FolderSorter apt repository served at
# https://aurghya-0.github.io/foldersorter/ (the gh-pages branch).
#
# Usage:
#   bash packaging/debian/update-repo.sh REPO_DIR [DEB_FILE...]
#
# REPO_DIR is a checkout of the gh-pages branch. Packages already in
# REPO_DIR/pool/main are kept, so old versions stay available; pass one or more
# .deb files (for example from dist/) to add or replace them.
#
# Signing:
#   APT_GPG_KEY_ID=<fingerprint or key id>   signs InRelease and Release.gpg and
#                                           refreshes the keyring on the site
# Without APT_GPG_KEY_ID the repository is regenerated unsigned, which is handy
# for local testing but not for publishing.
#
# Environment overrides: CODENAME (stable), COMPONENT (main), ORIGIN/LABEL/
# DESCRIPTION (FolderSorter).
#
# Requires: dpkg-deb, dpkg-scanpackages (dpkg-dev), apt-ftparchive (apt-utils),
# gzip, and gpg when signing.

set -euo pipefail

REPO_DIR="${1:?usage: update-repo.sh REPO_DIR [DEB_FILE...]}"
shift

CODENAME="${CODENAME:-stable}"
COMPONENT="${COMPONENT:-main}"
ORIGIN="${ORIGIN:-FolderSorter}"
LABEL="${LABEL:-FolderSorter}"
DESCRIPTION="${DESCRIPTION:-FolderSorter apt repository}"

POOL="$COMPONENT"
mkdir -p "$REPO_DIR/pool/$POOL"
REPO_DIR="$(cd "$REPO_DIR" && pwd)"

for deb in "$@"; do
  if [[ ! -f "$deb" ]]; then
    echo "error: no such file: $deb" >&2
    exit 1
  fi
  cp -f "$deb" "$REPO_DIR/pool/$POOL/"
done

shopt -s nullglob
debs=("$REPO_DIR/pool/$POOL"/*.deb)
if (( ${#debs[@]} == 0 )); then
  echo "error: no .deb files in $REPO_DIR/pool/$POOL" >&2
  exit 1
fi
deb_arches=()
for deb in "${debs[@]}"; do
  deb_arches+=("$(dpkg-deb -f "$deb" Architecture)")
done
mapfile -t ARCHES < <(printf '%s\n' "${deb_arches[@]}" | sort -u)

DIST="$REPO_DIR/dists/$CODENAME"
rm -rf "$DIST"
for arch in "${ARCHES[@]}"; do
  mkdir -p "$DIST/$COMPONENT/binary-$arch"
  (
    cd "$REPO_DIR"
    dpkg-scanpackages --multiversion --arch "$arch" "pool/$POOL" /dev/null \
      > "dists/$CODENAME/$COMPONENT/binary-$arch/Packages"
  )
  gzip -9nkf "$DIST/$COMPONENT/binary-$arch/Packages"
done

(
  cd "$REPO_DIR"
  apt-ftparchive \
    -o APT::FTPArchive::Release::Origin="$ORIGIN" \
    -o APT::FTPArchive::Release::Label="$LABEL" \
    -o APT::FTPArchive::Release::Suite="$CODENAME" \
    -o APT::FTPArchive::Release::Codename="$CODENAME" \
    -o APT::FTPArchive::Release::Architectures="${ARCHES[*]}" \
    -o APT::FTPArchive::Release::Components="$COMPONENT" \
    -o APT::FTPArchive::Release::Description="$DESCRIPTION" \
    release "dists/$CODENAME" > "dists/$CODENAME/Release"
)

if [[ -n "${APT_GPG_KEY_ID:-}" ]]; then
  gpg --batch --yes --local-user "$APT_GPG_KEY_ID" \
    --clearsign -o "$DIST/InRelease" "$DIST/Release"
  gpg --batch --yes --local-user "$APT_GPG_KEY_ID" \
    --armor --detach-sign -o "$DIST/Release.gpg" "$DIST/Release"
  gpg --batch --export "$APT_GPG_KEY_ID" \
    > "$REPO_DIR/foldersorter-archive-keyring.gpg"
  gpg --batch --armor --export "$APT_GPG_KEY_ID" \
    > "$REPO_DIR/foldersorter-archive-keyring.asc"
else
  echo "warning: APT_GPG_KEY_ID is not set, repository left unsigned" >&2
fi

echo "Updated apt repository in $REPO_DIR (architectures: ${ARCHES[*]})"

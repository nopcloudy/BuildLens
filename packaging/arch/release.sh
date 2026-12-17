#!/usr/bin/env bash
# Prepare from a committed tree. No system installation, publication or sudo.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -1)
owner=${BUILDLENS_GITHUB_OWNER:-nopcloudy}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && $owner =~ ^[a-zA-Z0-9-]+$ ]] || exit 2
git diff --quiet HEAD -- || { echo 'Commit source changes before packaging.' >&2; exit 1; }
out="$PWD/dist"
mkdir -p "$out/aur"
tarball="buildlens-$version.tar.gz"
git archive --format=tar --prefix="buildlens-$version/" HEAD | gzip -n -9 > "$out/$tarball"
hash=$(sha256sum "$out/$tarball" | cut -d' ' -f1)
sed -e "s/@VERSION@/$version/g" -e "s/@CHECKSUM@/$hash/g" -e "s/@OWNER@/$owner/g" \
  packaging/arch/PKGBUILD.in > "$out/aur/PKGBUILD"
cd "$out/aur"
makepkg --printsrcinfo > .SRCINFO
if [[ ${1:-} == --source-only ]]; then exit 0; fi
# The release archive is already present. No GitHub access is needed locally.
SRCDEST="$out" PKGDEST="$out" makepkg --cleanbuild --clean --noconfirm --force
cd "$out"
sha256sum "$tarball" "buildlens-$version-1-x86_64.pkg.tar.zst" > SHA256SUMS

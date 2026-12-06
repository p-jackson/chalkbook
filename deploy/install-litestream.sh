#!/bin/sh
# Installs the pinned Litestream into the directory given (default
# /usr/local/bin), after checking its checksum. The Dockerfile and the restore
# drill both use it, so production and the drill run the same version.
set -eu

version=0.5.19
dest="${1:-/usr/local/bin}"

# SHA-256 sums from the release's checksums.txt.
case "$(uname -m)" in
x86_64 | amd64)
  arch=x86_64
  sha256=35d6df14ea5462e442a56f819318a6fd305ae7d9f8a5d9b71b27662124c2ec87
  ;;
aarch64 | arm64)
  arch=arm64
  sha256=031b0929c903a52b3a90177f16c168b837bd01978027237806fdca88bbd970f9
  ;;
*)
  echo "install-litestream: no Litestream build for $(uname -m)" >&2
  exit 1
  ;;
esac

tarball="litestream-${version}-linux-${arch}.tar.gz"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fsSL -o "$tmp/$tarball" \
  "https://github.com/benbjohnson/litestream/releases/download/v${version}/${tarball}"
echo "$sha256  $tmp/$tarball" | sha256sum -c -
tar -xzf "$tmp/$tarball" -C "$tmp" litestream
mkdir -p "$dest"
install -m 0755 "$tmp/litestream" "$dest/litestream"
"$dest/litestream" version

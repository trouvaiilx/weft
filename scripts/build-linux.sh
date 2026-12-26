#!/bin/bash
# Builds Weft's Linux packages for one processor, inside a container of the oldest system that
# they should run on:
#
#   docker run --rm -v "$PWD:/weft" -w /weft ubuntu:22.04 scripts/build-linux.sh x64
#   docker run --rm -v "$PWD:/weft" -w /weft ubuntu:22.04 scripts/build-linux.sh arm64   (on ARM)
#   docker run --rm -v "$PWD:/weft" -w /weft debian:12    scripts/build-linux.sh x86
#   docker run --rm -v "$PWD:/weft" -w /weft debian:12    scripts/build-linux.sh armv7
#   docker run --rm -v "$PWD:/weft" -w /weft debian:13    scripts/build-linux.sh riscv64
#
# The packages end up in packages/. More arguments go to `tauri build`.
set -euo pipefail

RUST_VERSION=1.100.1
NODE_VERSION=24.24.0
PNPM_VERSION=12.30.1

arch=$1
shift
gnu= bundles=deb,rpm
case $arch in
  x64) target=x86_64-unknown-linux-gnu debian=amd64 bundles=deb,rpm,appimage ;;
  arm64) target=aarch64-unknown-linux-gnu debian=arm64 bundles=deb,rpm,appimage ;;
  x86) target=i686-unknown-linux-gnu debian=i386 gnu=i686-linux-gnu ;;
  armv7) target=armv7-unknown-linux-gnueabihf debian=armhf gnu=arm-linux-gnueabihf ;;
  riscv64) target=riscv64gc-unknown-linux-gnu debian=riscv64 gnu=riscv64-linux-gnu ;;
  *) echo "x64, arm64, x86, armv7 or riscv64?" >&2; exit 2 ;;
esac

export DEBIAN_FRONTEND=noninteractive
[ -z "$gnu" ] || dpkg --add-architecture "$debian"
apt-get -qq update
stand_in=
if [ -n "$gnu" ] && [ "$(. /etc/os-release && echo "$VERSION_ID")" = 12 ]; then
  # Debian 12 cannot install this tool for a second processor. The libraries ask for it, but
  # building with them does not use it, so an empty package takes its place.
  stand_in=/tmp/gobject-introspection.deb
  mkdir -p /tmp/stand-in/DEBIAN
  cat > /tmp/stand-in/DEBIAN/control <<END
Package: gobject-introspection
Version: $(apt-cache show "gobject-introspection:$debian" | sed -n 's/^Version: //p' | head -1)
Architecture: $debian
Maintainer: Weft
Description: stand-in for building Weft
END
  dpkg-deb --build /tmp/stand-in "$stand_in" > /dev/null
fi
apt-get -qq install --no-install-recommends $stand_in \
  build-essential ca-certificates curl file git pkg-config xdg-utils xz-utils \
  ${gnu:+gcc-$gnu g++-$gnu} \
  "libwebkit2gtk-4.1-dev:$debian" "librsvg2-dev:$debian" > /dev/null

curl -sSf https://sh.rustup.rs |
  sh -s -- -y --profile minimal --default-toolchain "$RUST_VERSION" --target "$target"
. "$HOME/.cargo/env"

case $(uname -m) in x86_64) node=x64 ;; aarch64) node=arm64 ;; esac
file=node-v$NODE_VERSION-linux-$node.tar.xz
cd /tmp
curl -sSfO "https://nodejs.org/dist/v$NODE_VERSION/$file"
curl -sSf "https://nodejs.org/dist/v$NODE_VERSION/SHASUMS256.txt" | grep " $file\$" | sha256sum -c
tar -xJf "$file" -C /usr/local --strip-components=1
npm install --silent --global "pnpm@$PNPM_VERSION"
cd - > /dev/null

if [ -n "$gnu" ]; then
  name=$(echo "$target" | tr 'a-z-' 'A-Z_')
  export "CARGO_TARGET_${name}_LINKER=$gnu-gcc"
  export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_LIBDIR="/usr/lib/$(dpkg-architecture -a"$debian" -qDEB_HOST_MULTIARCH)/pkgconfig:/usr/share/pkgconfig"
fi
# There is no FUSE in a container for the tools that make the AppImage.
export APPIMAGE_EXTRACT_AND_RUN=1

out=$PWD/packages
cd apps/desktop
pnpm install --frozen-lockfile
pnpm tauri build --target "$target" --bundles "$bundles" "$@" -- --locked
mkdir -p "$out"
find "${CARGO_TARGET_DIR:-../../target}/$target/release/bundle" -maxdepth 2 -type f \
  \( -name '*.deb' -o -name '*.rpm' -o -name '*.AppImage' \) -exec cp -v {} "$out" \;

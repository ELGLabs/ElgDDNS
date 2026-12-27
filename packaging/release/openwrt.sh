#!/usr/bin/env bash
# Use a fresh runner per CPU. Archive each variant before Cargo reuses the
# target's output path. Reuse the checksummed toolchain and libcurl build.
set -euo pipefail
cd "$(dirname "$0")/../.."
arch=${1:?Pass an OpenWrt architecture}
case "$arch" in
    mips|mipsel) target=$arch-unknown-linux-musl ;;
    mips64) target=mips64-openwrt-linux-musl ;;
    *) echo "Unknown OpenWrt architecture: $arch" >&2; exit 2 ;;
esac
if [[ ${ELG_INSTALL_TOOLS:-0} == 1 ]]; then
    apt-get -qq update
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        binutils file pkg-config qemu-user zstd xz-utils
    rustup toolchain install "${RUST_NIGHTLY:-nightly-2026-10-15}" \
        --profile minimal --component rust-src --no-self-update
fi
export ELG_TEST_STATIC=1
for link in dynamic static; do
    for profile in full lite; do
        packaging/openwrt/build.sh "$arch" "$profile" "$link"
        packaging/release/package.sh "$target" "$link" "$profile" "qemu-$arch"
    done
done

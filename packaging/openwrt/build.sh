#!/usr/bin/env bash
# Dynamic builds use the router's libcurl. Static builds embed Rustls and
# root certificates. The default remains dynamic, including for Lite.
set -euo pipefail
cpu=24kc
case ${1:-} in
  mips)
    board=ath79/generic
    sha=63ed967c34497bedfaee6ecca5ce88fcb5634955d613a5687fabae2427abdd32 ;;
  mipsel)
    board=ramips/mt76x8
    sha=b256506e94602344da1f62f852a0c87320f25e0693941d2edc3d68b5c80f706c ;;
  mips64)
    board=malta/be64
    cpu=mips64r2_64
    sha=ea5d59bcbcca12dac8783b7a44755efd6ed0209379d18806d2f08638d65922d9 ;;
  *) echo 'Usage: packaging/openwrt/build.sh mips|mipsel|mips64 [full|lite] [dynamic|static]' >&2; exit 2 ;;
esac
features=()
extra_flags=""
case ${2:-} in
  lite)
    # A smaller CLI-only release for the 4 KiB page 24Kc boards above.
    # Keep the default page alignment for other targets.
    export CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_PANIC=abort
    features+=(--no-default-features -Z build-std-features=optimize_for_size)
    extra_flags="-Zlocation-detail=none"
    if [[ $cpu == 24kc ]]; then extra_flags+=" -Clink-arg=-Wl,-z,max-page-size=4096"; fi
    ;;
  full|'') ;;
  *) echo 'Build profile must be full or lite' >&2; exit 2 ;;
esac
linkage=${3:-dynamic}
if (( $# > 3 )) || [[ $linkage != dynamic && $linkage != static ]]; then
    echo 'Linkage must be dynamic or static' >&2
    exit 2
fi
arch=$1
target=$arch-unknown-linux-musl
if [[ $arch == mips64 ]]; then target=mips64-openwrt-linux-musl; fi
tool=$arch-openwrt-linux-musl
# This rust-src predates the libc 0.2.191 MIPS64 socket constant regression.
nightly=${RUST_NIGHTLY:-nightly-2026-10-15}
cd "$(dirname "$0")/../.."
cache=${ELG_BUILD_CACHE:-${CARGO_TARGET_DIR:-$PWD/target}/openwrt}
mkdir -p "$cache"
cache=$(cd "$cache" && pwd)
case "$cache" in *[[:space:]]*) echo 'Use an ELG_BUILD_CACHE path without spaces' >&2; exit 1 ;; esac
root=$cache/25.12.0/$arch
mkdir -p "$root"
archive=openwrt-toolchain-25.12.0-${board//\//-}_gcc-14.3.0_musl.Linux-x86_64.tar.zst

fetch() {
    local url=$1 file=$2 digest=$3
    if ! test -e "$file"; then
        curl --retry 2 -fsSL "$url" -o "$file.tmp"
        mv "$file.tmp" "$file"
    fi
    printf '%s  %s\n' "$digest" "$file" | sha256sum -c -
}
fetch "https://downloads.openwrt.org/releases/25.12.0/targets/$board/$archive" "$root/$archive" "$sha"
tc=$root/toolchain-${arch}_${cpu}_gcc-14.3.0_musl
if ! test -x "$tc/bin/$tool-gcc"; then
    tar --zstd -C "$root" -xf "$root/$archive" --strip-components=1
fi
export STAGING_DIR=$root PATH="$tc/bin:$PATH"
"$tool-gcc" -dumpmachine

key=${target//-/_}
export "CC_$key=$tool-gcc" "AR_$key=$tool-ar"
export "CARGO_TARGET_${key^^}_LINKER=$tool-gcc"

if [[ $linkage == static ]]; then
    # Rust's musl target expects -lunwind. OpenWrt ships the GCC unwind
    # implementation as libgcc_eh.a. Keep this alias inside our build cache.
    unwind=$("$tool-gcc" -print-file-name=libgcc_eh.a)
    test -f "$unwind"
    mkdir -p "$root/unwind"
    ln -sfn "$unwind" "$root/unwind/libunwind.a"
    # OpenWrt's startup objects need a non-PIE link for static MIPS.
    flags="-Ctarget-feature=+crt-static -Crelocation-model=static -Clink-arg=-no-pie"
    # MIPS64's default executable base is above 4 GiB. Keep addresses
    # representable by the static code model used by this Rust target.
    if [[ $arch == mips64 ]]; then flags+=" -Clink-arg=-Wl,-Ttext-segment=0x12000000"; fi
    flags+=" -Lnative=$root/unwind"
else
    # The runtime APK strips ELF section headers. Generate a link-time libcurl
    # from upstream source. Only its SONAME is retained, never deploy this copy.
    libs=$root/link
    mkdir -p "$libs/pkgconfig"
    if ! test -s "$libs/libcurl.so"; then
        fetch https://curl.se/download/curl-8.23.0.tar.xz "$root/curl.tar.xz" \
            8dadd7d2536a314f982ad05a651b713f426bf7d02cc2c76cffb9796f2218e6c5
        tar -C "$root" -xJf "$root/curl.tar.xz"
        (
            cd "$root/curl-8.23.0"
            ./configure --host="$tool" --enable-shared --disable-static \
                --without-ssl --without-libpsl --without-libidn2 --without-nghttp2 \
                --without-zlib --without-zstd --without-brotli --disable-ldap \
                --disable-ldaps --disable-docs --disable-manual --disable-dependency-tracking
            make -j"${JOBS:-4}" -C lib
            cp -L lib/.libs/libcurl.so "$libs/libcurl.so"
        )
    fi
    readelf -d "$libs/libcurl.so" | grep -F '[libcurl.so.4]'
    cat > "$libs/pkgconfig/libcurl.pc" <<EOF
Name: libcurl
Description: ELGLabs cross-link library
Version: 8.23.0
Libs: -L$libs -lcurl
EOF
    export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_LIBDIR="$libs/pkgconfig" PKG_CONFIG_PATH=
    flags="-Ctarget-feature=-crt-static -Lnative=$libs"
fi
export "CARGO_TARGET_${key^^}_RUSTFLAGS=$flags -Clink-self-contained=no $extra_flags"
if [[ $linkage == static && ${2:-full} == full && ${ELG_TEST_STATIC:-0} == 1 ]]; then
    export "CARGO_TARGET_${key^^}_RUNNER=qemu-$arch"
    cargo "+$nightly" test --locked --release --target "$target" \
        -Z build-std=std,panic_abort --lib http::tests::socket_timeouts_work_on_this_target -- --exact
fi
cargo "+$nightly" build --locked --release --target "$target" \
    -Z build-std=std,panic_abort "${features[@]}"
bin=${CARGO_TARGET_DIR:-target}/$target/release/elgddns
if [[ $linkage == dynamic ]]; then
    readelf -d "$bin" | grep -F '[libcurl.so.4]'
else
    if readelf -l -d "$bin" | grep -E 'INTERP|NEEDED'; then
        echo 'Unexpected runtime dependency in static binary' >&2
        exit 1
    fi
fi
file "$bin"

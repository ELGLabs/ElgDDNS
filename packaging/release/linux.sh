#!/usr/bin/env bash
# Run inside the Debian Bookworm builder. Cross packages are only unpacked
# into a private sysroot so their maintainer scripts never run on the host.
set -euo pipefail
cd "$(dirname "$0")/../.."
arch=${1:?Pass a Linux architecture}
case "$arch" in
    x86_64)     deb=amd64;    triple=x86_64-linux-gnu;       qemu=x86_64 ;;
    i686)       deb=i386;     triple=i686-linux-gnu;         qemu=i386 ;;
    aarch64)    deb=arm64;    triple=aarch64-linux-gnu;      qemu=aarch64 ;;
    armv5te|arm) deb=armel;   triple=arm-linux-gnueabi;      qemu=arm ;;
    armv7)      deb=armhf;    triple=arm-linux-gnueabihf;    qemu=arm ;;
    powerpc64le) deb=ppc64el; triple=powerpc64le-linux-gnu;  qemu=ppc64le ;;
    riscv64gc)  deb=riscv64;  triple=riscv64-linux-gnu;      qemu=riscv64 ;;
    mipsel)     deb=mipsel;   triple=mipsel-linux-gnu;       qemu=mipsel ;;
    mips64el)   deb=mips64el; triple=mips64el-linux-gnuabi64; qemu=mips64el ;;
    *) echo "Unknown Linux architecture: $arch" >&2; exit 2 ;;
esac
target="$arch-unknown-linux-${triple##*-}"
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/target}
root="$CARGO_TARGET_DIR/release-sysroot/$deb"
host=$(dpkg --print-architecture)
runner=()
cargo_args=()
case "$arch" in
    arm*|powerpc64le|mips*) curl=yes ;;
    *) curl=no ;;
esac
if [[ $host != "$deb" ]]; then
    runner=("qemu-$qemu")
fi

# Installation is opt-in and used only inside disposable build containers.
if [[ ${ELG_INSTALL_TOOLS:-0} == 1 ]]; then
    if [[ $curl == yes ]]; then dpkg --add-architecture "$deb"; fi
    apt-get -qq update
    tools=(file binutils pkg-config cmake python3)
    if [[ $host != "$deb" ]]; then
        tools+=("gcc-$triple" "libc6-dev-$deb-cross" qemu-user)
        if [[ $curl == no ]]; then tools+=("g++-$triple"); fi
    fi
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${tools[@]}"
    if [[ $curl == yes ]]; then
        mkdir -p "$root/debs/partial"
        apt-get -o Dir::State::status=/dev/null -o Dir::Cache::archives="$root/debs" \
            --download-only --no-install-recommends -y install "libcurl4:$deb"
        for pkg in "$root"/debs/*.deb; do dpkg-deb -x "$pkg" "$root"; done
    fi
fi

configure() {
    local key=${1//-/_}
    export "CC_$key=$triple-gcc" "AR_$key=$triple-ar" "CXX_$key=$triple-g++"
    export "CARGO_TARGET_${key^^}_LINKER=$triple-gcc"
}
configure "$target"
case "$arch" in
    mips*)
        nightly=${RUST_NIGHTLY:-nightly-2026-10-15}
        if [[ ${ELG_INSTALL_TOOLS:-0} == 1 ]]; then
            rustup toolchain install "$nightly" --profile minimal --component rust-src --no-self-update
        fi
        cargo_args=("-Zbuild-std=std,panic_abort")
        export RUSTUP_TOOLCHAIN="$nightly"
        ;;
    *)
        musl=${target/linux-gnu/linux-musl}
        if [[ ${ELG_INSTALL_TOOLS:-0} == 1 ]]; then rustup target add "$target" "$musl"; fi
        configure "$musl"
        key=${musl//-/_}
        export "CARGO_TARGET_${key^^}_LINKER=rust-lld"
        export "CARGO_TARGET_${key^^}_RUSTFLAGS=-Ctarget-feature=+crt-static"
        cargo build --release --locked --target "$musl"
        packaging/release/package.sh "$musl" static full "${runner[@]}"
        ;;
esac

if [[ $curl == yes ]]; then
    lib="$root/usr/lib/$triple"
    test -f "$lib/libcurl.so.4"
    mkdir -p "$lib/pkgconfig"
    ln -sfn libcurl.so.4 "$lib/libcurl.so"
    cat > "$lib/pkgconfig/libcurl.pc" <<EOF
Name: libcurl
Description: Target Debian libcurl
Version: $(dpkg-deb -f "$root"/debs/libcurl4_*.deb Version | cut -d- -f1)
Libs: -L$lib -lcurl
EOF
    export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_LIBDIR="$lib/pkgconfig" PKG_CONFIG_PATH=
    key=${target//-/_}
    export "CARGO_TARGET_${key^^}_RUSTFLAGS=-Clink-arg=-Wl,-rpath-link,$lib:$root/lib/$triple"
    if [[ $host != "$deb" ]]; then
        # Match the staged libc to its own loader. Debian's lib64 links
        # can be absolute, which would resolve against the build host.
        for loader in "$root"/lib64/ld*.so.*; do
            if [[ -L $loader && $(readlink "$loader") == /lib/"$triple"/* ]]; then
                ln -sfn "..$(readlink "$loader")" "$loader"
            fi
        done
        runner+=(-L "$root" -E "LD_LIBRARY_PATH=$lib:$root/lib/$triple")
    fi
elif [[ $host != "$deb" ]]; then
    runner+=(-L "/usr/$triple")
fi
cargo build --release --locked --target "$target" "${cargo_args[@]}"
packaging/release/package.sh "$target" dynamic full "${runner[@]}"

#!/usr/bin/env bash
# Validate first, then wrap one binary and its license. The GitHub release
# already supplies the version in its tag, so asset URLs remain predictable.
set -euo pipefail
target=${1:?Rust target required}
link=${2:?Linkage required}
profile=${3:?Profile required}
shift 3
out=${DIST_DIR:-dist}
dir=${CARGO_TARGET_DIR:-target}
base=elgddns
case "$target" in *-windows-*) base=elgddns.exe ;; esac
bin="$dir/$target/release/$base"
test -s "$bin"
case "$link" in dynamic|static) ;; *) exit 2 ;; esac
case "$profile" in full|lite) ;; *) exit 2 ;; esac

# Inspect the ELF headers directly. A static PIE may have a dynamic
# section but must have neither an interpreter nor any shared dependencies.
if [[ $target == *-linux-* ]]; then
    headers=$(LC_ALL=C readelf -W -l -d "$bin")
    if [[ $link == static ]]; then
        if grep -Eq 'INTERP|\(NEEDED\)' <<<"$headers"; then
            echo "Runtime dependency in $bin" >&2
            exit 1
        fi
    else
        grep -q 'INTERP' <<<"$headers"
        grep -q '(NEEDED)' <<<"$headers"
    fi
elif [[ $link != dynamic ]]; then
    echo "Static packaging only supports Linux targets" >&2
    exit 2
fi

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
mkdir -p "$out" "$scratch/home" "$scratch/files"
# OpenWrt dynamic builds are linked against a build-only libcurl.
# Their ABI is checked by build.sh. Never run them with this library.
if [[ $link != dynamic || $target != mips*linux-musl ]]; then
    HOME="$scratch/home" USERPROFILE="$scratch/home" "$@" "$bin" --scheduled
    status=0
    "$@" "$bin" --invalid >"$scratch/usage" 2>&1 || status=$?
    if [[ $status != 2 ]]; then
        echo "Unexpected CLI status $status for $bin" >&2
        exit 1
    fi
    grep -qF 'Usage: elgddns [tui]' "$scratch/usage"
fi
install -m 0755 "$bin" "$scratch/files/$base"
install -m 0644 LICENSE "$scratch/files/LICENSE"
name="elgddns-$target-$link"
if [[ $profile == lite ]]; then name+="-lite"; fi
if [[ $base == *.exe ]]; then
    python -m zipfile -c "$out/$name.zip" "$scratch/files/$base" "$scratch/files/LICENSE"
else
    COPYFILE_DISABLE=1 tar -czf "$out/$name.tar.gz" -C "$scratch/files" "$base" LICENSE
fi
echo "Packaged $name"

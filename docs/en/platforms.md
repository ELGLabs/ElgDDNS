# Choosing a build

[English README](../../README.md) · [Tiếng Việt](../platforms.md)

The executable and Cargo package are both named `elgddns`. The default build includes the CLI and the Ratatui dashboard. The Lite build includes the CLI and background scheduling. For servers, see [starting at boot](services.md).

## Release downloads

Get a package from [GitHub Releases](https://github.com/ELGLabs/ElgDDNS/releases). Each archive contains the executable and the GPL license. Windows uses ZIP. Unix systems use tar.gz to preserve execute permissions.

| Choose | When to use it |
| --- | --- |
| `-static` | Linux or OpenWrt without the matching shared libraries. Includes musl, Rustls and certificate roots. Update the binary to refresh bundled dependencies |
| `-dynamic` | A system with the matching loader and runtime libraries. Usually smaller on routers that already have libcurl |
| `-lite` | OpenWrt CLI and scheduling without Ratatui. Offered with either linkage |

**Check the CPU, ABI and endianness.** Static packages still depend on the target CPU and kernel. For example, `elgddns-mipsel-unknown-linux-musl-static-lite.tar.gz` is for little-endian MIPS. It cannot run on big-endian MIPS. The static Rustls builds use the ring provider for portability, with no post-quantum key exchange.

Download the archive and `SHA256SUMS` from the same release into an empty directory. On Linux, verify the downloaded archives before extracting them. This example uses the x86-64 static build.

```sh
sha256sum --check --ignore-missing SHA256SUMS &&
tar -xzf elgddns-x86_64-unknown-linux-musl-static.tar.gz &&
./elgddns tui
```

## Publishing a release

The [release workflow](../../.github/workflows/release.yml) builds only on creation of a remote tag. Push one new tag at a time. Any tag name is eligible. The example below is for maintainers and **publishes a release**. Select an unused version and the reviewed commit first.

```sh
git tag -s v0.0.1 -m "ElgDDNS v0.0.1"
git push origin refs/tags/v0.0.1
```

The workflow tests the tagged commit, then packages **34 archives** and a `SHA256SUMS` file. It checks the tag before creating a draft and again before publishing it. Branch pushes, tag updates and deletions do not run the build jobs. Existing releases and drafts are left untouched. If an upload fails, inspect the draft before retrying. A tag does not change the Cargo version.

| Platform | Dynamic | Static |
| --- | --- | --- |
| Linux | x86-64, i686, ARM64, ARMv5TE, ARMv6, ARMv7 hard-float, PowerPC64LE, RISC-V 64, MIPSel, MIPS64el | Same CPUs except MIPSel and MIPS64el |
| OpenWrt | MIPS, MIPSel, MIPS64, each full and Lite | Same six variants |
| macOS | Apple Silicon and Intel | — |
| Windows | x86-64 MSVC | — |
| FreeBSD | x86-64 | — |

To build a Linux static binary locally on an x86-64 Linux host, use Rustup, GCC and the bundled Rust linker. The [Linux builder](../../packaging/release/linux.sh) sets the cross-compilers and checks both types of ELF file for a release.

```sh
rustup target add x86_64-unknown-linux-musl
CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-Ctarget-feature=+crt-static" \
CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld \
cargo build --release --locked --target x86_64-unknown-linux-musl
```

## Tested platforms

| System | Architecture | Test coverage |
| --- | --- | --- |
| macOS | Apple Silicon, Intel | Built and tested. The Intel build ran under Rosetta |
| Debian Linux | ARM64 | Built and tested in Docker, including terminal and HTTPS checks |
| Linux with glibc | x86, x86-64, ARMv5TE, ARMv6, ARMv7 hard-float, MIPSel, MIPS64el, PowerPC64LE, RISC-V 64 | Built and tested under QEMU user mode |
| OpenWrt 25.12 | MIPS 24Kc, MIPSel 24Kc, MIPS64r2 big-endian | Built and tested under QEMU with OpenWrt libraries, including an IPv4 lookup over HTTPS |
| Windows x64, FreeBSD 14.4 x64 | x86-64 | Cross-compiled only. Neither build has been run on its target OS |

The same CPU family can use different ABIs, C libraries, byte orders and floating-point conventions. Emulation cannot verify a physical router, hardware key store, scheduler daemon or network driver. Tests use mock DNS writes.

Linux glibc builds for x86, x86-64, ARM64 and RISC-V 64 use `ureq` and `rustls`. The dynamic builds for macOS, FreeBSD, OpenWrt and the other Linux targets use an HTTPS-capable libcurl and a CA bundle. Building against libcurl also requires development headers and `pkg-config`. The Windows build uses curl with Schannel.

## OpenWrt routers

Run `ubus call system board` to identify the device and firmware. Check the package architecture with `apk --print-arch` if supported, or read `DISTRIB_ARCH` in `/etc/openwrt_release`.

| Build argument | Toolchain 25.12.0 | Rust target |
| --- | --- | --- |
| `mips` | ath79/generic, big-endian | `mips-unknown-linux-musl` |
| `mipsel` | ramips/mt76x8, little-endian | `mipsel-unknown-linux-musl` |
| `mips64` | malta/be64, big-endian | `mips64-openwrt-linux-musl` |

Build on **x86-64 Linux** with Bash, Rustup, GCC, Make, curl, file, pkg-config, binutils, tar, xz and zstd. The script checks the toolchain SHA-256 and builds the Rust standard library. Dynamic builds also download and verify the curl source.

```sh
rustup toolchain install nightly-2026-10-15 --profile minimal --component rust-src
packaging/openwrt/build.sh mipsel full dynamic
```

The example produces `target/mipsel-unknown-linux-musl/release/elgddns`. Replace `mipsel` with the argument for your device. The second argument is `full` or `lite`, the third is `dynamic` or `static`. The defaults are `full dynamic`. For a standalone CLI, run `packaging/openwrt/build.sh mipsel lite static`. Both 32-bit Lite builds use 4 KiB page alignment. Choose the full build if you are unsure of your kernel page size. Builds for the same CPU reuse the output path. Copy each variant before building the next one.

1. For dynamic builds, install `libcurl4` and `ca-bundle` from the package repository for your firmware. Copy only the executable to `/usr/bin/elgddns`. The build directory's libcurl is for linking only.
2. Run `/usr/bin/elgddns` as the account that will update DNS. If the router uses root, keep the executable owned and writable only by root.
3. If the vault can unlock unattended, use cron and check that its daemon is running. As root, you can also copy the [WAN hook](../../packaging/openwrt/95-elgddns) to `/etc/hotplug.d/iface/95-elgddns`. It watches `wan` and `wan6` and uses `/root/.elglabs/elgddns/`. Keep the regular checks enabled as well.
4. If the vault cannot unlock unattended, choose a background worker when prompted. It detaches from the terminal, but the OS may stop it when it cleans up an SSH session. For boot-time operation, use the [procd template](services.md#openwrt) with a separately supplied passphrase.

## Docker

The Dockerfile targets ARM64 and x86-64 Linux. Create a persistent volume and run the setup wizard.

```sh
docker build -t elgddns .
docker volume create elgddns-data
docker run --rm -it -v elgddns-data:/home/elg/.elglabs/elgddns elgddns tui
```

Omit `tui` to use the CLI. Finish setup and exit the interactive container. Mount the **vault passphrase** as a read-only secret at `/run/secrets/elgddns_passphrase`. Keep the secret separate from the data volume. The container runs as UID 10001 and must be able to read the file. This example assumes a secret manager has supplied the file in memory at `/run/secrets/elgddns_passphrase` on the Linux host.

```sh
docker run -d --name elgddns --read-only --restart unless-stopped \
  -e ELGDDNS_INTERVAL_MINUTES=1 \
  -v elgddns-data:/home/elg/.elglabs/elgddns \
  --mount type=bind,src=/run/secrets/elgddns_passphrase,dst=/run/secrets/elgddns_passphrase,readonly \
  elgddns
```

ElgDDNS checks immediately, then every 1–1440 minutes. The default is 1 minute. To change the interval, recreate the container with the new value and reuse the volume. Stop it with `docker stop elgddns`. If you update the profile in the volume, the service reloads it on the next check. Run only one automatic updater per volume.

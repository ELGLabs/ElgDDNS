# Choosing a build

[English README](../../README.md) · [Tiếng Việt](../platforms.md)

The executable is named `elglabs` and the Cargo package is `elgddns`. The default build includes the CLI and the Ratatui dashboard. The Lite build includes the CLI and background scheduling. For servers, see [starting at boot](services.md).

## Tested platforms

| System | Architecture | Test coverage |
| --- | --- | --- |
| macOS | Apple Silicon, Intel | Built and tested. The Intel build ran under Rosetta |
| Debian Linux | ARM64 | Built and tested in Docker, including terminal and HTTPS checks |
| Linux with glibc | x86, x86-64, ARMv5TE, ARMv6, ARMv7 hard-float, MIPSel, MIPS64el, PowerPC64LE, RISC-V 64 | Built and tested under QEMU user mode |
| OpenWrt 25.12 | MIPS 24Kc, MIPSel 24Kc, MIPS64r2 big-endian | Built and tested under QEMU with OpenWrt libraries, including an IPv4 lookup over HTTPS |
| Windows x64, FreeBSD 14.4 x64 | x86-64 | Cross-compiled only. Neither build has been run on its target OS |

The same CPU family can use different ABIs, C libraries, byte orders and floating-point conventions. Emulation cannot verify a physical router, hardware key store, scheduler daemon or network driver. Tests use mock DNS writes.

Linux glibc builds for x86, x86-64, ARM64 and RISC-V 64 use `ureq` and `rustls`. On macOS, FreeBSD, OpenWrt and other Linux targets, use an HTTPS-capable libcurl and a CA bundle. Building against libcurl also requires development headers and `pkg-config`. The Windows build uses curl with Schannel.

## OpenWrt routers

Run `ubus call system board` to identify the device and firmware. Check the package architecture with `apk --print-arch` if supported, or read `DISTRIB_ARCH` in `/etc/openwrt_release`.

| Build argument | Toolchain 25.12.0 | Rust target |
| --- | --- | --- |
| `mips` | ath79/generic, big-endian | `mips-unknown-linux-musl` |
| `mipsel` | ramips/mt76x8, little-endian | `mipsel-unknown-linux-musl` |
| `mips64` | malta/be64, big-endian | `mips64-openwrt-linux-musl` |

Build on **x86-64 Linux** with Bash, Rustup, GCC, Make, curl, file, pkg-config, binutils, tar, xz and zstd. The script downloads the toolchain and curl sources, verifies their SHA-256 checksums and builds the Rust standard library for the target.

```sh
rustup toolchain install nightly-2026-12-26 --profile minimal --component rust-src
packaging/openwrt/build.sh mipsel
```

The example produces `target/mipsel-unknown-linux-musl/release/elglabs`. Replace `mipsel` with the argument for your device. Append `lite` to build the CLI alone. Both 32-bit Lite builds use 4 KiB page alignment. Choose the full build if you are unsure of your kernel page size. Both variants write to the same output path.

1. Install `libcurl4` and `ca-bundle` from the package repository for your firmware. Copy only the executable to `/usr/bin/elglabs`. The build directory's libcurl is for linking only.
2. Run `/usr/bin/elglabs` as the account that will update DNS. If the router uses root, keep the executable owned and writable only by root.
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

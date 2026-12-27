# Chọn bản chạy

Tên binary là `elglabs`, tên gói Cargo là `elgddns`. Bản mặc định có CLI và Ratatui. Bản Lite chỉ có CLI và vẫn hỗ trợ lịch nền. [Mẫu chạy lúc khởi động máy chủ](services.md) có sẵn cho các trình quản lý dịch vụ thông dụng.

### Các nền tảng đã thử

| Hệ điều hành | Kiến trúc | Mức kiểm tra |
| --- | --- | --- |
| macOS | Apple Silicon, Intel | Build và kiểm thử. Bản Intel chạy qua Rosetta |
| Debian Linux | ARM64 | Build, kiểm thử, thử terminal và HTTPS trong Docker |
| Linux glibc | x86, x86-64, ARMv5TE, ARMv6, ARMv7 hard-float, MIPSel, MIPS64el, PowerPC64LE, RISC-V 64 | Build và kiểm thử qua QEMU user mode |
| OpenWrt 25.12 | MIPS 24Kc, MIPSel 24Kc, MIPS64r2 big-endian | Build, chạy thử, kiểm thử và lấy IPv4 qua HTTPS dưới QEMU với thư viện của OpenWrt |
| Windows x64, FreeBSD 14.4 x64 | x86-64 | Cross-build. Chưa chạy trên hệ điều hành đích |

Cùng tên CPU vẫn có thể khác ABI, libc, byte order hoặc kiểu xử lý số thực. Các bài kiểm thử giả lập không kiểm chứng được router vật lý, kho khóa phần cứng, daemon lên lịch hay driver mạng. Phần ghi DNS dùng dữ liệu giả.

Trên Linux glibc x86, x86-64, ARM64 và RISC-V 64, chương trình dùng `ureq` và `rustls`. Trên macOS, FreeBSD, OpenWrt và các target Linux còn lại, hãy dùng libcurl có HTTPS và bộ chứng chỉ CA. Khi tự build bản dùng libcurl, cần cả gói phát triển và `pkg-config`. Trên Windows, curl được build với Schannel.

### Router OpenWrt

Chạy `ubus call system board` trên router để xem dòng máy và firmware. Kiểm tra kiến trúc gói bằng `apk --print-arch` nếu phiên bản apk hỗ trợ, hoặc xem trường `DISTRIB_ARCH` trong `/etc/openwrt_release`.

| Tham số build | Toolchain 25.12.0 | Target Rust |
| --- | --- | --- |
| `mips` | ath79/generic, big-endian | `mips-unknown-linux-musl` |
| `mipsel` | ramips/mt76x8, little-endian | `mipsel-unknown-linux-musl` |
| `mips64` | malta/be64, big-endian | `mips64-openwrt-linux-musl` |

Build trên **Linux x86-64** với Bash, Rustup, GCC, Make, curl, file, pkg-config, binutils, tar, xz và zstd. Script tải toolchain cùng mã nguồn curl, kiểm tra SHA-256 và build thư viện chuẩn Rust cho target.

```sh
rustup toolchain install nightly-2026-12-26 --profile minimal --component rust-src
packaging/openwrt/build.sh mipsel
```

Binary nằm trong `target/mipsel-unknown-linux-musl/release/elglabs`. Thay `mipsel` bằng kiến trúc ở bảng trên nếu cần. Với bản CLI, thêm `lite` vào cuối lệnh build. Hai bản Lite 32-bit dùng căn chỉnh trang 4 KiB. Nếu không chắc kích thước trang của kernel, chọn bản đầy đủ. Hai cấu hình build ghi cùng đường dẫn đầu ra.

1. Cài `libcurl4` và `ca-bundle` từ kho gói đúng firmware. Chỉ chép **binary** sang `/usr/bin/elglabs`. Bản libcurl trong thư mục build chỉ dùng để liên kết.
2. Chạy `/usr/bin/elglabs` bằng tài khoản sẽ cập nhật DNS. Với router dùng root, giữ binary thuộc quyền root và chỉ cho root ghi.
3. Nếu có thể mở khóa tự động, dùng cron định kỳ. Kiểm tra dịch vụ cron của router đang chạy. Có thể chép thêm [hook WAN](../packaging/openwrt/95-elgddns) vào `/etc/hotplug.d/iface/95-elgddns` nếu cài bằng root. Hook sử dụng `/root/.elglabs/elgddns/`, lắng nghe `wan` và `wan6`. Nó không thay thế lượt kiểm tra định kỳ.
4. Nếu router không thể tự mở kho, hãy chọn tiến trình nền khi ứng dụng hỏi. Tiến trình tách khỏi terminal, nhưng có thể bị dừng khi hệ điều hành dọn phiên SSH. Để chạy từ lúc khởi động, dùng [mẫu procd](services.md#openwrt) với mật khẩu kho được cấp riêng.

### Docker

Dockerfile dành cho Linux ARM64 và x86-64. Ví dụ khởi tạo volume và mở TUI lần đầu.

```sh
docker build -t elgddns .
docker volume create elgddns-data
docker run --rm -it -v elgddns-data:/home/elg/.elglabs/elgddns elgddns tui
```

Bỏ `tui` để dùng CLI. Để chuyển sang chạy nền, hoàn tất thiết lập rồi thoát phiên. Gắn **mật khẩu kho** dưới dạng secret chỉ đọc tại `/run/secrets/elgddns_passphrase`. Giữ nguồn secret tách khỏi volume. Container chạy bằng UID 10001 nên UID này cần có quyền đọc secret. Ví dụ nếu trình quản lý bí mật đã cấp một file trong RAM tại `/run/secrets/elgddns_passphrase` trên máy chủ Linux.

```sh
docker run -d --name elgddns --read-only --restart unless-stopped \
  -e ELGDDNS_INTERVAL_MINUTES=1 \
  -v elgddns-data:/home/elg/.elglabs/elgddns \
  --mount type=bind,src=/run/secrets/elgddns_passphrase,dst=/run/secrets/elgddns_passphrase,readonly \
  elgddns
```

Ứng dụng kiểm tra ngay khi chạy và theo chu kỳ 1–1440 phút, mặc định 1 phút. Để đổi chu kỳ, tạo lại container với giá trị mới và giữ nguyên volume. Dùng `docker stop elgddns` để dừng. Khi thay cấu hình trong volume, dịch vụ đọc lại kho ở lượt kế tiếp. Tránh chạy hai phiên tự động trên cùng volume.

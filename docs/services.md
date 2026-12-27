# Đồng bộ trước khi đăng nhập

**Chỉ cần đóng terminal?** Mở `S Settings` trong TUI rồi chọn `Timer` bằng `Enter`, xác nhận và nhập số phút. Xem [lịch của tài khoản và tiến trình nền](operations.md#lịch-cập-nhật). Phần dưới dành cho máy phải tự đồng bộ sau khi khởi động lại, kể cả khi chưa ai đăng nhập.

### Chuẩn bị

1. Chọn **một** trình quản lý cho mỗi cấu hình. Tắt lịch cũ bằng `S` → `Enter` → `Y` → `0` → `Enter` → `Y` trước khi chuyển sang dịch vụ. Bản Lite cũng cho đổi lịch qua `./elglabs`. Kiểm tra và gỡ các lịch thủ công cũ nếu có.
2. Đặt binary đúng kiến trúc ở vị trí cố định. Các mẫu Unix dùng `/usr/local/bin/elglabs` thuộc quyền quản trị, trừ OpenWrt dùng `/usr/bin/elglabs`. Tài khoản chạy dịch vụ cần quyền thực thi và ghi vào thư mục dữ liệu của chính nó.
3. Trên Linux (trừ OpenWrt), BSD và macOS, các mẫu dùng tài khoản riêng `elgddns` có thư mục nhà `/var/lib/elgddns`. Tạo tài khoản và nhóm cùng tên theo cách của hệ điều hành. Tạo thư mục nhà thuộc tài khoản này với quyền `0700`. Khởi tạo kho **một lần** trong terminal, ví dụ trên máy có `sudo`.

```sh
sudo -u elgddns env HOME=/var/lib/elgddns ELGDDNS_SERVICE=1 /usr/local/bin/elglabs
```

Lệnh trên dùng mật khẩu kho để dịch vụ không phụ thuộc phiên đồ họa. Thư mục cấu hình là `/var/lib/elgddns/.elglabs/elgddns/`. Nếu tài khoản đã có kho Keychain và cần chạy trước đăng nhập, tạo hồ sơ dịch vụ riêng thay vì chép kho sang tài khoản khác.

### Thông số

| Biến | Giá trị |
| --- | --- |
| `ELGDDNS_SERVICE` | `1` để chạy vòng lặp khi không có terminal tương tác. Trình quản lý dịch vụ giữ tiến trình và khởi động lại khi cần |
| `ELGDDNS_INTERVAL_MINUTES` | Số nguyên 1–1440, mặc định 1. Đổi trong cấu hình dịch vụ rồi khởi động lại dịch vụ |
| `ELGDDNS_PASSPHRASE_FILE` | Đường dẫn tuyệt đối đến file mật khẩu kho do hệ thống cấp, chỉ cần với kho dùng mật khẩu. Nếu không đặt, dịch vụ có thể đọc `elgddns_passphrase` từ `CREDENTIALS_DIRECTORY` của systemd |

File bí mật chứa một dòng mật khẩu kho, không chứa API token. Trên Unix dùng file thường, quyền `0400` hoặc `0600`, thuộc tài khoản dịch vụ. Đặt ngoài thư mục lưu kho. Ưu tiên để trình quản lý bí mật cấp file trong RAM trước khi dịch vụ khởi động. Không ghi mật khẩu vào biến môi trường, tham số lệnh hoặc script. Người đọc được cả file bí mật và kho có thể mở kho. Khi đã dùng dịch vụ, điều chỉnh hoặc dừng nó qua trình quản lý tương ứng.

### Linux với systemd

[Mẫu systemd](../packaging/services/elgddns.service) dùng `LoadCredentialEncrypted`. Trên máy hỗ trợ [systemd-creds](https://www.freedesktop.org/software/systemd/man/latest/systemd-creds.html), cấp mật khẩu kho đã dùng ở bước khởi tạo bằng lệnh sau. Chạy từ thư mục dự án, trong shell quản trị. Dừng nếu tên file đích đã thuộc dịch vụ khác.

```sh
install -d -m 0700 /etc/credstore.encrypted
systemd-ask-password 'ElgDDNS vault passphrase' | systemd-creds encrypt --name=elgddns_passphrase - /etc/credstore.encrypted/elgddns_passphrase
install -m 0644 packaging/services/elgddns.service /etc/systemd/system/elgddns.service
systemctl daemon-reload
systemctl enable --now elgddns.service
systemctl status elgddns.service
```

Ví dụ đổi chu kỳ thành 7 phút bằng `systemctl edit elgddns.service`. Thêm hai dòng dưới đây, lưu rồi chạy `systemctl restart elgddns.service`.

```ini
[Service]
Environment=ELGDDNS_INTERVAL_MINUTES=7
```

Nếu systemd chưa hỗ trợ thông tin xác thực mã hóa, thay dòng `LoadCredentialEncrypted` trong mẫu bằng `Environment=ELGDDNS_PASSPHRASE_FILE=/run/secrets/elgddns_passphrase` và cung cấp file như trên. Dừng bằng `systemctl disable --now elgddns.service`.

### OpenRC

[Mẫu OpenRC](../packaging/services/elgddns.openrc) dùng `supervise-daemon`. Chép thành `/etc/init.d/elgddns` với quyền `0755`. Cấp mật khẩu tại `/run/secrets/elgddns_passphrase`. Tùy chỉnh `elgddns_minutes` và `elgddns_secret` trong `/etc/conf.d/elgddns`. Dùng `rc-update add elgddns default` và `rc-service elgddns start`. Dừng bằng `rc-service elgddns stop` và `rc-update del elgddns default`.

### OpenWrt

[Mẫu procd](../packaging/services/elgddns.procd) dùng `HOME=/root`. Khởi tạo bằng `HOME=/root ELGDDNS_SERVICE=1 /usr/bin/elglabs`. Cấp mật khẩu tại `/var/run/secrets/elgddns_passphrase` mỗi lần khởi động. Chép mẫu thành `/etc/init.d/elgddns` với quyền `0755`. Sửa số phút trong dòng `procd_set_param env`. Dùng `/etc/init.d/elgddns enable` và `/etc/init.d/elgddns start`. Dừng bằng `/etc/init.d/elgddns stop` và `/etc/init.d/elgddns disable`.

### FreeBSD

[Mẫu rc.d](../packaging/services/elgddns.freebsd) dùng [daemon(8)](https://man.freebsd.org/cgi/man.cgi?query=daemon&sektion=8). Chép thành `/usr/local/etc/rc.d/elgddns` với quyền `0755`. Cấp mật khẩu tại `/var/run/secrets/elgddns_passphrase`. Đặt `elgddns_enable="YES"`, `elgddns_minutes="1"` và nếu cần `elgddns_secret` trong `/etc/rc.conf`. Dùng `service elgddns start`. Dừng bằng `service elgddns stop` rồi đặt `elgddns_enable="NO"`.

### macOS

Để dùng máy khi đã đăng nhập, chọn lịch trong ứng dụng. Để chạy trước đăng nhập, dùng [LaunchDaemon](../packaging/services/org.elglabs.elgddns.server.plist) với hồ sơ dịch vụ ở trên. Cấp file bí mật tại `/var/run/secrets/elgddns_passphrase`. Chép plist vào `/Library/LaunchDaemons/` với chủ sở hữu `root:wheel`, quyền `0644`. Kiểm tra bằng `plutil -lint` và nạp bằng `sudo launchctl bootstrap system /Library/LaunchDaemons/org.elglabs.elgddns.server.plist`. Xem bằng `sudo launchctl print system/org.elglabs.elgddns.server`. Để dừng, dùng `sudo launchctl bootout system/org.elglabs.elgddns.server` rồi chuyển plist ra ngoài thư mục LaunchDaemons.

### Windows và Windows Server

Chạy `elglabs.exe` trong terminal bằng tài khoản Windows sẽ chạy tác vụ. Giữ kho **Windows DPAPI** và chọn `N` khi được hỏi bật lịch trong ứng dụng. Đặt [elgddns.cmd](../packaging/services/elgddns.cmd) bên cạnh binary trong thư mục cố định mà chỉ quản trị viên được sửa.

Trong Task Scheduler, tạo tác vụ riêng có tên `ElgDDNS Server`. Chọn đúng tài khoản đã tạo kho, **Run whether user is logged on or not** và trigger **At startup**. Dùng `C:\Windows\System32\cmd.exe` với đối số `/d /c ""C:\Program Files\ElgDDNS\elgddns.cmd""` nếu đây là vị trí đã chọn. Đặt chạy lại khi lỗi và chọn **Do not start a new instance**. Bỏ giới hạn [thời gian chạy mặc định 72 giờ](https://learn.microsoft.com/en-us/windows/win32/taskschd/tasksettings-executiontimelimit). Trên laptop, kiểm tra tùy chọn nguồn điện.

Cấp thông tin đăng nhập của tài khoản Windows trực tiếp cho Task Scheduler khi được yêu cầu. Tránh tùy chọn **Do not store password** vì [S4U hạn chế truy cập mạng và dữ liệu mã hóa](https://learn.microsoft.com/en-us/windows/win32/taskschd/principal-logontype). Không chuyển sang SYSTEM vì kho DPAPI gắn với tài khoản ban đầu. Nhấn **Run** để thử ngay. Dùng **Disable** và **End** để tắt. Đổi số phút trong file cmd rồi khởi động lại tác vụ.

### Docker và các trình quản lý khác

Xem [ví dụ Docker có chính sách khởi động lại](platforms.md#docker). Với runit, s6 hoặc trình giám sát khác, gọi trực tiếp binary ở chế độ `ELGDDNS_SERVICE=1` với stdin trỏ tới `/dev/null`, đặt thư mục nhà và cấp mật khẩu kho như trên. Tiến trình chạy liên tục để trình giám sát theo dõi. Không cần thêm cron.

### Kiểm tra sau khi cài

Kiểm tra tài khoản, đường dẫn kho và trạng thái dịch vụ. Đóng terminal, đợi qua một chu kỳ và kiểm tra nhật ký của trình quản lý dịch vụ. Khi IP và DNS khớp, dịch vụ trả `Verified`. Nếu phải cập nhật bản ghi, dịch vụ trả `Updated`. Khi triển khai chính thức, thử cả đăng xuất và khởi động lại máy để kiểm tra nguồn mở kho có sẵn đúng lúc.

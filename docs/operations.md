# Vận hành và bảo mật

### Token nằm ở đâu?

Mỗi tài khoản hệ điều hành có thư mục riêng `~/.elglabs/elgddns/`. Trên Windows, dấu `~` tương ứng với thư mục hồ sơ người dùng.

| File | Nội dung |
| --- | --- |
| `vault.bin` | API token, hostname, Zone ID, danh sách ID bản ghi, được mã hóa cùng nhau bằng XChaCha20-Poly1305 |
| `state.json` | IP, ID và mốc xác minh gần nhất, lưu dạng rõ để làm cache |
| `sync.lock` | File khóa đồng bộ. Hệ điều hành nhả khóa khi tiến trình thoát |

Trên Unix, ứng dụng tạo thư mục với quyền `0700` và file với quyền `0600`. Nếu quyền quá rộng, chương trình báo lỗi. Hãy kiểm tra chủ sở hữu và quyền trước khi dùng lại. Không đưa thư mục này vào Git hoặc gửi kèm báo lỗi.

- **macOS** giữ khóa trong Keychain cục bộ của tài khoản.
- **Windows** bảo vệ khóa bằng DPAPI của người dùng hiện tại.
- **Linux** thử dùng TPM2 và `systemd-creds` nếu có. Nếu dùng mật khẩu, ứng dụng thử giữ khóa đã dẫn xuất trong kernel keyring của tài khoản đến khi hết hạn hoặc khởi động lại.
- **Thiết bị thiếu kho khóa** dùng mật khẩu với salt ngẫu nhiên và PBKDF2-HMAC-SHA256, 600.000 vòng. Mật khẩu không được ghi vào file cấu hình. Dùng cụm từ dài và riêng biệt. Quên mật khẩu thì cần tạo cấu hình mới.
- **Docker** dùng mật khẩu. Khi chạy nền, mật khẩu đến từ secret được gắn riêng. Người có cả secret và volume có thể mở kho.

Mã hóa giảm rủi ro khi chỉ file kho bị sao chép. Tiến trình cần token trong bộ nhớ khi gọi API. Người có toàn quyền điều khiển máy hoặc phiên đã mở khóa có thể đọc được bí mật. Một token được cấp quyền ghi cho zone có thể sửa cả các bản ghi khác trong zone. Dùng token riêng cho từng thiết bị.

### Thay token hoặc khôi phục

1. Nếu nghi bị lộ, [thu hồi hoặc xoay token](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/) trên Cloudflare ngay.
2. Mở `./elglabs tui`, mở khóa kho cục bộ và nhấn `E`. Nhập lại hostname và token mới. Kiểm tra các thay đổi rồi xác nhận. Chỉ bản cấu hình hoàn tất mới thay thế kho cũ.
3. Nhấn `U` để đối chiếu với Cloudflare. Nếu bộ lập lịch dùng tài khoản khác, cấp lại lịch dưới đúng tài khoản đã thiết lập kho.

Nếu không thể mở kho hoặc dùng CLI Lite, hãy dừng lịch và chuyển thư mục `~/.elglabs/elgddns/` đến nơi sao lưu riêng. Sau đó chạy lại `./elglabs` để thiết lập. Không xóa thư mục `~/.elglabs/` vì ứng dụng khác có thể dùng chung.

### Lịch cập nhật

| Môi trường | Cách hoạt động | Cách dừng |
| --- | --- | --- |
| Linux với systemd | Timer của người dùng, phụ thuộc phiên user manager | `systemctl --user disable --now elgddns.timer` |
| Linux, OpenWrt, FreeBSD dùng cron | Mục có dấu `# org.elglabs.elgddns` trong crontab của người dùng | Dùng `crontab -e` và chỉ bỏ dòng đó |
| macOS | LaunchAgent chạy khi đăng nhập và mỗi 300 giây | `launchctl bootout "gui/$(id -u)/org.elglabs.elgddns"` rồi chuyển file `~/Library/LaunchAgents/org.elglabs.elgddns.plist` ra ngoài thư mục LaunchAgents |
| Windows | Task Scheduler chạy khi tài khoản thiết lập đang đăng nhập | Tắt task `ELGLabs-elgddns` trong Task Scheduler |
| Phiên đang mở | Kiểm tra mỗi 5 phút cho tới khi đóng ứng dụng | CLI dùng Ctrl+C. TUI dùng `S` hoặc `Q` |

Nếu đã cài hook OpenWrt, chuyển `95-elgddns` ra khỏi `/etc/hotplug.d/iface/` khi cần dừng cả cập nhật theo sự kiện. Dừng lịch hoặc thoát ứng dụng giữ nguyên DNS hiện tại.

### Khi có lỗi

- **Không thấy zone** — kiểm tra zone đã active, token được cấp đúng zone và có quyền đọc zone.
- **Có nhiều bản ghi cùng loại** — dùng một hostname dành riêng cho DDNS. Không ghi đè cụm bản ghi cân bằng tải.
- **ID đã thay đổi** — kiểm tra bản ghi trên Cloudflare rồi dùng `E` để kết nối lại. Lịch tự động không tạo lại bản ghi đã xóa.
- **Không thể kết nối HTTPS** — kiểm tra đồng hồ máy, DNS, mạng và CA khi dùng libcurl. Ứng dụng không dùng proxy từ biến môi trường.
- **Đã cập nhật nhưng chưa truy cập được** — kiểm tra cache DNS, tường lửa, chuyển tiếp cổng và CGNAT. Với bản ghi có Proxy, truy vấn công khai có thể trả IP Cloudflare.

CLI trả mã `0` khi chạy xong hoặc người dùng từ chối xác nhận, `1` khi lỗi và `2` khi truyền đối số không hợp lệ.

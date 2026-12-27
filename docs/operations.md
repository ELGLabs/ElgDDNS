# Vận hành và bảo mật

### Token nằm ở đâu?

Mỗi tài khoản hệ điều hành có thư mục riêng `~/.elglabs/elgddns/`. Trên Windows, dấu `~` tương ứng với thư mục hồ sơ người dùng.

| File | Nội dung |
| --- | --- |
| `vault.bin` | Từng hostname cùng API token, Zone ID và các ID bản ghi tương ứng được mã hóa bằng XChaCha20-Poly1305 |
| `state.json` | Cache dạng rõ chứa IP, mã băm của cặp ID zone và bản ghi, trạng thái lỗi, mốc xác minh và lần đồng bộ nền thành công gần nhất |
| `schedule.json` | Chế độ, chu kỳ phút, mốc tính lịch và trạng thái lần kiểm tra nền gần nhất. Tiến trình `Background` tính giờ trong RAM, chỉ ghi kết quả đầu tiên và khi chuyển giữa thành công và thất bại để giảm ghi lên bộ nhớ flash. Không chứa token |
| `worker.lock` | Khóa riêng cho tiến trình nền hoặc dịch vụ. File vẫn có thể tồn tại sau khi dừng |
| `sync.lock` | File khóa đồng bộ. Hệ điều hành nhả khóa khi tiến trình thoát |

Trên Unix, ứng dụng tạo thư mục với quyền `0700` và file với quyền `0600`. Nếu quyền quá rộng, chương trình báo lỗi. Hãy kiểm tra chủ sở hữu và quyền trước khi dùng lại. Không đưa thư mục này vào Git hoặc gửi kèm báo lỗi.

- **macOS** giữ khóa trong Keychain cục bộ của tài khoản.
- **Windows** bảo vệ khóa bằng DPAPI của người dùng hiện tại.
- **Linux** thử dùng TPM2 và `systemd-creds` nếu có. Nếu dùng mật khẩu, ứng dụng thử giữ khóa đã dẫn xuất trong kernel keyring của tài khoản đến khi hết hạn hoặc khởi động lại.
- **Thiết bị thiếu kho khóa** dùng mật khẩu với salt ngẫu nhiên và PBKDF2-HMAC-SHA256, 600.000 vòng. Mật khẩu không được ghi vào file cấu hình. Dùng cụm từ dài và riêng biệt. Quên mật khẩu thì cần tạo cấu hình mới.
- **Docker** dùng mật khẩu. Khi chạy nền, mật khẩu đến từ secret được gắn riêng. Người có cả secret và volume có thể mở kho.

Mã hóa giảm rủi ro khi chỉ file kho bị sao chép. Tiến trình cần token trong bộ nhớ khi gọi API. Người có toàn quyền điều khiển máy hoặc phiên đã mở khóa có thể đọc được bí mật. Một token được cấp quyền ghi cho zone có thể sửa cả các bản ghi khác trong zone. Dùng token riêng cho từng thiết bị.

### Quản lý nhiều tên

Nhập tên đầy đủ, cách nhau bằng dấu phẩy, ví dụ `example.com, home.example.com, nas.example.net`. Các tên dùng chung địa chỉ IP công cộng của máy và một lịch nền. Mỗi tên có zone, bản ghi A hoặc AAAA và token tương ứng. Một kho chứa tối đa 16 tên. Với tên miền có dấu, nhập dạng Punycode.

- **Thêm tên** bằng `E` → `A` trong TUI hoặc chọn `A` ở menu CLI sau khi đồng bộ. Các tên thêm cùng lúc sẽ dùng chung token. Ở ô token, nhấn `Enter` để dùng lại token của tên đang hiển thị hoặc dán token mới. TUI gợi ý token của tên đang chọn. CLI gợi ý token của tên đầu danh sách.
- **Xem trước từng thay đổi** rồi xác nhận ở bước cuối. Từ chối ở bất kỳ bước nào sẽ hủy cả nhóm. Ứng dụng kiểm tra lại toàn bộ trước khi ghi. Nếu một yêu cầu gửi đến Cloudflare bị lỗi giữa chừng, những thay đổi trước đó có thể đã được áp dụng. Hãy kiểm tra các bản ghi rồi thử lại. Cấu hình cũ trên máy vẫn được giữ khi bước ghi DNS thất bại.
- **Xem trạng thái** bằng `←` và `→` ở màn hình tổng quan. Nhấn `E` để mở danh sách, chọn một dòng rồi nhấn `Enter` để xem tên đầy đủ và lần xác minh từng bản ghi. Một tên gặp lỗi không ngăn các tên khác đồng bộ. Nhấn `U` để kiểm tra tất cả và xem lỗi đầu tiên.
- **Ngừng quản lý một tên** bằng cách nhấn `R` trong danh sách hoặc menu CLI rồi xác nhận. Các bản ghi trên Cloudflare vẫn được giữ nguyên. Nếu chỉ còn một tên, dùng `E` để thay tên đó. Để tạm dừng đồng bộ nền, tắt lịch.

**Khi nâng cấp từ `v0.0.1`**, bạn không cần nhập lại token. Trước khi thêm tên thứ hai, cập nhật tệp thực thi mà lịch nền gọi. Nếu đang dùng tiến trình nền riêng, hãy dừng tiến trình cũ rồi bật lại bằng bản mới. Nếu dùng dịch vụ, hãy khởi động lại dịch vụ với bản mới. Bản cũ không đọc được kho nhiều tên. Khi danh sách chỉ còn một tên, ứng dụng lưu lại theo định dạng cũ.

### Thay token hoặc khôi phục

1. Nếu nghi bị lộ, [thu hồi hoặc xoay token](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/) trên Cloudflare ngay.
2. Mở `./elgddns tui`, nhấn `E`, chọn tên rồi nhấn `E` lần nữa. Nếu dùng CLI hoặc Lite, chọn `E` sau khi đồng bộ. Nhấn `Enter` để giữ tên, dán token mới, xem trước rồi xác nhận. Lặp lại cho từng tên dùng token cũ.
3. Nhấn `U` để đối chiếu với Cloudflare. Nếu bộ lập lịch dùng tài khoản khác, cấp lại lịch dưới đúng tài khoản đã thiết lập kho.

Nếu không thể mở kho, hãy dừng lịch và chuyển thư mục `~/.elglabs/elgddns/` đến nơi sao lưu riêng. Sau đó chạy lại `./elgddns` để thiết lập. Không xóa thư mục `~/.elglabs/` vì ứng dụng khác có thể dùng chung.

### Lịch cập nhật

Chạy `./elgddns` trong terminal và chọn `T` sau khi đồng bộ, hoặc mở `./elgddns tui`, nhấn `S` để vào **Settings** rồi `Enter` để chọn **Timer**. Phím `T` mở thẳng phần hẹn giờ. Chọn `Y` nếu muốn sửa lịch. Nhập số nguyên từ 1 đến 1440 để đặt số phút giữa hai lần kiểm tra IP. Lần đầu nhấn `Enter` dùng 1 phút, những lần sau giữ chu kỳ hiển thị. Nhập `0` khi có lịch rồi chọn `Y` để tắt. Chọn `N` giữ nguyên. Thoát TUI bằng `Q` không tắt lịch.

| Chế độ | Sau khi đóng terminal | Sau khi đăng xuất hoặc khởi động lại |
| --- | --- | --- |
| [systemd user timer](https://www.freedesktop.org/software/systemd/man/latest/systemd.timer.html) | Chạy khi trình quản lý dịch vụ của tài khoản còn hoạt động | Cần phiên người dùng hoặc [linger](https://www.freedesktop.org/software/systemd/man/latest/loginctl.html). Ứng dụng không tự bật linger |
| cron trên Linux, OpenWrt hoặc BSD | Daemon cron gọi chương trình theo tài khoản cài đặt | Cần cron hoạt động và tài khoản tự mở được kho |
| [LaunchAgent của macOS](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingLaunchdJobs.html) | Tiếp tục khi tài khoản còn đăng nhập | Chạy lại khi đăng nhập, cần Keychain mở được |
| [Task Scheduler của Windows](https://learn.microsoft.com/en-us/windows/win32/taskschd/principal-logontype) | Tiếp tục khi tài khoản còn đăng nhập | Chờ đăng nhập lại bằng tài khoản đã tạo kho DPAPI |
| `Background / … min` | Tiến trình riêng giữ khóa trong RAM và tự đọc lại thay đổi cấu hình | Cần khởi động lại tiến trình sau reboot hoặc khi hệ điều hành dọn phiên |
| [Dịch vụ và container](services.md) | Trình quản lý dịch vụ chịu trách nhiệm chạy | Có thể chạy trước khi đăng nhập nếu đã cấu hình tự khởi động và có nguồn mở kho |

Lịch hệ điều hành gọi `elgddns --scheduled` mỗi phút. Nếu chưa đến hạn, chương trình thoát trước khi mở kho hay kết nối Cloudflare. Ví dụ, đặt 7 phút và kiểm tra lúc 10:58 thì lượt tiếp theo đến hạn lúc 11:05. Lịch có thể trễ khi máy ngủ, mất mạng hoặc bận đồng bộ. Lượt chạy lại không phát lại toàn bộ các lượt đã lỡ. Đồng bộ thủ công bằng `U` không thay đổi chu kỳ.

Khi chỉ dùng mật khẩu, tiến trình riêng nhận khóa qua đường ống một lần rồi giữ trong RAM. Không có mật khẩu hoặc token trong tham số lệnh hay lịch. Sau khi khởi động lại máy Linux sử dụng kernel keyring, mở ứng dụng để nhập lại mật khẩu. Nếu cần tiếp tục sau khi ngắt SSH hoặc khi chưa đăng nhập, dùng [dịch vụ hệ thống](services.md).

**Đọc thời gian trên màn hình tổng quan.** `Last auto sync` chỉ thay đổi khi tất cả bản ghi trong một lượt chạy nền đều thành công. `DNS verified` hiển thị lần xác minh gần nhất của từng bản ghi, kể cả khi kiểm tra thủ công bằng `U`. TUI đọc lại dữ liệu sau mỗi 5 giây. Sau khi nâng cấp, chờ lượt nền thành công đầu tiên để thấy mốc tự động.

Mỗi lượt đồng bộ chỉ dò IP công cộng một lần cho mỗi loại địa chỉ cần dùng. Với từng tên, A và AAAA dùng chung một lần đọc DNS trên Cloudflare khi đến hạn. Khi khớp, chương trình chỉ cập nhật thời gian trong file cục bộ. Nếu bản ghi có cùng ID bị đổi IP ở nơi khác, lần chạy kế tiếp sẽ đưa nó về IP của máy này. Chỉ nên dùng hostname riêng cho DDNS. Lệnh CLI chạy một lần có thể dùng cache tối đa 6 giờ khi IP không đổi. Bản ghi bị lỗi sẽ được thử lại ngay lượt sau. Khi sửa danh sách, ứng dụng đặt lại mốc đồng bộ tự động cho đến khi toàn bộ danh sách mới được kiểm tra thành công trong một lượt chạy nền.

**Kiểm tra trạng thái** ở dòng `Timer`. `Off` là chưa bật, `Stopped` là tiến trình đã thoát. `last check failed` cho biết lượt kiểm tra trước bị lỗi. Với lịch hệ điều hành, `overdue` cho biết đã trễ hơn chu kỳ cộng 90 giây. Tên bộ lập lịch phản ánh cấu hình đã lưu. Để kiểm tra dịch vụ thực tế, dùng `systemctl --user status elgddns.timer`, `crontab -l`, `launchctl print "gui/$(id -u)/org.elglabs.elgddns"` hoặc xem `ELGLabs-elgddns` trong Task Scheduler.

**Nâng cấp từ `elglabs`.** Đặt `elgddns` cùng thư mục với tệp cũ. Giữ tệp cũ, mở `./elgddns tui`, nhấn `T`, chọn `Y` rồi nhấn `Enter`. Thao tác này giữ nguyên chu kỳ và chuyển lịch khớp với mẫu của ứng dụng sang đường dẫn mới. Kiểm tra lượt đồng bộ tiếp theo thành công trước khi bỏ tệp cũ. Nếu bạn tự cài dịch vụ, hãy cập nhật riêng đường dẫn tệp thực thi của dịch vụ đó. Kho token và thư mục cấu hình vẫn giữ nguyên.

**Khi nâng cấp từ lịch 5 phút** hãy chạy chương trình ở đúng vị trí cũ và mở phần lịch. Nếu ứng dụng nhận ra lịch cũ, chọn nâng cấp rồi nhập chu kỳ mong muốn. Khi gặp lịch đã sửa hoặc trỏ sang đường dẫn khác, kiểm tra và gỡ mục cũ trước khi tạo lịch mới. Không xóa toàn bộ crontab.

Nếu đã cài hook OpenWrt, chuyển `95-elgddns` ra khỏi `/etc/hotplug.d/iface/` khi cần dừng cả cập nhật theo sự kiện. Dừng lịch hoặc thoát ứng dụng giữ nguyên DNS hiện tại.

### Khi có lỗi

- **Không thấy zone** — kiểm tra zone đã active, token được cấp đúng zone và có quyền đọc zone.
- **Có nhiều bản ghi cùng loại** — dùng một hostname dành riêng cho DDNS. Không ghi đè cụm bản ghi cân bằng tải.
- **ID đã thay đổi** — kiểm tra bản ghi trên Cloudflare rồi chọn tên tương ứng trong danh sách và nhấn `E` để kết nối lại. Lịch tự động không tạo lại bản ghi đã xóa.
- **Không thể kết nối HTTPS** — kiểm tra đồng hồ máy, DNS, mạng và CA khi dùng libcurl. Ứng dụng không dùng proxy từ biến môi trường.
- **Đã cập nhật nhưng chưa truy cập được** — kiểm tra cache DNS, tường lửa, chuyển tiếp cổng và CGNAT. Với bản ghi có Proxy, truy vấn công khai có thể trả IP Cloudflare.

CLI trả mã `0` khi chạy xong hoặc người dùng từ chối xác nhận, `1` khi lỗi và `2` khi truyền đối số không hợp lệ.

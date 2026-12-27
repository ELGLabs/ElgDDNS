# ElgDDNS

[English](README.md) · **Tiếng Việt** · [简体中文](README_zh-CN.md) · [繁體中文](README_zh-TW.md) · [日本語](README_ja.md) · [한국어](README_ko.md) · [Bahasa Indonesia](README_id.md)

[Español](README_es.md) · [Português (Brasil)](README_pt-BR.md) · [Français](README_fr.md) · [Deutsch](README_de.md) · [Italiano](README_it.md) · [Türkçe](README_tr.md) · [Русский](README_ru.md) · [Українська](README_uk.md)

**Giữ tên miền Cloudflare trỏ đúng IP khi nhà mạng đổi địa chỉ.** ElgDDNS là ứng dụng DNS động (DDNS) gọn nhẹ, viết bằng Rust. Bạn có thể chạy trên máy tính trong mạng nhà, NAS hoặc router. Lần đầu bạn nhập tên miền và API token. Khi bật cập nhật nền, bạn có thể đóng terminal. ElgDDNS mặc định kiểm tra IP mỗi phút và chỉ gửi thay đổi DNS khi cần.

[Tải bản phát hành](https://github.com/ELGLabs/ElgDDNS/releases) · [Chọn bản dynamic, static hoặc Lite](docs/platforms.md#tải-bản-phát-hành)

```sh
./elgddns       # Thiết lập hoặc đồng bộ qua dòng lệnh
./elgddns tui   # Mở bảng điều khiển Ratatui
```

![Màn hình nhập hostname của ElgDDNS trên terminal 112×32 với đường nối chuyển động giữa hai logo](docs/tui.gif)

## Cài từ mã nguồn

Cần Rust ổn định và trình biên dịch C. Dự án đã được thử với Rust 1.95 trên Linux. Trên Debian hoặc Ubuntu dùng `build-essential`, `pkg-config` và `cmake`. Với bản dùng libcurl hệ thống, cài thêm `libcurl4-openssl-dev` và `ca-certificates`. Trên macOS cần Xcode Command Line Tools.

Chạy các lệnh sau từ thư mục gốc của dự án. Nếu muốn bật lịch, hãy chuyển tệp thực thi đến vị trí cố định trước lần chạy đầu tiên.

```sh
cargo build --release --locked
cd target/release
./elgddns tui
```

Trên Windows, sau khi biên dịch, chạy `.\target\release\elgddns.exe tui` từ thư mục gốc của dự án. Bản chỉ có CLI vẫn hỗ trợ chạy nền. Để biên dịch bản này, dùng `cargo build --locked --release --no-default-features`.

[Hướng dẫn cho OpenWrt, Docker và danh sách nền tảng](docs/platforms.md)

## Kết nối Cloudflare

1. Chọn một tên riêng cho DDNS, ví dụ `home.example.com`. Zone chứa tên này phải hoạt động trên Cloudflare. Nếu dùng tên miền có dấu, nhập dạng Punycode.
2. Trong [Cloudflare API Tokens](https://dash.cloudflare.com/profile/api-tokens), tạo một token cho thiết bị. Cấp **Zone Read** và **DNS Write** (hoặc **DNS Edit** trên một số giao diện). Chỉ cấp quyền trên những zone chứa tên cần cập nhật. Không dùng Global API Key.
3. Chạy một trong hai lệnh trên. Nhập một tên hoặc nhiều tên cách nhau bằng dấu phẩy, ví dụ `example.com, home.example.com, nas.example.net`. Dán token vào ô ẩn. ElgDDNS tự tìm Zone ID và Record ID cho từng tên.
4. Đọc địa chỉ và những thay đổi sắp áp dụng. Chỉ chọn `Y` khi đúng máy, đúng tên và đúng loại bản ghi. Nếu không có kho khóa hệ thống, tạo mật khẩu riêng dài ít nhất 12 ký tự để mã hóa token.
5. Để đồng bộ khi đóng terminal, chọn `Y` tại **Enable background updates?**. Nhấn `Enter` để dùng 1 phút hoặc nhập số phút từ **1 đến 1440**, ví dụ `7` hay `90`. Chờ thông báo **You can close the terminal** rồi thoát.

**Tối đa 16 tên miền và tên miền phụ** dùng chung IP công cộng của máy và một lịch nền. Mỗi tên có thể có một bản ghi A và một AAAA. Xem trước từng tên. Ứng dụng chỉ ghi DNS sau lần xác nhận cuối. Nếu dùng nhiều token, hãy thêm riêng từng nhóm.

Trong TUI, nhấn `E` ở màn hình tổng quan để mở **Settings → Hostnames & tokens**. Trong CLI, dùng menu sau khi đồng bộ. Chọn `A` để thêm, `E` để sửa tên hoặc token, `R` để ngừng quản lý một tên trên máy. Bản ghi trên Cloudflare vẫn được giữ nguyên. Ở ô token, nhấn `Enter` để dùng lại token của tên đang hiển thị.

**Đang dùng `v0.0.1`?** Trước khi thêm tên thứ hai, cập nhật tệp thực thi mà lịch nền gọi và khởi động lại tiến trình hoặc dịch vụ cũ nếu có. Bản mới mở được kho một tên hiện tại. Bản cũ không đọc được kho nhiều tên.

## Đổi lịch hoặc dừng chạy nền

Mở `./elgddns tui`, nhấn `S` (Settings) → `Enter` (Timer) rồi chọn `Y`. Nhập chu kỳ mới hoặc nhập `0` và xác nhận để dừng. Nhấn `Enter` để giữ số phút đang hiển thị. Trong CLI, chọn `T` sau khi đồng bộ. Chọn `N` để giữ nguyên hiện trạng. Khi gọi từ script không tương tác, CLI mặc định chỉ đồng bộ một lần.

**Đóng terminal khác với đăng xuất hoặc khởi động lại.** Dòng `Timer` cho biết chế độ đang dùng. Lịch theo tài khoản có thể cần đăng nhập lại. Nếu dòng này hiện `Background / … min`, hãy bật lại sau khi khởi động máy. Với máy chủ cần chạy liên tục, xem [cách chạy từ lúc khởi động](docs/services.md). Xem thêm [trạng thái và giới hạn từng hệ điều hành](docs/operations.md#lịch-cập-nhật).

## Dùng chuột và bàn phím trong TUI

Nhấn `S` để mở **Settings**. Dùng `↑` / `↓` hoặc `Tab` để chọn, rồi nhấn `Enter` để mở hoặc bật tắt một mục. Bạn cũng có thể bấm trực tiếp vào dòng đó. Nhấn `Esc` để quay lại. Tùy chỉnh hiển thị và chuột chỉ áp dụng trong phiên này. Ở màn hình tổng quan, **Q Close UI** chỉ đóng giao diện và giữ nguyên lịch đã bật.

**Bấm nút để thao tác.** TUI nhận chuột ngay khi mở nếu terminal hỗ trợ. Kéo chuột qua nút sẽ hủy cú bấm. Để sao chép, nhấn `F2`, bôi đen như bình thường rồi nhấn `F2` lần nữa để trả chuột cho TUI. Một số terminal vẫn cho phép giữ `Shift` để chọn văn bản.

| Phím | Chức năng |
| --- | --- |
| `F2` | Chuyển giữa thao tác bằng chuột và chọn văn bản |
| `F3` | Tạm dừng hoặc bật lại chuyển động |
| `F4` | Đổi giữa pixel mịn và ô màu ASCII khi font hiển thị sai |
| `↑` / `↓` hoặc con lăn | Cuộn khi nội dung dài hơn khung |
| `U` | Kiểm tra ngay tất cả các tên, kể cả khi IP đã có trong cache |
| `E` | Mở danh sách tên miền và tên miền phụ |
| `←` / `→` | Chuyển tên đang xem ở màn hình tổng quan |
| `S` | Mở `Settings` để chỉnh lịch, hostname, token, hiển thị và chuột |
| `T` | Bật, đổi chu kỳ hoặc dừng đồng bộ nền |
| `F` | Chuyển giữa màu và đơn sắc ở màn hình tổng quan |
| `Q` / `Esc` | Thoát bảng điều khiển hoặc hủy thao tác hiện tại |

**Kích thước.** Trên terminal màu hỗ trợ UTF-8, cửa sổ 80×24 hiển thị hai logo và tên in đậm. Cửa sổ rộng từ 92 cột và đủ cao sẽ hiện chữ ElgDDNS lớn. Khi thiếu chỗ, giao diện thu gọn thành một dòng tên để ưu tiên biểu mẫu. Kích thước tối thiểu là 40×14. Nếu chưa hiện đủ các thay đổi DNS, hãy phóng to cửa sổ để xác nhận.

**Màu và chuyển động.** TUI chọn chế độ hiển thị theo khả năng màu, loại terminal và thiết lập UTF-8. Ứng dụng không thể kiểm tra trực tiếp từng ký tự trong font. Dùng `F4` khi thấy ô vuông hoặc nét đứt. Đặt `NO_MOTION=1` để tắt hiệu ứng khi mở ứng dụng hoặc `NO_COLOR=1` để dùng đơn sắc. Với `TERM=dumb`, ứng dụng chuyển sang nhập liệu văn bản.

Hiệu ứng chạy tối đa 8 khung hình/giây, giảm còn 4 qua SSH và 2,5 trên MIPS. Chuyển động dừng khi chọn văn bản hoặc khi terminal báo mất tiêu điểm. CLI và các lượt chạy theo lịch không vẽ giao diện.

## DNS thay đổi thế nào?

- Với bản ghi hiện có, chỉ cập nhật IP bằng [PATCH](https://developers.cloudflare.com/api/dns/records/methods/edit/). TTL và Proxy được giữ nguyên. Lần đầu chỉ nhận quản lý những loại địa chỉ hiện có và phát hiện được trên máy.
- Với hostname mới, ứng dụng đề xuất tạo A, AAAA hoặc cả hai theo kết nối khả dụng. **Bản ghi mới dùng DNS only và công khai IP**. TTL ở chế độ Auto.
- Khi gặp CNAME, bản ghi cùng loại bị trùng hoặc ID đã thay đổi, ứng dụng dừng thay vì đoán. Nếu một loại IP mất kết nối, loại còn lại vẫn có thể đồng bộ. Không xóa bản ghi.
- **Khi IP không đổi**, mỗi lượt đến hạn vẫn đọc DNS từ Cloudflare. Với mỗi tên, A và AAAA dùng chung một lần đọc. Khi một tên gặp lỗi, các tên khác vẫn được đồng bộ. Ứng dụng chỉ ghi khi bản ghi bị lệch. **Last auto sync** là lần đồng bộ nền gần nhất thành công. **DNS verified** là lần xác minh thành công gần nhất của từng bản ghi.
- IPv4 trên OpenWrt ưu tiên địa chỉ WAN công khai duy nhất. Các trường hợp còn lại dùng HTTPS tới [Cloudflare Trace](https://developers.cloudflare.com/fundamentals/reference/cdn-cgi-endpoint/). Đây là endpoint chẩn đoán. Nếu không đọc được IP hợp lệ, ứng dụng giữ nguyên DNS của loại IP đó.

DDNS không mở cổng trên router hoặc vượt qua CGNAT. Khi dùng VPN hay nhiều đường mạng, hãy kiểm tra IP phát hiện được trước khi xác nhận.

## Dữ liệu và bảo mật

Thư mục `~/.elglabs/elgddns/` chứa `vault.bin` cho các token và cấu hình đã mã hóa, `state.json` cho IP, mã băm định danh bản ghi, trạng thái lỗi và mốc xác minh, `schedule.json` cho lịch và các file khóa để tránh chạy trùng. Token chỉ gửi tới `api.cloudflare.com` qua HTTPS. ELGLabs không vận hành máy chủ trung gian cho ứng dụng này.

Xem [cách bảo vệ kho khóa, thay token và gỡ lịch](docs/operations.md). Nếu nghi ngờ token bị lộ, [đổi token trên Cloudflare](https://developers.cloudflare.com/fundamentals/api/how-to/roll-token/) ngay.

## Giấy phép

Dự án dùng [GNU GPL phiên bản 3](LICENSE), mã SPDX `GPL-3.0-only`. Khi phân phối bản sửa đổi thuộc phạm vi GPL, hãy giữ giấy phép và cung cấp mã nguồn tương ứng theo các điều khoản của GPL. [FAQ của GNU](https://www.gnu.org/licenses/gpl-faq.html#GPLRequireSourcePostedPublic) giải thích việc sử dụng riêng và phân phối lại.

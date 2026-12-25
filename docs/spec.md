# lich — Đặc tả v1

Âm dương lịch Việt Nam trên terminal cho macOS, Linux và Windows. Ý tưởng lấy từ [lich.day](https://lich.day/). Thuật ngữ: xem [GLOSSARY.md](../GLOSSARY.md). Quyết định kiến trúc: xem [docs/adr/](adr/).

## Tham khảo: lich.day

- Trang web âm dương lịch. Lệnh `curl lich.day` in tháng hiện tại. `curl lich.day/YYYYMM` in một tháng, và `curl lich.day/YYYYMMDD` in một ngày.
- Trang dùng thuật toán thiên văn của Hồ Ngọc Đức, dựa trên Jean Meeus, *Astronomical Algorithms*. Mô tả cách tính: <https://lich.day/gioi-thieu#cach-tinh>.
- Thông tin chi tiết của một ngày: Can Chi của ngày, tháng và năm, ngày hoàng/hắc đạo, Trực, tuổi xung, giờ hoàng đạo, việc nên làm.
- App `lich` lấy các chức năng này và thêm điều hướng bằng phím và chuột, theme và lịch ICS.

## Nền tảng

- Rust, ratatui và crossterm. App không dùng `libc`, để app build được trên Windows.
- Tên binary: `lich`.
- Release dùng cargo-dist với các target sau:
  - `aarch64-apple-darwin`, `x86_64-apple-darwin`
  - `aarch64-unknown-linux-musl`, `x86_64-unknown-linux-musl`
  - `x86_64-pc-windows-msvc`
- Kênh xuất bản: GitHub Releases, Homebrew tap `voquanghoa/homebrew-tap`, file cài `.sh` cho macOS và Linux, và file cài `.ps1` cho Windows. Chưa có crates.io: tên `lich` đã có người dùng ở đó (xem [releasing.md](releasing.md)).
- File config `config.toml` ở các đường dẫn sau:
  - Linux và macOS: `$XDG_CONFIG_HOME/lich/`, rồi `~/.config/lich/`.
  - Windows: `%APPDATA%\lich\`.
- App sửa `config.toml` bằng `toml_edit`. Như vậy, app giữ comment và thứ tự khi người dùng sửa file bằng tay.
- App đọc lại `config.toml` ngay trước mỗi lần đổi một giá trị, rồi mới ghi file. Như vậy, app giữ những gì người dùng sửa bằng tay trong lúc app đang mở.
  - Nếu file không đọc được (ví dụ TOML sai), app không ghi đè file. Khi file đọc được lại, app ghi được tiếp.
  - Nếu file đã bị xóa, app tạo lại file từ nội dung đang có.
  - App chỉ áp dụng các thay đổi bằng tay (theme, tùy chọn, lịch) khi khởi động.
- Thư mục cache của hệ điều hành:
  - Linux: `~/.cache/lich/`
  - macOS: `~/Library/Caches/lich/`
  - Windows: `%LOCALAPPDATA%\lich\`
- Giao diện chỉ dùng tiếng Việt. Can Chi, tiết khí và Trực hiện thêm chữ Hán.

## Âm lịch

- Thuật toán: Hồ Ngọc Đức.
- Phạm vi: năm 1900–2100.
- Múi giờ:
  - UTC+7 từ 08/08/1967.
  - UTC+8 trước ngày đó.
- Quy tắc tính:
  - Mùng 1 là ngày chứa điểm sóc.
  - Tháng 11 âm lịch luôn chứa Đông chí.
  - Tháng nhuận là tháng đầu tiên không chứa trung khí.
- Unit test so sánh kết quả với bảng của Hồ Ngọc Đức.
- Thuật toán tính các mục sau:
  - Ngày âm, mùng 1, rằm, tháng nhuận.
  - Can Chi của năm, tháng, ngày và giờ, bằng tiếng Việt và chữ Hán. Ví dụ: Kỷ Tỵ 己巳.
  - Xem ngày, với nhãn "chỉ để tham khảo":
    - Ngày hoàng/hắc đạo theo 12 thần.
    - Giờ hoàng đạo.
    - 12 Trực.
    - Tuổi xung.
    - Ngày Tam nương và Nguyệt kỵ.
    - Việc nên làm và việc kiêng, từ Trực và Nhị thập bát tú.
  - Mặt trăng (`src/moon.rs`):
    - Tuổi trăng: thời gian từ điểm sóc gần nhất (công thức sóc của Hồ Ngọc Đức), lúc 12 giờ trưa.
    - Pha trăng, từ góc giữa Mặt Trăng và Mặt Trời trên hoàng đạo. Hoàng kinh Mặt Trăng dùng các số hạng chính của Meeus, chương 47.
    - Chỉ ngày chứa thời điểm của một pha chính (Trăng mới, Thượng huyền, Trăng tròn, Hạ huyền), theo giờ Việt Nam, có tên pha chính. Các ngày khác có tên pha trung gian, theo góc lúc 12 giờ trưa.
    - Phần trăm được chiếu sáng: (1 − cos góc) / 2.
    - Pha chính tiếp theo: từ Trăng mới đến trước Trăng tròn, app đếm số ngày đến Trăng tròn. Từ Trăng tròn đến trước Trăng mới, app đếm số ngày đến Trăng mới.
- Thuật toán **không** tính ngày lễ (ADR 0001).

## Lịch và sự kiện

- Mọi ngày lễ và sự kiện chỉ đến từ lịch ICS. App chỉ đọc lịch.
- App hỗ trợ các mục ICS sau:
  - `VEVENT`
  - Sự kiện cả ngày (`VALUE=DATE`) và sự kiện có giờ
  - `RRULE`, `EXDATE`, `RECURRENCE-ID`
  - `TZID`/`VTIMEZONE`. App đổi giờ sự kiện sang múi giờ của máy.
- App không hỗ trợ `RSCALE` trong v1.

### Lịch có sẵn

- Một danh sách JSON nhúng trong app khai báo các lịch có sẵn. Danh sách chỉ thay đổi khi app có phiên bản mới.
- Mỗi lịch có các trường sau: `id` (cố định), `name`, `description`, `url`, `enabled_by_default`, `color`, `day_off`.
- Người dùng chỉ bật hoặc tắt được lịch có sẵn.
- Binary có một bản nhúng của file ICS cho mỗi lịch có sẵn. App dùng bản này khi chưa có cache.
- Một công việc riêng, ngoài app, tạo các file ICS này. File liệt kê ngày dương cụ thể của sự kiện âm lịch cho từng năm.

### Lịch người dùng

- Nguồn: một URL hoặc một đường dẫn file `.ics`.
- Người dùng thêm, xóa, bật và tắt được lịch người dùng.
- Màu: người dùng tự chọn một màu, hoặc app chọn ngẫu nhiên.
  - App chọn ngẫu nhiên từ một bảng có hơn 12 màu, ví dụ khoảng 20 màu.
  - App không chọn màu mà một lịch khác đã dùng.
- Khi người dùng lưu lịch mới, app tải và parse lịch ngay:
  - Khi có lỗi, form hiện lỗi đó và app không lưu lịch. Ví dụ: "Không tải được (HTTP 404)" hoặc "Không phải file ICS".
  - Khi parse thành công, form hiện "Đã đọc N sự kiện".
- Khi người dùng xóa lịch, app xóa cache của lịch đó.
- Các URL bí mật, ví dụ URL ICS bí mật của Google Calendar, được lưu trong `config.toml`.
  - App không in URL đầy đủ. App chỉ hiện tên lịch và tên host.
  - Tài liệu cảnh báo người dùng không commit hoặc chia sẻ `config.toml`.

```toml
disabled_builtin = ["ngay-ky-niem"]

[[calendars]]
name = "Gia đình"
source = "https://…/basic.ics"
color = "#e5c07b"
enabled = true
```

### Cập nhật

- App chỉ cập nhật lịch trong chế độ tương tác.
- App cập nhật trong nền, nhiều nhất một lần mỗi ngày, cho mỗi lịch đang bật có URL.
- App đọc lại file cục bộ mỗi khi khởi động.
- Khi không có mạng, app bỏ qua lỗi và không báo lỗi.
- Thứ tự đọc của app:
  1. Bản cache.
  2. Bản nhúng, nếu không có cache.
- Khi người dùng cài app mới, app xóa cache. Như vậy, bản cache không bao giờ cũ hơn bản nhúng.
- Khi người dùng tắt một lịch, app giữ cache của lịch đó, nhưng không tải và không parse lịch đó.
- App không hiện thông báo cập nhật. Tab Lịch của màn hình Cài đặt hiện thời điểm cập nhật cuối của mỗi lịch.
- Tùy chọn "Tự cập nhật lịch" tắt mọi cập nhật trong nền.
- Tài liệu ghi rõ mọi URL mà app truy cập.

### Năm không có dữ liệu

Nếu lịch không có sự kiện nào trong một năm, năm đó không có sự kiện. App không hiện thông báo về điều này.

## Chế độ tương tác

`lich` không có tham số mở chế độ tương tác. Các option như `--theme <name>` và `--no-cjk` vẫn mở chế độ tương tác.

### Bố cục

- Khi terminal rộng ít nhất 100 cột, khung lịch tháng và khung "Chi tiết ngày" ở bên trái, khung "Sự kiện" ở bên phải. Khung Chi tiết ngày nằm dưới lưới và cuộn được. Khi terminal thấp quá, app bỏ khung này, và lưới kéo dài tới đáy.
- Khi terminal hẹp hơn: lưới, rồi khung Sự kiện, rồi khung Chi tiết ngày. Khung Sự kiện cao vừa đủ cho các sự kiện, nhưng không quá 1/3 phần dưới lưới. Khung Chi tiết ngày cuộn được.
- Khi terminal nhỏ hơn 50×21, app chỉ hiện "Cửa sổ quá nhỏ (cần ≥ 50×21)". App vẽ lại khi người dùng thay đổi kích thước cửa sổ.
- Tiêu đề "Lịch âm dương" nằm ở bên trái viền trên của khung lịch tháng, như tiêu đề của các khung khác. Ngày âm và Can Chi chỉ hiện trong khung "Chi tiết ngày".
- Hàng đầu của khung lịch tháng là hàng điều hướng: `«` (năm trước), `‹` (tháng trước), tên tháng, `›`, `»`, `Hôm nay` và `Đi đến`. Khi cửa sổ hẹp, app bỏ bớt khoảng trống giữa các mục.
- Hàng cuối màn hình là footer:
  - Bên trái là các phím của khung active: lưới `←↑↓→ Ngày   Tab Khung`; Sự kiện `↑↓ Chọn   Enter Mở   Tab Khung`; Chi tiết ngày `↑↓ Cuộn   Tab Khung`. Click vào `Tab Khung` chuyển khung active.
  - Bên phải là các nút phím chung: `. Hôm nay`, `o Tùy chọn`, `c Lịch`, `t Theme` và `q Thoát`. `o` `c` `t` mở màn hình Cài đặt ở tab tương ứng.
  - Khi thiếu chỗ, app bỏ các phím của khung và đặt các nút ở giữa. Khi vẫn thiếu chỗ, app bỏ khoảng trống hai bên nhãn của nút.

### Khung active

- Màn hình chính có 3 khung: lưới tháng, Sự kiện và Chi tiết ngày. Mỗi lần chỉ một khung active. Khung active nhận các phím riêng của khung.
- Lưới là khung active khi app mở.
- Khung active có viền đôi (`╔═╗║`) màu nổi bật và tiêu đề in đậm. Các khung khác có viền đậm (`┏━┓┃`) màu nhạt. Hai đầu của đường kẻ bên trong lưới theo viền của lưới (`╟` `╢` hoặc `┠` `┨`), nên chỗ nối liền nét với viền.
- `Tab` chuyển khung active theo thứ tự lưới → Sự kiện → Chi tiết ngày → lưới. `Shift+Tab` đi ngược lại. Thứ tự này giống nhau ở mọi bố cục. Mũi tên không chuyển khung.
- `Tab` bỏ qua khung Sự kiện khi ngày được chọn không có sự kiện nào, và bỏ qua khung không có trên màn hình. Khi cửa sổ đổi cỡ và khung active không còn trên màn hình, lưới thành khung active.
- Click vào bất kỳ chỗ nào của một khung (viền, chỗ trống, nút hoặc ô bên trong nó) làm khung đó active, kể cả khung Sự kiện khi nó trống. Con lăn cuộn khung dưới con trỏ và không đổi khung active.
- `Esc` ở khung Sự kiện hoặc Chi tiết ngày đưa khung active về lưới. `Esc` ở lưới thoát app.
- Khung Sự kiện và khung Chi tiết ngày có thanh cuộn trên viền phải khi nội dung dài hơn khung: `▲` ở trên, `▼` ở dưới, và con chạy `█` trên rãnh. Thanh cuộn có màu của viền. Ở khung Sự kiện, thanh cuộn tính theo dòng.

### Lưới tháng

- Tuần bắt đầu từ Thứ Hai (mặc định) hoặc Chủ nhật, theo tùy chọn.
- Ngày ngoài tháng (tùy chọn, mặc định tắt):
  - App chỉ điền các ô trống trong những tuần đang có. Ô nằm ngoài phạm vi 1900–2100 vẫn trống.
  - Ô hiện đủ các mục như ô thường. Cả ô dùng màu chữ phụ (`hint`) của theme. Hôm nay vẫn giữ màu hôm nay.
  - Rê chuột chỉ đảo màu ô. Click chọn ngày đó, và lưới chuyển sang tháng của ngày đó.
- Mỗi ô ngày hiện các mục sau:
  - Ngày dương.
  - Ngày âm.
  - ★ cho mùng 1 và ✦ cho rằm.
  - Nhiều nhất 3 chấm `•`.
- Mỗi chấm có màu của một lịch:
  - Mỗi lịch có nhiều nhất một chấm trong một ô.
  - App chọn 3 lịch đầu tiên có sự kiện trong ngày đó, theo thứ tự trong tab Lịch: lịch có sẵn trước, rồi lịch người dùng theo thứ tự thêm vào.
- Màu của ô:
  - Thứ Bảy và Chủ nhật có màu riêng. Màu Chủ nhật sáng hơn.
  - Một sự kiện cả ngày của lịch có `day_off: true` làm ô dùng màu Chủ nhật.
  - Hôm nay và ngày được chọn có màu riêng.

### Khung Chi tiết ngày (cho ngày được chọn)

- Thứ, ngày dương, ngày âm, và tháng nhuận nếu có.
- Can Chi của ngày, tháng và năm, bằng tiếng Việt và chữ Hán.
- Ngày hoàng/hắc đạo, Trực, tuổi xung, và ngày Tam nương hoặc Nguyệt kỵ nếu có.
- Tiết khí.
- Mặt trăng, 2 dòng ngay sau tiết khí:
  - `Mặt trăng  🌔 Trăng khuyết đầu tháng · sáng 78%`
  - `Tuổi trăng 10,3 ngày · trăng tròn sau 4 ngày`
- Giờ tốt (giờ hoàng đạo), kèm chữ Hán theo tùy chọn "Hiện chữ Hán" và khung giờ, ví dụ `Tý 子 23–01`. Một giờ không bị ngắt dòng.
- Việc nên làm và việc kiêng.
- Nếu ngày được chọn khác hôm nay, khung hiện số ngày từ hôm nay đến ngày được chọn.
- Khi khung active: `↑` `↓` (hoặc `k` `j`) cuộn 1 dòng, `PgUp` `PgDn` cuộn 1 trang.

### Khung Sự kiện

- Mọi sự kiện của ngày được chọn, kèm giờ và tên lịch.
- Sự kiện sắp tới:
  - Sự kiện của mọi lịch đang bật sau ngày được chọn.
  - Nhiều nhất 5 sự kiện, trong vòng 3 tháng.
  - Mỗi sự kiện hiện số ngày còn lại.
- Danh sách chọn được. Mọi sự kiện (trong ngày và sắp tới) đều chọn được.
- Khi khung Sự kiện active:
  - Sự kiện đang chọn có màu nền.
  - `↑` `↓` (hoặc `k` `j`) chọn sự kiện. `PgUp` `PgDn` nhảy một trang (số sự kiện hiện trọn trong khung).
  - `Enter` mở Chi tiết sự kiện.
- Khi ngày được chọn đổi, app chọn sự kiện đầu tiên. Nếu ngày mới không có sự kiện nào và khung Sự kiện đang active, lưới thành khung active.
- Chuột: click vào một sự kiện thì mở Chi tiết sự kiện ngay. Con lăn trên khung Sự kiện chọn sự kiện trước hoặc sau.

### Hộp Chi tiết sự kiện

- Nội dung, mỗi trường có nhãn:
  - Tên sự kiện, với chấm màu của lịch.
  - Lịch.
  - Thời gian: "Thứ Hai, 21/12/2026 · 09:00–10:30", "… · cả ngày", hoặc khoảng ngày giờ cho sự kiện nhiều ngày. Sau đó là khoảng cách từ hôm nay: "còn N ngày", "hôm nay", "đang diễn ra" hoặc "N ngày trước".
  - Âm lịch của ngày bắt đầu.
  - Địa điểm, Link (trường `URL` của ICS) và Mô tả, nếu có.
- Mô tả có HTML: app bỏ tag, đổi `<br>`, `<p>` và `<li>` thành xuống dòng, giải mã `&amp;` và các ký tự khác. Với `<a href>`, app giữ chữ của link và thêm link trong ngoặc, khi chữ khác link.
- Địa điểm hiện như chữ thường, có số `[n]` màu nhạt ở sau. Click vào chữ địa điểm hoặc bấm `n` thì mở `https://www.google.com/maps/search/<từ khoá>`, với từ khóa được mã hóa cho URL. Nếu địa điểm đã chứa link, app không thêm link bản đồ.
- Link `http://` và `https://` trong địa điểm, trường Link và mô tả được tô màu và gạch chân, và có số `[n]`. Click vào link hoặc bấm `1`–`9` thì mở link bằng trình duyệt mặc định (`open`, `xdg-open`, `rundll32`). App không mở link có scheme khác, ví dụ `file://`.
- `y` hoặc mục "y Copy" của footer copy mọi trường, mỗi trường một dòng "Nhãn: nội dung". Không có nút copy cho từng trường. App copy bằng OSC 52, rồi gọi thêm `pbcopy`, `clip`, `wl-copy`, `xclip` hoặc `xsel`. Sau đó app hiện "Đã copy" trong 2 giây.
- Footer: `↑↓ Cuộn   1-n Mở link   y Copy   Esc Đóng`, với `n` là số link (nhiều nhất 9). Với một link, mục này là `1 Mở link`. Mục này chỉ hiện khi sự kiện có link.
- Kích thước: rộng khoảng 80% terminal, không quá 80 cột. Chiều cao bằng khoảng 130% chiều cao của nội dung, không quá 90% terminal. Nội dung dài hơn thì cuộn.
- `Esc`, `q`, nút `[x]` hoặc click bên ngoài đóng hộp. Khung Sự kiện vẫn active.

### Phím

Phím chung, có tác dụng ở mọi khung active:

| Phím | Hành động |
|---|---|
| `Tab`, `Shift+Tab` | Chuyển khung active (khung sau / khung trước) |
| `Home`, `.` | Về hôm nay |
| `g` | Mở hộp Đi đến |
| `o` | Cài đặt, tab Tùy chọn |
| `c` | Cài đặt, tab Lịch |
| `t`, `T` | Cài đặt, tab Theme |
| `i` | Cài đặt, tab Giới thiệu |
| `q`, `Ctrl+C` | Thoát |

Phím riêng của khung, chỉ có tác dụng khi khung đó active:

| Khung | Phím | Hành động |
|---|---|---|
| Lưới | `←` `→` | ±1 ngày |
| Lưới | `↑` `↓` | ±7 ngày |
| Lưới | `Shift+↑` `Shift+↓` | Tháng trước / tháng sau |
| Lưới | `Shift+←` `Shift+→` | Năm trước / năm sau |
| Lưới | `Esc` | Thoát |
| Sự kiện | `↑` `↓`, `k` `j` | Chọn sự kiện |
| Sự kiện | `PgUp` `PgDn` | Nhảy một trang |
| Sự kiện | `Enter` | Mở Chi tiết sự kiện |
| Chi tiết ngày | `↑` `↓`, `k` `j` | Cuộn 1 dòng |
| Chi tiết ngày | `PgUp` `PgDn` | Cuộn 1 trang |
| Sự kiện, Chi tiết ngày | `Esc` | Lưới thành khung active |

Khi màn hình Cài đặt hoặc hộp Chi tiết sự kiện mở, nó nhận mọi phím. `Esc` và `q` đóng nó.

- `←` `→` `↑` `↓` đi theo lịch thật. Khi ngày mới ở tháng khác, lưới chuyển sang tháng đó.
- `Shift+mũi tên` giữ ngày trong tháng. Nếu ngày đó không có trong tháng mới, app chọn ngày cuối tháng. Ví dụ: 31/01 → 28 hoặc 29/02, và 29/02/2024 → 28/02/2025.
- Phím thay thế cho Shift+mũi tên trên Mac: để lại sau (Q8).

### Hộp Đi đến

- Mở bằng phím `g` hoặc nút `Đi đến`.
- Ba chế độ: `Dương lịch`, `Âm lịch` và `Số ngày`. Hộp luôn mở ở `Dương lịch`, con trỏ ở ô ngày.
- Hai chế độ đầu có 3 ô ngày, tháng, năm. Chế độ `Số ngày` có 1 ô.
- App điền sẵn ngày được chọn. Ký tự đầu tiên người dùng gõ vào một ô thay cả giá trị cũ.
- Số ngày chênh lệch tính từ ngày được chọn. Số âm là về trước, số dương là về sau.
- Chế độ `Âm lịch` luôn đến tháng thường, không đến tháng nhuận.
- Hộp xem trước ngày đích. Khi ngày không tồn tại hoặc nằm ngoài 1900–2100, hộp hiện lỗi và vẫn mở.
- Khi đổi chế độ, app chuyển ngày đích đang xem trước sang chế độ mới. Nếu ngày đích không hợp lệ, app điền theo ngày được chọn.
- Phím: `Tab`, `Shift+Tab`, `↑`, `↓` chuyển ô; `←` `→` đổi chế độ; `Enter` đi đến ngày; `Esc` đóng hộp.
- Chuột: click chọn chế độ, chọn ô, bấm `OK` hoặc `[x]`. Click bên ngoài đóng hộp.
- Sau khi đi đến ngày, lưới là khung active.

### Chuột

- Click vào nút để điều hướng.
- Click vào ô ngày để chọn ngày đó.
- Cuộn lên hoặc xuống để đổi tháng. Trên khung Chi tiết ngày, con lăn cuộn khung đó. Trên khung Sự kiện, con lăn chọn sự kiện.
- Click vào một sự kiện để mở Chi tiết sự kiện.
- Khi con trỏ chuột nằm trên một sự kiện, các dòng của sự kiện đó hiện đảo màu, như ô ngày dưới con trỏ. Sự kiện đang chọn (khi khung Sự kiện active) giữ màu chọn.
- Click vào một khung làm khung đó active (xem "Khung active").
- Màn hình Cài đặt và hộp Chi tiết sự kiện hỗ trợ chuột.

### Màn hình Cài đặt

- Màn hình có 5 tab: `Tùy chọn · Lịch · Theme · Phím tắt · Giới thiệu`.
- Viền trên có tiêu đề ` Cài đặt ` ở bên trái và nút `[x]` ở bên phải. Hàng đầu bên trong là hàng tab; tab đang hiện có màu nổi bật. Một đường kẻ ngăn hàng tab với nội dung của tab.
- Đáy màn hình có một footer hướng dẫn, ngăn với nội dung bằng một đường kẻ:
  - Footer hiện các phím riêng của tab đang hiện, rồi `Tab Chuyển tab` và `Esc Đóng`. Ví dụ: tab Lịch có `Space Bật/tắt`, `a Thêm`, `d Xóa`, `r Cập nhật` và `R Cập nhật tất cả`; tab Tùy chọn có `Space Đổi`; tab Theme có `↑↓ Thay đổi`.
  - Form thêm lịch có footer riêng: `Enter Lưu`, `Tab Trường sau`, `Esc Đóng form`. Câu hỏi xác nhận xóa có `y Xóa` và `Esc Hủy`.
  - Footer xuống dòng khi thiếu chỗ. Click vào một mục của footer có cùng tác dụng như phím đó.
- Mọi tab dùng cùng một kích thước: khoảng 80% terminal, không lớn hơn 90×30. Nội dung dài hơn khung thì cuộn.
- Phím tắt không phân biệt hoa thường, để Caps Lock không làm mất phím tắt. Ngoại lệ: tab Lịch phân biệt `r` và `R`. Form thêm lịch giữ nguyên chữ người dùng gõ.
- Phím tắt trên màn hình chính: `o` (Tùy chọn), `c` (Lịch), `t` (Theme), `i` (Giới thiệu). Tab Phím tắt không có phím tắt.
- Trong màn hình Cài đặt:
  - `o` `c` `t` `i` nhảy đến tab tương ứng. Phím của tab đang hiện không làm gì.
  - `Tab` / `Shift+Tab` chuyển sang tab sau / tab trước, quay vòng. Click vào tên tab cũng chuyển tab.
  - Khi form thêm lịch hoặc câu hỏi xác nhận xóa đang mở, mọi phím thuộc về form hoặc câu hỏi đó.
- `Esc`, `q` hoặc nút `[x]` đóng màn hình. Khi form thêm lịch đang mở, `Esc` chỉ đóng form. Bấm chuột bên ngoài khung thì đóng hẳn màn hình.

### Tab Theme (`t`)

- Tab có 29 theme của `vtop2`, ở định dạng JSON vtop/blessed. Theme mặc định là `parallax`.
- Theme thêm các trường màu tùy chọn cho lịch:
  - Thứ Bảy, Chủ nhật
  - Hôm nay, ngày được chọn
  - Ngày âm, mùng 1/rằm
  - Giờ hoàng đạo
  - Nút, nút đang hover
- Nếu một trường không có, app suy ra màu từ 10 slot cũ.
- App dùng truecolor khi `COLORTERM` là `truecolor` hoặc `24bit`. Nếu không, app làm tròn màu về 256 màu.
- `↑` `↓`, `j` `k`, cuộn chuột hoặc click chọn theme. App áp dụng và lưu theme ngay. Không có bước xem thử hoặc hủy.
- Thứ tự chọn theme khi khởi động: `--theme`, rồi theme đã lưu, rồi `parallax`.

### Tab Lịch (`c`)

- Tab có hai phần: "Có sẵn" và "Của bạn".
- Mỗi dòng có `[✓]` (lịch đang bật) hoặc `[ ]`, tên lịch, thời điểm cập nhật cuối và tên host.
- `Space` hoặc click bật hoặc tắt lịch.
- `a` thêm một lịch người dùng. Form có các trường tên, URL hoặc đường dẫn file, và màu.
- `d` xóa lịch người dùng sau khi người dùng xác nhận.
- `r` cập nhật lịch đang chọn ngay. `R` cập nhật mọi lịch đang bật.

### Tab Tùy chọn (`o`)

- Ngày đầu tuần: Thứ Hai (mặc định) hoặc Chủ nhật.
- Hiện chữ Hán: bật hoặc tắt. Flag `--no-cjk` vẫn tắt chữ Hán cho một lần chạy.
- Tự cập nhật lịch: bật hoặc tắt.
- Hiện ngày ngoài tháng: bật hoặc tắt (mặc định tắt). `config.toml` lưu là `show_outside_days`.
- `↑` `↓` chọn dòng. `Space`, `Enter` hoặc click đổi giá trị. `←` `→` không làm gì, để mũi tên không đổi giao diện phía dưới.
- App áp dụng thay đổi ngay và lưu vào `config.toml`.

### Tab Phím tắt

- Danh sách các phím của màn hình chính và của màn hình Cài đặt.

### Tab Giới thiệu (`i`)

- Tên app, phiên bản, mô tả, tác giả, giấy phép MIT và link repo.
- Đường dẫn của `config.toml` và thư mục cache.
- Dòng cuối là một lưu ý, màu nhạt: sau khi sửa file cấu hình bằng tay, người dùng mở lại app để áp dụng thay đổi.
- Ghi công: thuật toán âm lịch của Hồ Ngọc Đức và ý tưởng từ lich.day.
- Một dòng ghi rằng file `THIRD-PARTY-LICENSES` đi kèm bản phát hành.
- Tab không truy cập mạng: nó không kiểm tra phiên bản mới.

## Chế độ in

- Các lệnh sau bật chế độ in. App in kết quả rồi thoát.
  - `lich 202612`: in lưới tháng 12/2026.
  - `lich 20261221`: in lưới tháng và đánh dấu ngày đó. App in Chi tiết ngày của ngày đó dưới lưới, có cả mặt trăng và giờ hoàng đạo có chữ Hán.
  - `lich -p` hoặc `lich --print`: in tháng hiện tại.
- Chế độ in cũng theo tùy chọn "Hiện ngày ngoài tháng". Khi không dùng mã ANSI, các ô ngoài tháng vẫn trống.
- Chế độ in dùng các lịch đang bật và chỉ đọc từ cache hoặc bản nhúng. Nó không truy cập mạng.
- Màu:
  - App dùng màu của theme đã lưu khi stdout là terminal.
  - App không dùng mã ANSI khi stdout là pipe hoặc khi `NO_COLOR` có giá trị.

## Để lại sau v1

- Q8: phím thay thế cho Shift+mũi tên trên Mac. Terminal.app mặc định không gửi Shift+↑/↓, và máy Mac không có phím PgUp/PgDn.
- Việc tạo file ICS cho các lịch có sẵn. Đây là một công việc riêng.
- Ngày riêng theo âm lịch (`RSCALE`).
- Sắp xếp lại thứ tự lịch.
- Scoop và winget.

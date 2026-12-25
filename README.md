# lich

Âm dương lịch Việt Nam trên terminal, cho macOS, Linux và Windows. Ý tưởng lấy từ [lich.day](https://lich.day/).

- Lịch tháng với ngày âm, ngày lễ và sự kiện từ lịch ICS.
- Chi tiết ngày: Can Chi (chữ Việt và chữ Hán), hoàng đạo/hắc đạo, Trực, Nhị thập bát tú, tiết khí, mặt trăng (pha trăng, tuổi trăng), giờ hoàng đạo, việc nên làm và việc kiêng.
- Điều hướng bằng phím và chuột, 29 theme.
- Ngày âm tính theo thuật toán của Hồ Ngọc Đức, cho các năm 1900–2100.

![Demo lich: di chuyển ngày, đi đến một ngày âm, xem sự kiện, đổi theme, thêm một lịch ICS](docs/images/demo.gif)

## Yêu cầu terminal

- Kích thước tối thiểu 50×21. Khi cửa sổ rộng từ 102 cột, khung Sự kiện nằm bên phải lịch tháng.
- Font có chữ Việt. Chữ Hán cần font có chữ Hán; nếu không có, chạy `lich --no-cjk` hoặc tắt trong tab Tùy chọn.
- Màu 24 bit khi `COLORTERM` là `truecolor` hoặc `24bit`; nếu không, app dùng 256 màu.

## Cài đặt

> Ba cách cài đầu tiên chạy được từ bản release đầu tiên. Hiện tại, hãy cài từ mã nguồn.

macOS và Linux, với Homebrew:

```sh
brew install voquanghoa/tap/lich
```

macOS và Linux, không có Homebrew:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/voquanghoa/lich/releases/latest/download/lich-installer.sh | sh
```

Windows (PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/voquanghoa/lich/releases/latest/download/lich-installer.ps1 | iex"
```

Với Rust, từ mã nguồn:

```sh
cargo install --git https://github.com/voquanghoa/lich
```

Cách này cần Rust 1.88 trở lên. `lich` không phát hành trên crates.io: đừng chạy `cargo install lich`, vì tên đó là của một package khác.

## Cách dùng

| Lệnh | Kết quả |
| ---- | ------- |
| `lich` | Mở lịch tương tác |
| `lich 202612` | In tháng 12/2026 rồi thoát |
| `lich 20261222` | In tháng và chi tiết ngày 22/12/2026 rồi thoát |
| `lich -p` | In tháng hiện tại rồi thoát |
| `lich --theme nord` | Dùng theme `nord` |
| `lich --no-cjk` | Không hiện chữ Hán |

Chế độ in dùng được trong script. Khi output đi vào pipe, hoặc khi `NO_COLOR` có giá trị, app không dùng mã màu. Ví dụ `lich 202702`:

```text
              LỊCH ÂM DƯƠNG - THÁNG 2/2027
            Tháng 12–1 Âm lịch - Năm Đinh Mùi
┌───────┬───────┬───────┬───────┬───────┬───────┬───────┐
│  T2   │  T3   │  T4   │  T5   │  T6   │  T7   │  CN   │
├───────┼───────┼───────┼───────┼───────┼───────┼───────┤
│  01   │  02   │  03   │ 04 •  │ 05 •  │ 06 •  │ 07 •  │
│ 25/12 │ 26/12 │ 27/12 │ 28/12 │ 29/12 │ 1/1★  │  2/1  │
├───────┼───────┼───────┼───────┼───────┼───────┼───────┤
│ 08 •  │  09   │  10   │  11   │  12   │  13   │  14   │
│  3/1  │  4/1  │  5/1  │  6/1  │  7/1  │  8/1  │  9/1  │
├───────┼───────┼───────┼───────┼───────┼───────┼───────┤
│  15   │  16   │  17   │  18   │  19   │  20   │  21   │
│ 10/1  │ 11/1  │ 12/1  │ 13/1  │ 14/1  │ 15/1✦ │ 16/1  │
├───────┼───────┼───────┼───────┼───────┼───────┼───────┤
│  22   │  23   │  24   │  25   │  26   │  27   │  28   │
│ 17/1  │ 18/1  │ 19/1  │ 20/1  │ 21/1  │ 22/1  │ 23/1  │
└───────┴───────┴───────┴───────┴───────┴───────┴───────┘
★ M1  ✦ Rằm
```

Trong chế độ tương tác:

| Phím | Việc |
| ---- | ---- |
| `Tab` / `Shift+Tab` | Chuyển khung active: lịch tháng → Sự kiện → Chi tiết ngày |
| `←` `→` `↑` `↓` | Lịch tháng: ngày trước, ngày sau, tuần trước, tuần sau |
| `Shift+↑` `Shift+↓` | Lịch tháng: tháng trước, tháng sau |
| `Shift+←` `Shift+→` | Lịch tháng: năm trước, năm sau |
| `↑` `↓` `PgUp` `PgDn` | Sự kiện: chọn sự kiện; Chi tiết ngày: cuộn |
| `Enter` | Sự kiện: mở chi tiết sự kiện |
| `.` hoặc `Home` | Hôm nay |
| `g` | Đi đến một ngày: ngày dương, ngày âm hoặc số ngày chênh lệch |
| `o` | Cài đặt, tab Tùy chọn: ngày đầu tuần, chữ Hán, tự cập nhật lịch, ngày ngoài tháng |
| `c` | Cài đặt, tab Lịch: cấu hình lịch ICS |
| `t` | Cài đặt, tab Theme |
| `i` | Cài đặt, tab Giới thiệu |
| `q` hoặc `Esc` | Đóng Cài đặt, hoặc thoát. `Esc` ở Sự kiện hoặc Chi tiết ngày đưa khung active về lịch tháng |

Phím chữ không phân biệt hoa thường, trừ `r` và `R` trong tab Lịch.

Chuột: click một ngày, một nút hoặc một sự kiện. Cuộn chuột trên lịch tháng để đổi tháng.

Trên macOS, Terminal.app mặc định không gửi `Shift+↑` `Shift+↓`. Hãy dùng con lăn chuột, nút `‹` `›`, hoặc phím `g`.

Phím mũi tên chỉ có tác dụng trong khung active. Khung active có viền đôi màu nổi bật; click vào một khung để khung đó active. Trong Cài đặt, `Tab` / `Shift+Tab` chuyển tab.

Tab Phím tắt trong Cài đặt có danh sách đầy đủ của các phím.

## Lịch ICS

ICS (iCalendar, [RFC 5545](https://datatracker.ietf.org/doc/html/rfc5545)) là định dạng file văn bản để trao đổi lịch. Google Calendar, Apple Calendar và Outlook đều đọc được định dạng này. Một sự kiện cả ngày trông như sau:

```text
BEGIN:VCALENDAR
VERSION:2.0
BEGIN:VEVENT
UID:sinh-nhat-1@example
SUMMARY:Sinh nhật mẹ
DTSTART;VALUE=DATE:20270315
RRULE:FREQ=YEARLY
END:VEVENT
END:VCALENDAR
```

Mọi ngày lễ và sự kiện trong `lich` đến từ các lịch ICS. App chỉ đọc lịch, không sửa.

### Lịch có sẵn

| Lịch | Nội dung |
| ---- | -------- |
| Ngày nghỉ ở Việt Nam | Ngày nghỉ từ 2020 đến 2100. Ngày có sự kiện của lịch này có màu ngày nghỉ |
| Thiên văn | Sự kiện thiên văn, từ một lịch Google công khai (tạm dùng để thử nghiệm) |

Lịch "Ngày nghỉ ở Việt Nam" được tính bằng thuật toán. Đây **không** phải thông báo chính thức và **không** có ngày nghỉ bù.

Bạn cũng có thể dùng lịch này trong ứng dụng khác. Thêm URL sau vào chức năng đăng ký lịch bằng URL của ứng dụng đó:

```text
https://raw.githubusercontent.com/voquanghoa/lich/main/calendars/ngay-nghi-viet-nam.ics
```

### Thêm lịch của bạn

1. Bấm `c` để mở tab Lịch.
2. Bấm `a`.
3. Nhập tên, URL hoặc đường dẫn tuyệt đối của file `.ics`, và màu.
4. Bấm `Enter` để lưu. App đọc thử lịch và báo lỗi nếu không đọc được.

Trong tab Lịch, `Space` bật hoặc tắt một lịch, `d` xóa lịch của bạn, `r` cập nhật lịch đang chọn và `R` cập nhật mọi lịch đang bật.

URL phải bắt đầu bằng `https://` hoặc `http://`. Nếu bạn có URL `webcal://`, hãy đổi thành `https://`.

Với Google Calendar: mở cài đặt của lịch, phần **Integrate calendar**, rồi copy **Secret address in iCal format**. Ai có URL này đều đọc được toàn bộ lịch đó, nên đừng chia sẻ URL hoặc file `config.toml`.

Bạn cũng có thể khai báo lịch trong `config.toml`:

```toml
# Tắt một lịch có sẵn.
disabled_builtin = ["thien-van"]

[[calendars]]
name = "Gia đình"
source = "/đường/dẫn/tới/gia-dinh.ics"
color = "#e5c07b"
enabled = true
```

### Cập nhật và giới hạn

- Trong chế độ tương tác, app tải lịch có URL trong nền, nhiều nhất một lần mỗi ngày.
- App đọc lại file trên máy mỗi khi khởi động.
- Chế độ in không truy cập mạng.
- App đọc sự kiện (`VEVENT`), gồm sự kiện lặp lại và sự kiện có múi giờ.
- App không hỗ trợ lặp theo âm lịch (`RSCALE`) và không hiện công việc (`VTODO`).

Xem [docs/network.md](docs/network.md) để biết mọi URL mà app truy cập.

## File cấu hình

App lưu cài đặt và lịch người dùng trong `config.toml`. Tab Giới thiệu hiện đường dẫn của file này:

| Hệ điều hành | Đường dẫn |
| ------------ | --------- |
| Linux, macOS | `$XDG_CONFIG_HOME/lich/config.toml`, hoặc `~/.config/lich/config.toml` |
| Windows | `%APPDATA%\lich\config.toml` |

 Bạn có thể sửa file bằng tay, kể cả khi `lich` đang mở: app đọc lại file ngay trước mỗi lần lưu, nên nó giữ những gì bạn đã sửa. App chỉ áp dụng các thay đổi bằng tay khi khởi động, vì vậy hãy mở lại `lich` sau khi sửa.

## Phát triển

```sh
cargo run
cargo test
cargo clippy --all-targets
```

Tạo lại ảnh demo (cần [VHS](https://github.com/charmbracelet/vhs)). Ảnh dùng ngày hôm nay và một thư mục cấu hình tạm. Cảnh thêm lịch cần mạng:

```sh
cargo build --release
vhs docs/images/demo.tape
```

Tài liệu khác: [spec](docs/spec.md), [thuật ngữ](GLOSSARY.md), [quyết định thiết kế](docs/adr/), [lịch ICS của dự án](calendars/README.md), [phát hành](docs/releasing.md).

## Giấy phép

MIT. Xem [LICENSE](LICENSE) và [NOTICE](NOTICE).

# lich

Âm dương lịch Việt Nam trên terminal, cho macOS, Linux và Windows. Ý tưởng lấy từ [lich.day](https://lich.day/).

- Lịch tháng với ngày âm, ngày lễ và sự kiện từ lịch ICS.
- Chi tiết ngày: Can Chi (chữ Việt và chữ Hán), hoàng đạo/hắc đạo, Trực, Nhị thập bát tú, tiết khí, mặt trăng (pha trăng, tuổi trăng), giờ hoàng đạo, việc nên làm và việc kiêng.
- Điều hướng bằng phím và chuột, 29 theme.
- Ngày âm cho các năm 1900–2100.

![Demo lich: di chuyển ngày, đi đến một ngày âm, xem sự kiện, đổi theme, thêm một lịch ICS](docs/images/demo.gif)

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

Trong chế độ tương tác:

| Phím | Việc |
| ---- | ---- |
| `←` `→` `↑` `↓` | Ngày trước, ngày sau, tuần trước, tuần sau |
| `Shift+↑` `Shift+↓` | Tháng trước, tháng sau |
| `Shift+←` `Shift+→` | Năm trước, năm sau |
| `Tab` | Chuyển khung: lịch tháng, Sự kiện, Chi tiết ngày |
| `Enter` | Mở chi tiết sự kiện |
| `.` | Hôm nay |
| `g` | Đi đến một ngày dương, ngày âm hoặc số ngày chênh lệch |
| `o` `c` `t` `i` | Cài đặt: Tùy chọn, Lịch, Theme, Giới thiệu |
| `q` hoặc `Esc` | Đóng hoặc thoát |

Bạn cũng dùng được chuột. Trên Terminal.app của macOS, `Shift+↑` `Shift+↓` không hoạt động: hãy cuộn chuột trên lịch tháng.

## Lịch ICS

Ngày lễ và sự kiện đến từ lịch ICS, định dạng lịch mà Google Calendar, Apple Calendar và Outlook đều hỗ trợ. App chỉ đọc lịch.

App có sẵn hai lịch:

- **Ngày nghỉ ở Việt Nam** (2020–2100). Đây **không** phải thông báo chính thức và **không** có ngày nghỉ bù.
- **Thiên văn**: sự kiện thiên văn (tạm dùng để thử nghiệm).

Để thêm lịch của bạn, bấm `c` rồi `a`, và nhập tên, URL (`https://…`) hoặc đường dẫn file `.ics`, và màu.

Với Google Calendar, URL là **Secret address in iCal format** trong phần **Integrate calendar** của cài đặt lịch. Đừng chia sẻ URL này: ai có nó đều đọc được lịch của bạn.

Bạn có thể đăng ký lịch ngày nghỉ trong ứng dụng khác bằng URL:

```text
https://raw.githubusercontent.com/voquanghoa/lich/main/calendars/ngay-nghi-viet-nam.ics
```

App tải lịch nhiều nhất một lần mỗi ngày. Xem [docs/network.md](docs/network.md) để biết app truy cập những gì.

## Giấy phép

MIT. Xem [LICENSE](LICENSE) và [NOTICE](NOTICE).

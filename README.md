# lich

Âm dương lịch Việt Nam trên terminal, cho macOS, Linux và Windows. Ý tưởng lấy từ [lich.day](https://lich.day/).

- Lịch tháng với ngày âm, ngày lễ và sự kiện từ lịch ICS.
- Chi tiết ngày: Can Chi (chữ Việt và chữ Hán), hoàng đạo/hắc đạo, Trực, Nhị thập bát tú, tiết khí, mặt trăng (pha trăng, tuổi trăng), giờ hoàng đạo, việc nên làm và việc kiêng.
- Điều hướng bằng phím và chuột, 29 theme.
- Ngày âm tính theo thuật toán của Hồ Ngọc Đức, cho các năm 1900–2100.

## Cài đặt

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

Phím mũi tên chỉ có tác dụng trong khung active. Khung active có viền đôi màu nổi bật; click vào một khung để khung đó active. Trong Cài đặt, `Tab` / `Shift+Tab` chuyển tab.

Tab Phím tắt trong Cài đặt có danh sách đầy đủ của các phím.

## Lịch ICS và mạng

App đọc ngày lễ và sự kiện từ lịch ICS. Trong chế độ tương tác, app tải lịch trong nền, nhiều nhất một lần mỗi ngày. Chế độ in không truy cập mạng. Xem [docs/network.md](docs/network.md).

## File cấu hình

App lưu cài đặt và lịch người dùng trong `config.toml`. Tab Giới thiệu hiện đường dẫn của file này. Bạn có thể sửa file bằng tay, kể cả khi `lich` đang mở: app đọc lại file ngay trước mỗi lần lưu, nên nó giữ những gì bạn đã sửa. App chỉ áp dụng các thay đổi bằng tay khi khởi động, vì vậy hãy mở lại `lich` sau khi sửa.

## Giấy phép

MIT. Xem [LICENSE](LICENSE) và [NOTICE](NOTICE).

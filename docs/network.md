# Truy cập mạng

App `lich` chỉ truy cập mạng để tải lịch ICS. Nó không gửi dữ liệu nào khác.

- **Khi nào:** chỉ trong chế độ tương tác, trong nền, khi app khởi động. Mỗi lịch đang bật được tải nhiều nhất một lần mỗi 24 giờ. Chế độ in (`lich 202612`) không bao giờ truy cập mạng.
- **Tắt:** đặt `auto_update = false` trong `config.toml`.
- **Không có mạng:** app dùng bản cache và không báo lỗi.
- **Yêu cầu:** một lệnh `GET` thường, header `User-Agent: lich/<phiên bản>`. App không gửi cookie hoặc thông tin đăng nhập.

## Các URL

Lịch có sẵn (khai báo trong `src/builtin_calendars.json`). Hai lịch dưới đây là lịch thử nghiệm tạm thời:

| Lịch | Host |
|---|---|
| Ngày lễ | `calendar.google.com` (lịch công khai "Ngày lễ ở Việt Nam") |
| Thiên văn | `calendar.google.com` (lịch công khai về sự kiện thiên văn) |

Lịch người dùng: các URL trong `[[calendars]]` của `config.toml`.

## Cache

| Hệ điều hành | Thư mục |
|---|---|
| Linux | `$XDG_CACHE_HOME/lich/`, hoặc `~/.cache/lich/` |
| macOS | `~/Library/Caches/lich/` |
| Windows | `%LOCALAPPDATA%\lich\` |

Cache bị xóa khi app có phiên bản mới.

# Truy cập mạng

App `lich` chỉ truy cập mạng để tải lịch ICS. Nó không gửi dữ liệu nào khác.

- **Khi nào:** chỉ trong chế độ tương tác.
  - Trong nền, khi app khởi động: mỗi lịch đang bật được tải nhiều nhất một lần mỗi 24 giờ.
  - Khi người dùng bật lại một lịch mà cache đã cũ hơn 24 giờ.
  - Khi người dùng bấm `r` hoặc `R` trong tab Lịch của màn hình Cài đặt (`c`).
  - Khi người dùng thêm một lịch có URL: app tải thử để kiểm tra.
  - Chế độ in (`lich 202612`) không bao giờ truy cập mạng.
- **Tắt:** đặt `auto_update = false` trong `config.toml`.
- **Không có mạng:** app dùng bản cache và không báo lỗi.
- **Yêu cầu:** một lệnh `GET` thường, header `User-Agent: lich/<phiên bản>`. App không gửi cookie hoặc thông tin đăng nhập.

## Các URL

Lịch có sẵn (khai báo trong `src/builtin_calendars.json`). Lịch "Thiên văn" là lịch thử nghiệm tạm thời:

| Lịch | Host |
|---|---|
| Ngày nghỉ ở Việt Nam | `raw.githubusercontent.com` (file `calendars/ngay-nghi-viet-nam.ics` của dự án, nhánh `main`) |
| Thiên văn | `calendar.google.com` (lịch công khai về sự kiện thiên văn) |

Lịch người dùng: các URL trong `[[calendars]]` của `config.toml`.

**URL bí mật.** Một số URL, ví dụ "địa chỉ bí mật ở định dạng iCal" của Google Calendar, cho quyền đọc toàn bộ lịch đó. App lưu URL trong `config.toml` và không bao giờ hiện URL đầy đủ: tab Lịch chỉ hiện tên lịch và tên host. Đừng commit hoặc chia sẻ `config.toml`.

## Cache

| Hệ điều hành | Thư mục |
|---|---|
| Linux | `$XDG_CACHE_HOME/lich/`, hoặc `~/.cache/lich/` |
| macOS | `~/Library/Caches/lich/` |
| Windows | `%LOCALAPPDATA%\lich\` |

Cache bị xóa khi app có phiên bản mới.

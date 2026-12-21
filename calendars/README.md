# Lịch mẫu (thử nghiệm)

Các file ICS trong thư mục này chỉ dùng để thử nghiệm app `lich`. Chúng **không phải** lịch chính thức.

| File | Nội dung | Năm |
|---|---|---|
| `ngay-nghi-le.ics` | Tết Dương lịch, Tết Nguyên Đán (3 ngày), Giỗ Tổ Hùng Vương, 30/4, 1/5, Quốc khánh (2 ngày) | 2025–2028 |
| `le-co-truyen.ics` | Lễ theo âm lịch: Vía Thần Tài, Rằm tháng Giêng, Hàn thực, Phật đản, Đoan ngọ, Vu Lan, Trung thu, Trùng cửu, Hạ nguyên, Ông Công Ông Táo, Giao thừa | 2025–2028 |
| `ngay-ky-niem.ics` | Ngày kỷ niệm theo dương lịch, lặp hằng năm bằng `RRULE:FREQ=YEARLY` | từ 2025 |

- Ngày nghỉ lễ ở đây **không** theo thông báo nghỉ lễ của Chính phủ. Số ngày nghỉ Tết và ngày nghỉ bù là dữ liệu giả.
- Ngày âm lịch được đổi sang ngày dương bằng thuật toán của app (UTC+7).
- Mọi sự kiện là sự kiện cả ngày (`VALUE=DATE`), `DTEND` là ngày sau ngày cuối.

# Lịch

`ngay-nghi-viet-nam.ics` là lịch có sẵn của app. Hai file còn lại chỉ dùng để thử nghiệm app `lich`, và **không phải** lịch chính thức.

| File | Nội dung | Năm |
|---|---|---|
| `le-co-truyen.ics` | Lễ theo âm lịch: Vía Thần Tài, Rằm tháng Giêng, Hàn thực, Phật đản, Đoan ngọ, Vu Lan, Trung thu, Trùng cửu, Hạ nguyên, Ông Công Ông Táo, Giao thừa | 2025–2028 |
| `ngay-ky-niem.ics` | Ngày kỷ niệm theo dương lịch, lặp hằng năm bằng `RRULE:FREQ=YEARLY` | từ 2025 |

- Ngày âm lịch được đổi sang ngày dương bằng thuật toán của app (UTC+7).
- Mọi sự kiện là sự kiện cả ngày (`VALUE=DATE`), `DTEND` là ngày sau ngày cuối.

## Ngày nghỉ ở Việt Nam (`ngay-nghi-viet-nam.ics`)

Lịch này có các ngày nghỉ từ 2020 đến 2100, không có ngày nghỉ bù. Ngày Văn hoá Việt Nam có từ 2026, và Ngày Thương binh, Liệt sĩ có từ 2027. App nhúng file này và tải bản mới từ nhánh `main`, nên mỗi thay đổi trên `main` đến được người dùng.

- `examples/tao_ngay_nghi.rs` tạo file lần đầu và ghi các quy tắc tính. Sau đó file `.ics` là nguồn chính: tạo lại sẽ ghi đè các sửa đổi bằng tay.
- Xem file dưới dạng HTML để kiểm tra: `cargo run --example xem_ngay_nghi > target/ngay-nghi.html`

# Mọi ngày lễ và sự kiện chỉ đến từ lịch ICS

App có thuật toán âm lịch của Hồ Ngọc Đức, nên app tự tính được ngày lễ âm lịch. Nhưng app không dùng thuật toán này cho ngày lễ. Mọi ngày lễ và sự kiện chỉ đến từ lịch ICS: lịch có sẵn do dự án công bố và lịch người dùng. Lý do: Chính phủ công bố ngày nghỉ lễ cụ thể và ngày nghỉ bù theo từng năm, và một thuật toán không biết được các ngày đó. Một nguồn dữ liệu duy nhất cũng tránh xung đột giữa dữ liệu và thuật toán. Thuật toán chỉ dùng cho ngày âm, Can Chi và thông tin xem ngày.

## Consequences

- ICS không lặp được theo âm lịch (`RSCALE` ít được hỗ trợ). Vì vậy, file ICS của lịch có sẵn liệt kê ngày dương cụ thể của sự kiện âm lịch cho từng năm. Một công việc riêng, ngoài app, tạo các file này.
- Năm mà lịch ICS không có dữ liệu thì không có ngày lễ, dù thuật toán tính được.
- Danh sách lịch có sẵn không được tải qua mạng. Nó chỉ thay đổi khi app có phiên bản mới.
- App truy cập mạng: trong nền, nhiều nhất một lần mỗi ngày, cho mỗi lịch đang bật. App đọc bản cache, và nếu không có cache thì đọc bản nhúng trong binary. Cài app mới thì app xóa cache. Tài liệu ghi rõ việc truy cập mạng này.

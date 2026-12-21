---
status: accepted
---

# Trực và thần trực nhật tính theo tháng âm

Ta tính 12 Trực và 12 thần trực nhật (hoàng đạo, hắc đạo) theo Chi của **tháng âm**, giống lich.day. Sách xưa (Ngọc Hạp, Hiệp Kỷ Biện Phương Thư) tính Trực theo **tháng tiết khí**: Trực Kiến tại Dần từ Lập xuân, và ngày bắt đầu tiết khí lặp lại Trực của ngày trước. Ta chọn tháng âm vì lich.day là trang tham khảo của dự án, và người dùng sẽ so sánh với trang đó. Năm ngày đối chiếu với lich.day đều khớp theo tháng âm và không khớp theo tháng tiết khí.

## Consequences

- Ở những ngày nằm giữa ngày bắt đầu tiết khí và mùng 1, Trực của app khác với các trang theo sách xưa, ví dụ xemlicham.com. Ví dụ: 01/01/2025 là Chấp theo tháng âm và Phá theo tháng tiết khí.
- Nếu đổi sang tháng tiết khí, ta chỉ cần đổi Chi tháng trong `almanac::day_info` và thêm quy tắc lặp Trực.

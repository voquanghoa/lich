# lich

Âm dương lịch Việt Nam trên terminal: lưới tháng, thông tin chi tiết của một ngày, và sự kiện của các lịch.

## Ngày và lịch

**Hôm nay**:
Ngày hiện tại theo đồng hồ của máy.
_Avoid_: ngày hiện hành

**Ngày được chọn**:
Ngày mà con trỏ đang ở trên lưới tháng. Khung Chi tiết ngày luôn mô tả ngày này.
_Avoid_: ngày đang xem, ngày active, focus

**Tháng hiển thị**:
Tháng dương lịch chứa ngày được chọn. Lưới tháng luôn vẽ tháng này.

**Ngày ngoài tháng**:
Ngày của tháng trước hoặc tháng sau, nằm trong tuần đầu hoặc tuần cuối của lưới tháng. Nó không thuộc tháng hiển thị.
_Avoid_: ngày liền kề, ngày thừa, ô mờ

**Ngày âm**:
Ngày theo âm lịch Việt Nam, tính theo thuật toán của Hồ Ngọc Đức.
_Avoid_: ngày lunar

**Mùng 1** / **Rằm**:
Ngày 1 và ngày 15 của một tháng âm.

**Tháng nhuận**:
Tháng âm được thêm trong năm có 13 tháng âm. Nó là tháng đầu tiên không chứa trung khí.

**Tuổi trăng**:
Số ngày từ thời điểm trăng mới (sóc) gần nhất trước đó, ví dụ 10,3 ngày. Pha trăng và phần trăm được chiếu sáng suy ra từ tuổi trăng.
_Avoid_: tuổi mặt trăng

**Pha trăng**:
Một trong 8 pha: Trăng mới, Lưỡi liềm đầu tháng, Thượng huyền, Trăng khuyết đầu tháng, Trăng tròn, Trăng khuyết cuối tháng, Hạ huyền, Lưỡi liềm cuối tháng.
_Avoid_: tuần trăng

**Can Chi**:
Tên theo hệ 10 Can và 12 Chi cho năm, tháng, ngày và giờ. App hiện tên tiếng Việt và chữ Hán, ví dụ Kỷ Tỵ 己巳.

## Lịch và sự kiện

**Lịch**:
Một nguồn sự kiện ở định dạng ICS mà app chỉ đọc. Lịch là lịch có sẵn hoặc lịch người dùng.
_Avoid_: calendar, nguồn dữ liệu

**Lịch có sẵn**:
Lịch do dự án công bố và khai báo trong danh sách lịch có sẵn. Người dùng chỉ bật hoặc tắt được lịch này.
_Avoid_: lịch build-in, lịch mặc định, lịch hệ thống

**Lịch người dùng**:
Lịch mà người dùng thêm vào. Người dùng thêm, xoá, bật hoặc tắt được lịch này.
_Avoid_: lịch custom, lịch riêng

**Danh sách lịch có sẵn**:
Danh sách đi kèm mỗi phiên bản app. Nó cho tên, nguồn và màu của mỗi lịch có sẵn, ví dụ lịch "Ngày nghỉ ở Việt Nam". Danh sách chỉ thay đổi khi app có phiên bản mới.

**Lịch tắt**:
Lịch không hiển thị và không cập nhật.
_Avoid_: lịch ẩn

**Sự kiện**:
Một mục có ngày (và có thể có giờ) trong một lịch. Sự kiện âm lịch, ví dụ Rằm tháng Giêng, là một sự kiện riêng trên ngày dương của mỗi năm.
_Avoid_: event, ngày lễ (khi nói về mục trong lịch)

**Sự kiện sắp tới**:
Các sự kiện của mọi lịch đang bật sau ngày được chọn, nhiều nhất 5 sự kiện và không xa hơn 3 tháng, kèm số ngày còn lại.
_Avoid_: đếm ngược sự kiện lớn, ngày lễ sắp tới

**Ngày linh động**:
Ngày thứ năm của đợt nghỉ Tết Nguyên đán. Nó là mùng 4 nếu mùng 4 là Thứ Sáu, nếu không thì là ngày áp chót của tháng Chạp.
_Avoid_: ngày nghỉ thêm, ngày hoán đổi

## Xem ngày (chỉ để tham khảo)

**Ngày hoàng đạo** / **Ngày hắc đạo**:
Ngày tốt hoặc ngày xấu theo 12 thần trực nhật (Thanh Long, Minh Đường, …).

**Giờ hoàng đạo**:
Sáu trong mười hai giờ Chi của một ngày, được coi là giờ tốt.

**Trực**:
Một trong 12 Trực (Kiến, Trừ, Mãn, …) gắn với mỗi ngày.

**Nhị thập bát tú**:
Chu kỳ 28 sao (Giác, Cang, …), mỗi ngày một sao. Mỗi sao được coi là tốt hoặc xấu.
_Avoid_: sao (khi đứng một mình), 28 tú

**Tuổi xung**:
Chi của năm sinh được coi là xung khắc với ngày.

**Việc nên làm** / **Việc kiêng**:
Các việc được coi là hợp hoặc không hợp với ngày, suy ra từ Trực và Nhị thập bát tú.
_Avoid_: việc không nên làm, việc cấm

## App

**Chế độ tương tác**:
App mở giao diện toàn màn hình và nhận phím và chuột. Đây là chế độ khi chạy `lich` không có tham số.

**Chế độ in**:
App in một tháng hoặc một ngày ra stdout rồi thoát. Đây là chế độ khi chạy `lich` có tham số.

**Cài đặt**:
Màn hình đặt trên giao diện chính, gồm nhiều tab. Mỗi tab có một phím tắt mở màn hình và hiện tab đó.
_Avoid_: popup, hộp thoại, màn hình phụ, menu

**Chi tiết ngày**:
Khung mô tả ngày được chọn: ngày âm, Can Chi, xem ngày và mặt trăng.
_Avoid_: khung chi tiết, Chi tiết

**Chi tiết sự kiện**:
Hộp hiện mọi thông tin của một sự kiện, với nút copy và link mở được.
_Avoid_: popup sự kiện

**Khung active**:
Khung trên màn hình chính đang nhận phím riêng của khung: lưới tháng, Sự kiện hoặc Chi tiết ngày. Mỗi lần chỉ một khung active.
_Avoid_: focus, vùng chọn

**Hộp Đi đến**:
Hộp để người dùng nhập một ngày dương, một ngày âm hoặc số ngày chênh lệch, rồi chọn ngày đó.
_Avoid_: popup đi đến, nhảy đến ngày

**Số ngày chênh lệch**:
Số ngày tính từ ngày được chọn đến ngày đích. Số âm là về trước, số dương là về sau.
_Avoid_: offset, khoảng cách ngày

**Tab**:
Một phần của màn hình Cài đặt. Mỗi lần chỉ một tab hiện ra.

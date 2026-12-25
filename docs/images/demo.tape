# Tạo lại ảnh (cần VHS và mạng), từ thư mục gốc của repo:
#   cargo build --release && vhs docs/images/demo.tape
# Ảnh dùng ngày hôm nay và một thư mục cấu hình tạm.
Output docs/images/demo.gif

Set Shell bash
Set FontSize 14
Set Width 1200
Set Height 760
Set Padding 10
Set Framerate 12
Set TypingSpeed 120ms
Env COLORTERM "truecolor"

Hide
Type "export HOME=$(mktemp -d) && unset XDG_CONFIG_HOME XDG_CACHE_HOME && clear && ./target/release/lich"
Enter
Sleep 4s
Show
Sleep 2s

# Di chuyển ngày.
Right@350ms 4
Down@350ms 1
Sleep 1s

# Đi đến mồng 1 Tết Đinh Mùi theo âm lịch.
Type "g"
Sleep 800ms
Right
Sleep 800ms
Type "1"
Tab
Type "1"
Tab
Type "2027"
Sleep 800ms
Enter
Sleep 2500ms

# Chi tiết sự kiện.
Tab
Sleep 800ms
Enter
Sleep 2500ms
Escape
Sleep 500ms
Escape
Sleep 500ms

# Theme.
Type "t"
Sleep 1s
Down@700ms 4
Sleep 800ms
Escape
Sleep 800ms

# Thêm một lịch ICS từ URL.
Type "c"
Sleep 1500ms
Type "a"
Sleep 1s
Type@60ms "Lịch Arsenal"
Tab
Sleep 300ms
Type@30ms "https://www.footballwebpages.co.uk/arsenal/calendar.ics"
Tab
Sleep 300ms
Type "#e5c07b"
Sleep 800ms
Enter
Sleep 5s
Escape
Sleep 500ms

# Sự kiện của lịch vừa thêm.
Type "."
Sleep 2500ms
Tab
Sleep 500ms
Down@500ms 1
Sleep 500ms
Enter
Sleep 3s
Escape
Sleep 1s

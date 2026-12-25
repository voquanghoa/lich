//! Tạo lần đầu lịch "Ngày nghỉ ở Việt Nam" (2020–2100) và in ra stdout.
//!
//! `cargo run --example tao_ngay_nghi > calendars/ngay-nghi-viet-nam.ics`
//!
//! File `.ics` là nguồn chính sau lần tạo đầu tiên: lệnh trên ghi đè mọi sửa
//! đổi bằng tay.

use lich::lunar::{SolarDate, lunar_to_solar};

const FIRST_YEAR: i32 = 2020;
const LAST_YEAR: i32 = 2100;
/// Năm đầu tiên có Ngày Thương binh, Liệt sĩ và Ngày Văn hoá Việt Nam.
const FIRST_THUONG_BINH_YEAR: i32 = 2027;
const FIRST_VAN_HOA_YEAR: i32 = 2026;
const FRIDAY: u8 = 4;
const SATURDAY: u8 = 5;

/// Một ngày nghỉ: ngày, phần đầu của UID và tên.
type Holiday = (SolarDate, &'static str, &'static str);

/// 5 ngày nghỉ liền nhau của Tết Nguyên đán năm âm `year`.
fn tet(year: i32) -> [SolarDate; 5] {
    // Ngày trước mùng 1 là ngày cuối của tháng Chạp (tháng 12 cuối cùng).
    let first = lunar_to_solar(year, 1, 1).expect("mùng 1 Tết").jd();
    let fourth = SolarDate::from_jd(first + 3);
    // Ngày linh động: mùng 4 nếu là Thứ Sáu, nếu không thì ngày áp chót tháng Chạp.
    let start = if fourth.weekday() == FRIDAY {
        first - 1
    } else {
        first - 2
    };
    std::array::from_fn(|i| SolarDate::from_jd(start + i as i64))
}

fn holidays(year: i32) -> Vec<Holiday> {
    let solar = |month, day| SolarDate::new(year, month, day);
    let mut list = vec![(solar(1, 1), "tet-duong-lich", "Tết Dương lịch")];
    list.extend(tet(year).map(|date| (date, "tet-nguyen-dan", "Tết Nguyên đán")));
    // Tháng 3 thường, không phải tháng 3 nhuận.
    let gio_to = lunar_to_solar(year, 3, 10).expect("10/3 âm lịch");
    // Nếu 3/9 là Thứ Bảy hoặc Chủ nhật thì nghỉ 1/9 thay cho 3/9.
    let extra = if solar(9, 3).weekday() >= SATURDAY {
        solar(9, 1)
    } else {
        solar(9, 3)
    };
    list.extend([
        (gio_to, "gio-to", "Giỗ Tổ Hùng Vương"),
        (solar(4, 30), "giai-phong", "Ngày Giải phóng miền Nam"),
        (solar(5, 1), "lao-dong", "Quốc tế Lao động"),
        (solar(9, 2), "quoc-khanh", "Quốc khánh"),
        (extra, "quoc-khanh", "Quốc khánh"),
    ]);
    if year >= FIRST_THUONG_BINH_YEAR {
        list.push((solar(7, 27), "thuong-binh", "Ngày Thương binh, Liệt sĩ"));
    }
    if year >= FIRST_VAN_HOA_YEAR {
        list.push((solar(11, 24), "van-hoa", "Ngày Văn hoá Việt Nam"));
    }
    list.sort_by_key(|h| h.0);
    list
}

fn ymd(date: SolarDate) -> String {
    format!("{}{:02}{:02}", date.year, date.month, date.day)
}

/// Các dòng của file ICS.
fn calendar() -> Vec<String> {
    let mut lines: Vec<String> = [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//lich//ngay-nghi-viet-nam//VI",
        "CALSCALE:GREGORIAN",
        "X-WR-CALNAME:Ngày nghỉ ở Việt Nam",
        "X-WR-TIMEZONE:Asia/Ho_Chi_Minh",
    ]
    .map(String::from)
    .to_vec();
    for (date, id, name) in (FIRST_YEAR..=LAST_YEAR).flat_map(holidays) {
        lines.extend([
            "BEGIN:VEVENT".to_string(),
            format!("UID:{id}-{}@lich", ymd(date)),
            "DTSTAMP:20261225T000000Z".to_string(),
            format!("DTSTART;VALUE=DATE:{}", ymd(date)),
            format!(
                "DTEND;VALUE=DATE:{}",
                ymd(SolarDate::from_jd(date.jd() + 1))
            ),
            format!("SUMMARY:{}", name.replace(',', "\\,")),
            "TRANSP:TRANSPARENT".to_string(),
            "END:VEVENT".to_string(),
        ]);
    }
    lines.push("END:VCALENDAR".to_string());
    lines
}

fn main() {
    for line in calendar() {
        print!("{line}\r\n");
    }
}

//! Chế độ in: lưới tháng và chi tiết một ngày, dạng văn bản cho stdout.

use std::fmt::Write;

use chrono::Datelike;

use crate::almanac::{self, DayInfo, Rating};
use crate::calendars::Calendars;
use crate::colour::Colour;
use crate::ics::Occurrence;
use crate::lunar::{MAX_YEAR, MIN_YEAR, SolarDate, days_in_month, solar_to_lunar};
use crate::theme::{Pair, Theme};

/// Ngày đầu tuần trên lưới tháng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WeekStart {
    #[default]
    Monday,
    Sunday,
}

/// Tùy chọn cho chế độ in.
#[derive(Debug, Clone)]
pub struct PrintOptions {
    /// In mã màu ANSI.
    pub color: bool,
    /// Hiện chữ Hán.
    pub cjk: bool,
    pub week_start: WeekStart,
    /// Hiện ngày ngoài tháng. Chế độ in chỉ hiện chúng khi có màu.
    pub outside_days: bool,
    pub today: SolarDate,
    pub theme: Theme,
    /// Terminal hỗ trợ truecolor; nếu không, màu được làm tròn về 256 màu.
    pub truecolor: bool,
}

/// Vai trò màu trong chế độ in.
#[derive(Debug, Clone, Copy)]
enum Role {
    Title,
    Subtitle,
    Header,
    Saturday,
    Sunday,
    Special,
    Today,
    Selected,
    Dim,
    /// Ngày ngoài tháng.
    Outside,
}

fn sgr(opts: &PrintOptions, role: Role) -> String {
    let t = &opts.theme;
    let fg = |c: Colour| c.sgr(false, opts.truecolor);
    let pair = |p: Pair| {
        format!(
            "{};{}",
            p.fg.sgr(false, opts.truecolor),
            p.bg.sgr(true, opts.truecolor)
        )
    };
    match role {
        Role::Title => format!("1;{}", fg(t.title)),
        Role::Subtitle => fg(t.subtitle),
        Role::Header => format!("1;{}", fg(t.text)),
        Role::Saturday => fg(t.saturday),
        Role::Sunday => format!("1;{}", fg(t.sunday)),
        Role::Special => fg(t.special),
        Role::Today => match t.today {
            Some(p) => pair(p),
            None => format!("1;7;{}", fg(t.accent)),
        },
        Role::Selected => pair(t.selected),
        Role::Dim => "2".to_string(),
        Role::Outside => format!("2;{}", fg(t.hint)),
    }
}

fn paint(opts: &PrintOptions, role: Option<Role>, text: &str) -> String {
    match role {
        Some(role) if opts.color => format!("\x1b[{}m{text}\x1b[0m", sgr(opts, role)),
        _ => text.to_string(),
    }
}

const CELL: usize = 7;
const WEEKDAY_SHORT: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];
pub(crate) const WEEKDAY_LONG: [&str; 7] = [
    "Thứ Hai",
    "Thứ Ba",
    "Thứ Tư",
    "Thứ Năm",
    "Thứ Sáu",
    "Thứ Bảy",
    "Chủ nhật",
];

fn center(text: &str, width: usize) -> String {
    let len = text.chars().count();
    let left = width.saturating_sub(len) / 2;
    let right = width.saturating_sub(len + left);
    format!("{}{text}{}", " ".repeat(left), " ".repeat(right))
}

/// Cột (0..7) của một ngày trong tuần (0 = Thứ Hai) theo ngày đầu tuần.
fn column(weekday: u8, start: WeekStart) -> usize {
    match start {
        WeekStart::Monday => weekday as usize,
        WeekStart::Sunday => ((weekday + 1) % 7) as usize,
    }
}

fn border(left: char, mid: char, right: char) -> String {
    let segment = "─".repeat(CELL);
    let mut line = String::from(left);
    for i in 0..7 {
        line.push_str(&segment);
        line.push(if i == 6 { right } else { mid });
    }
    line
}

/// Nhãn ngày âm trong ô: "23/10", "1/11★", "15/11✦"; tháng nhuận có hậu tố "n".
fn lunar_label(date: SolarDate) -> (String, bool) {
    let lunar = solar_to_lunar(date);
    let leap = if lunar.leap { "n" } else { "" };
    let mark = match lunar.day {
        1 => "★",
        15 => "✦",
        _ => "",
    };
    (
        format!("{}/{}{leap}{mark}", lunar.day, lunar.month),
        !mark.is_empty(),
    )
}

/// Lưới tháng `month`/`year`. `selected` được tô màu, nếu nằm trong tháng.
pub fn month(
    year: i32,
    month: u32,
    selected: Option<SolarDate>,
    opts: &PrintOptions,
    cals: &Calendars,
) -> String {
    let mut out = String::new();
    let first = SolarDate::new(year, month, 1);
    let days = days_in_month(year, month);
    let last = SolarDate::new(year, month, days);

    let lunar_first = solar_to_lunar(first);
    let lunar_last = solar_to_lunar(last);
    let lunar_months = if lunar_first.month == lunar_last.month {
        format!("Tháng {}", lunar_first.month)
    } else {
        format!("Tháng {}–{}", lunar_first.month, lunar_last.month)
    };
    let year_name = crate::canchi::year(lunar_last.year).vi();
    let width = 7 * (CELL + 1) + 1;
    let title = format!("LỊCH ÂM DƯƠNG - THÁNG {month}/{year}");
    let subtitle = format!("{lunar_months} Âm lịch - Năm {year_name}");
    let _ = writeln!(
        out,
        "{}",
        paint(opts, Some(Role::Title), center(&title, width).trim_end())
    );
    let _ = writeln!(
        out,
        "{}",
        paint(
            opts,
            Some(Role::Subtitle),
            center(&subtitle, width).trim_end()
        )
    );

    let _ = writeln!(out, "{}", border('┌', '┬', '┐'));
    let mut header = String::from("│");
    for col in 0..7 {
        let weekday = match opts.week_start {
            WeekStart::Monday => col,
            WeekStart::Sunday => (col + 6) % 7,
        };
        let role = match weekday {
            5 => Role::Saturday,
            6 => Role::Sunday,
            _ => Role::Header,
        };
        header.push_str(&paint(
            opts,
            Some(role),
            &center(WEEKDAY_SHORT[weekday], CELL),
        ));
        header.push('│');
    }
    let _ = writeln!(out, "{header}");

    let offset = column(first.weekday(), opts.week_start);
    let weeks = (offset + days as usize).div_ceil(7);
    for week in 0..weeks {
        let _ = writeln!(out, "{}", border('├', '┼', '┤'));
        let mut top = String::from("│");
        let mut bottom = String::from("│");
        for col in 0..7 {
            let index = week * 7 + col;
            let date = SolarDate::from_jd(first.jd() + index as i64 - offset as i64);
            let outside = date.month != month;
            // Không có màu thì không phân biệt được ngày ngoài tháng, nên để trống.
            let hidden = outside
                && !(opts.outside_days && opts.color && (MIN_YEAR..=MAX_YEAR).contains(&date.year));
            if hidden {
                top.push_str(&" ".repeat(CELL));
                bottom.push_str(&" ".repeat(CELL));
            } else {
                let (lunar, special) = lunar_label(date);
                let weekday_role = match date.weekday() {
                    _ if cals.is_day_off(date) => Some(Role::Sunday),
                    5 => Some(Role::Saturday),
                    6 => Some(Role::Sunday),
                    _ => None,
                };
                let cell_role = if Some(date) == selected {
                    Some(Role::Selected)
                } else if date == opts.today {
                    Some(Role::Today)
                } else if outside {
                    Some(Role::Outside)
                } else {
                    None
                };
                let dots = cals.dots(date);
                let lunar_text = center(&lunar, CELL);
                let lunar_role = if special {
                    Some(Role::Special)
                } else {
                    weekday_role
                };
                top.push_str(&day_cell(opts, date.day, &dots, cell_role.or(weekday_role)));
                bottom.push_str(&paint(opts, cell_role.or(lunar_role), &lunar_text));
            }
            top.push('│');
            bottom.push('│');
        }
        let _ = writeln!(out, "{top}");
        let _ = writeln!(out, "{bottom}");
    }
    let _ = writeln!(out, "{}", border('└', '┴', '┘'));
    let _ = writeln!(
        out,
        "{} M1  {} Rằm",
        paint(opts, Some(Role::Special), "★"),
        paint(opts, Some(Role::Special), "✦")
    );
    out
}

/// Dòng trên của ô ngày: số ngày và nhiều nhất 3 chấm sự kiện, mỗi chấm theo màu lịch.
fn day_cell(opts: &PrintOptions, day: u32, dots: &[Colour], role: Option<Role>) -> String {
    let number = format!("{day:02}");
    let len = number.len() + if dots.is_empty() { 0 } else { 1 + dots.len() };
    let left = (CELL - len) / 2;
    let right = CELL - len - left;
    let mut text = " ".repeat(left);
    let plain_dots = "•".repeat(dots.len());
    let in_cell = matches!(role, Some(Role::Selected | Role::Today | Role::Outside));
    if !opts.color || in_cell {
        if !dots.is_empty() {
            text.push_str(&paint(opts, role, &format!("{number} {plain_dots}")));
        } else {
            text.push_str(&paint(opts, role, &number));
        }
    } else {
        text.push_str(&paint(opts, role, &number));
        if !dots.is_empty() {
            text.push(' ');
            for dot in dots {
                text.push_str(&format!("\x1b[{}m•\x1b[0m", dot.sgr(false, opts.truecolor)));
            }
        }
    }
    text.push_str(&" ".repeat(right));
    text
}

pub(crate) fn with_han(opts: &PrintOptions, vi: &str, han: &str) -> String {
    if opts.cjk {
        format!("{vi} {han}")
    } else {
        vi.to_string()
    }
}

pub(crate) fn rating_word(rating: Rating) -> &'static str {
    match rating {
        Rating::Tot => "tốt",
        Rating::Binh => "bình",
        Rating::Xau => "xấu",
    }
}

pub(crate) fn list(items: &[&str]) -> String {
    if items.is_empty() {
        "—".to_string()
    } else {
        items.join(", ")
    }
}

/// Chi tiết của một ngày.
pub fn day(date: SolarDate, opts: &PrintOptions, cals: &Calendars) -> String {
    let info: DayInfo = almanac::day_info(date);
    let mut out = String::new();
    let l = info.lunar;
    let leap = if l.leap { " (nhuận)" } else { "" };
    let heading = format!(
        "{}, {:02}/{:02}/{} — Âm lịch {}/{}{leap} năm {}",
        WEEKDAY_LONG[date.weekday() as usize],
        date.day,
        date.month,
        date.year,
        l.day,
        l.month,
        info.can_chi_year.vi(),
    );
    let _ = writeln!(out, "{}", paint(opts, Some(Role::Title), &heading));

    let diff = date.jd() - opts.today.jd();
    let relative = match diff {
        0 => "Hôm nay".to_string(),
        d if d > 0 => format!("Còn {d} ngày nữa"),
        d => format!("{} ngày trước", -d),
    };
    let _ = writeln!(out, "{}", paint(opts, Some(Role::Dim), &relative));

    let _ = writeln!(
        out,
        "Ngày {} · tháng {} · năm {}",
        with_han(opts, &info.can_chi_day.vi(), &info.can_chi_day.han()),
        with_han(opts, &info.can_chi_month.vi(), &info.can_chi_month.han()),
        with_han(opts, &info.can_chi_year.vi(), &info.can_chi_year.han()),
    );

    let kind = if info.than.is_hoang_dao() {
        "hoàng đạo"
    } else {
        "hắc đạo"
    };
    let mut flags = String::new();
    if info.tam_nuong {
        flags.push_str(" · Ngày Tam nương");
    }
    if info.nguyet_ky {
        flags.push_str(" · Ngày Nguyệt kỵ");
    }
    let _ = writeln!(
        out,
        "Ngày {kind} ({}) · Tuổi xung: {}{flags}",
        info.than.name(),
        info.tuoi_xung.vi()
    );

    let hours: Vec<String> = info
        .gio_hoang_dao
        .iter()
        .map(|g| {
            format!(
                "{} ({:02}–{:02})",
                with_han(opts, g.chi.vi(), g.chi.han()),
                g.start_hour,
                g.end_hour
            )
        })
        .collect();

    let tiet = match info.tiet_khi_start {
        Some(term) => format!(
            "{} (bắt đầu hôm nay)",
            with_han(opts, term.vi(), term.han())
        ),
        None => with_han(opts, info.tiet_khi.vi(), info.tiet_khi.han()),
    };
    let _ = writeln!(out, "Tiết khí: {tiet}");

    let moon = crate::moon::moon_info(date);
    let _ = writeln!(out, "Mặt trăng: {}", moon.phase_text());
    let _ = writeln!(out, "Tuổi trăng: {}", moon.age_text());
    let _ = writeln!(out, "Giờ hoàng đạo: {}", hours.join(", "));

    let truc = info.truc;
    let _ = writeln!(
        out,
        "Trực {} ({}): nên {}; kiêng {}",
        with_han(opts, truc.vi(), truc.han()),
        rating_word(truc.rating()),
        list(truc.nen()),
        list(truc.kieng())
    );
    let sao = info.sao;
    let _ = writeln!(
        out,
        "Sao {} ({}): nên {}; kiêng {}",
        with_han(opts, sao.full_name(), sao.han()),
        if sao.is_good() { "tốt" } else { "xấu" },
        list(sao.nen()),
        list(sao.kieng())
    );
    let _ = writeln!(
        out,
        "{}",
        paint(
            opts,
            Some(Role::Dim),
            "Xem ngày theo quan niệm dân gian, chỉ để tham khảo."
        )
    );
    write_events(&mut out, date, opts, cals);
    out
}

/// Ngày và giờ của một sự kiện, so với ngày `date` đang xem.
pub(crate) fn event_time(date: SolarDate, event: &Occurrence) -> String {
    let start = event.start;
    if event.all_day {
        let last = (event.end - chrono::Duration::days(1)).date();
        if last > start.date() {
            return format!("đến {}", last.format("%d/%m"));
        }
        return String::new();
    }
    let same_day = start.date() == event.end.date();
    let starts_today = start.date().year() == date.year
        && start.date().month() == date.month
        && start.date().day() == date.day;
    match (starts_today, same_day) {
        (true, true) if event.end > start => {
            format!("{}–{}", start.format("%H:%M"), event.end.format("%H:%M"))
        }
        (true, _) => start.format("%H:%M").to_string(),
        (false, _) => format!("đến {}", event.end.format("%H:%M %d/%m")),
    }
}

fn write_events(out: &mut String, date: SolarDate, opts: &PrintOptions, cals: &Calendars) {
    let today = cals.on(date);
    if !today.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "{}", paint(opts, Some(Role::Title), "Sự kiện"));
        for entry in today {
            let time = event_time(date, entry.event);
            let time = if time.is_empty() {
                time
            } else {
                format!("{time} ")
            };
            let _ = writeln!(
                out,
                "{} {time}{} {}",
                dot(opts, entry.calendar.colour),
                entry.event.summary,
                paint(opts, Some(Role::Dim), &format!("· {}", entry.calendar.name)),
            );
        }
    }
    let until = crate::nav::add_months(date, 3);
    let next = cals.upcoming(date, until, 5);
    if !next.is_empty() {
        let _ = writeln!(out);
        let _ = writeln!(out, "{}", paint(opts, Some(Role::Title), "Sự kiện sắp tới"));
        for entry in next {
            let start = entry.event.start.date();
            let start_solar = SolarDate::new(start.year(), start.month(), start.day());
            let days = start_solar.jd() - date.jd();
            let _ = writeln!(
                out,
                "{} {} {} {}",
                dot(opts, entry.calendar.colour),
                start.format("%d/%m"),
                entry.event.summary,
                paint(opts, Some(Role::Dim), &format!("· còn {days} ngày")),
            );
        }
    }
}

fn dot(opts: &PrintOptions, colour: Colour) -> String {
    if opts.color {
        format!("\x1b[{}m•\x1b[0m", colour.sgr(false, opts.truecolor))
    } else {
        "•".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> PrintOptions {
        PrintOptions {
            color: false,
            cjk: true,
            week_start: WeekStart::Monday,
            outside_days: false,
            today: SolarDate::new(2026, 12, 21),
            theme: crate::theme::load(crate::theme::DEFAULT_THEME).unwrap(),
            truecolor: true,
        }
    }

    #[test]
    fn december_2026_grid() {
        let text = month(2026, 12, None, &opts(), &Calendars::empty());
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].contains("LỊCH ÂM DƯƠNG - THÁNG 12/2026"));
        assert!(lines[1].contains("Tháng 10–11 Âm lịch - Năm Bính Ngọ"));
        assert_eq!(
            lines[3],
            "│  T2   │  T3   │  T4   │  T5   │  T6   │  T7   │  CN   │"
        );
        // Tuần đầu: 01/12 là Thứ Ba.
        assert_eq!(
            lines[5],
            "│       │  01   │  02   │  03   │  04   │  05   │  06   │"
        );
        assert_eq!(
            lines[6],
            "│       │ 23/10 │ 24/10 │ 25/10 │ 26/10 │ 27/10 │ 28/10 │"
        );
        assert!(text.contains(" 1/11★ "));
        assert!(text.contains("15/11✦"));
        assert_eq!(text.lines().filter(|l| l.starts_with('├')).count(), 5);
    }

    #[test]
    fn sunday_first() {
        let o = PrintOptions {
            week_start: WeekStart::Sunday,
            ..opts()
        };
        let text = month(2026, 12, None, &o, &Calendars::empty());
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[3],
            "│  CN   │  T2   │  T3   │  T4   │  T5   │  T6   │  T7   │"
        );
        assert_eq!(
            lines[5],
            "│       │       │  01   │  02   │  03   │  04   │  05   │"
        );
    }

    #[test]
    fn color_only_when_asked() {
        assert!(!month(2026, 12, None, &opts(), &Calendars::empty()).contains('\x1b'));
        let o = PrintOptions {
            color: true,
            ..opts()
        };
        assert!(month(2026, 12, None, &o, &Calendars::empty()).contains("\x1b["));
    }

    #[test]
    fn outside_days_need_colour() {
        let on = PrintOptions {
            outside_days: true,
            ..opts()
        };
        let cals = Calendars::empty();
        // Không có màu: các ô ngoài tháng vẫn trống.
        assert_eq!(
            month(2026, 12, None, &on, &cals),
            month(2026, 12, None, &opts(), &cals)
        );
        let colour = PrintOptions { color: true, ..on };
        let text = month(2026, 12, None, &colour, &cals);
        // 30/11 ở tuần đầu và 01/01/2027 ở tuần cuối.
        let dim = format!("\x1b[{}m", sgr(&colour, Role::Outside));
        assert!(text.contains(&format!("{dim}30\x1b[0m")));
        assert!(text.contains(&format!("{dim}01\x1b[0m")));
        // Ở cuối phạm vi năm, các ô sau 31/12/2100 vẫn trống.
        assert!(!month(2100, 12, None, &colour, &cals).contains(&format!("{dim}01\x1b[0m")));
    }

    #[test]
    fn day_detail() {
        let text = day(SolarDate::new(2026, 12, 21), &opts(), &Calendars::empty());
        assert!(text.starts_with("Thứ Hai, 21/12/2026 — Âm lịch 13/11 năm Bính Ngọ"));
        assert!(text.contains("Hôm nay"));
        assert!(text.contains("Ngày Kỷ Tỵ 己巳 · tháng Canh Tý 庚子 · năm Bính Ngọ 丙午"));
        assert!(text.contains("Ngày hắc đạo (Huyền Vũ) · Tuổi xung: Hợi · Ngày Tam nương"));
        assert!(text.contains("Giờ hoàng đạo: Sửu 丑 (01–03), Thìn 辰 (07–09)"));
        assert!(text.contains("Trực Chấp 執 (xấu)"));
        // 21/12/2026: 3 ngày trước trăng tròn (24/12).
        assert!(text.contains("Mặt trăng: 🌔 Trăng khuyết đầu tháng · sáng"));
        assert!(text.contains("ngày · trăng tròn sau 3 ngày"));
    }

    #[test]
    fn day_detail_without_cjk() {
        let o = PrintOptions {
            cjk: false,
            ..opts()
        };
        let text = day(SolarDate::new(2026, 12, 22), &o, &Calendars::empty());
        assert!(text.contains("Còn 1 ngày nữa"));
        assert!(text.contains("Tiết khí: Đông chí (bắt đầu hôm nay)"));
        assert!(text.contains("Giờ hoàng đạo: Tý (23–01), Sửu (01–03)"));
        assert!(!text.contains("己") && !text.contains("丑"));
    }

    #[test]
    fn events_in_grid_and_detail() {
        use crate::calendars::CalendarInfo;
        let dir = std::env::temp_dir().join(format!("lich-print-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("le.ics");
        std::fs::write(
            &file,
            "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nDTSTART;VALUE=DATE:20261224\r\n\
SUMMARY:Đêm Giáng sinh\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:2\r\n\
DTSTART:20261221T090000\r\nDTEND:20261221T103000\r\nSUMMARY:Họp\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        )
        .unwrap();
        let cals = Calendars::load(
            vec![CalendarInfo {
                key: "le".into(),
                name: "Ngày lễ".into(),
                source: file.to_string_lossy().into_owned(),
                colour: Colour::Ansi(1),
                day_off: true,
                builtin: true,
                enabled: true,
            }],
            None,
        );
        std::fs::remove_dir_all(&dir).unwrap();

        let grid = month(2026, 12, None, &opts(), &cals);
        assert!(grid.contains("│ 24 •  │"));
        let text = day(SolarDate::new(2026, 12, 21), &opts(), &cals);
        assert!(text.contains("Sự kiện\n• 09:00–10:30 Họp · Ngày lễ"));
        assert!(text.contains("Sự kiện sắp tới\n• 24/12 Đêm Giáng sinh · còn 3 ngày"));
    }
}

//! Nội dung của khung "Chi tiết ngày" và khung "Sự kiện".
//!
//! Mỗi dòng có nhãn ở cột trái; giá trị dài được ngắt dòng và thụt vào
//! thẳng cột giá trị.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::{App, Styles};
use crate::almanac::{self, Rating};
use crate::calendars::Entry;
use crate::lunar::SolarDate;
use crate::print::{WEEKDAY_LONG, event_time, list, rating_word, with_han};

/// Độ rộng cột nhãn.
const LABEL: usize = 11;

fn width_of(text: &str) -> usize {
    Span::raw(text).width()
}

/// Ngắt `spans` thành các dòng rộng tối đa `width`, ngắt ở khoảng trắng.
/// Mỗi dòng sau dòng đầu bắt đầu bằng `indent` khoảng trắng.
pub(super) fn wrap(spans: Vec<Span<'static>>, width: usize, indent: usize) -> Vec<Line<'static>> {
    let width = width.max(indent + 8);
    let mut lines = Vec::new();
    let mut current: Vec<Span<'static>> = Vec::new();
    let mut used = 0;
    for span in spans {
        let style = span.style;
        // Giữ khoảng trắng ở cuối mỗi từ để ghép lại đúng như cũ.
        for word in span.content.split_inclusive(' ') {
            let w = width_of(word);
            let w_trimmed = width_of(word.trim_end());
            if used > indent && used + w_trimmed > width {
                lines.push(Line::from(std::mem::take(&mut current)));
                current.push(Span::raw(" ".repeat(indent)));
                used = indent;
            }
            current.push(Span::styled(word.to_string(), style));
            used += w;
        }
    }
    if !current.is_empty() {
        lines.push(Line::from(current));
    }
    lines
}

/// Một dòng "nhãn  giá trị", với giá trị được ngắt dòng.
pub(super) fn labelled(
    st: &Styles,
    label: &str,
    value: Vec<Span<'static>>,
    width: usize,
) -> Vec<Line<'static>> {
    let pad = LABEL.saturating_sub(width_of(label));
    let mut spans = vec![Span::styled(
        format!("{label}{}", " ".repeat(pad)),
        st.subtitle,
    )];
    spans.extend(value);
    wrap(spans, width, LABEL)
}

fn rating_style(st: &Styles, rating: Rating) -> Style {
    match rating {
        Rating::Tot => st.special.add_modifier(Modifier::BOLD),
        Rating::Binh => st.text.add_modifier(Modifier::BOLD),
        Rating::Xau => st.sunday,
    }
}

/// Khung "Chi tiết ngày": ngày âm, Can Chi, hoàng đạo, tiết khí, mặt trăng, giờ tốt, Trực và Sao.
pub(super) fn almanac_lines(app: &App, st: &Styles, width: usize) -> Vec<Line<'static>> {
    let date = app.selected;
    let opts = &app.opts;
    let info = almanac::day_info(date);
    let l = info.lunar;
    let mut out = Vec::new();

    out.push(Line::styled(
        format!(
            "{}, {:02}/{:02}/{}",
            WEEKDAY_LONG[date.weekday() as usize],
            date.day,
            date.month,
            date.year
        ),
        st.title,
    ));
    let leap = if l.leap { " nhuận" } else { "" };
    let diff = date.jd() - opts.today.jd();
    let relative = match diff {
        0 => "hôm nay".to_string(),
        d if d > 0 => format!("còn {d} ngày"),
        d => format!("{} ngày trước", -d),
    };
    out.extend(wrap(
        vec![
            Span::styled(
                format!(
                    "Âm lịch {}/{}{leap} năm {}",
                    l.day,
                    l.month,
                    info.can_chi_year.vi()
                ),
                st.lunar,
            ),
            Span::styled(format!(" · {relative}"), st.hint),
        ],
        width,
        0,
    ));
    out.push(Line::raw(""));

    let can_chi = format!(
        "Ngày {} · tháng {} · năm {}",
        with_han(opts, &info.can_chi_day.vi(), &info.can_chi_day.han()),
        with_han(opts, &info.can_chi_month.vi(), &info.can_chi_month.han()),
        with_han(opts, &info.can_chi_year.vi(), &info.can_chi_year.han()),
    );
    out.extend(labelled(
        st,
        "Can Chi",
        vec![Span::styled(can_chi, st.text)],
        width,
    ));

    let (kind, kind_rating) = if info.than.is_hoang_dao() {
        ("Hoàng đạo", Rating::Tot)
    } else {
        ("Hắc đạo", Rating::Xau)
    };
    out.extend(labelled(
        st,
        "Ngày",
        vec![
            Span::styled(kind.to_string(), rating_style(st, kind_rating)),
            Span::styled(format!(" ({})", info.than.name()), st.text),
        ],
        width,
    ));
    out.extend(labelled(
        st,
        "Tuổi xung",
        vec![Span::styled(info.tuoi_xung.vi().to_string(), st.text)],
        width,
    ));
    let mut warnings = Vec::new();
    if info.tam_nuong {
        warnings.push("Tam nương");
    }
    if info.nguyet_ky {
        warnings.push("Nguyệt kỵ");
    }
    if !warnings.is_empty() {
        out.extend(labelled(
            st,
            "Ngày kỵ",
            vec![Span::styled(warnings.join(", "), st.sunday)],
            width,
        ));
    }
    let tiet = match info.tiet_khi_start {
        Some(term) => format!(
            "{} (bắt đầu hôm nay)",
            with_han(opts, term.vi(), term.han())
        ),
        None => with_han(opts, info.tiet_khi.vi(), info.tiet_khi.han()),
    };
    out.extend(labelled(
        st,
        "Tiết khí",
        vec![Span::styled(tiet, st.text)],
        width,
    ));
    let moon = crate::moon::moon_info(app.selected);
    out.extend(labelled(
        st,
        "Mặt trăng",
        vec![Span::styled(moon.phase_text(), st.text)],
        width,
    ));
    out.extend(labelled(
        st,
        "Tuổi trăng",
        vec![Span::styled(moon.age_text(), st.text)],
        width,
    ));
    let hours: Vec<String> = info
        .gio_hoang_dao
        .iter()
        // Khoảng trắng không ngắt: mỗi giờ (tên, chữ Hán, khung giờ) nằm trên một dòng.
        .map(|g| {
            format!(
                "{}\u{a0}{:02}–{:02}",
                with_han(opts, g.chi.vi(), g.chi.han()).replace(' ', "\u{a0}"),
                g.start_hour,
                g.end_hour
            )
        })
        .collect();
    out.extend(labelled(
        st,
        "Giờ tốt",
        vec![Span::styled(hours.join(", "), st.text)],
        width,
    ));

    let truc = info.truc;
    let sao = info.sao;
    let sao_rating = if sao.is_good() {
        Rating::Tot
    } else {
        Rating::Xau
    };
    let sections = [
        (
            format!("Trực {}", with_han(opts, truc.vi(), truc.han())),
            truc.rating(),
            truc.nen(),
            truc.kieng(),
        ),
        (
            format!("Sao {}", with_han(opts, sao.full_name(), sao.han())),
            sao_rating,
            sao.nen(),
            sao.kieng(),
        ),
    ];
    for (name, rating, nen, kieng) in sections {
        out.push(Line::raw(""));
        out.push(Line::from(vec![
            Span::styled(name, st.subtitle.add_modifier(Modifier::BOLD)),
            Span::styled(" · ", st.hint),
            Span::styled(rating_word(rating).to_string(), rating_style(st, rating)),
        ]));
        out.extend(labelled(
            st,
            "  Nên",
            vec![Span::styled(list(nen), st.text)],
            width,
        ));
        out.extend(labelled(
            st,
            "  Kiêng",
            vec![Span::styled(list(kieng), st.text)],
            width,
        ));
    }
    out.push(Line::raw(""));
    out.extend(wrap(
        vec![Span::styled(
            "Xem ngày theo quan niệm dân gian, chỉ để tham khảo.".to_string(),
            st.hint,
        )],
        width,
        0,
    ));
    out
}

fn event_line(
    app: &App,
    st: &Styles,
    entry: &Entry,
    when: String,
    note: String,
    width: usize,
) -> Vec<Line<'static>> {
    let colour = entry.calendar.colour.to_ratatui(app.opts.truecolor);
    let mut spans = vec![Span::styled("● ", Style::new().fg(colour))];
    if !when.is_empty() {
        spans.push(Span::styled(format!("{when} "), st.lunar));
    }
    spans.push(Span::styled(entry.event.summary.clone(), st.text));
    spans.push(Span::styled(format!(" · {note}"), st.hint));
    wrap(spans, width, 2)
}

/// Các sự kiện chọn được: sự kiện của ngày được chọn, rồi các sự kiện sắp tới
/// (nhiều nhất 5, trong vòng 3 tháng).
pub(super) fn event_entries(app: &App) -> (Vec<Entry<'_>>, Vec<Entry<'_>>) {
    let date = app.selected;
    let until = crate::nav::add_months(date, 3);
    (
        app.calendars.on(date),
        app.calendars.upcoming(date, until, 5),
    )
}

/// Khung "Sự kiện": sự kiện của ngày được chọn và các sự kiện sắp tới.
/// Trả về các dòng, và với mỗi sự kiện (theo thứ tự của `event_entries`) dòng
/// đầu tiên và số dòng của nó.
pub(super) fn event_lines(
    app: &App,
    st: &Styles,
    width: usize,
) -> (Vec<Line<'static>>, Vec<(usize, usize)>) {
    let date = app.selected;
    let mut out = Vec::new();
    let mut spans = Vec::new();
    let (today, next) = event_entries(app);
    if today.is_empty() {
        out.push(Line::styled("Không có sự kiện trong ngày.", st.hint));
    }
    for entry in &today {
        let when = event_time(date, entry.event);
        let lines = event_line(app, st, entry, when, entry.calendar.name.clone(), width);
        spans.push((out.len(), lines.len()));
        out.extend(lines);
    }
    if !next.is_empty() {
        out.push(Line::raw(""));
        out.push(Line::styled(
            "Sắp tới",
            st.subtitle.add_modifier(Modifier::BOLD),
        ));
        for entry in &next {
            let start = entry.event.start.date();
            let start = SolarDate::new(
                chrono::Datelike::year(&start),
                chrono::Datelike::month(&start),
                chrono::Datelike::day(&start),
            );
            let days = start.jd() - date.jd();
            let when = format!("{:02}/{:02}", start.day, start.month);
            let lines = event_line(app, st, entry, when, format!("còn {days} ngày"), width);
            spans.push((out.len(), lines.len()));
            out.extend(lines);
        }
    }
    if app.calendars.list.iter().all(|c| !c.enabled) {
        out.push(Line::raw(""));
        out.push(Line::styled("Mọi lịch đang tắt. Bấm c để bật.", st.hint));
    }
    (out, spans)
}

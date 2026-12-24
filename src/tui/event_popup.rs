//! Hộp Chi tiết sự kiện: mọi thông tin của một sự kiện, với nút copy và link
//! mở được.
//!
//! - Mô tả có HTML (ví dụ của Google Calendar): app bỏ tag, đổi `<br>` và cuối
//!   đoạn thành xuống dòng, và giữ link của `<a href>`.
//! - Link (`http://`, `https://`) trong trường `URL`, địa điểm và mô tả có số
//!   `[n]`. Click vào link hoặc bấm phím `n` thì mở link.

use std::time::{Duration, Instant};

use chrono::Datelike;
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::Paragraph;

use super::settings::{self, FooterItem};
use super::{Action, App, Styles, dialog_frame};
use crate::calendars::Entry;
use crate::colour::Colour;
use crate::ics::Occurrence;
use crate::lunar::{SolarDate, solar_to_lunar};
use crate::print::WEEKDAY_LONG;

/// Độ rộng cột nhãn.
const LABEL: usize = 11;
/// Thời gian hiện thông báo "Đã copy …".
const TOAST: Duration = Duration::from_secs(2);
/// Chiều rộng lớn nhất của hộp.
const MAX_WIDTH: u16 = 80;

/// Một trường của sự kiện.
#[derive(Debug, Clone)]
struct Field {
    label: &'static str,
    /// Nội dung để hiện.
    text: String,
    /// Phần thêm vào sau nội dung, màu nhạt, không copy (ví dụ "còn 3 ngày").
    note: Option<String>,
    /// Link mà cả nội dung mở khi bấm vào (địa điểm: tìm trên Google Maps).
    link: Option<usize>,
}

/// Hộp Chi tiết sự kiện đang mở.
pub(super) struct EventPopup {
    summary: String,
    colour: Colour,
    fields: Vec<Field>,
    /// Các link, theo thứ tự xuất hiện; link `[n]` là `links[n - 1]`.
    pub(super) links: Vec<String>,
    scroll: u16,
    max_scroll: u16,
    toast: Option<(String, Instant)>,
}

impl EventPopup {
    pub(super) fn new(entry: &Entry, today: SolarDate) -> Self {
        let ev = entry.event;
        let mut fields = vec![
            Field {
                label: "Lịch",
                text: entry.calendar.name.clone(),
                note: None,
                link: None,
            },
            Field {
                label: "Thời gian",
                text: time_text(ev),
                note: Some(relative(ev, today)),
                link: None,
            },
            Field {
                label: "Âm lịch",
                text: lunar_text(to_solar(ev.start.date())),
                note: None,
                link: None,
            },
        ];
        let optional = [
            ("Địa điểm", ev.location.clone()),
            ("Link", ev.url.clone()),
            ("Mô tả", ev.description.as_deref().map(html_to_text)),
        ];
        for (label, text) in optional {
            if let Some(text) = text.filter(|t| !t.trim().is_empty()) {
                fields.push(Field {
                    label,
                    text,
                    note: None,
                    link: None,
                });
            }
        }
        let mut links: Vec<String> = Vec::new();
        for field in &mut fields[3..] {
            let mut has_link = false;
            for word in field.text.split_whitespace() {
                if let Some((_, url, _)) = split_link(word) {
                    has_link = true;
                    if !links.iter().any(|l| l == url) {
                        links.push(url.to_string());
                    }
                }
            }
            // Địa điểm không phải link: bấm vào thì tìm địa điểm trên Google Maps.
            if field.label == "Địa điểm" && !has_link {
                links.push(maps_url(&field.text));
                field.link = Some(links.len() - 1);
            }
        }
        EventPopup {
            summary: ev.summary.clone(),
            colour: entry.calendar.colour,
            fields,
            links,
            scroll: 0,
            max_scroll: 0,
            toast: None,
        }
    }

    /// Mọi trường, mỗi trường một dòng "Nhãn: nội dung".
    pub(super) fn copy_all(&self) -> String {
        let mut out = self.summary.clone();
        for field in &self.fields {
            let sep = if field.text.contains('\n') { "\n" } else { " " };
            out.push_str(&format!("\n{}:{sep}{}", field.label, field.text));
        }
        out
    }

    pub(super) fn show_toast(&mut self, text: String) {
        self.toast = Some((text, Instant::now()));
    }

    pub(super) fn scroll_by(&mut self, n: i32) {
        self.scroll = (self.scroll as i32 + n).clamp(0, self.max_scroll as i32) as u16;
    }
}

/// Link tìm `place` trên Google Maps.
fn maps_url(place: &str) -> String {
    let query = place.split_whitespace().collect::<Vec<_>>().join(" ");
    format!(
        "https://www.google.com/maps/search/{}",
        percent_encode(&query)
    )
}

/// Mã hóa URL (RFC 3986): giữ chữ, số và `-._~`; khoảng trắng thành `+`.
fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn to_solar(date: chrono::NaiveDate) -> SolarDate {
    SolarDate::new(date.year(), date.month(), date.day())
}

fn long_date(date: chrono::NaiveDate) -> String {
    let d = to_solar(date);
    format!(
        "{}, {:02}/{:02}/{}",
        WEEKDAY_LONG[d.weekday() as usize],
        d.day,
        d.month,
        d.year
    )
}

/// Thời gian của sự kiện, ví dụ "Thứ Hai, 21/12/2026 · 09:00–10:30".
fn time_text(ev: &Occurrence) -> String {
    let start = ev.start;
    if ev.all_day {
        let last = (ev.end - chrono::Duration::days(1)).date();
        if last > start.date() {
            return format!(
                "{} – {} · cả ngày",
                start.format("%d/%m/%Y"),
                last.format("%d/%m/%Y")
            );
        }
        return format!("{} · cả ngày", long_date(start.date()));
    }
    if start.date() == ev.end.date() || ev.end <= start {
        let hours = if ev.end > start {
            format!("{}–{}", start.format("%H:%M"), ev.end.format("%H:%M"))
        } else {
            start.format("%H:%M").to_string()
        };
        return format!("{} · {hours}", long_date(start.date()));
    }
    format!(
        "{} – {}",
        start.format("%d/%m/%Y %H:%M"),
        ev.end.format("%d/%m/%Y %H:%M")
    )
}

/// Khoảng cách từ hôm nay: "còn 3 ngày", "hôm nay", "đang diễn ra", "2 ngày trước".
fn relative(ev: &Occurrence, today: SolarDate) -> String {
    let start = to_solar(ev.start.date()).jd();
    let last = if ev.all_day {
        (ev.end - chrono::Duration::days(1)).date()
    } else {
        ev.end.date()
    };
    let last = to_solar(last).jd().max(start);
    let t = today.jd();
    match t {
        t if t < start => format!("còn {} ngày", start - t),
        t if t == start => "hôm nay".to_string(),
        t if t <= last => "đang diễn ra".to_string(),
        t => format!("{} ngày trước", t - start),
    }
}

/// Ngày âm của ngày bắt đầu, ví dụ "16/11 năm Bính Ngọ".
fn lunar_text(date: SolarDate) -> String {
    let l = solar_to_lunar(date);
    let leap = if l.leap { " (nhuận)" } else { "" };
    let year = crate::almanac::day_info(date).can_chi_year.vi();
    format!("{}/{}{leap} năm {year}", l.day, l.month)
}

/// Đổi HTML thành chữ: bỏ tag, xuống dòng ở `<br>` và cuối đoạn, giữ link
/// của `<a href>` khi chữ của link khác link.
pub(super) fn html_to_text(text: &str) -> String {
    let looks_html = text.char_indices().any(|(i, c)| {
        c == '<' && text[i + 1..].starts_with(|n: char| n.is_ascii_alphabetic() || n == '/')
    }) && text.contains('>');
    if !looks_html {
        return decode_entities(text);
    }
    let mut out = String::new();
    let mut rest = text;
    let mut anchor: Option<(String, usize)> = None;
    while let Some(i) = rest.find('<') {
        out.push_str(&decode_entities(&rest[..i]));
        let Some(j) = rest[i..].find('>') else {
            break;
        };
        let tag = &rest[i + 1..i + j];
        rest = &rest[i + j + 1..];
        // "<https://…>" không phải là tag.
        if tag.starts_with("http") {
            out.push_str(tag);
            continue;
        }
        let closing = tag.starts_with('/');
        let name = tag
            .trim_start_matches('/')
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        match (name.as_str(), closing) {
            ("br", _) => out.push('\n'),
            ("li", false) => out.push_str("\n• "),
            ("p" | "div" | "ul" | "ol" | "tr" | "h1" | "h2" | "h3" | "h4", _) => out.push('\n'),
            ("a", false) => {
                anchor = attribute(tag, "href").map(|href| (href, out.len()));
            }
            ("a", true) => {
                if let Some((href, at)) = anchor.take() {
                    let label = out[at..].trim().to_string();
                    if label.is_empty() {
                        out.push_str(&href);
                    } else if !label.contains(&href) {
                        out.push_str(&format!(" ({href})"));
                    }
                }
            }
            _ => {}
        }
    }
    out.push_str(&decode_entities(rest));
    // Bỏ khoảng trắng ở cuối dòng và các dòng trống thừa.
    let mut lines: Vec<&str> = Vec::new();
    for line in out.lines().map(str::trim_end) {
        if line.trim().is_empty() && lines.last().is_none_or(|l| l.trim().is_empty()) {
            continue;
        }
        lines.push(line);
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

/// Giá trị của thuộc tính `name` trong một tag, ví dụ `href="…"`.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let at = lower.find(&format!("{name}="))? + name.len() + 1;
    let rest = &tag[at..];
    let value = match rest.chars().next()? {
        q @ ('"' | '\'') => rest[1..].split(q).next()?,
        _ => rest.split(|c: char| c.is_whitespace()).next()?,
    };
    Some(decode_entities(value))
}

fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|&e| e <= 10);
        let decoded = end.and_then(|e| {
            let name = &rest[1..e];
            let c = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" | "#39" => Some('\''),
                "nbsp" => Some(' '),
                _ if name.starts_with("#x") || name.starts_with("#X") => {
                    u32::from_str_radix(&name[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if name.starts_with('#') => name[1..].parse().ok().and_then(char::from_u32),
                _ => None,
            };
            c.map(|c| (c, e))
        });
        match decoded {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Tách một từ thành (phần trước, link, phần sau) nếu từ đó chứa link.
fn split_link(word: &str) -> Option<(&str, &str, &str)> {
    let lower = word.to_ascii_lowercase();
    let at = lower.find("https://").or_else(|| lower.find("http://"))?;
    let rest = &word[at..];
    let end = rest
        .trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '>', '"', '\''])
        .len();
    let url = &rest[..end];
    (url.len() > "https://".len()).then_some((&word[..at], url, &rest[end..]))
}

/// Một đoạn chữ của một dòng: chữ, style, và link (nếu có).
#[derive(Debug, Clone)]
struct Seg {
    text: String,
    style: Style,
    link: Option<usize>,
}

/// Một dòng của hộp.
struct Row {
    segs: Vec<Seg>,
}

fn width_of(text: &str) -> usize {
    Span::raw(text).width()
}

/// Chia một đoạn chữ thành các từ (có khoảng trắng ở cuối), tô màu link.
fn words(text: &str, style: Style, st: &Styles, links: &[String]) -> Vec<Seg> {
    let mut out = Vec::new();
    for word in text.split_inclusive(' ') {
        let bare = word.trim_end_matches(' ');
        let space = &word[bare.len()..];
        match split_link(bare) {
            Some((before, url, after)) => {
                let n = links.iter().position(|l| l == url);
                if !before.is_empty() {
                    out.push(Seg {
                        text: before.to_string(),
                        style,
                        link: None,
                    });
                }
                out.push(Seg {
                    text: url.to_string(),
                    style: st.special.add_modifier(Modifier::UNDERLINED),
                    link: n,
                });
                let tail = match n {
                    Some(n) => format!("{after} [{}]{space}", n + 1),
                    None => format!("{after}{space}"),
                };
                out.push(Seg {
                    text: tail,
                    style: st.hint,
                    link: None,
                });
            }
            None => out.push(Seg {
                text: word.to_string(),
                style,
                link: None,
            }),
        }
    }
    out
}

/// Xếp các đoạn chữ thành dòng rộng tối đa `width`. Các dòng sau dòng đầu thụt
/// vào `indent` cột. Từ dài hơn một dòng (ví dụ link dài) bị cắt thành nhiều mảnh.
fn lay_out(segs: Vec<Seg>, width: usize, indent: usize) -> Vec<Vec<Seg>> {
    let width = width.max(indent + 8);
    let mut rows: Vec<Vec<Seg>> = vec![Vec::new()];
    let mut used = 0;
    let new_row = |rows: &mut Vec<Vec<Seg>>, used: &mut usize| {
        rows.push(vec![Seg {
            text: " ".repeat(indent),
            style: Style::new(),
            link: None,
        }]);
        *used = indent;
    };
    for seg in segs {
        let w = width_of(seg.text.trim_end());
        if used > indent && used + w > width {
            new_row(&mut rows, &mut used);
        }
        if used + w <= width {
            used += width_of(&seg.text);
            rows.last_mut().unwrap().push(seg);
            continue;
        }
        // Cắt từ dài theo độ rộng còn lại của dòng.
        let mut piece = String::new();
        for c in seg.text.chars() {
            if used + width_of(&piece) + width_of(&c.to_string()) > width {
                rows.last_mut().unwrap().push(Seg {
                    text: std::mem::take(&mut piece),
                    ..seg.clone()
                });
                new_row(&mut rows, &mut used);
            }
            piece.push(c);
        }
        used += width_of(&piece);
        rows.last_mut().unwrap().push(Seg { text: piece, ..seg });
    }
    rows
}

/// Các dòng của hộp với độ rộng nội dung `width`.
fn rows(popup: &EventPopup, st: &Styles, truecolor: bool, width: usize) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    let colour = Style::new().fg(popup.colour.to_ratatui(truecolor));
    let mut title = vec![Seg {
        text: "● ".into(),
        style: colour,
        link: None,
    }];
    title.extend(words(&popup.summary, st.title, st, &popup.links));
    for segs in lay_out(title, width, 2) {
        out.push(Row { segs });
    }
    out.push(Row { segs: Vec::new() });
    for field in &popup.fields {
        let label = Seg {
            text: format!("{:<LABEL$}", field.label),
            style: st.subtitle,
            link: None,
        };
        let multiline = field.text.contains('\n') || field.label == "Mô tả";
        if multiline {
            // Mô tả: nhãn ở một dòng, các đoạn ở dưới, thụt vào 2 cột.
            out.push(Row { segs: vec![label] });
            for paragraph in field.text.split('\n') {
                let mut segs = vec![Seg {
                    text: "  ".into(),
                    style: Style::new(),
                    link: None,
                }];
                segs.extend(words(paragraph, st.text, st, &popup.links));
                for segs in lay_out(segs, width, 2) {
                    out.push(Row { segs });
                }
            }
            continue;
        }
        let mut segs = vec![label];
        match field.link {
            // Chữ bình thường, nhưng cả nội dung là vùng bấm; số link màu nhạt ở sau.
            Some(n) => {
                for mut seg in words(&field.text, st.text, st, &popup.links) {
                    seg.link = Some(n);
                    segs.push(seg);
                }
                segs.push(Seg {
                    text: format!(" [{}]", n + 1),
                    style: st.hint,
                    link: None,
                });
            }
            None => segs.extend(words(&field.text, st.text, st, &popup.links)),
        }
        if let Some(note) = &field.note {
            segs.push(Seg {
                text: format!(" · {note}"),
                style: st.hint,
                link: None,
            });
        }
        for segs in lay_out(segs, width, LABEL) {
            out.push(Row { segs });
        }
    }
    out
}

/// Mục "Mở link" của footer, chỉ với các phím có link: "1", "1-2", …, "1-9".
fn link_footer(popup: &EventPopup) -> Option<FooterItem> {
    const KEYS: [&str; 9] = ["1", "1-2", "1-3", "1-4", "1-5", "1-6", "1-7", "1-8", "1-9"];
    let last = popup.links.len().checked_sub(1)?;
    Some((KEYS[last.min(8)], "Mở link", None))
}

/// Phím khi hộp Chi tiết sự kiện đang mở.
pub(super) fn key(popup: &EventPopup, key: KeyEvent) -> Option<Action> {
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => Some(Action::PopupScroll(-1)),
        KeyCode::Down | KeyCode::Char('j') => Some(Action::PopupScroll(1)),
        KeyCode::PageUp => Some(Action::PopupScroll(-10)),
        KeyCode::PageDown => Some(Action::PopupScroll(10)),
        KeyCode::Char(c @ '1'..='9') => {
            let n = c as usize - '1' as usize;
            (n < popup.links.len()).then_some(Action::OpenLink(n))
        }
        KeyCode::Char('y') => Some(Action::Copy),
        KeyCode::Esc | KeyCode::Char('q') => Some(Action::Close),
        _ => None,
    }
}

pub(super) fn render(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    let truecolor = app.opts.truecolor;
    let Some(popup) = app.popup.as_ref() else {
        return;
    };
    let width = (area.width * 4 / 5)
        .max(area.width.min(48))
        .min(MAX_WIDTH)
        .min(area.width);
    // Viền (2) và lề trong (2).
    let content_width = width.saturating_sub(4) as usize;
    let lines = rows(popup, st, truecolor, content_width);
    let mut footer: Vec<FooterItem> = vec![("↑↓", "Cuộn", None)];
    footer.extend(link_footer(popup));
    footer.push(("y", "Copy", Some(Action::Copy)));
    footer.push(("Esc", "Đóng", Some(Action::Close)));
    let footer = settings::footer_rows(&footer, width.saturating_sub(4));
    let toast = popup
        .toast
        .as_ref()
        .filter(|(_, at)| at.elapsed() < TOAST)
        .map(|(t, _)| t.clone());
    // Viền (2), dòng trống ở trên (1), đường kẻ và footer, thông báo.
    let chrome = 3 + 1 + footer.len() as u16 + u16::from(toast.is_some());
    // Cao hơn nội dung khoảng 30%, nhưng không quá 90% terminal.
    let max_height = (area.height * 9 / 10).max(area.height.min(12));
    let height = ((lines.len() as u16 + chrome) * 13 / 10)
        .min(max_height)
        .min(area.height);
    let rect = super::centered(area, width, height);
    let inner = dialog_frame(frame, app, st, rect, "Chi tiết sự kiện");
    if inner.height < chrome - 1 || inner.width < 10 {
        return;
    }
    let footer_height = footer.len() as u16 + 1;
    let footer_top = inner.y + inner.height - footer_height;
    settings::render_footer(frame, app, st, inner, footer_top, footer);
    let mut bottom = footer_top;
    if let Some(text) = toast {
        bottom -= 1;
        let r = Rect::new(inner.x + 1, bottom, inner.width.saturating_sub(2), 1);
        frame.render_widget(Paragraph::new(Span::styled(text, st.special)), r);
    }
    let top = inner.y + 1;
    let visible = bottom.saturating_sub(top) as usize;

    let Some(popup) = app.popup.as_mut() else {
        return;
    };
    popup.max_scroll = lines.len().saturating_sub(visible) as u16;
    popup.scroll = popup.scroll.min(popup.max_scroll);
    let scroll = popup.scroll as usize;

    for (i, row) in lines.into_iter().skip(scroll).take(visible).enumerate() {
        let y = top + i as u16;
        let mut x = inner.x + 1;
        for seg in row.segs {
            let w = width_of(&seg.text) as u16;
            let r = Rect::new(x, y, w, 1).intersection(inner);
            let style = match seg.link {
                Some(_) if app.hovered(r) => seg.style.add_modifier(Modifier::REVERSED),
                _ => seg.style,
            };
            frame.render_widget(Paragraph::new(Span::styled(seg.text, style)), r);
            if let Some(n) = seg.link {
                app.hits.push((r, Action::OpenLink(n)));
            }
            x += w;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_becomes_text_with_links() {
        let html = "Xem <b>chi tiết</b> tại <a href=\"https://a.example/x?y=1&amp;z=2\">trang này</a>.<br>Dòng 2<br/><ul><li>Một</li><li>Hai</li></ul>&lt;3 &#39;ok&#39; &#x2764;";
        assert_eq!(
            html_to_text(html),
            "Xem chi tiết tại trang này (https://a.example/x?y=1&z=2).\nDòng 2\n\n• Một\n• Hai\n<3 'ok' ❤"
        );
        // Link mà chữ là chính link: không lặp lại.
        assert_eq!(
            html_to_text("<a href=\"https://b.example\">https://b.example</a>"),
            "https://b.example"
        );
        // Không phải HTML: giữ nguyên, chỉ giải mã ký tự.
        assert_eq!(html_to_text("a < b > c"), "a < b > c");
        assert_eq!(html_to_text("<https://c.example>"), "https://c.example");
    }

    #[test]
    fn footer_names_only_the_link_keys() {
        let mut popup = EventPopup {
            summary: "x".into(),
            colour: Colour::Default,
            fields: Vec::new(),
            links: Vec::new(),
            scroll: 0,
            max_scroll: 0,
            toast: None,
        };
        let footer_text = |popup: &EventPopup| {
            link_footer(popup)
                .map(|(key, what, _)| format!("{key} {what}"))
                .unwrap_or_default()
        };
        assert_eq!(footer_text(&popup), "");
        popup.links = vec!["https://a.example".into()];
        assert_eq!(footer_text(&popup), "1 Mở link");
        popup.links = (0..12).map(|i| format!("https://{i}.example")).collect();
        assert_eq!(footer_text(&popup), "1-9 Mở link");
    }

    #[test]
    fn maps_links_are_encoded() {
        assert_eq!(
            maps_url("Phòng 3,  tầng 2"),
            "https://www.google.com/maps/search/Ph%C3%B2ng+3%2C+t%E1%BA%A7ng+2"
        );
    }

    #[test]
    fn finds_links_in_words() {
        assert_eq!(
            split_link("(https://a.example/b)."),
            Some(("(", "https://a.example/b", ").")),
        );
        assert_eq!(split_link("http://x.vn,"), Some(("", "http://x.vn", ",")));
        assert_eq!(split_link("https://"), None);
        assert_eq!(split_link("nothing"), None);
    }

    #[test]
    fn long_words_are_cut() {
        let seg = Seg {
            text: "https://example.com/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            style: Style::new(),
            link: Some(0),
        };
        let rows = lay_out(vec![seg], 20, 2);
        assert!(rows.len() >= 3);
        for row in &rows {
            let w: usize = row.iter().map(|s| width_of(&s.text)).sum();
            assert!(w <= 20);
        }
        assert!(rows.iter().flatten().filter(|s| s.link == Some(0)).count() >= 3);
    }
}

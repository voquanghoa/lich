//! Đọc file ICS (RFC 5545) và trải sự kiện lặp thành các lần xảy ra.
//!
//! Chỉ đọc `VEVENT` với các trường: `UID`, `SUMMARY`, `DESCRIPTION`, `LOCATION`,
//! `DTSTART`, `DTEND`, `DURATION`, `RRULE`, `EXDATE`, `RECURRENCE-ID`, `STATUS`.

use std::collections::{HashMap, HashSet};

use chrono::{Duration, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};

/// Giới hạn số lần lặp của một sự kiện.
const MAX_OCCURRENCES: u16 = 5000;

/// Một giá trị thời gian trong ICS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IcsTime {
    /// Cả ngày (`VALUE=DATE`).
    Date(NaiveDate),
    /// Giờ UTC (hậu tố `Z`).
    Utc(NaiveDateTime),
    /// Giờ theo múi giờ `TZID`.
    Zoned(NaiveDateTime, chrono_tz::Tz),
    /// Giờ "trôi": theo múi giờ của máy (không có `TZID` hoặc `TZID` lạ).
    Floating(NaiveDateTime),
}

impl IcsTime {
    /// Thời điểm theo giờ của máy. Ngày cả ngày cho 00:00 của ngày đó.
    pub fn to_local(self) -> NaiveDateTime {
        match self {
            IcsTime::Date(d) => d.and_time(NaiveTime::MIN),
            IcsTime::Utc(t) => Utc
                .from_utc_datetime(&t)
                .with_timezone(&Local)
                .naive_local(),
            IcsTime::Zoned(t, tz) => tz
                .from_local_datetime(&t)
                .earliest()
                .map(|z| z.with_timezone(&Local).naive_local())
                .unwrap_or(t),
            IcsTime::Floating(t) => t,
        }
    }

    fn is_date(self) -> bool {
        matches!(self, IcsTime::Date(_))
    }

    /// Khóa để so sánh `EXDATE`/`RECURRENCE-ID` với một lần xảy ra.
    fn key(self) -> NaiveDateTime {
        self.to_local()
    }
}

/// Một `VEVENT` đã đọc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEvent {
    pub uid: String,
    pub summary: String,
    pub description: Option<String>,
    pub location: Option<String>,
    /// Trường `URL`.
    pub url: Option<String>,
    pub start: IcsTime,
    pub end: Option<IcsTime>,
    pub duration: Option<Duration>,
    pub rrule: Option<String>,
    pub exdates: Vec<IcsTime>,
    pub recurrence_id: Option<IcsTime>,
    pub cancelled: bool,
}

/// Một lần xảy ra của sự kiện, theo giờ của máy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    pub summary: String,
    pub description: Option<String>,
    pub location: Option<String>,
    /// Trường `URL`.
    pub url: Option<String>,
    pub all_day: bool,
    pub start: NaiveDateTime,
    /// Thời điểm kết thúc (không tính). Sự kiện cả ngày kết thúc lúc 00:00 ngày sau.
    pub end: NaiveDateTime,
}

/// Một dòng nội dung: tên, tham số, giá trị.
struct ContentLine<'a> {
    name: String,
    params: Vec<(String, &'a str)>,
    value: &'a str,
}

impl ContentLine<'_> {
    fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.trim_matches('"'))
    }
}

/// Nối các dòng bị gấp (dòng bắt đầu bằng khoảng trắng hoặc tab).
fn unfold(text: &str) -> String {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out = String::with_capacity(text.len());
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some(rest) = line.strip_prefix([' ', '\t']) {
            out.push_str(rest);
        } else {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(line);
        }
    }
    out
}

fn parse_line(line: &str) -> Option<ContentLine<'_>> {
    // Dấu ':' đầu tiên ngoài ngoặc kép ngăn tên/tham số với giá trị.
    let mut in_quotes = false;
    let colon = line.char_indices().find_map(|(i, c)| match c {
        '"' => {
            in_quotes = !in_quotes;
            None
        }
        ':' if !in_quotes => Some(i),
        _ => None,
    })?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let mut parts = head.split(';');
    let name = parts.next()?.trim().to_ascii_uppercase();
    let params = parts
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (k.trim().to_ascii_uppercase(), v))
        .collect();
    Some(ContentLine {
        name,
        params,
        value,
    })
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n' | 'N') => out.push('\n'),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

fn parse_time(line: &ContentLine, value: &str) -> Option<IcsTime> {
    let value = value.trim();
    if line.param("VALUE") == Some("DATE") || value.len() == 8 {
        return NaiveDate::parse_from_str(value, "%Y%m%d")
            .ok()
            .map(IcsTime::Date);
    }
    let (text, utc) = match value.strip_suffix('Z') {
        Some(t) => (t, true),
        None => (value, false),
    };
    let time = NaiveDateTime::parse_from_str(text, "%Y%m%dT%H%M%S").ok()?;
    if utc {
        return Some(IcsTime::Utc(time));
    }
    let tz = line
        .param("TZID")
        .and_then(|id| id.trim_start_matches('/').parse::<chrono_tz::Tz>().ok());
    Some(match tz {
        Some(tz) => IcsTime::Zoned(time, tz),
        None => IcsTime::Floating(time),
    })
}

/// Đọc `DURATION` dạng `P1D`, `PT1H30M`, `P1W`, `-PT15M`.
fn parse_duration(text: &str) -> Option<Duration> {
    let (sign, rest) = match text.trim().strip_prefix('-') {
        Some(r) => (-1, r),
        None => (1, text.trim().trim_start_matches('+')),
    };
    let rest = rest.strip_prefix('P')?;
    let mut total = Duration::zero();
    let mut number = String::new();
    for c in rest.chars() {
        match c {
            'T' => {}
            '0'..='9' => number.push(c),
            unit => {
                let n: i64 = number.parse().ok()?;
                number.clear();
                total += match unit {
                    'W' => Duration::weeks(n),
                    'D' => Duration::days(n),
                    'H' => Duration::hours(n),
                    'M' => Duration::minutes(n),
                    'S' => Duration::seconds(n),
                    _ => return None,
                };
            }
        }
    }
    Some(total * sign)
}

/// Đọc mọi `VEVENT` trong `text`. Lỗi khi văn bản không phải một `VCALENDAR`.
pub fn parse(text: &str) -> Result<Vec<RawEvent>, String> {
    let text = unfold(text);
    if !text
        .lines()
        .any(|l| l.trim().eq_ignore_ascii_case("BEGIN:VCALENDAR"))
    {
        return Err("Không phải file ICS".to_string());
    }
    let mut events = Vec::new();
    // Tên các khối đang mở; chỉ đọc thuộc tính nằm ngay trong VEVENT.
    let mut stack: Vec<String> = Vec::new();
    let mut current: Option<Partial> = None;
    for raw in text.lines() {
        let Some(line) = parse_line(raw) else {
            continue;
        };
        match line.name.as_str() {
            "BEGIN" => {
                let block = line.value.trim().to_ascii_uppercase();
                if block == "VEVENT" {
                    current = Some(Partial::default());
                }
                stack.push(block);
            }
            "END" => {
                if stack.pop().as_deref() == Some("VEVENT")
                    && let Some(event) = current.take().and_then(Partial::finish)
                {
                    events.push(event);
                }
            }
            _ if stack.last().map(String::as_str) == Some("VEVENT") => {
                if let Some(partial) = current.as_mut() {
                    partial.read(&line);
                }
            }
            _ => {}
        }
    }
    Ok(events)
}

#[derive(Default)]
struct Partial {
    uid: String,
    summary: String,
    description: Option<String>,
    location: Option<String>,
    url: Option<String>,
    start: Option<IcsTime>,
    end: Option<IcsTime>,
    duration: Option<Duration>,
    rrule: Option<String>,
    exdates: Vec<IcsTime>,
    recurrence_id: Option<IcsTime>,
    cancelled: bool,
}

impl Partial {
    fn read(&mut self, line: &ContentLine) {
        match line.name.as_str() {
            "UID" => self.uid = line.value.trim().to_string(),
            "SUMMARY" => self.summary = unescape(line.value).trim().to_string(),
            "DESCRIPTION" => self.description = Some(unescape(line.value).trim().to_string()),
            "LOCATION" => self.location = Some(unescape(line.value).trim().to_string()),
            "URL" => self.url = Some(line.value.trim().to_string()),
            "DTSTART" => self.start = parse_time(line, line.value),
            "DTEND" => self.end = parse_time(line, line.value),
            "DURATION" => self.duration = parse_duration(line.value),
            "RRULE" => self.rrule = Some(line.value.trim().to_string()),
            "EXDATE" => self
                .exdates
                .extend(line.value.split(',').filter_map(|v| parse_time(line, v))),
            "RECURRENCE-ID" => self.recurrence_id = parse_time(line, line.value),
            "STATUS" => self.cancelled = line.value.trim().eq_ignore_ascii_case("CANCELLED"),
            _ => {}
        }
    }

    fn finish(self) -> Option<RawEvent> {
        Some(RawEvent {
            uid: self.uid,
            summary: self.summary,
            description: self.description.filter(|d| !d.is_empty()),
            location: self.location.filter(|l| !l.is_empty()),
            url: self.url.filter(|u| !u.is_empty()),
            start: self.start?,
            end: self.end,
            duration: self.duration,
            rrule: self.rrule,
            exdates: self.exdates,
            recurrence_id: self.recurrence_id,
            cancelled: self.cancelled,
        })
    }
}

/// Độ dài của sự kiện: `DTEND - DTSTART`, `DURATION`, hoặc mặc định
/// (1 ngày cho sự kiện cả ngày, 0 cho sự kiện có giờ).
fn length(event: &RawEvent) -> Duration {
    if let Some(end) = event.end {
        let d = end.to_local() - event.start.to_local();
        if d > Duration::zero() {
            return d;
        }
    }
    if let Some(d) = event.duration.filter(|d| *d > Duration::zero()) {
        return d;
    }
    if event.start.is_date() {
        Duration::days(1)
    } else {
        Duration::zero()
    }
}

/// Các thời điểm bắt đầu theo `RRULE`, đến hết `until`.
fn expand_rule(event: &RawEvent, rule: &str, until: NaiveDate) -> Vec<IcsTime> {
    // rrule cần DTSTART có múi giờ: sự kiện cả ngày và giờ trôi dùng UTC rồi đổi lại.
    let (dtstart, tz): (String, Option<chrono_tz::Tz>) = match event.start {
        IcsTime::Date(d) => (format!("DTSTART:{}T000000Z", d.format("%Y%m%d")), None),
        IcsTime::Utc(t) => (format!("DTSTART:{}Z", t.format("%Y%m%dT%H%M%S")), None),
        IcsTime::Floating(t) => (format!("DTSTART:{}Z", t.format("%Y%m%dT%H%M%S")), None),
        IcsTime::Zoned(t, tz) => (
            format!("DTSTART;TZID={}:{}", tz.name(), t.format("%Y%m%dT%H%M%S")),
            Some(tz),
        ),
    };
    let Ok(set) = format!("{dtstart}\nRRULE:{rule}").parse::<rrule::RRuleSet>() else {
        return vec![event.start];
    };
    let limit = until.and_time(NaiveTime::MIN) + Duration::days(1);
    let before = match tz {
        Some(tz) => rrule::Tz::Tz(tz).from_local_datetime(&limit).earliest(),
        None => Some(rrule::Tz::UTC.from_utc_datetime(&limit)),
    };
    let set = match before {
        Some(b) => set.before(b),
        None => set,
    };
    set.all(MAX_OCCURRENCES)
        .dates
        .into_iter()
        .map(|dt| match event.start {
            IcsTime::Date(_) => IcsTime::Date(dt.date_naive()),
            IcsTime::Utc(_) => IcsTime::Utc(dt.naive_utc()),
            IcsTime::Floating(_) => IcsTime::Floating(dt.naive_utc()),
            IcsTime::Zoned(_, tz) => IcsTime::Zoned(dt.naive_local(), tz),
        })
        .collect()
}

/// Trải mọi sự kiện thành các lần xảy ra, đến hết ngày `until`.
pub fn expand(events: &[RawEvent], until: NaiveDate) -> Vec<Occurrence> {
    // Các lần lặp đã bị thay thế bởi một sự kiện có RECURRENCE-ID.
    let mut overridden: HashMap<&str, HashSet<NaiveDateTime>> = HashMap::new();
    for event in events {
        if let Some(rid) = event.recurrence_id {
            overridden
                .entry(event.uid.as_str())
                .or_default()
                .insert(rid.key());
        }
    }
    let mut out = Vec::new();
    for event in events {
        if event.cancelled {
            continue;
        }
        let len = length(event);
        let starts = match (&event.rrule, event.recurrence_id) {
            (Some(rule), None) => expand_rule(event, rule, until),
            _ => vec![event.start],
        };
        let excluded: HashSet<NaiveDateTime> = event.exdates.iter().map(|t| t.key()).collect();
        let replaced = overridden.get(event.uid.as_str());
        for start in starts {
            let key = start.key();
            if excluded.contains(&key) {
                continue;
            }
            if event.recurrence_id.is_none() && replaced.is_some_and(|r| r.contains(&key)) {
                continue;
            }
            let start = start.to_local();
            if start.date() > until {
                continue;
            }
            out.push(Occurrence {
                summary: event.summary.clone(),
                description: event.description.clone(),
                location: event.location.clone(),
                url: event.url.clone(),
                all_day: event.start.is_date(),
                start,
                end: start + len,
            });
        }
    }
    out.sort_by(|a, b| a.start.cmp(&b.start).then(a.summary.cmp(&b.summary)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    const SAMPLE: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n\
BEGIN:VEVENT\r\nUID:a\r\nDTSTART;VALUE=DATE:20260217\r\nDTEND;VALUE=DATE:20260220\r\n\
SUMMARY:Tết Nguyên Đán\\, nghỉ\r\nDESCRIPTION:dòng 1\\ndòng\r\n  2\r\n\
BEGIN:VALARM\r\nSUMMARY:báo thức\r\nEND:VALARM\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:b\r\nDTSTART;VALUE=DATE:20250214\r\nRRULE:FREQ=YEARLY\r\n\
EXDATE;VALUE=DATE:20260214\r\nSUMMARY:Valentine\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:c\r\nDTSTART:20261130T163000Z\r\nDTEND:20261130T173000Z\r\nSUMMARY:Thiên văn\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:d\r\nDTSTART;TZID=Asia/Ho_Chi_Minh:20260105T090000\r\nDURATION:PT1H30M\r\n\
RRULE:FREQ=WEEKLY;COUNT=3\r\nSUMMARY:Họp\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:d\r\nRECURRENCE-ID;TZID=Asia/Ho_Chi_Minh:20260112T090000\r\n\
DTSTART;TZID=Asia/Ho_Chi_Minh:20260113T140000\r\nDTEND;TZID=Asia/Ho_Chi_Minh:20260113T150000\r\nSUMMARY:Họp (dời)\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:e\r\nDTSTART;VALUE=DATE:20260301\r\nSTATUS:CANCELLED\r\nSUMMARY:Hủy\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

    #[test]
    fn rejects_non_ics() {
        assert!(parse("<html></html>").is_err());
    }

    #[test]
    fn reads_events() {
        let events = parse(SAMPLE).unwrap();
        assert_eq!(events.len(), 6);
        let tet = &events[0];
        assert_eq!(tet.summary, "Tết Nguyên Đán, nghỉ");
        assert_eq!(tet.description.as_deref(), Some("dòng 1\ndòng 2"));
        assert_eq!(tet.start, IcsTime::Date(d(2026, 2, 17)));
        assert_eq!(parse_duration("PT1H30M"), Some(Duration::minutes(90)));
        assert_eq!(parse_duration("-P1W"), Some(Duration::weeks(-1)));
    }

    #[test]
    fn expands_recurrence() {
        let occ = expand(&parse(SAMPLE).unwrap(), d(2027, 12, 31));
        let summaries = |name: &str| -> Vec<NaiveDate> {
            occ.iter()
                .filter(|o| o.summary == name)
                .map(|o| o.start.date())
                .collect()
        };
        // Lặp hằng năm, bỏ 2026 vì EXDATE.
        assert_eq!(summaries("Valentine"), vec![d(2025, 2, 14), d(2027, 2, 14)]);
        // Sự kiện 3 ngày.
        let tet = occ.iter().find(|o| o.summary.starts_with("Tết")).unwrap();
        assert!(tet.all_day);
        assert_eq!(tet.end.date(), d(2026, 2, 20));
        // Lặp hằng tuần, lần thứ hai bị dời bởi RECURRENCE-ID.
        assert_eq!(summaries("Họp").len(), 2);
        assert_eq!(summaries("Họp (dời)"), vec![d(2026, 1, 13)]);
        let meeting = occ.iter().find(|o| o.summary == "Họp").unwrap();
        assert_eq!(meeting.end - meeting.start, Duration::minutes(90));
        // Sự kiện bị hủy không xuất hiện.
        assert!(summaries("Hủy").is_empty());
        assert_eq!(summaries("Thiên văn").len(), 1);
    }
}

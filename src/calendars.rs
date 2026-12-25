//! Lịch: lịch có sẵn và lịch người dùng, cache, cập nhật trong nền.
//!
//! - Lịch có sẵn được khai báo trong `builtin_calendars.json`, nhúng trong app.
//! - App đọc bản cache; không có cache thì đọc bản nhúng (nếu lịch có bản nhúng).
//! - Lịch là file cục bộ được đọc lại mỗi lần app khởi động.
//! - Lịch có URL được tải lại trong nền, nhiều nhất một lần mỗi ngày.
//! - Cài app mới (phiên bản khác) thì cache lịch bị xóa.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{NaiveDate, NaiveTime};
use serde::Deserialize;

use crate::colour::Colour;
use crate::config::Config;
use crate::ics::{self, Occurrence};
use crate::lunar::{MAX_YEAR, SolarDate};

/// Khoảng thời gian tối thiểu giữa hai lần tải một lịch.
pub const UPDATE_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// Kích thước lớn nhất của một file ICS tải về.
const MAX_DOWNLOAD: u64 = 20 * 1024 * 1024;
/// Một sự kiện nhiều ngày chỉ được đánh dấu trên lưới tối đa chừng này ngày.
const MAX_SPAN_DAYS: i64 = 62;
/// Bảng màu cho lịch người dùng chưa chọn màu.
pub const USER_PALETTE: [&str; 20] = [
    "#e5c07b", "#98c379", "#c678dd", "#56b6c2", "#d19a66", "#be5046", "#7ec699", "#f78c6c",
    "#82aaff", "#c3e88d", "#ff5370", "#ffcb6b", "#89ddff", "#f07178", "#b2ccd6", "#a3be8c",
    "#ebcb8b", "#b48ead", "#88c0d0", "#d08770",
];

#[derive(Deserialize)]
struct Builtin {
    id: String,
    name: String,
    #[allow(dead_code)]
    description: String,
    url: String,
    enabled_by_default: bool,
    color: String,
    day_off: bool,
}

const BUILTIN_JSON: &str = include_str!("builtin_calendars.json");

/// Bản nhúng của các lịch có sẵn, theo `id`. Chưa có bản nhúng cho lịch thử nghiệm.
const EMBEDDED: [(&str, &str); 1] = [(
    "ngay-le",
    include_str!("../calendars/ngay-nghi-viet-nam.ics"),
)];

/// Một lịch đã cấu hình.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarInfo {
    /// Khóa cache, ổn định: `builtin-<id>` hoặc `user-<hash của nguồn>`.
    pub key: String,
    pub name: String,
    /// URL `http(s)://` hoặc đường dẫn file.
    pub source: String,
    pub colour: Colour,
    /// Sự kiện cả ngày của lịch này làm ô ngày có màu ngày nghỉ.
    pub day_off: bool,
    pub builtin: bool,
    pub enabled: bool,
}

impl CalendarInfo {
    pub fn is_remote(&self) -> bool {
        self.source.starts_with("https://") || self.source.starts_with("http://")
    }

    /// Tên host của URL, hoặc "file". Không bao giờ hiện URL đầy đủ.
    pub fn host(&self) -> String {
        if !self.is_remote() {
            return "file".to_string();
        }
        self.source
            .split("://")
            .nth(1)
            .and_then(|rest| rest.split(['/', '?', '#']).next())
            .map(|host| host.rsplit('@').next().unwrap_or(host).to_string())
            .unwrap_or_default()
    }

    /// `id` của lịch có sẵn.
    pub fn builtin_id(&self) -> Option<&str> {
        self.key.strip_prefix("builtin-")
    }

    fn embedded(&self) -> Option<&'static str> {
        let id = self.key.strip_prefix("builtin-")?;
        EMBEDDED
            .iter()
            .find(|(k, _)| *k == id)
            .map(|(_, text)| *text)
    }
}

/// Hash FNV-1a 64 bit, dùng cho khóa cache của lịch người dùng.
fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Mọi lịch theo cấu hình: lịch có sẵn trước, rồi lịch người dùng theo thứ tự trong file.
pub fn configured(config: &Config) -> Vec<CalendarInfo> {
    let builtins: Vec<Builtin> =
        serde_json::from_str(BUILTIN_JSON).expect("builtin_calendars.json hợp lệ");
    let disabled = config.disabled_builtin();
    let mut list: Vec<CalendarInfo> = builtins
        .into_iter()
        .map(|b| CalendarInfo {
            enabled: b.enabled_by_default && !disabled.contains(&b.id),
            key: format!("builtin-{}", b.id),
            name: b.name,
            source: b.url,
            colour: Colour::parse(&b.color),
            day_off: b.day_off,
            builtin: true,
        })
        .collect();
    for (i, user) in config.user_calendars().into_iter().enumerate() {
        let colour = user
            .color
            .as_deref()
            .map(Colour::parse)
            .unwrap_or_else(|| Colour::parse(USER_PALETTE[i % USER_PALETTE.len()]));
        list.push(CalendarInfo {
            key: user_key(&user.source),
            name: if user.name.is_empty() {
                user.source.clone()
            } else {
                user.name
            },
            source: user.source,
            colour,
            day_off: false,
            builtin: false,
            enabled: user.enabled,
        });
    }
    list
}

/// Thư mục cache của app.
pub fn cache_dir() -> Option<PathBuf> {
    let env = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let base = if cfg!(windows) {
        env("LOCALAPPDATA")?
    } else if cfg!(target_os = "macos") {
        env("HOME")?.join("Library").join("Caches")
    } else {
        env("XDG_CACHE_HOME").or_else(|| env("HOME").map(|h| h.join(".cache")))?
    };
    Some(base.join("lich"))
}

/// Thư mục chứa cache lịch. Xóa cache khi phiên bản app thay đổi.
pub fn prepare_cache(base: &Path) -> io::Result<PathBuf> {
    let dir = base.join("calendars");
    let version_file = base.join("version");
    let version = env!("CARGO_PKG_VERSION");
    let cached = std::fs::read_to_string(&version_file).unwrap_or_default();
    if cached.trim() != version {
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
        }
        std::fs::create_dir_all(base)?;
        std::fs::write(&version_file, version)?;
    }
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Thời điểm cập nhật cuối (giây Unix) của lịch `key` trong cache.
pub fn last_updated(dir: &Path, key: &str) -> Option<u64> {
    std::fs::read_to_string(dir.join(format!("{key}.meta")))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Lịch `key` cần tải lại không (chưa có cache, hoặc cache cũ hơn một ngày).
pub fn is_due(dir: &Path, key: &str) -> bool {
    last_updated(dir, key).is_none_or(|t| now_secs().saturating_sub(t) >= UPDATE_INTERVAL.as_secs())
}

/// Ghi bản tải về vào cache.
pub fn store(dir: &Path, key: &str, text: &str) -> io::Result<()> {
    std::fs::write(dir.join(format!("{key}.ics")), text)?;
    std::fs::write(dir.join(format!("{key}.meta")), now_secs().to_string())
}

/// Xóa cache của lịch `key`.
pub fn remove_cache(dir: &Path, key: &str) {
    let _ = std::fs::remove_file(dir.join(format!("{key}.ics")));
    let _ = std::fs::remove_file(dir.join(format!("{key}.meta")));
}

/// Tải một lịch qua HTTP(S) và kiểm tra nội dung là ICS.
pub fn fetch(url: &str) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent(concat!("lich/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let mut response = agent.get(url).call().map_err(|e| match e {
        ureq::Error::StatusCode(code) => format!("Không tải được (HTTP {code})"),
        other => format!("Không tải được ({other})"),
    })?;
    let text = response
        .body_mut()
        .with_config()
        .limit(MAX_DOWNLOAD)
        .read_to_string()
        .map_err(|e| format!("Không đọc được nội dung ({e})"))?;
    ics::parse(&text)?;
    Ok(text)
}

/// Đọc thử một nguồn lịch (URL hoặc file) cho form thêm lịch.
/// Trả về nội dung và số sự kiện.
pub fn check_source(source: &str) -> Result<(String, usize), String> {
    let text = if source.starts_with("https://") || source.starts_with("http://") {
        fetch(source)?
    } else {
        std::fs::read_to_string(source).map_err(|e| format!("Không đọc được file ({e})"))?
    };
    let count = ics::parse(&text)?.len();
    Ok((text, count))
}

/// Khóa cache của lịch người dùng có nguồn `source`.
pub fn user_key(source: &str) -> String {
    format!("user-{:016x}", fnv1a(source))
}

/// Một màu trong bảng màu mà chưa lịch nào dùng, chọn ngẫu nhiên.
pub fn pick_colour(used: &[Colour]) -> &'static str {
    let free: Vec<&str> = USER_PALETTE
        .iter()
        .copied()
        .filter(|c| !used.contains(&Colour::parse(c)))
        .collect();
    let pool: &[&str] = if free.is_empty() {
        &USER_PALETTE
    } else {
        &free
    };
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as usize)
        .unwrap_or(0);
    pool[seed % pool.len()]
}

/// Kết quả tải một lịch trong nền: khóa lịch và nội dung hoặc lỗi.
pub type UpdateResult = (String, Result<String, String>);

/// Tải các lịch trong nền, mỗi lịch một luồng. Kết quả thành công đã được ghi vào cache.
pub fn spawn_updates(list: Vec<CalendarInfo>, dir: PathBuf) -> Receiver<UpdateResult> {
    let (tx, rx) = mpsc::channel();
    for cal in list {
        let (tx, dir) = (tx.clone(), dir.clone());
        std::thread::spawn(move || {
            let result = fetch(&cal.source);
            if let Ok(text) = &result {
                let _ = store(&dir, &cal.key, text);
            }
            let _ = tx.send((cal.key, result));
        });
    }
    rx
}

fn to_naive(d: SolarDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(d.year, d.month, d.day).expect("ngày hợp lệ")
}

/// Một sự kiện kèm lịch của nó.
pub struct Entry<'a> {
    pub calendar: &'a CalendarInfo,
    pub event: &'a Occurrence,
}

/// Sự kiện của mọi lịch đang bật, đánh chỉ mục theo ngày.
#[derive(Default)]
pub struct Calendars {
    pub list: Vec<CalendarInfo>,
    events: Vec<Vec<Occurrence>>,
    /// Lỗi đọc của từng lịch, nếu có.
    pub errors: Vec<Option<String>>,
    by_day: HashMap<NaiveDate, Vec<(usize, usize)>>,
}

impl Calendars {
    pub fn empty() -> Self {
        Self::default()
    }

    /// Đọc mọi lịch đang bật từ file cục bộ, cache, hoặc bản nhúng. Không truy cập mạng.
    pub fn load(list: Vec<CalendarInfo>, cache: Option<&Path>) -> Self {
        let mut cals = Calendars {
            events: vec![Vec::new(); list.len()],
            errors: vec![None; list.len()],
            list,
            by_day: HashMap::new(),
        };
        for i in 0..cals.list.len() {
            let cal = &cals.list[i];
            if !cal.enabled {
                continue;
            }
            let text = if cal.is_remote() {
                cache
                    .and_then(|dir| {
                        std::fs::read_to_string(dir.join(format!("{}.ics", cal.key))).ok()
                    })
                    .or_else(|| cal.embedded().map(String::from))
            } else {
                match std::fs::read_to_string(&cal.source) {
                    Ok(text) => Some(text),
                    Err(e) => {
                        cals.errors[i] = Some(format!("Không đọc được file ({e})"));
                        None
                    }
                }
            };
            if let Some(text) = text {
                cals.parse_into(i, &text);
            }
        }
        cals.reindex();
        cals
    }

    fn parse_into(&mut self, index: usize, text: &str) {
        match ics::parse(text) {
            Ok(raw) => {
                let until = NaiveDate::from_ymd_opt(MAX_YEAR, 12, 31).expect("ngày hợp lệ");
                self.events[index] = ics::expand(&raw, until);
                self.errors[index] = None;
            }
            Err(e) => self.errors[index] = Some(e),
        }
    }

    /// Thay nội dung của lịch `key` (sau khi tải xong trong nền).
    pub fn set_text(&mut self, key: &str, text: &str) {
        if let Some(i) = self.list.iter().position(|c| c.key == key) {
            self.parse_into(i, text);
            self.reindex();
        }
    }

    fn reindex(&mut self) {
        self.by_day.clear();
        for (c, events) in self.events.iter().enumerate() {
            if !self.list[c].enabled {
                continue;
            }
            for (e, ev) in events.iter().enumerate() {
                let first = ev.start.date();
                // Ngày cuối: ngày của thời điểm ngay trước `end`.
                let last = if ev.end > ev.start {
                    (ev.end - chrono::Duration::seconds(1)).date()
                } else {
                    first
                };
                let span = (last - first).num_days().clamp(0, MAX_SPAN_DAYS);
                for offset in 0..=span {
                    let day = first + chrono::Duration::days(offset);
                    self.by_day.entry(day).or_default().push((c, e));
                }
            }
        }
        for entries in self.by_day.values_mut() {
            entries.sort_unstable();
        }
    }

    fn entry(&self, (c, e): (usize, usize)) -> Entry<'_> {
        Entry {
            calendar: &self.list[c],
            event: &self.events[c][e],
        }
    }

    /// Sự kiện của ngày `date`, theo thứ tự lịch rồi theo giờ.
    pub fn on(&self, date: SolarDate) -> Vec<Entry<'_>> {
        let mut entries: Vec<Entry> = self
            .by_day
            .get(&to_naive(date))
            .into_iter()
            .flatten()
            .map(|&k| self.entry(k))
            .collect();
        entries.sort_by_key(|e| (!e.event.all_day, e.event.start));
        entries
    }

    /// Màu chấm của nhiều nhất 3 lịch đầu tiên có sự kiện trong ngày `date`.
    pub fn dots(&self, date: SolarDate) -> Vec<Colour> {
        let mut seen: Vec<usize> = Vec::new();
        for &(c, _) in self.by_day.get(&to_naive(date)).into_iter().flatten() {
            if !seen.contains(&c) {
                seen.push(c);
            }
        }
        seen.into_iter()
            .take(3)
            .map(|c| self.list[c].colour)
            .collect()
    }

    /// Ngày `date` có sự kiện cả ngày của một lịch ngày nghỉ.
    pub fn is_day_off(&self, date: SolarDate) -> bool {
        self.by_day
            .get(&to_naive(date))
            .into_iter()
            .flatten()
            .any(|&(c, e)| self.list[c].day_off && self.events[c][e].all_day)
    }

    /// Sự kiện bắt đầu sau ngày `after` và không muộn hơn ngày `until`,
    /// nhiều nhất `max` sự kiện, theo thứ tự thời gian.
    pub fn upcoming(&self, after: SolarDate, until: SolarDate, max: usize) -> Vec<Entry<'_>> {
        let from = to_naive(after)
            .succ_opt()
            .unwrap_or(to_naive(after))
            .and_time(NaiveTime::MIN);
        let until = to_naive(until);
        let mut found: Vec<(usize, usize)> = Vec::new();
        for (c, events) in self.events.iter().enumerate() {
            if !self.list[c].enabled {
                continue;
            }
            let first = events.partition_point(|ev| ev.start < from);
            found.extend(
                events[first..]
                    .iter()
                    .take_while(|ev| ev.start.date() <= until)
                    .enumerate()
                    .map(|(k, _)| (c, first + k)),
            );
        }
        found.sort_by_key(|&(c, e)| (self.events[c][e].start, c));
        found.truncate(max);
        found.into_iter().map(|k| self.entry(k)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICS: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nDTSTART;VALUE=DATE:20260217\r\n\
DTEND;VALUE=DATE:20260220\r\nSUMMARY:Tết\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:2\r\n\
DTSTART;VALUE=DATE:20260303\r\nSUMMARY:Rằm\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    fn info(key: &str, source: &str, day_off: bool) -> CalendarInfo {
        CalendarInfo {
            key: key.to_string(),
            name: key.to_string(),
            source: source.to_string(),
            colour: Colour::Ansi(1),
            day_off,
            builtin: false,
            enabled: true,
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lich-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn builtin_list_parses() {
        let (config, _) = (Config::load().0, ());
        let list = configured(&config);
        assert!(list.iter().any(|c| c.key == "builtin-ngay-le" && c.day_off));
        assert!(list.iter().all(|c| !c.builtin || c.is_remote()));
    }

    #[test]
    fn days_off_work_without_a_cache() {
        let config = Config::in_memory();
        let cals = Calendars::load(configured(&config), None);
        assert!(cals.is_day_off(SolarDate::new(2027, 7, 27)));
        assert!(!cals.is_day_off(SolarDate::new(2026, 7, 27)));
        assert!(cals.is_day_off(SolarDate::new(2100, 1, 1)));
    }

    #[test]
    fn picks_an_unused_colour() {
        let used: Vec<Colour> = USER_PALETTE[1..].iter().map(|c| Colour::parse(c)).collect();
        assert_eq!(pick_colour(&used), USER_PALETTE[0]);
    }

    #[test]
    fn host_never_shows_secret_path() {
        let cal = info(
            "x",
            "https://user:pw@calendar.google.com/calendar/ical/secret/basic.ics",
            false,
        );
        assert_eq!(cal.host(), "calendar.google.com");
        assert_eq!(info("y", "/home/a/b.ics", false).host(), "file");
    }

    #[test]
    fn index_and_queries() {
        let dir = temp_dir("cal");
        let file = dir.join("a.ics");
        std::fs::write(&file, ICS).unwrap();
        let mut other = info("b", "https://example.com/b.ics", false);
        other.colour = Colour::Ansi(2);
        store(&dir, "b", ICS).unwrap();
        let cals = Calendars::load(
            vec![info("a", file.to_str().unwrap(), true), other],
            Some(&dir),
        );
        std::fs::remove_dir_all(&dir).unwrap();

        let d = SolarDate::new;
        assert_eq!(cals.on(d(2026, 2, 18)).len(), 2);
        assert_eq!(cals.on(d(2026, 2, 20)).len(), 0);
        assert_eq!(
            cals.dots(d(2026, 2, 19)),
            vec![Colour::Ansi(1), Colour::Ansi(2)]
        );
        assert!(cals.is_day_off(d(2026, 2, 17)));
        assert!(!cals.is_day_off(d(2026, 2, 20)));

        let next = cals.upcoming(d(2026, 2, 17), d(2026, 5, 17), 5);
        let names: Vec<&str> = next.iter().map(|e| e.event.summary.as_str()).collect();
        assert_eq!(names, vec!["Rằm", "Rằm"]);
        assert_eq!(cals.upcoming(d(2026, 1, 1), d(2026, 2, 16), 5).len(), 0);
    }

    #[test]
    fn cache_is_cleared_for_a_new_version() {
        let base = temp_dir("cache");
        std::fs::write(base.join("version"), "0.0.0-old").unwrap();
        std::fs::create_dir_all(base.join("calendars")).unwrap();
        std::fs::write(base.join("calendars").join("x.ics"), ICS).unwrap();
        let dir = prepare_cache(&base).unwrap();
        assert!(!dir.join("x.ics").exists());
        store(&dir, "x", ICS).unwrap();
        assert!(!is_due(&dir, "x"));
        assert!(is_due(&dir, "missing"));
        let dir = prepare_cache(&base).unwrap();
        assert!(dir.join("x.ics").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }
}

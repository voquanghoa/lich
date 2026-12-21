use std::io::IsTerminal;
use std::process::ExitCode;

use chrono::Datelike;
use clap::Parser;

use lich::calendars::{self, Calendars};
use lich::colour::truecolor_supported;
use lich::config::Config;
use lich::lunar::{MAX_YEAR, MIN_YEAR, SolarDate};
use lich::print::{self, PrintOptions, WeekStart};
use lich::theme::{self, Theme};
use lich::tui;

/// Âm dương lịch Việt Nam trên terminal.
#[derive(Parser)]
#[command(name = "lich", version)]
struct Cli {
    /// Tháng (YYYYMM) hoặc ngày (YYYYMMDD) cần in. Có tham số này thì app in rồi thoát.
    /// Không có tham số thì app mở chế độ tương tác.
    date: Option<String>,

    /// In tháng hiện tại rồi thoát.
    #[arg(short, long)]
    print: bool,

    /// Không hiện chữ Hán.
    #[arg(long)]
    no_cjk: bool,

    /// Theme cho lần chạy này, ví dụ `nord`. Mặc định: theme đã lưu, rồi `parallax`.
    #[arg(long, value_name = "TÊN")]
    theme: Option<String>,
}

/// Tham số ngày: một tháng hoặc một ngày.
enum Target {
    Month(i32, u32),
    Day(SolarDate),
}

fn parse_target(text: &str) -> Result<Target, String> {
    let invalid = || format!("'{text}' không phải YYYYMM hoặc YYYYMMDD.");
    if !text.chars().all(|c| c.is_ascii_digit()) {
        return Err(invalid());
    }
    let num = |range: std::ops::Range<usize>| text[range].parse::<u32>().map_err(|_| invalid());
    let out_of_range = || format!("App chỉ hỗ trợ năm {MIN_YEAR}–{MAX_YEAR}.");
    match text.len() {
        6 => {
            let (year, month) = (num(0..4)? as i32, num(4..6)?);
            if !(1..=12).contains(&month) {
                return Err(invalid());
            }
            if !(MIN_YEAR..=MAX_YEAR).contains(&year) {
                return Err(out_of_range());
            }
            Ok(Target::Month(year, month))
        }
        8 => {
            let date = SolarDate::new(num(0..4)? as i32, num(4..6)?, num(6..8)?);
            if !(MIN_YEAR..=MAX_YEAR).contains(&date.year) {
                return Err(out_of_range());
            }
            if !date.is_valid() {
                return Err(format!("Ngày {text} không tồn tại."));
            }
            Ok(Target::Day(date))
        }
        _ => Err(invalid()),
    }
}

/// Theme theo thứ tự: `--theme`, theme đã lưu, rồi theme mặc định.
/// Theme đã lưu mà không tồn tại thì bị bỏ qua.
fn choose_theme(flag: Option<&str>, saved: Option<&str>) -> Result<Theme, String> {
    if let Some(name) = flag {
        return theme::load(name).ok_or_else(|| {
            let names: Vec<&str> = theme::ids().collect();
            format!(
                "Theme '{name}' không tồn tại. Các theme: {}.",
                names.join(", ")
            )
        });
    }
    Ok(saved
        .and_then(theme::load)
        .or_else(|| theme::load(theme::DEFAULT_THEME))
        .expect("theme mặc định luôn có"))
}

/// Dùng màu khi stdout là terminal và `NO_COLOR` không có giá trị.
fn use_color() -> bool {
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    std::io::stdout().is_terminal() && !no_color
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let now = chrono::Local::now().date_naive();
    let today = SolarDate::new(now.year(), now.month(), now.day());
    let (mut config, warning) = Config::load();
    if let Some(warning) = warning {
        eprintln!("lich: {warning}");
    }
    let theme = match choose_theme(cli.theme.as_deref(), config.theme()) {
        Ok(theme) => theme,
        Err(message) => {
            eprintln!("lich: {message}");
            return ExitCode::from(2);
        }
    };
    let opts = PrintOptions {
        color: use_color(),
        cjk: !cli.no_cjk,
        week_start: WeekStart::Monday,
        today,
        theme,
        truecolor: truecolor_supported(),
    };

    // Lịch: đọc từ file cục bộ, cache hoặc bản nhúng. Chế độ in không truy cập mạng.
    let cache = calendars::cache_dir().and_then(|base| calendars::prepare_cache(&base).ok());
    let cals = Calendars::load(calendars::configured(&config), cache.as_deref());

    let target = match cli.date.as_deref() {
        Some(text) => match parse_target(text) {
            Ok(target) => target,
            Err(message) => {
                eprintln!("lich: {message}");
                return ExitCode::from(2);
            }
        },
        // Không có tham số: chế độ tương tác, trừ khi có `-p` hoặc stdout không phải terminal.
        None if !cli.print && std::io::stdout().is_terminal() => {
            let mut app = tui::App::new(opts, theme::all(), cals);
            if config.auto_update()
                && let Some(dir) = cache.clone()
            {
                let due: Vec<_> = app
                    .calendars
                    .list
                    .iter()
                    .filter(|c| c.enabled && c.is_remote() && calendars::is_due(&dir, &c.key))
                    .cloned()
                    .collect();
                if !due.is_empty() {
                    app.updates = Some(calendars::spawn_updates(due, dir));
                }
            }
            return match tui::run(&mut app, &mut config) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("lich: {error}");
                    ExitCode::FAILURE
                }
            };
        }
        None => Target::Month(today.year, today.month),
    };

    match target {
        Target::Month(year, month) => {
            print!("{}", print::month(year, month, None, &opts, &cals))
        }
        Target::Day(date) => {
            print!(
                "{}",
                print::month(date.year, date.month, Some(date), &opts, &cals)
            );
            println!();
            print!("{}", print::day(date, &opts, &cals));
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_targets() {
        assert!(matches!(
            parse_target("202612"),
            Ok(Target::Month(2026, 12))
        ));
        assert!(matches!(
            parse_target("20261221"),
            Ok(Target::Day(SolarDate {
                year: 2026,
                month: 12,
                day: 21
            }))
        ));
        assert!(parse_target("202613").is_err());
        assert!(parse_target("20260230").is_err());
        assert!(parse_target("189912").is_err());
        assert!(parse_target("2026-12").is_err());
    }

    #[test]
    fn theme_priority() {
        assert_eq!(choose_theme(Some("nord"), Some("acid")).unwrap().id, "nord");
        assert_eq!(choose_theme(None, Some("acid")).unwrap().id, "acid");
        assert_eq!(choose_theme(None, Some("không-có")).unwrap().id, "parallax");
        assert_eq!(choose_theme(None, None).unwrap().id, "parallax");
        assert!(choose_theme(Some("không-có"), None).is_err());
    }
}

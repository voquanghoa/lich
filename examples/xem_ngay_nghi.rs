//! Đọc một file ICS và in ra trang HTML để kiểm tra: ngày dương, thứ, ngày âm
//! và tên của mỗi sự kiện, theo từng năm.
//!
//! `cargo run --example xem_ngay_nghi > target/ngay-nghi.html`
//!
//! Tham số (tùy chọn): đường dẫn file ICS. Ngày âm dùng cùng thuật toán với app.

use std::collections::BTreeMap;
use std::process::ExitCode;

use chrono::{Datelike, Days, NaiveDate, NaiveTime};
use lich::ics;
use lich::lunar::{SolarDate, solar_to_lunar};

const DEFAULT_FILE: &str = "calendars/ngay-nghi-viet-nam.ics";
const WEEKDAYS: [&str; 7] = [
    "Thứ Hai",
    "Thứ Ba",
    "Thứ Tư",
    "Thứ Năm",
    "Thứ Sáu",
    "Thứ Bảy",
    "Chủ nhật",
];

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Mỗi ngày của mỗi sự kiện, theo năm rồi theo ngày.
fn days_by_year(text: &str) -> Result<BTreeMap<i32, Vec<(NaiveDate, String)>>, String> {
    let events = ics::parse(text)?;
    let until = NaiveDate::from_ymd_opt(2100, 12, 31).expect("ngày hợp lệ");
    let mut years: BTreeMap<i32, Vec<(NaiveDate, String)>> = BTreeMap::new();
    for event in ics::expand(&events, until) {
        let mut date = event.start.date();
        loop {
            years
                .entry(date.year())
                .or_default()
                .push((date, event.summary.clone()));
            date = date + Days::new(1);
            // `end` không thuộc sự kiện khi nó là nửa đêm.
            if date.and_time(NaiveTime::MIN) >= event.end {
                break;
            }
        }
    }
    for days in years.values_mut() {
        days.sort();
    }
    Ok(years)
}

fn page(file: &str, years: &BTreeMap<i32, Vec<(NaiveDate, String)>>) -> String {
    let mut html = String::from(
        "<!DOCTYPE html>\n<html lang=\"vi\">\n<head>\n<meta charset=\"utf-8\">\n\
<title>Kiểm tra lịch</title>\n<style>\n\
body { font-family: system-ui, sans-serif; margin: 2rem; }\n\
table { border-collapse: collapse; margin-bottom: 2rem; }\n\
th, td { border: 1px solid #ccc; padding: .25rem .75rem; text-align: left; }\n\
tr.weekend td { background: #fde8e0; }\n\
nav a { display: inline-block; margin: 0 .5rem .25rem 0; }\n\
</style>\n</head>\n<body>\n",
    );
    html += &format!("<h1>{}</h1>\n<nav>", escape(file));
    for year in years.keys() {
        html += &format!("<a href=\"#y{year}\">{year}</a>");
    }
    html += "</nav>\n";
    for (year, days) in years {
        html += &format!(
            "<h2 id=\"y{year}\">{year} — {} dòng</h2>\n<table>\n\
<tr><th>Ngày dương</th><th>Thứ</th><th>Ngày âm</th><th>Sự kiện</th></tr>\n",
            days.len()
        );
        for (date, name) in days {
            let solar = SolarDate::new(date.year(), date.month(), date.day());
            let lunar = solar_to_lunar(solar);
            let weekday = solar.weekday();
            let class = if weekday >= 5 {
                " class=\"weekend\""
            } else {
                ""
            };
            let leap = if lunar.leap { " (nhuận)" } else { "" };
            html += &format!(
                "<tr{class}><td>{}</td><td>{}</td><td>{:02}/{:02}{leap}/{}</td><td>{}</td></tr>\n",
                date.format("%d/%m/%Y"),
                WEEKDAYS[weekday as usize],
                lunar.day,
                lunar.month,
                lunar.year,
                escape(name),
            );
        }
        html += "</table>\n";
    }
    html + "</body>\n</html>\n"
}

fn main() -> ExitCode {
    let file = std::env::args()
        .nth(1)
        .unwrap_or_else(|| DEFAULT_FILE.to_string());
    let years = std::fs::read_to_string(&file)
        .map_err(|e| e.to_string())
        .and_then(|text| days_by_year(&text));
    match years {
        Ok(years) => {
            print!("{}", page(&file, &years));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{file}: {error}");
            ExitCode::FAILURE
        }
    }
}

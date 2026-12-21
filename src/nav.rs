//! Điều hướng ngày: cộng ngày, tháng, năm trong khoảng năm mà app hỗ trợ.

use crate::lunar::{MAX_YEAR, MIN_YEAR, SolarDate, days_in_month};

fn clamp(date: SolarDate) -> SolarDate {
    let first = SolarDate::new(MIN_YEAR, 1, 1);
    let last = SolarDate::new(MAX_YEAR, 12, 31);
    date.clamp(first, last)
}

/// Ngày cách `date` `n` ngày.
pub fn add_days(date: SolarDate, n: i64) -> SolarDate {
    clamp(SolarDate::from_jd(date.jd() + n))
}

/// Cùng ngày trong tháng, cách `n` tháng. Nếu tháng mới ngắn hơn, chọn ngày cuối tháng.
pub fn add_months(date: SolarDate, n: i32) -> SolarDate {
    let total = date.year * 12 + date.month as i32 - 1 + n;
    let year = total.div_euclid(12);
    let month = total.rem_euclid(12) as u32 + 1;
    if !(MIN_YEAR..=MAX_YEAR).contains(&year) {
        return clamp(SolarDate::new(year, month, 1));
    }
    let day = date.day.min(days_in_month(year, month));
    SolarDate::new(year, month, day)
}

/// Cùng ngày và tháng, cách `n` năm (29/02 → 28/02 nếu năm mới không nhuận).
pub fn add_years(date: SolarDate, n: i32) -> SolarDate {
    add_months(date, n * 12)
}

/// Ngày `date.day` trong tháng `month` cùng năm, hoặc ngày cuối tháng.
pub fn with_month(date: SolarDate, month: u32) -> SolarDate {
    let day = date.day.min(days_in_month(date.year, month));
    SolarDate::new(date.year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> SolarDate {
        SolarDate::new(y, m, day)
    }

    #[test]
    fn days_cross_months() {
        assert_eq!(add_days(d(2026, 12, 31), 1), d(2027, 1, 1));
        assert_eq!(add_days(d(2026, 12, 3), -7), d(2026, 11, 26));
    }

    #[test]
    fn months_clamp_to_last_day() {
        assert_eq!(add_months(d(2026, 1, 31), 1), d(2026, 2, 28));
        assert_eq!(add_months(d(2024, 1, 31), 1), d(2024, 2, 29));
        assert_eq!(add_months(d(2026, 12, 21), 1), d(2027, 1, 21));
        assert_eq!(add_months(d(2026, 1, 15), -1), d(2025, 12, 15));
    }

    #[test]
    fn years_clamp_leap_day() {
        assert_eq!(add_years(d(2024, 2, 29), 1), d(2025, 2, 28));
        assert_eq!(add_years(d(2024, 2, 29), 4), d(2028, 2, 29));
    }

    #[test]
    fn stays_in_range() {
        assert_eq!(add_days(d(1900, 1, 1), -1), d(1900, 1, 1));
        assert_eq!(add_months(d(2100, 12, 5), 1), d(2100, 12, 31));
        assert_eq!(add_years(d(1900, 6, 5), -1), d(1900, 1, 1));
    }
}

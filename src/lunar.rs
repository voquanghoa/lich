//! Âm lịch Việt Nam theo thuật toán của Hồ Ngọc Đức.
//!
//! Nguồn: <https://www.informatik.uni-leipzig.de/~duc/amlich/>, dựa trên
//! Jean Meeus, *Astronomical Algorithms* (1998).
//!
//! Múi giờ: UTC+8 trước 08/08/1967, UTC+7 từ ngày đó (giống lich.day).

use std::f64::consts::PI;

/// Năm nhỏ nhất mà app hỗ trợ.
pub const MIN_YEAR: i32 = 1900;
/// Năm lớn nhất mà app hỗ trợ.
pub const MAX_YEAR: i32 = 2100;

/// Một ngày dương lịch (Gregorian; Julian trước 15/10/1582).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SolarDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl SolarDate {
    pub const fn new(year: i32, month: u32, day: u32) -> Self {
        Self { year, month, day }
    }

    /// Số ngày Julius (JDN) của ngày này.
    pub fn jd(self) -> i64 {
        jd_from_date(self.day, self.month, self.year)
    }

    /// Ngày dương lịch có số ngày Julius `jd`.
    pub fn from_jd(jd: i64) -> Self {
        jd_to_date(jd)
    }

    /// Ngày trong tuần: 0 = Thứ Hai … 6 = Chủ nhật.
    pub fn weekday(self) -> u8 {
        self.jd().rem_euclid(7) as u8
    }

    /// Ngày này có tồn tại và nằm trong khoảng năm mà app hỗ trợ không.
    pub fn is_valid(self) -> bool {
        (MIN_YEAR..=MAX_YEAR).contains(&self.year)
            && (1..=12).contains(&self.month)
            && self.day >= 1
            && self.day <= days_in_month(self.year, self.month)
    }
}

/// Số ngày của tháng dương lịch.
pub fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_y, next_m) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    (jd_from_date(1, next_m, next_y) - jd_from_date(1, month, year)) as u32
}

/// Một ngày âm lịch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LunarDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    /// Ngày thuộc tháng nhuận.
    pub leap: bool,
}

/// Số ngày Julius của ngày 08/08/1967, ngày Việt Nam chuyển sang UTC+7.
const JD_UTC7_START: i64 = 2_439_711;

/// Múi giờ (giờ lệch so với UTC) dùng để tính âm lịch cho ngày `jd`.
pub fn time_zone_for(jd: i64) -> f64 {
    if jd < JD_UTC7_START { 8.0 } else { 7.0 }
}

fn jd_from_date(dd: u32, mm: u32, yy: i32) -> i64 {
    let (dd, mm, yy) = (dd as i64, mm as i64, yy as i64);
    let a = (14 - mm) / 12;
    let y = yy + 4800 - a;
    let m = mm + 12 * a - 3;
    let jd = dd + (153 * m + 2) / 5 + 365 * y + y / 4 - y / 100 + y / 400 - 32045;
    if jd < 2_299_161 {
        dd + (153 * m + 2) / 5 + 365 * y + y / 4 - 32083
    } else {
        jd
    }
}

fn jd_to_date(jd: i64) -> SolarDate {
    let (b, c) = if jd > 2_299_160 {
        let a = jd + 32044;
        let b = (4 * a + 3) / 146_097;
        (b, a - (b * 146_097) / 4)
    } else {
        (0, jd + 32082)
    };
    let d = (4 * c + 3) / 1461;
    let e = c - (1461 * d) / 4;
    let m = (5 * e + 2) / 153;
    let day = e - (153 * m + 2) / 5 + 1;
    let month = m + 3 - 12 * (m / 10);
    let year = b * 100 + d - 4800 + m / 10;
    SolarDate::new(year as i32, month as u32, day as u32)
}

/// Thời điểm (JD, UTC) của điểm sóc thứ `k` sau điểm sóc 01/01/1900.
pub(crate) fn new_moon(k: i64) -> f64 {
    let k = k as f64;
    let t = k / 1236.85;
    let t2 = t * t;
    let t3 = t2 * t;
    let dr = PI / 180.0;
    let mut jd1 = 2_415_020.759_33 + 29.530_588_68 * k + 0.000_117_8 * t2 - 0.000_000_155 * t3;
    jd1 += 0.000_33 * ((166.56 + 132.87 * t - 0.009_173 * t2) * dr).sin();
    let m = 359.2242 + 29.105_356_08 * k - 0.000_033_3 * t2 - 0.000_003_47 * t3;
    let mpr = 306.0253 + 385.816_918_06 * k + 0.010_730_6 * t2 + 0.000_012_36 * t3;
    let f = 21.2964 + 390.670_506_46 * k - 0.001_652_8 * t2 - 0.000_002_39 * t3;
    let mut c1 = (0.1734 - 0.000_393 * t) * (m * dr).sin() + 0.0021 * (2.0 * dr * m).sin();
    c1 = c1 - 0.4068 * (mpr * dr).sin() + 0.0161 * (dr * 2.0 * mpr).sin();
    c1 -= 0.0004 * (dr * 3.0 * mpr).sin();
    c1 = c1 + 0.0104 * (dr * 2.0 * f).sin() - 0.0051 * (dr * (m + mpr)).sin();
    c1 = c1 - 0.0074 * (dr * (m - mpr)).sin() + 0.0004 * (dr * (2.0 * f + m)).sin();
    c1 = c1 - 0.0004 * (dr * (2.0 * f - m)).sin() - 0.0006 * (dr * (2.0 * f + mpr)).sin();
    c1 = c1 + 0.0010 * (dr * (2.0 * f - mpr)).sin() + 0.0005 * (dr * (2.0 * mpr + m)).sin();
    let delta_t = if t < -11.0 {
        0.001 + 0.000_839 * t + 0.000_226_1 * t2 - 0.000_008_45 * t3 - 0.000_000_081 * t * t3
    } else {
        -0.000_278 + 0.000_265 * t + 0.000_262 * t2
    };
    jd1 + c1 - delta_t
}

/// Hoàng kinh của Mặt Trời (radian, 0..2π) tại thời điểm `jdn` (JD, UTC).
pub(crate) fn sun_longitude(jdn: f64) -> f64 {
    let t = (jdn - 2_451_545.0) / 36_525.0;
    let t2 = t * t;
    let dr = PI / 180.0;
    let m = 357.529_10 + 35_999.050_30 * t - 0.000_155_9 * t2 - 0.000_000_48 * t * t2;
    let l0 = 280.466_45 + 36_000.769_83 * t + 0.000_303_2 * t2;
    let mut dl = (1.914_600 - 0.004_817 * t - 0.000_014 * t2) * (dr * m).sin();
    dl += (0.019_993 - 0.000_101 * t) * (dr * 2.0 * m).sin() + 0.000_290 * (dr * 3.0 * m).sin();
    let l = (l0 + dl) * dr;
    l - 2.0 * PI * (l / (2.0 * PI)).floor()
}

/// Ngày (JDN, giờ địa phương) chứa điểm sóc thứ `k`.
fn new_moon_day(k: i64, tz: f64) -> i64 {
    (new_moon(k) + 0.5 + tz / 24.0).floor() as i64
}

/// Cung hoàng kinh (0..11, mỗi cung 30°) của Mặt Trời vào đầu ngày `day_number`.
fn sun_longitude_sector(day_number: i64, tz: f64) -> i64 {
    (sun_longitude(day_number as f64 - 0.5 - tz / 24.0) / PI * 6.0).floor() as i64
}

/// Ngày bắt đầu tháng 11 âm lịch (tháng chứa Đông chí) của năm `yy`.
fn lunar_month_11(yy: i32, tz: f64) -> i64 {
    let off = jd_from_date(31, 12, yy) - 2_415_021;
    let k = (off as f64 / 29.530_588_853).floor() as i64;
    let nm = new_moon_day(k, tz);
    if sun_longitude_sector(nm, tz) >= 9 {
        new_moon_day(k - 1, tz)
    } else {
        nm
    }
}

/// Vị trí tháng nhuận, tính từ tháng 11 bắt đầu ngày `a11`.
fn leap_month_offset(a11: i64, tz: f64) -> i64 {
    let k = ((a11 as f64 - 2_415_021.076_998_695) / 29.530_588_853 + 0.5).floor() as i64;
    let mut i = 1;
    let mut arc = sun_longitude_sector(new_moon_day(k + i, tz), tz);
    loop {
        let last = arc;
        i += 1;
        arc = sun_longitude_sector(new_moon_day(k + i, tz), tz);
        if arc == last || i >= 14 {
            break;
        }
    }
    i - 1
}

/// Đổi một ngày dương lịch sang âm lịch.
pub fn solar_to_lunar(date: SolarDate) -> LunarDate {
    let day_number = date.jd();
    let tz = time_zone_for(day_number);
    // Bản gốc chỉ thử k và k + 1. Với UTC+8, ước lượng k có thể lệch thêm một
    // tháng khi điểm sóc gần nửa đêm (ví dụ tháng 4/1939), nên ta dò đến khi đúng.
    let mut k = ((day_number as f64 - 2_415_021.076_998_695) / 29.530_588_853).floor() as i64;
    while new_moon_day(k + 1, tz) <= day_number {
        k += 1;
    }
    while new_moon_day(k, tz) > day_number {
        k -= 1;
    }
    let month_start = new_moon_day(k, tz);
    let mut a11 = lunar_month_11(date.year, tz);
    let mut b11 = a11;
    let mut lunar_year;
    if a11 >= month_start {
        lunar_year = date.year;
        a11 = lunar_month_11(date.year - 1, tz);
    } else {
        lunar_year = date.year + 1;
        b11 = lunar_month_11(date.year + 1, tz);
    }
    let lunar_day = day_number - month_start + 1;
    let diff = (month_start - a11) / 29;
    let mut leap = false;
    let mut lunar_month = diff + 11;
    if b11 - a11 > 365 {
        let leap_diff = leap_month_offset(a11, tz);
        if diff >= leap_diff {
            lunar_month = diff + 10;
            leap = diff == leap_diff;
        }
    }
    if lunar_month > 12 {
        lunar_month -= 12;
    }
    if lunar_month >= 11 && diff < 4 {
        lunar_year -= 1;
    }
    LunarDate {
        year: lunar_year,
        month: lunar_month as u32,
        day: lunar_day as u32,
        leap,
    }
}

/// Ngày dương lịch của ngày `day`, tháng `month` (tháng thường, không nhuận), năm
/// âm `year`. `None` khi ngày âm đó không có. Kết quả có thể nằm ngoài khoảng
/// năm mà app hỗ trợ.
pub fn lunar_to_solar(year: i32, month: u32, day: u32) -> Option<SolarDate> {
    if !(1..=12).contains(&month) || !(1..=30).contains(&day) {
        return None;
    }
    // Ngày cần tìm không sớm hơn mùng 1 tháng `month` dương lịch, và muộn hơn
    // không quá 120 ngày.
    let start = SolarDate::new(year, month, 1).jd();
    (start..start + 120).map(SolarDate::from_jd).find(|&date| {
        let l = solar_to_lunar(date);
        !l.leap && (l.year, l.month, l.day) == (year, month, day)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lunar(y: i32, m: u32, d: u32) -> (i32, u32, u32, bool) {
        let l = solar_to_lunar(SolarDate::new(y, m, d));
        (l.year, l.month, l.day, l.leap)
    }

    #[test]
    fn weekday_and_month_length() {
        assert_eq!(SolarDate::new(2026, 12, 21).weekday(), 0); // Thứ Hai
        assert_eq!(SolarDate::new(2026, 12, 6).weekday(), 6); // Chủ nhật
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2100, 2), 28);
        assert_eq!(days_in_month(2026, 12), 31);
        assert!(!SolarDate::new(2026, 2, 29).is_valid());
        assert!(!SolarDate::new(1899, 12, 31).is_valid());
    }

    #[test]
    fn jd_round_trip() {
        for jd in [2_415_021, 2_439_711, 2_451_545, 2_461_396, 2_488_069] {
            assert_eq!(SolarDate::from_jd(jd).jd(), jd);
        }
        assert_eq!(SolarDate::new(2000, 1, 1).jd(), 2_451_545);
        assert_eq!(SolarDate::new(1967, 8, 8).jd(), JD_UTC7_START);
    }

    /// Tháng 12/2026, theo ảnh chụp của lich.day.
    #[test]
    fn december_2026_matches_lich_day() {
        assert_eq!(lunar(2026, 12, 1), (2026, 10, 23, false));
        assert_eq!(lunar(2026, 12, 8), (2026, 10, 30, false));
        assert_eq!(lunar(2026, 12, 9), (2026, 11, 1, false));
        assert_eq!(lunar(2026, 12, 21), (2026, 11, 13, false));
        assert_eq!(lunar(2026, 12, 23), (2026, 11, 15, false));
        assert_eq!(lunar(2026, 12, 31), (2026, 11, 23, false));
        assert_eq!(lunar(2027, 1, 8), (2026, 12, 1, false));
    }

    /// Mùng 1 Tết của các năm mà lich.day nêu, theo giờ Việt Nam.
    #[test]
    fn tet_dates() {
        assert_eq!(lunar(1968, 1, 29), (1968, 1, 1, false));
        assert_eq!(lunar(1985, 1, 21), (1985, 1, 1, false));
        assert_eq!(lunar(2007, 2, 17), (2007, 1, 1, false));
        assert_eq!(lunar(2026, 2, 17), (2026, 1, 1, false));
        assert_eq!(lunar(2027, 2, 6), (2027, 1, 1, false));
    }

    #[test]
    fn leap_months() {
        // Năm Quý Mão 2023 có tháng 2 nhuận; năm Ất Tỵ 2025 có tháng 6 nhuận.
        assert_eq!(lunar(2023, 3, 22), (2023, 2, 1, true));
        assert_eq!(lunar(2025, 7, 25), (2025, 6, 1, true));
    }

    #[test]
    fn lunar_dates_go_back_to_solar() {
        let start = SolarDate::new(MIN_YEAR, 1, 1).jd();
        let end = SolarDate::new(MAX_YEAR, 12, 31).jd();
        for jd in (start..=end).step_by(11) {
            let date = SolarDate::from_jd(jd);
            let l = solar_to_lunar(date);
            if !l.leap {
                assert_eq!(lunar_to_solar(l.year, l.month, l.day), Some(date), "{l:?}");
            }
        }
        // Tháng 6 âm 2025 là tháng thường, không phải tháng 6 nhuận.
        assert_eq!(
            lunar_to_solar(2025, 6, 1),
            Some(SolarDate::new(2025, 6, 25))
        );
        // Một tháng âm không quá 30 ngày, và một năm có tháng 1 đến 12.
        assert_eq!(lunar_to_solar(2026, 10, 31), None);
        assert_eq!(lunar_to_solar(2026, 13, 1), None);
    }

    #[test]
    fn every_day_in_range_is_continuous() {
        let start = SolarDate::new(MIN_YEAR, 1, 1).jd();
        let end = SolarDate::new(MAX_YEAR, 12, 31).jd();
        let mut prev = solar_to_lunar(SolarDate::from_jd(start));
        for jd in start + 1..=end {
            let cur = solar_to_lunar(SolarDate::from_jd(jd));
            if cur.day == 1 {
                assert!(
                    (29..=30).contains(&prev.day),
                    "tháng dài {} ngày trước {jd}",
                    prev.day
                );
                let same_month_leap = cur.leap && cur.month == prev.month && !prev.leap;
                let next_month = cur.month == prev.month % 12 + 1 && !cur.leap;
                assert!(same_month_leap || next_month, "{prev:?} -> {cur:?}");
                if cur.month == 1 && !cur.leap {
                    assert_eq!(cur.year, prev.year + 1);
                } else {
                    assert_eq!(cur.year, prev.year);
                }
            } else {
                assert_eq!(cur.day, prev.day + 1, "{prev:?} -> {cur:?}");
            }
            prev = cur;
        }
    }
}

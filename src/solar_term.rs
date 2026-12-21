//! 24 tiết khí.

use std::f64::consts::PI;

use crate::lunar::{sun_longitude, time_zone_for};

const NAMES_VI: [&str; 24] = [
    "Xuân phân",
    "Thanh minh",
    "Cốc vũ",
    "Lập hạ",
    "Tiểu mãn",
    "Mang chủng",
    "Hạ chí",
    "Tiểu thử",
    "Đại thử",
    "Lập thu",
    "Xử thử",
    "Bạch lộ",
    "Thu phân",
    "Hàn lộ",
    "Sương giáng",
    "Lập đông",
    "Tiểu tuyết",
    "Đại tuyết",
    "Đông chí",
    "Tiểu hàn",
    "Đại hàn",
    "Lập xuân",
    "Vũ thủy",
    "Kinh trập",
];
const NAMES_HAN: [&str; 24] = [
    "春分", "清明", "穀雨", "立夏", "小滿", "芒種", "夏至", "小暑", "大暑", "立秋", "處暑", "白露",
    "秋分", "寒露", "霜降", "立冬", "小雪", "大雪", "冬至", "小寒", "大寒", "立春", "雨水", "驚蟄",
];

/// Một tiết khí: 0 = Xuân phân (hoàng kinh 0°), mỗi tiết khí cách nhau 15°.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SolarTerm(pub u8);

impl SolarTerm {
    pub fn vi(self) -> &'static str {
        NAMES_VI[self.0 as usize]
    }
    pub fn han(self) -> &'static str {
        NAMES_HAN[self.0 as usize]
    }
}

/// Hoàng kinh của Mặt Trời (độ) vào 0 giờ, giờ địa phương, của ngày `jd`.
fn longitude_at_day_start(jd: i64) -> f64 {
    let tz = time_zone_for(jd);
    sun_longitude(jd as f64 - 0.5 - tz / 24.0) * 180.0 / PI
}

/// Tiết khí đang diễn ra vào đầu ngày `jd`.
pub fn current(jd: i64) -> SolarTerm {
    SolarTerm((longitude_at_day_start(jd) / 15.0).floor() as u8 % 24)
}

/// Tiết khí bắt đầu trong ngày `jd`, nếu có.
pub fn starting_on(jd: i64) -> Option<SolarTerm> {
    let today = current(jd);
    let tomorrow = current(jd + 1);
    (today != tomorrow).then_some(tomorrow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lunar::SolarDate;

    fn term_on(y: i32, m: u32, d: u32) -> Option<&'static str> {
        starting_on(SolarDate::new(y, m, d).jd()).map(SolarTerm::vi)
    }

    #[test]
    fn known_terms_2026() {
        assert_eq!(term_on(2026, 2, 4), Some("Lập xuân"));
        assert_eq!(term_on(2026, 3, 20), Some("Xuân phân"));
        assert_eq!(term_on(2026, 6, 21), Some("Hạ chí"));
        assert_eq!(term_on(2026, 12, 22), Some("Đông chí"));
        assert_eq!(term_on(2026, 12, 21), None);
    }

    #[test]
    fn every_year_has_24_terms() {
        for year in [1900, 1967, 2026, 2100] {
            let start = SolarDate::new(year, 1, 1).jd();
            let end = SolarDate::new(year, 12, 31).jd();
            let count = (start..=end)
                .filter(|&jd| starting_on(jd).is_some())
                .count();
            assert_eq!(count, 24, "năm {year}");
        }
    }
}

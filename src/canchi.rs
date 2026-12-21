//! Can Chi của năm, tháng, ngày và giờ.

use crate::lunar::LunarDate;

const CAN_VI: [&str; 10] = [
    "Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ", "Canh", "Tân", "Nhâm", "Quý",
];
const CAN_HAN: [&str; 10] = ["甲", "乙", "丙", "丁", "戊", "己", "庚", "辛", "壬", "癸"];
const CHI_VI: [&str; 12] = [
    "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi", "Thân", "Dậu", "Tuất", "Hợi",
];
const CHI_HAN: [&str; 12] = [
    "子", "丑", "寅", "卯", "辰", "巳", "午", "未", "申", "酉", "戌", "亥",
];

/// Một Chi (0 = Tý … 11 = Hợi).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chi(pub u8);

impl Chi {
    pub fn vi(self) -> &'static str {
        CHI_VI[self.0 as usize]
    }
    pub fn han(self) -> &'static str {
        CHI_HAN[self.0 as usize]
    }
}

/// Một cặp Can Chi (Can 0 = Giáp … 9 = Quý).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CanChi {
    pub can: u8,
    pub chi: Chi,
}

impl CanChi {
    fn new(can: i64, chi: i64) -> Self {
        Self {
            can: can.rem_euclid(10) as u8,
            chi: Chi(chi.rem_euclid(12) as u8),
        }
    }

    /// Tên tiếng Việt, ví dụ "Kỷ Tỵ".
    pub fn vi(self) -> String {
        format!("{} {}", CAN_VI[self.can as usize], self.chi.vi())
    }

    /// Tên chữ Hán, ví dụ "己巳".
    pub fn han(self) -> String {
        format!("{}{}", CAN_HAN[self.can as usize], self.chi.han())
    }
}

/// Can Chi của năm âm lịch.
pub fn year(lunar_year: i32) -> CanChi {
    let y = lunar_year as i64;
    CanChi::new(y + 6, y + 8)
}

/// Can Chi của tháng âm lịch. Tháng nhuận có cùng Can Chi với tháng thường.
pub fn month(lunar: LunarDate) -> CanChi {
    let (y, m) = (lunar.year as i64, lunar.month as i64);
    CanChi::new(y * 12 + m + 3, m + 1)
}

/// Can Chi của ngày có số ngày Julius `jd`.
pub fn day(jd: i64) -> CanChi {
    CanChi::new(jd + 9, jd + 1)
}

/// Can Chi của giờ `chi` (0 = giờ Tý) trong ngày có số ngày Julius `jd`.
pub fn hour(jd: i64, chi: Chi) -> CanChi {
    CanChi::new((jd - 1) * 2 + chi.0 as i64, chi.0 as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lunar::{SolarDate, solar_to_lunar};

    /// 21/12/2026: ngày Kỷ Tỵ, tháng Canh Tý, năm Bính Ngọ (theo lich.day).
    #[test]
    fn december_21_2026() {
        let date = SolarDate::new(2026, 12, 21);
        let lunar = solar_to_lunar(date);
        assert_eq!(day(date.jd()).vi(), "Kỷ Tỵ");
        assert_eq!(day(date.jd()).han(), "己巳");
        assert_eq!(month(lunar).vi(), "Canh Tý");
        assert_eq!(year(lunar.year).vi(), "Bính Ngọ");
        assert_eq!(year(lunar.year).han(), "丙午");
    }

    #[test]
    fn known_years() {
        assert_eq!(year(1968).vi(), "Mậu Thân");
        assert_eq!(year(2027).vi(), "Đinh Mùi");
        assert_eq!(year(1984).vi(), "Giáp Tý");
    }

    #[test]
    fn first_month_of_year() {
        // Tháng Giêng năm Bính Ngọ 2026 là tháng Canh Dần.
        let lunar = solar_to_lunar(SolarDate::new(2026, 2, 17));
        assert_eq!(month(lunar).vi(), "Canh Dần");
    }

    #[test]
    fn hour_ty_of_day() {
        // Ngày Giáp hoặc Kỷ: giờ Tý là Giáp Tý.
        let jd = SolarDate::new(2026, 12, 21).jd(); // Kỷ Tỵ
        assert_eq!(hour(jd, Chi(0)).vi(), "Giáp Tý");
        assert_eq!(hour(jd, Chi(1)).vi(), "Ất Sửu");
    }
}

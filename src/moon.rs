//! Mặt trăng của một ngày: tuổi trăng, pha trăng và phần trăm được chiếu sáng.
//!
//! - Tuổi trăng là thời gian từ điểm sóc gần nhất trước đó (`lunar::new_moon`).
//! - Pha trăng dựa vào góc giữa Mặt Trăng và Mặt Trời trên hoàng đạo (elongation).
//!   Một ngày có tên pha chính (Trăng mới, Thượng huyền, Trăng tròn, Hạ huyền)
//!   khi góc này đi qua 0°, 90°, 180° hoặc 270° trong ngày đó, theo giờ địa phương.
//!   Các ngày khác có tên pha trung gian, theo góc lúc 12 giờ trưa.

use std::f64::consts::PI;

use crate::lunar::{self, SolarDate};

/// Một trong 8 pha trăng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    New,
    WaxingCrescent,
    FirstQuarter,
    WaxingGibbous,
    Full,
    WaningGibbous,
    LastQuarter,
    WaningCrescent,
}

impl Phase {
    pub fn vi(self) -> &'static str {
        match self {
            Phase::New => "Trăng mới",
            Phase::WaxingCrescent => "Lưỡi liềm đầu tháng",
            Phase::FirstQuarter => "Thượng huyền",
            Phase::WaxingGibbous => "Trăng khuyết đầu tháng",
            Phase::Full => "Trăng tròn",
            Phase::WaningGibbous => "Trăng khuyết cuối tháng",
            Phase::LastQuarter => "Hạ huyền",
            Phase::WaningCrescent => "Lưỡi liềm cuối tháng",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Phase::New => "🌑",
            Phase::WaxingCrescent => "🌒",
            Phase::FirstQuarter => "🌓",
            Phase::WaxingGibbous => "🌔",
            Phase::Full => "🌕",
            Phase::WaningGibbous => "🌖",
            Phase::LastQuarter => "🌗",
            Phase::WaningCrescent => "🌘",
        }
    }
}

/// Mặt trăng của một ngày.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoonInfo {
    pub phase: Phase,
    /// Tuổi trăng lúc 12 giờ trưa, tính bằng ngày.
    pub age: f64,
    /// Phần được chiếu sáng lúc 12 giờ trưa, từ 0 đến 1.
    pub illumination: f64,
    /// Pha chính tiếp theo cần chờ (Trăng tròn hoặc Trăng mới) và số ngày còn lại.
    pub next: (Phase, i64),
}

impl MoonInfo {
    /// Dòng thứ nhất: "🌔 Trăng khuyết đầu tháng · sáng 78%".
    pub fn phase_text(&self) -> String {
        format!(
            "{} {} · sáng {}%",
            self.phase.emoji(),
            self.phase.vi(),
            (self.illumination * 100.0).round() as i64
        )
    }

    /// Dòng thứ hai: "10,3 ngày · trăng tròn sau 4 ngày".
    pub fn age_text(&self) -> String {
        let age = format!("{:.1}", self.age).replace('.', ",");
        let next = match self.next.0 {
            Phase::Full => "trăng tròn",
            _ => "trăng mới",
        };
        format!("{age} ngày · {next} sau {} ngày", self.next.1)
    }
}

fn degrees(x: f64) -> f64 {
    x.rem_euclid(360.0)
}

/// Hoàng kinh của Mặt Trăng (độ) tại thời điểm `jd` (JD, UTC). Các số hạng chính
/// của Meeus, chương 47: sai số vài phút cung, tức vài phút thời gian.
fn moon_longitude(jd: f64) -> f64 {
    let t = (jd - 2_451_545.0) / 36_525.0;
    let r = PI / 180.0;
    let l = 218.316_447_7 + 481_267.881_234_21 * t;
    let d = (297.850_192_1 + 445_267.111_403_4 * t) * r;
    let m = (357.529_109_2 + 35_999.050_290_9 * t) * r;
    let mp = (134.963_396_4 + 477_198.867_505_5 * t) * r;
    let f = (93.272_095_0 + 483_202.017_523_3 * t) * r;
    let terms = 6.288_774 * mp.sin()
        + 1.274_027 * (2.0 * d - mp).sin()
        + 0.658_314 * (2.0 * d).sin()
        + 0.213_618 * (2.0 * mp).sin()
        - 0.185_116 * m.sin()
        - 0.114_332 * (2.0 * f).sin()
        + 0.058_793 * (2.0 * d - 2.0 * mp).sin()
        + 0.057_066 * (2.0 * d - m - mp).sin()
        + 0.053_322 * (2.0 * d + mp).sin()
        + 0.045_758 * (2.0 * d - m).sin()
        - 0.040_923 * (m - mp).sin()
        - 0.034_720 * d.sin()
        - 0.030_383 * (m + mp).sin();
    degrees(l + terms)
}

/// Góc giữa Mặt Trăng và Mặt Trời trên hoàng đạo (độ, 0..360) tại `jd`.
fn elongation(jd: f64) -> f64 {
    degrees(moon_longitude(jd) - lunar::sun_longitude(jd).to_degrees())
}

/// Thời điểm (JD, UTC) bắt đầu ngày `date` theo giờ địa phương.
fn day_start(date: SolarDate) -> f64 {
    let jdn = date.jd();
    jdn as f64 - 0.5 - lunar::time_zone_for(jdn) / 24.0
}

/// Pha chính mà ngày `date` chứa, nếu có.
fn principal_phase(date: SolarDate) -> Option<Phase> {
    let start = day_start(date);
    let e0 = elongation(start);
    let moved = degrees(elongation(start + 1.0) - e0);
    [
        (0.0, Phase::New),
        (90.0, Phase::FirstQuarter),
        (180.0, Phase::Full),
        (270.0, Phase::LastQuarter),
    ]
    .into_iter()
    .find(|&(target, _)| degrees(target - e0) < moved)
    .map(|(_, phase)| phase)
}

/// Tuổi trăng (ngày) tại `jd`: thời gian từ điểm sóc gần nhất trước đó.
fn age_at(jd: f64) -> f64 {
    let mut k = ((jd - 2_415_021.076_998_695) / 29.530_588_853).floor() as i64;
    while lunar::new_moon(k) > jd {
        k -= 1;
    }
    while lunar::new_moon(k + 1) <= jd {
        k += 1;
    }
    jd - lunar::new_moon(k)
}

/// Mặt trăng của ngày `date`.
pub fn moon_info(date: SolarDate) -> MoonInfo {
    let noon = day_start(date) + 0.5;
    let e = elongation(noon);
    let phase = principal_phase(date).unwrap_or(match e {
        e if e < 90.0 => Phase::WaxingCrescent,
        e if e < 180.0 => Phase::WaxingGibbous,
        e if e < 270.0 => Phase::WaningGibbous,
        _ => Phase::WaningCrescent,
    });
    // Từ trăng mới đến trước trăng tròn: chờ trăng tròn. Từ trăng tròn: chờ trăng mới.
    let waiting = match phase {
        Phase::New | Phase::WaxingCrescent | Phase::FirstQuarter | Phase::WaxingGibbous => {
            Phase::Full
        }
        _ => Phase::New,
    };
    let days = (1..=31)
        .find(|&n| principal_phase(SolarDate::from_jd(date.jd() + n)) == Some(waiting))
        .unwrap_or(0);
    MoonInfo {
        phase,
        age: age_at(noon),
        illumination: (1.0 - e.to_radians().cos()) / 2.0,
        next: (waiting, days),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phase_on(y: i32, m: u32, d: u32) -> Phase {
        moon_info(SolarDate::new(y, m, d)).phase
    }

    #[test]
    fn principal_phases_fall_on_the_right_local_day() {
        // Trăng mới 08/04/2024 18:21 UTC = 09/04 01:21 giờ Việt Nam.
        assert_eq!(phase_on(2024, 4, 9), Phase::New);
        assert_ne!(phase_on(2024, 4, 8), Phase::New);
        // Trăng tròn 18/09/2024 02:34 UTC = 09:34 giờ Việt Nam.
        assert_eq!(phase_on(2024, 9, 18), Phase::Full);
        assert_ne!(phase_on(2024, 9, 17), Phase::Full);
        assert_ne!(phase_on(2024, 9, 19), Phase::Full);
        // Thượng huyền 11/09/2024 06:05 UTC; Hạ huyền 24/09/2024 18:49 UTC = 25/09.
        assert_eq!(phase_on(2024, 9, 11), Phase::FirstQuarter);
        assert_eq!(phase_on(2024, 9, 25), Phase::LastQuarter);
    }

    #[test]
    fn intermediate_phases_and_numbers() {
        let info = moon_info(SolarDate::new(2024, 9, 14));
        assert_eq!(info.phase, Phase::WaxingGibbous);
        assert!(info.illumination > 0.6 && info.illumination < 0.95);
        assert!(info.age > 10.0 && info.age < 12.0);
        assert_eq!(info.next, (Phase::Full, 4));
        assert_eq!(
            moon_info(SolarDate::new(2024, 9, 20)).phase,
            Phase::WaningGibbous
        );
        assert_eq!(
            moon_info(SolarDate::new(2024, 9, 5)).phase,
            Phase::WaxingCrescent
        );
        assert_eq!(
            moon_info(SolarDate::new(2024, 9, 28)).phase,
            Phase::WaningCrescent
        );
        // Ngày trăng tròn: chờ trăng mới (02/10/2024 18:49 UTC = 03/10 giờ Việt Nam).
        let full = moon_info(SolarDate::new(2024, 9, 18));
        assert_eq!(full.next, (Phase::New, 15));
        assert!(full.illumination > 0.99);
        assert!(full.age_text().contains("trăng mới sau 15 ngày"));
    }

    #[test]
    fn age_resets_at_new_moon() {
        let before = moon_info(SolarDate::new(2024, 4, 8)).age;
        let after = moon_info(SolarDate::new(2024, 4, 9)).age;
        assert!(before > 28.0 && after < 1.0, "{before} {after}");
    }

    #[test]
    fn principal_phases_repeat_every_29_or_30_days() {
        // Mỗi pha chính có đúng một ngày trong mỗi chu kỳ, cách nhau 29 hoặc 30 ngày.
        for phase in [
            Phase::New,
            Phase::FirstQuarter,
            Phase::Full,
            Phase::LastQuarter,
        ] {
            let mut last: Option<i64> = None;
            let start = SolarDate::new(1900, 1, 1).jd();
            let end = SolarDate::new(2100, 12, 31).jd();
            for jd in start..=end {
                if principal_phase(SolarDate::from_jd(jd)) == Some(phase) {
                    if let Some(prev) = last {
                        assert!(matches!(jd - prev, 29 | 30), "{phase:?} {prev} → {jd}");
                    }
                    last = Some(jd);
                }
            }
        }
    }
}

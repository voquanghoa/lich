//! Xem ngày: hoàng đạo, Trực, Nhị thập bát tú, tuổi xung, Tam nương, Nguyệt kỵ,
//! giờ hoàng đạo, việc nên làm và việc kiêng.
//!
//! Mọi thông tin ở đây theo quan niệm dân gian, chỉ để tham khảo.
//!
//! Tháng dùng để tính thần trực nhật và Trực là **tháng âm**, giống lich.day.
//! Sách xưa (Ngọc Hạp) tính Trực theo tháng tiết khí, nên một số trang lịch khác
//! cho Trực khác ở những ngày gần ranh giới tiết khí.

use crate::canchi::{self, CanChi, Chi};
use crate::lunar::{LunarDate, SolarDate, solar_to_lunar};
use crate::sao::Sao;
use crate::solar_term::{self, SolarTerm};

/// 12 thần trực nhật, bắt đầu từ Thanh Long.
const THAN: [(&str, bool); 12] = [
    ("Thanh Long", true),
    ("Minh Đường", true),
    ("Thiên Hình", false),
    ("Chu Tước", false),
    ("Kim Quỹ", true),
    ("Kim Đường", true),
    ("Bạch Hổ", false),
    ("Ngọc Đường", true),
    ("Thiên Lao", false),
    ("Huyền Vũ", false),
    ("Tư Mệnh", true),
    ("Câu Trận", false),
];

/// Mức tốt xấu theo quan niệm dân gian.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rating {
    Tot,
    Binh,
    Xau,
}

/// 12 Trực: tên, chữ Hán, mức tốt xấu, việc nên làm, việc kiêng.
/// Nguồn: tổng hợp từ khamphalichsu.com, dungquangha.com, phongthuyminhviet.com
/// (các nguồn không hoàn toàn giống nhau). Chỉ để tham khảo.
type TrucEntry = (
    &'static str,
    &'static str,
    Rating,
    &'static [&'static str],
    &'static [&'static str],
);

const TRUC: [TrucEntry; 12] = [
    (
        "Kiến",
        "建",
        Rating::Tot,
        &[
            "xuất hành",
            "cưới hỏi",
            "khai trương",
            "nhập trạch",
            "thi cử",
            "trồng cây",
        ],
        &["động thổ", "xây cất", "đào giếng", "an táng"],
    ),
    (
        "Trừ",
        "除",
        Rating::Tot,
        &["tẩy uế", "dọn dẹp", "bỏ cũ", "chữa bệnh"],
        &["cưới hỏi", "nhậm chức", "khai trương"],
    ),
    (
        "Mãn",
        "滿",
        Rating::Binh,
        &["cúng tế", "cầu tài", "cầu phúc", "ký kết"],
        &[
            "nhậm chức",
            "kiện tụng",
            "cưới hỏi",
            "động thổ",
            "an táng",
            "nhập trạch",
        ],
    ),
    (
        "Bình",
        "平",
        Rating::Binh,
        &["sửa đường", "san lấp", "sửa nhỏ", "giao thương"],
        &["kiện tụng", "gieo mạ"],
    ),
    (
        "Định",
        "定",
        Rating::Tot,
        &[
            "giao dịch",
            "ký kết",
            "đính hôn",
            "hội họp",
            "tiệc tùng",
            "cầu tài",
        ],
        &["kiện tụng", "chữa bệnh", "đi thuyền"],
    ),
    (
        "Chấp",
        "執",
        Rating::Xau,
        &["khởi công", "tu sửa", "lập khế ước", "trồng trọt"],
        &["dời nhà", "xuất hành xa", "khai trương", "xuất tiền"],
    ),
    (
        "Phá",
        "破",
        Rating::Xau,
        &["phá dỡ nhà", "chữa bệnh", "bỏ đồ cũ"],
        &["cưới hỏi", "động thổ", "khai trương", "việc lớn"],
    ),
    (
        "Nguy",
        "危",
        Rating::Xau,
        &["cúng sao giải hạn", "đi chùa"],
        &[
            "đi thuyền",
            "leo núi",
            "xuất hành xa",
            "nhập trạch",
            "cưới hỏi",
        ],
    ),
    (
        "Thành",
        "成",
        Rating::Tot,
        &[
            "khai trương",
            "cưới hỏi",
            "nhập học",
            "nhập trạch",
            "nhậm chức",
            "động thổ",
            "xuất hành",
        ],
        &["kiện tụng"],
    ),
    (
        "Thu",
        "收",
        Rating::Binh,
        &["thu tiền", "thu hoạch", "nhập kho", "đòi nợ"],
        &["khởi công", "xuất hành", "an táng", "chữa bệnh", "dời nhà"],
    ),
    (
        "Khai",
        "開",
        Rating::Tot,
        &[
            "khai trương",
            "cưới hỏi",
            "nhập trạch",
            "nhập học",
            "cầu tài",
            "buôn bán",
        ],
        &["an táng", "động thổ", "chặt cây", "săn bắn"],
    ),
    (
        "Bế",
        "閉",
        Rating::Xau,
        &["đắp đê", "lấp hố", "xây vá tường"],
        &[
            "khai trương",
            "cưới hỏi",
            "xây nhà",
            "xuất hành",
            "nhậm chức",
        ],
    ),
];

/// Một trong 12 thần trực nhật (0 = Thanh Long).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Than(pub u8);

impl Than {
    pub fn name(self) -> &'static str {
        THAN[self.0 as usize].0
    }
    /// Thần hoàng đạo (tốt) hay hắc đạo (xấu).
    pub fn is_hoang_dao(self) -> bool {
        THAN[self.0 as usize].1
    }
}

/// Một trong 12 Trực (0 = Kiến).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Truc(pub u8);

impl Truc {
    fn entry(self) -> &'static TrucEntry {
        &TRUC[self.0 as usize]
    }
    pub fn vi(self) -> &'static str {
        self.entry().0
    }
    pub fn han(self) -> &'static str {
        self.entry().1
    }
    pub fn rating(self) -> Rating {
        self.entry().2
    }
    pub fn nen(self) -> &'static [&'static str] {
        self.entry().3
    }
    pub fn kieng(self) -> &'static [&'static str] {
        self.entry().4
    }
}

/// Một giờ hoàng đạo: Chi của giờ và khung giờ (giờ bắt đầu, giờ kết thúc).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GioHoangDao {
    pub chi: Chi,
    pub can_chi: CanChi,
    pub start_hour: u8,
    pub end_hour: u8,
}

/// Thông tin xem ngày của một ngày dương lịch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayInfo {
    pub date: SolarDate,
    pub lunar: LunarDate,
    pub can_chi_day: CanChi,
    pub can_chi_month: CanChi,
    pub can_chi_year: CanChi,
    pub than: Than,
    pub truc: Truc,
    pub tuoi_xung: Chi,
    pub tam_nuong: bool,
    pub nguyet_ky: bool,
    pub gio_hoang_dao: [GioHoangDao; 6],
    /// Tiết khí bắt đầu trong ngày, nếu có.
    pub tiet_khi_start: Option<SolarTerm>,
    /// Tiết khí đang diễn ra vào đầu ngày.
    pub tiet_khi: SolarTerm,
    /// Sao của ngày trong Nhị thập bát tú.
    pub sao: Sao,
}

/// Chi bắt đầu của Thanh Long, theo Chi của tháng (cho ngày) hoặc của ngày (cho giờ).
/// Dần/Thân → Tý, Mão/Dậu → Dần, Thìn/Tuất → Thìn, Tỵ/Hợi → Ngọ, Ngọ/Tý → Thân, Mùi/Sửu → Tuất.
fn thanh_long_start(chi: Chi) -> u8 {
    ((chi.0 + 12 - 2) % 6) * 2
}

fn than_of(base: Chi, chi: Chi) -> Than {
    Than((chi.0 + 12 - thanh_long_start(base)) % 12)
}

/// Thông tin xem ngày của `date`.
pub fn day_info(date: SolarDate) -> DayInfo {
    let jd = date.jd();
    let lunar = solar_to_lunar(date);
    let can_chi_day = canchi::day(jd);
    let can_chi_month = canchi::month(lunar);
    let day_chi = can_chi_day.chi;
    let month_chi = can_chi_month.chi;

    let mut gio = (0..12u8)
        .map(Chi)
        .filter(|&h| than_of(day_chi, h).is_hoang_dao())
        .map(|chi| GioHoangDao {
            chi,
            can_chi: canchi::hour(jd, chi),
            start_hour: (chi.0 * 2 + 23) % 24,
            end_hour: chi.0 * 2 + 1,
        });
    let gio_hoang_dao = std::array::from_fn(|_| gio.next().expect("luôn có 6 giờ hoàng đạo"));

    DayInfo {
        date,
        lunar,
        can_chi_day,
        can_chi_month,
        can_chi_year: canchi::year(lunar.year),
        than: than_of(month_chi, day_chi),
        truc: Truc((day_chi.0 + 12 - month_chi.0) % 12),
        tuoi_xung: Chi((day_chi.0 + 6) % 12),
        tam_nuong: matches!(lunar.day, 3 | 7 | 13 | 18 | 22 | 27),
        nguyet_ky: matches!(lunar.day, 5 | 14 | 23),
        gio_hoang_dao,
        tiet_khi_start: solar_term::starting_on(jd),
        tiet_khi: solar_term::current(jd),
        sao: Sao::of_day(jd),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gio(info: &DayInfo) -> Vec<&'static str> {
        info.gio_hoang_dao.iter().map(|g| g.chi.vi()).collect()
    }

    /// Dữ liệu từ lich.day/YYYYMMDD (đọc ngày 21/12/2026).
    #[test]
    fn matches_lich_day() {
        // (ngày, hoàng đạo, Trực, tuổi xung, Tam nương, giờ hoàng đạo)
        type Case = (
            (i32, u32, u32),
            bool,
            &'static str,
            &'static str,
            bool,
            [&'static str; 6],
        );
        let cases: [Case; 5] = [
            (
                (2026, 12, 21),
                false,
                "Chấp",
                "Hợi",
                true,
                ["Sửu", "Thìn", "Ngọ", "Mùi", "Tuất", "Hợi"],
            ),
            (
                (2027, 1, 6),
                true,
                "Thu",
                "Mão",
                false,
                ["Tý", "Dần", "Mão", "Ngọ", "Mùi", "Dậu"],
            ),
            (
                (2027, 1, 7),
                false,
                "Khai",
                "Thìn",
                false,
                ["Dần", "Thìn", "Tỵ", "Thân", "Dậu", "Hợi"],
            ),
            (
                (2026, 2, 4),
                false,
                "Thành",
                "Mão",
                false,
                ["Tý", "Dần", "Mão", "Ngọ", "Mùi", "Dậu"],
            ),
            (
                (2026, 6, 20),
                true,
                "Nguy",
                "Mùi",
                false,
                ["Dần", "Mão", "Tỵ", "Thân", "Tuất", "Hợi"],
            ),
        ];
        for ((y, m, d), hoang_dao, truc, xung, tam_nuong, gio_hd) in cases {
            let info = day_info(SolarDate::new(y, m, d));
            let at = format!("{d}/{m}/{y}");
            assert_eq!(info.than.is_hoang_dao(), hoang_dao, "hoàng đạo {at}");
            assert_eq!(info.truc.vi(), truc, "Trực {at}");
            assert_eq!(info.tuoi_xung.vi(), xung, "tuổi xung {at}");
            assert_eq!(info.tam_nuong, tam_nuong, "Tam nương {at}");
            assert_eq!(gio(&info), gio_hd, "giờ hoàng đạo {at}");
        }
    }

    #[test]
    fn hour_ranges() {
        let info = day_info(SolarDate::new(2027, 1, 6));
        let ty = info.gio_hoang_dao[0];
        assert_eq!((ty.chi.vi(), ty.start_hour, ty.end_hour), ("Tý", 23, 1));
        let dau = info.gio_hoang_dao[5];
        assert_eq!(
            (dau.chi.vi(), dau.start_hour, dau.end_hour),
            ("Dậu", 17, 19)
        );
    }

    #[test]
    fn than_name() {
        // 21/12/2026: tháng Tý, ngày Tỵ → Huyền Vũ (hắc đạo).
        assert_eq!(
            day_info(SolarDate::new(2026, 12, 21)).than.name(),
            "Huyền Vũ"
        );
    }
}

//! Nhị thập bát tú (28 sao), theo Ngọc Hạp Thông Thư (bản lịch vạn sự).
//!
//! Nguồn: <https://blogdacthoi.blogspot.com/2015/07/nhi-thap-bat-tu.html>.
//! Mốc tính: 01/01/2025 là sao Sâm, 10/02/2024 là sao Đê (xemlicham.com, baohatinh.vn).
//! Chỉ để tham khảo.

/// Tên, chữ Hán, tên đầy đủ, tốt (true) hay xấu, việc nên làm, việc kiêng.
type Entry = (
    &'static str,
    &'static str,
    &'static str,
    bool,
    &'static [&'static str],
    &'static [&'static str],
);

const SAO: [Entry; 28] = [
    (
        "Giác",
        "角",
        "Giác Mộc Giao",
        true,
        &["cưới hỏi", "buôn bán", "thi cử", "động thổ", "may áo"],
        &["an táng", "sửa mộ"],
    ),
    (
        "Cang",
        "亢",
        "Cang Kim Long",
        false,
        &["may mặc"],
        &["an táng", "cưới hỏi", "kiện tụng", "xây nhà"],
    ),
    (
        "Đê",
        "氐",
        "Đê Thổ Lạc",
        false,
        &[],
        &["xây dựng", "an táng", "cưới hỏi", "đi thuyền"],
    ),
    (
        "Phòng",
        "房",
        "Phòng Nhật Thố",
        true,
        &["xây dựng", "cưới hỏi", "xuất hành", "đi thuyền", "cắt áo"],
        &[],
    ),
    (
        "Tâm",
        "心",
        "Tâm Nguyệt Hồ",
        false,
        &[],
        &[
            "xây dựng",
            "cưới hỏi",
            "an táng",
            "đóng giường",
            "kiện tụng",
        ],
    ),
    (
        "Vĩ",
        "尾",
        "Vĩ Hỏa Hổ",
        true,
        &["an táng", "cưới hỏi", "đào giếng", "khai mương", "xây dựng"],
        &["đóng giường", "đi thuyền"],
    ),
    (
        "Cơ",
        "箕",
        "Cơ Thủy Báo",
        true,
        &["an táng", "sửa mộ", "trổ cửa", "khai mương", "xây dựng"],
        &["đóng giường", "đi thuyền"],
    ),
    (
        "Đẩu",
        "斗",
        "Đẩu Mộc Giải",
        true,
        &[
            "sửa mộ",
            "trổ cửa",
            "khai mương",
            "may mặc",
            "cầu công danh",
        ],
        &["đi thuyền"],
    ),
    (
        "Ngưu",
        "牛",
        "Ngưu Kim Ngưu",
        false,
        &["đi thuyền", "may mặc"],
        &["xây dựng", "cưới hỏi", "trổ cửa", "khai mương", "xuất hành"],
    ),
    (
        "Nữ",
        "女",
        "Nữ Thổ Bức",
        false,
        &["may mặc"],
        &["trổ cửa", "khai mương", "an táng", "kiện tụng"],
    ),
    (
        "Hư",
        "虛",
        "Hư Nhật Thử",
        false,
        &[],
        &[
            "xây dựng",
            "cưới hỏi",
            "trổ cửa",
            "khai mương",
            "khai trương",
        ],
    ),
    (
        "Nguy",
        "危",
        "Nguy Nguyệt Yến",
        false,
        &["an táng", "đóng giường"],
        &[
            "xây nhà",
            "trổ cửa",
            "gác đòn dông",
            "khai mương",
            "đi thuyền",
        ],
    ),
    (
        "Thất",
        "室",
        "Thất Hỏa Trư",
        true,
        &[
            "xây dựng",
            "cưới hỏi",
            "an táng",
            "trổ cửa",
            "khai mương",
            "đi thuyền",
        ],
        &[],
    ),
    (
        "Bích",
        "壁",
        "Bích Thủy Du",
        true,
        &["xây dựng", "cưới hỏi", "an táng"],
        &[],
    ),
    (
        "Khuê",
        "奎",
        "Khuê Mộc Lang",
        false,
        &["xây phòng", "nhập học", "cầu công danh", "may mặc"],
        &[
            "an táng",
            "khai trương",
            "trổ cửa",
            "đào giếng",
            "kiện tụng",
        ],
    ),
    (
        "Lâu",
        "婁",
        "Lâu Kim Cẩu",
        true,
        &[
            "dựng cột",
            "xây dựng",
            "cưới hỏi",
            "trổ cửa",
            "khai mương",
            "may mặc",
        ],
        &["đóng giường", "đi thuyền"],
    ),
    (
        "Vị",
        "胃",
        "Vị Thổ Trĩ",
        true,
        &["xây dựng", "cưới hỏi", "an táng", "gieo trồng"],
        &["đi thuyền"],
    ),
    (
        "Mão",
        "昴",
        "Mão Nhật Kê",
        false,
        &["xây dựng"],
        &["an táng", "cưới hỏi", "trổ cửa", "xuất hành", "đóng giường"],
    ),
    (
        "Tất",
        "畢",
        "Tất Nguyệt Ô",
        true,
        &[
            "an táng",
            "cưới hỏi",
            "đào giếng",
            "nhập học",
            "xây nhà",
            "làm cầu",
        ],
        &["đi thuyền"],
    ),
    (
        "Chủy",
        "觜",
        "Chủy Hỏa Hầu",
        false,
        &[],
        &["an táng", "sửa mộ", "đóng thọ", "xây dựng"],
    ),
    (
        "Sâm",
        "參",
        "Sâm Thủy Viên",
        true,
        &[
            "xây dựng",
            "trổ cửa",
            "nhập học",
            "đi thuyền",
            "khai mương",
            "xuất hành",
        ],
        &["cưới hỏi", "an táng", "đóng giường", "kết bạn"],
    ),
    (
        "Tỉnh",
        "井",
        "Tỉnh Mộc Hãn",
        true,
        &[
            "xây dựng",
            "trổ cửa",
            "khai mương",
            "nhậm chức",
            "nhập học",
            "đi thuyền",
        ],
        &["an táng", "sửa mộ", "đóng thọ"],
    ),
    (
        "Quỷ",
        "鬼",
        "Quỷ Kim Dương",
        false,
        &["an táng", "may mặc"],
        &[
            "xây dựng",
            "cưới hỏi",
            "trổ cửa",
            "khai mương",
            "đào giếng",
            "dựng cột",
        ],
    ),
    (
        "Liễu",
        "柳",
        "Liễu Thổ Chương",
        false,
        &[],
        &["an táng", "xây mộ", "trổ cửa", "khai mương"],
    ),
    (
        "Tinh",
        "星",
        "Tinh Nhật Mã",
        false,
        &["xây phòng mới"],
        &["an táng", "cưới hỏi", "khai mương"],
    ),
    (
        "Trương",
        "張",
        "Trương Nguyệt Lộc",
        true,
        &[
            "xây dựng",
            "cưới hỏi",
            "an táng",
            "làm ruộng",
            "khai trương",
        ],
        &["sửa thuyền", "hạ thủy thuyền"],
    ),
    (
        "Dực",
        "翼",
        "Dực Hỏa Xà",
        false,
        &["may mặc"],
        &["an táng", "cưới hỏi", "xây dựng", "khai mương"],
    ),
    (
        "Chẩn",
        "軫",
        "Chẩn Thủy Dẫn",
        true,
        &["xây dựng", "an táng", "cưới hỏi", "nhập học", "mua ruộng"],
        &["đi thuyền"],
    ),
];

/// Một sao trong Nhị thập bát tú (0 = Giác … 27 = Chẩn).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sao(pub u8);

impl Sao {
    /// Sao của ngày có số ngày Julius `jd`.
    pub fn of_day(jd: i64) -> Self {
        Sao((jd + 11).rem_euclid(28) as u8)
    }
    fn entry(self) -> &'static Entry {
        &SAO[self.0 as usize]
    }
    pub fn vi(self) -> &'static str {
        self.entry().0
    }
    pub fn han(self) -> &'static str {
        self.entry().1
    }
    /// Tên đầy đủ, ví dụ "Giác Mộc Giao".
    pub fn full_name(self) -> &'static str {
        self.entry().2
    }
    pub fn is_good(self) -> bool {
        self.entry().3
    }
    pub fn nen(self) -> &'static [&'static str] {
        self.entry().4
    }
    pub fn kieng(self) -> &'static [&'static str] {
        self.entry().5
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lunar::SolarDate;

    #[test]
    fn anchors() {
        assert_eq!(Sao::of_day(SolarDate::new(2025, 1, 1).jd()).vi(), "Sâm");
        assert_eq!(Sao::of_day(SolarDate::new(2024, 2, 10).jd()).vi(), "Đê");
    }

    /// Thất diệu: Mộc = Thứ Năm, Kim = Thứ Sáu, Thổ = Thứ Bảy, Nhật = Chủ nhật,
    /// Nguyệt = Thứ Hai, Hỏa = Thứ Ba, Thủy = Thứ Tư.
    #[test]
    fn element_matches_weekday() {
        // jd % 7: 0 = Thứ Hai … 6 = Chủ nhật.
        let by_weekday = ["Nguyệt", "Hỏa", "Thủy", "Mộc", "Kim", "Thổ", "Nhật"];
        let start = SolarDate::new(2026, 1, 1).jd();
        for jd in start..start + 400 {
            let sao = Sao::of_day(jd);
            let element = by_weekday[jd.rem_euclid(7) as usize];
            assert!(
                sao.full_name().contains(element),
                "{} vào ngày jd {jd}",
                sao.full_name()
            );
        }
    }
}

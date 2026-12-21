//! Màu của theme: đọc từ chuỗi, đổi sang ratatui hoặc mã ANSI.

use ratatui::style::Color;

/// Một màu trong theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colour {
    /// Màu mặc định của terminal.
    Default,
    /// Một trong 16 màu ANSI (0 = đen … 15 = trắng sáng).
    Ansi(u8),
    Rgb(u8, u8, u8),
}

/// Terminal có hỗ trợ truecolor không.
pub fn truecolor_supported() -> bool {
    let colorterm = std::env::var("COLORTERM").unwrap_or_default();
    // Windows Terminal hỗ trợ truecolor nhưng không đặt COLORTERM.
    matches!(colorterm.as_str(), "truecolor" | "24bit") || std::env::var_os("WT_SESSION").is_some()
}

impl Colour {
    /// Đọc một màu: "#rrggbb", "#rgb", tên màu ANSI, hoặc "fg"/"bg"/"default".
    /// Chuỗi không hợp lệ cho màu mặc định.
    pub fn parse(text: &str) -> Self {
        let text = text.trim();
        if let Some(hex) = text.strip_prefix('#') {
            return parse_hex(hex).unwrap_or(Colour::Default);
        }
        let index = match text.to_ascii_lowercase().as_str() {
            "black" => 0,
            "red" => 1,
            "green" => 2,
            "yellow" => 3,
            "blue" => 4,
            "magenta" => 5,
            "cyan" => 6,
            "white" | "lightgrey" | "lightgray" => 7,
            "lightblack" | "brightblack" | "grey" | "gray" => 8,
            "lightred" | "brightred" => 9,
            "lightgreen" | "brightgreen" => 10,
            "lightyellow" | "brightyellow" => 11,
            "lightblue" | "brightblue" => 12,
            "lightmagenta" | "brightmagenta" => 13,
            "lightcyan" | "brightcyan" => 14,
            "lightwhite" | "brightwhite" => 15,
            _ => return Colour::Default,
        };
        Colour::Ansi(index)
    }

    /// Màu ratatui. Không có truecolor thì màu RGB được làm tròn về bảng 256 màu.
    pub fn to_ratatui(self, truecolor: bool) -> Color {
        match self {
            Colour::Default => Color::Reset,
            Colour::Ansi(i) => ansi_color(i),
            Colour::Rgb(r, g, b) if truecolor => Color::Rgb(r, g, b),
            Colour::Rgb(r, g, b) => Color::Indexed(nearest_256(r, g, b)),
        }
    }

    /// Tham số SGR của màu chữ (`background = false`) hoặc màu nền.
    pub fn sgr(self, background: bool, truecolor: bool) -> String {
        let base = if background { 40 } else { 30 };
        match self {
            Colour::Default => format!("{}", base + 9),
            Colour::Ansi(i) if i < 8 => format!("{}", base + i as u32),
            Colour::Ansi(i) => format!("{}", base + 60 + (i as u32 - 8)),
            Colour::Rgb(r, g, b) if truecolor => format!("{};2;{r};{g};{b}", base + 8),
            Colour::Rgb(r, g, b) => format!("{};5;{}", base + 8, nearest_256(r, g, b)),
        }
    }
}

fn parse_hex(hex: &str) -> Option<Colour> {
    let digits: Vec<u8> = hex
        .chars()
        .map(|c| c.to_digit(16).map(|d| d as u8))
        .collect::<Option<_>>()?;
    match digits.as_slice() {
        [r, g, b] => Some(Colour::Rgb(r * 17, g * 17, b * 17)),
        [r1, r2, g1, g2, b1, b2] => Some(Colour::Rgb(r1 * 16 + r2, g1 * 16 + g2, b1 * 16 + b2)),
        _ => None,
    }
}

fn ansi_color(i: u8) -> Color {
    const COLORS: [Color; 16] = [
        Color::Black,
        Color::Red,
        Color::Green,
        Color::Yellow,
        Color::Blue,
        Color::Magenta,
        Color::Cyan,
        Color::Gray,
        Color::DarkGray,
        Color::LightRed,
        Color::LightGreen,
        Color::LightYellow,
        Color::LightBlue,
        Color::LightMagenta,
        Color::LightCyan,
        Color::White,
    ];
    COLORS[(i & 15) as usize]
}

/// Màu gần nhất trong bảng xterm-256 (khối 6×6×6 và dải xám, chỉ số 16–255).
fn nearest_256(r: u8, g: u8, b: u8) -> u8 {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let distance = |c: [u8; 3]| {
        let d = |a: u8, b: u8| (a as i32 - b as i32).pow(2);
        d(c[0], r) + d(c[1], g) + d(c[2], b)
    };
    let cube = (0..216u16).map(|i| {
        let c = [
            LEVELS[(i / 36) as usize],
            LEVELS[(i / 6 % 6) as usize],
            LEVELS[(i % 6) as usize],
        ];
        (16 + i, c)
    });
    let grey = (0..24u16).map(|i| {
        let v = (8 + i * 10) as u8;
        (232 + i, [v, v, v])
    });
    cube.chain(grey)
        .min_by_key(|&(_, c)| distance(c))
        .map(|(i, _)| i as u8)
        .unwrap_or(16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_colours() {
        assert_eq!(Colour::parse("#a537fd"), Colour::Rgb(0xa5, 0x37, 0xfd));
        assert_eq!(Colour::parse("#fff"), Colour::Rgb(255, 255, 255));
        assert_eq!(Colour::parse("red"), Colour::Ansi(1));
        assert_eq!(Colour::parse("brightblue"), Colour::Ansi(12));
        assert_eq!(Colour::parse("fg"), Colour::Default);
        assert_eq!(Colour::parse("#zzzzzz"), Colour::Default);
    }

    #[test]
    fn rounds_to_256_without_truecolor() {
        assert_eq!(
            Colour::Rgb(255, 0, 0).to_ratatui(false),
            Color::Indexed(196)
        );
        assert_eq!(
            Colour::Rgb(128, 128, 128).to_ratatui(false),
            Color::Indexed(244)
        );
        assert_eq!(Colour::Rgb(1, 2, 3).to_ratatui(true), Color::Rgb(1, 2, 3));
    }

    #[test]
    fn sgr_codes() {
        assert_eq!(Colour::Default.sgr(false, true), "39");
        assert_eq!(Colour::Ansi(1).sgr(false, true), "31");
        assert_eq!(Colour::Ansi(9).sgr(true, true), "101");
        assert_eq!(Colour::Rgb(1, 2, 3).sgr(false, true), "38;2;1;2;3");
        assert_eq!(Colour::Rgb(255, 0, 0).sgr(true, false), "48;5;196");
    }
}

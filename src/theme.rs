//! Theme: 29 theme JSON của vtop2 (định dạng vtop/blessed), thêm các màu tùy chọn cho lịch.
//!
//! Một theme có thể có object `calendar` với các trường tùy chọn:
//! `saturday`, `sunday`, `lunar`, `special` (màu chữ), và `today`, `selected`,
//! `button`, `button_hover` (`{ "fg", "bg" }`). Trường không có được suy ra từ 10 màu
//! của vtop.

use serde::Deserialize;

use crate::colour::Colour;

/// Màu mặc định của Thứ Bảy: xanh dương dịu, để chỉ Chủ nhật và ngày nghỉ có màu ấm.
const DEFAULT_SATURDAY: Colour = Colour::Rgb(0x7a, 0xa2, 0xf7);
/// Màu mặc định của Chủ nhật và ngày nghỉ: cam san hô, dịu mắt hơn màu đỏ ANSI.
const DEFAULT_SUNDAY: Colour = Colour::Rgb(0xf7, 0x8c, 0x6c);

/// Theme mặc định.
pub const DEFAULT_THEME: &str = "parallax";

const THEMES: [(&str, &str); 29] = [
    ("acid", include_str!("../themes/acid.json")),
    ("amber", include_str!("../themes/amber.json")),
    ("becca", include_str!("../themes/becca.json")),
    ("blueprint", include_str!("../themes/blueprint.json")),
    ("brew", include_str!("../themes/brew.json")),
    ("candy", include_str!("../themes/candy.json")),
    ("certs", include_str!("../themes/certs.json")),
    ("champagne", include_str!("../themes/champagne.json")),
    ("citrus", include_str!("../themes/citrus.json")),
    ("dark", include_str!("../themes/dark.json")),
    ("deep-sea", include_str!("../themes/deep-sea.json")),
    ("emerald", include_str!("../themes/emerald.json")),
    ("gooey", include_str!("../themes/gooey.json")),
    ("gruvbox", include_str!("../themes/gruvbox.json")),
    ("matrix", include_str!("../themes/matrix.json")),
    ("mono", include_str!("../themes/mono.json")),
    ("monokai", include_str!("../themes/monokai.json")),
    ("nord", include_str!("../themes/nord.json")),
    ("parallax", include_str!("../themes/parallax.json")),
    ("prism", include_str!("../themes/prism.json")),
    ("rose-gold", include_str!("../themes/rose-gold.json")),
    ("sage", include_str!("../themes/sage.json")),
    ("sandstone", include_str!("../themes/sandstone.json")),
    ("seti", include_str!("../themes/seti.json")),
    ("slate", include_str!("../themes/slate.json")),
    ("synthwave", include_str!("../themes/synthwave.json")),
    ("tropical", include_str!("../themes/tropical.json")),
    ("velvet", include_str!("../themes/velvet.json")),
    ("wizard", include_str!("../themes/wizard.json")),
];

#[derive(Deserialize, Default)]
struct Fg {
    fg: Option<String>,
}

#[derive(Deserialize, Default)]
struct FgBg {
    fg: Option<String>,
    bg: Option<String>,
}

#[derive(Deserialize, Default)]
struct Chart {
    fg: Option<String>,
    border: Option<Fg>,
}

#[derive(Deserialize, Default)]
struct Items {
    selected: Option<FgBg>,
}

#[derive(Deserialize, Default)]
struct Table {
    fg: Option<String>,
    items: Option<Items>,
    border: Option<Fg>,
}

#[derive(Deserialize, Default)]
struct CalendarRaw {
    saturday: Option<String>,
    sunday: Option<String>,
    lunar: Option<String>,
    special: Option<String>,
    today: Option<FgBg>,
    selected: Option<FgBg>,
    button: Option<FgBg>,
    button_hover: Option<FgBg>,
}

#[derive(Deserialize, Default)]
struct Raw {
    name: Option<String>,
    title: Option<Fg>,
    chart: Option<Chart>,
    table: Option<Table>,
    footer: Option<Fg>,
    calendar: Option<CalendarRaw>,
}

/// Màu chữ và màu nền.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pair {
    pub fg: Colour,
    pub bg: Colour,
}

/// Một theme đã đọc xong; mọi màu đều có giá trị.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    /// Tên file, ví dụ "parallax".
    pub id: &'static str,
    /// Tên hiển thị, ví dụ "Parallax".
    pub name: String,
    pub title: Colour,
    pub subtitle: Colour,
    pub text: Colour,
    pub border: Colour,
    pub hint: Colour,
    pub saturday: Colour,
    pub sunday: Colour,
    pub lunar: Colour,
    pub special: Colour,
    /// Màu nhấn, dùng cho ô hôm nay khi theme không có `calendar.today`.
    pub accent: Colour,
    pub today: Option<Pair>,
    pub selected: Pair,
    pub button: Pair,
    pub button_hover: Pair,
}

fn colour(text: Option<&String>) -> Option<Colour> {
    text.map(|t| Colour::parse(t))
}

fn pair(raw: Option<&FgBg>, fallback: Pair) -> Pair {
    match raw {
        None => fallback,
        Some(p) => Pair {
            fg: colour(p.fg.as_ref()).unwrap_or(fallback.fg),
            bg: colour(p.bg.as_ref()).unwrap_or(fallback.bg),
        },
    }
}

impl Theme {
    fn from_json(id: &'static str, json: &str) -> Result<Self, serde_json::Error> {
        let raw: Raw = serde_json::from_str(json)?;
        let get = |c: Option<&String>| colour(c).unwrap_or(Colour::Default);
        let title = get(raw.title.as_ref().and_then(|t| t.fg.as_ref()));
        let chart = raw.chart.unwrap_or_default();
        let table = raw.table.unwrap_or_default();
        let chart_fg = get(chart.fg.as_ref());
        let chart_border = get(chart.border.as_ref().and_then(|b| b.fg.as_ref()));
        let table_border = get(table.border.as_ref().and_then(|b| b.fg.as_ref()));
        let selected_raw = table.items.as_ref().and_then(|i| i.selected.as_ref());
        let selected = Pair {
            fg: get(selected_raw.and_then(|s| s.fg.as_ref())),
            bg: get(selected_raw.and_then(|s| s.bg.as_ref())),
        };
        let cal = raw.calendar.unwrap_or_default();
        Ok(Theme {
            id,
            name: raw.name.unwrap_or_else(|| id.to_string()),
            title,
            subtitle: chart_fg,
            text: get(table.fg.as_ref()),
            border: table_border,
            hint: get(raw.footer.as_ref().and_then(|f| f.fg.as_ref())),
            saturday: colour(cal.saturday.as_ref()).unwrap_or(DEFAULT_SATURDAY),
            sunday: colour(cal.sunday.as_ref()).unwrap_or(DEFAULT_SUNDAY),
            lunar: colour(cal.lunar.as_ref()).unwrap_or(Colour::Default),
            special: colour(cal.special.as_ref()).unwrap_or(chart_fg),
            accent: chart_border,
            today: cal.today.as_ref().map(|t| {
                pair(
                    Some(t),
                    Pair {
                        fg: Colour::Default,
                        bg: Colour::Default,
                    },
                )
            }),
            selected: pair(cal.selected.as_ref(), selected),
            button: pair(
                cal.button.as_ref(),
                Pair {
                    fg: Colour::Default,
                    bg: Colour::Ansi(8),
                },
            ),
            button_hover: pair(cal.button_hover.as_ref(), selected),
        })
    }
}

/// Tên file của mọi theme, theo thứ tự chữ cái.
pub fn ids() -> impl Iterator<Item = &'static str> {
    THEMES.iter().map(|(id, _)| *id)
}

/// Theme có tên file `id`.
pub fn load(id: &str) -> Option<Theme> {
    let (id, json) = THEMES.iter().find(|(name, _)| *name == id)?;
    Theme::from_json(id, json).ok()
}

/// Mọi theme, theo thứ tự chữ cái.
pub fn all() -> Vec<Theme> {
    ids().filter_map(load).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_theme_parses() {
        for (id, json) in THEMES {
            let theme = Theme::from_json(id, json).unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(!theme.name.is_empty());
        }
        assert_eq!(all().len(), 29);
    }

    #[test]
    fn parallax_slots() {
        let theme = load(DEFAULT_THEME).unwrap();
        assert_eq!(theme.name, "Parallax");
        assert_eq!(theme.title, Colour::Rgb(0xa5, 0x37, 0xfd));
        assert_eq!(theme.selected.bg, Colour::Rgb(0xa5, 0x37, 0xfd));
        assert_eq!(theme.accent, Colour::Rgb(0x00, 0xeb, 0xbe));
        assert_eq!(theme.sunday, DEFAULT_SUNDAY);
        assert_eq!(theme.today, None);
    }

    #[test]
    fn calendar_fields_override() {
        let json = r##"{ "name": "X", "calendar": { "sunday": "#ff0000", "today": { "bg": "yellow" } } }"##;
        let theme = Theme::from_json("x", json).unwrap();
        assert_eq!(theme.sunday, Colour::Rgb(255, 0, 0));
        assert_eq!(
            theme.today,
            Some(Pair {
                fg: Colour::Default,
                bg: Colour::Ansi(3)
            })
        );
    }
}

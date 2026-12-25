//! Màn hình Cài đặt: các tab Tùy chọn, Lịch, Theme, Phím tắt và Giới thiệu.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::options;
use super::{Action, App, CalendarAction, Styles, calendar_page, centered, detail, dialog_frame};

/// Kích thước lớn nhất của màn hình Cài đặt.
const MAX_WIDTH: u16 = 90;
const MAX_HEIGHT: u16 = 30;
/// Số dòng ở trên nội dung của tab: hàng tab, đường kẻ, dòng trống.
const HEADER_ROWS: u16 = 3;

/// Một tab của màn hình Cài đặt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Options,
    Calendars,
    Theme,
    Keys,
    About,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Options,
        Tab::Calendars,
        Tab::Theme,
        Tab::Keys,
        Tab::About,
    ];

    fn label(self) -> &'static str {
        match self {
            Tab::Calendars => "Lịch",
            Tab::Options => "Tùy chọn",
            Tab::Theme => "Theme",
            Tab::Keys => "Phím tắt",
            Tab::About => "Giới thiệu",
        }
    }

    /// Tab của một phím tắt. Tab Phím tắt không có phím tắt.
    pub fn from_key(c: char) -> Option<Tab> {
        match c {
            'c' => Some(Tab::Calendars),
            'o' => Some(Tab::Options),
            't' | 'T' => Some(Tab::Theme),
            'i' => Some(Tab::About),
            _ => None,
        }
    }

    fn index(self) -> usize {
        Tab::ALL.iter().position(|&t| t == self).unwrap_or(0)
    }

    /// Tab cách tab này `n` bước, quay vòng.
    pub fn step(self, n: i32) -> Tab {
        let count = Tab::ALL.len() as i32;
        Tab::ALL[(self.index() as i32 + n).rem_euclid(count) as usize]
    }
}

impl App {
    /// Phím khi màn hình Cài đặt đang mở.
    pub(super) fn settings_key(&self, tab: Tab, key: KeyEvent) -> Option<Action> {
        // Form thêm lịch và câu hỏi xác nhận xóa nhận mọi phím.
        if let Some(page) = &self.page
            && tab == Tab::Calendars
            && page.busy()
        {
            return self.calendar_key(page, key);
        }
        match key.code {
            KeyCode::Tab => return Some(Action::NextTab(1)),
            KeyCode::BackTab => return Some(Action::NextTab(-1)),
            KeyCode::Esc | KeyCode::Char('q') => return Some(Action::Close),
            KeyCode::Char(c) if let Some(tab) = Tab::from_key(c) => {
                return Some(Action::OpenSettings(tab));
            }
            _ => {}
        }
        match tab {
            Tab::Calendars => self.page.as_ref().and_then(|p| self.calendar_key(p, key)),
            Tab::Options => options::key(self.option_cursor, key),
            Tab::Theme => {
                let all = self.themes.len() as i32;
                match key.code {
                    KeyCode::Up | KeyCode::Char('k') => Some(Action::ThemeMove(-1)),
                    KeyCode::Down | KeyCode::Char('j') => Some(Action::ThemeMove(1)),
                    KeyCode::Home => Some(Action::ThemeMove(-all)),
                    KeyCode::End => Some(Action::ThemeMove(all)),
                    _ => None,
                }
            }
            Tab::Keys | Tab::About => match key.code {
                KeyCode::Up | KeyCode::Char('k') => Some(Action::ScrollSettings(-1)),
                KeyCode::Down | KeyCode::Char('j') => Some(Action::ScrollSettings(1)),
                KeyCode::PageUp => Some(Action::ScrollSettings(-10)),
                KeyCode::PageDown => Some(Action::ScrollSettings(10)),
                _ => None,
            },
        }
    }

    /// Hành động của con lăn chuột trên màn hình Cài đặt.
    pub(super) fn settings_scroll(&self, tab: Tab, n: i32) -> Action {
        match tab {
            Tab::Calendars => Action::Calendar(CalendarAction::Cursor(n)),
            Tab::Options => Action::OptionCursor(n),
            Tab::Theme => Action::ThemeMove(n),
            Tab::Keys | Tab::About => Action::ScrollSettings(n),
        }
    }

    /// Mở màn hình Cài đặt, hoặc chuyển sang `tab` nếu màn hình đang mở.
    pub(super) fn open_settings(&mut self, tab: Tab) {
        if self.settings.is_none() {
            self.page = Some(Default::default());
            self.option_cursor = 0;
        }
        if self.settings != Some(tab) {
            self.settings = Some(tab);
            self.text_scroll = 0;
        }
    }

    pub(super) fn close_settings(&mut self) {
        self.settings = None;
        self.page = None;
    }

    /// Chọn theme thứ `index` và lưu ngay.
    pub(super) fn choose_theme(&mut self, index: usize) {
        self.set_theme(index);
        // Lưu thất bại thì theme vẫn dùng được cho lần chạy này.
        let _ = self.config.set_theme(self.theme().id);
    }

    pub(super) fn scroll_settings(&mut self, n: i32) {
        self.text_scroll = (self.text_scroll as i32 + n).clamp(0, self.text_max as i32) as u16;
    }
}

/// Vùng của màn hình Cài đặt trong `area`: khoảng 80% và không lớn hơn 90×30.
fn settings_rect(area: Rect) -> Rect {
    let width = (area.width * 4 / 5).max(area.width.min(48)).min(MAX_WIDTH);
    let height = (area.height * 4 / 5)
        .max(area.height.min(19))
        .min(MAX_HEIGHT);
    centered(area, width, height)
}

pub(super) fn render(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    let Some(tab) = app.settings else {
        return;
    };
    let inner = dialog_frame(frame, app, st, settings_rect(area), "Cài đặt");
    if inner.height <= HEADER_ROWS + 1 || inner.width < 20 {
        return;
    }
    render_tabs(
        frame,
        app,
        st,
        Rect::new(inner.x, inner.y, inner.width, 1),
        tab,
    );
    let rule = Rect::new(inner.x, inner.y + 1, inner.width, 1);
    frame.render_widget(
        Paragraph::new("─".repeat(inner.width as usize)).style(st.border),
        rule,
    );
    // Footer hướng dẫn ở đáy, ngăn với nội dung bằng một đường kẻ.
    let footer = footer_rows(&footer_items(app, tab), inner.width.saturating_sub(2));
    let footer_height = footer.len() as u16 + 1;
    if inner.height <= HEADER_ROWS + footer_height + 1 {
        return;
    }
    let footer_top = inner.y + inner.height - footer_height;
    render_footer(frame, app, st, inner, footer_top, footer);
    let content = Rect::new(
        inner.x,
        inner.y + HEADER_ROWS,
        inner.width,
        footer_top - inner.y - HEADER_ROWS,
    );
    match tab {
        Tab::Calendars => calendar_page::render(frame, app, st, content),
        Tab::Options => options::render(frame, app, st, content),
        Tab::Theme => render_themes(frame, app, st, content),
        Tab::Keys => {
            let lines = key_lines(st, content.width as usize - 2);
            render_text(frame, app, content, lines);
        }
        Tab::About => {
            let lines = about_lines(app, st, content.width as usize - 2);
            render_text(frame, app, content, lines);
        }
    }
}

/// Hàng tab. Tab đang hiện có màu nổi bật; bấm vào tên tab thì chuyển tab.
fn render_tabs(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect, current: Tab) {
    let padded: u16 = Tab::ALL
        .iter()
        .map(|t| t.label().chars().count() as u16 + 3)
        .sum();
    // Thiếu chỗ thì bỏ khoảng trắng hai bên tên tab.
    let pad = if padded < area.width { " " } else { "" };
    let mut x = area.x + 1;
    for tab in Tab::ALL {
        let label = format!("{pad}{}{pad}", tab.label());
        let width = label.chars().count() as u16;
        let rect = Rect::new(x, area.y, width, 1).intersection(area);
        let style = if tab == current {
            st.button_hover.add_modifier(Modifier::BOLD)
        } else if app.hovered(rect) {
            st.text.add_modifier(Modifier::REVERSED)
        } else {
            st.button
        };
        frame.render_widget(Paragraph::new(label).style(style), rect);
        app.hits.push((rect, Action::OpenSettings(tab)));
        x += width + 1;
    }
}

/// Vẽ các dòng chữ của tab Phím tắt hoặc Giới thiệu, cuộn được.
fn render_text(frame: &mut Frame, app: &mut App, area: Rect, lines: Vec<Line<'static>>) {
    app.text_max = (lines.len() as u16).saturating_sub(area.height);
    app.text_scroll = app.text_scroll.min(app.text_max);
    let area = Rect::new(
        area.x + 1,
        area.y,
        area.width.saturating_sub(2),
        area.height,
    );
    frame.render_widget(Paragraph::new(lines).scroll((app.text_scroll, 0)), area);
}

/// Tab Theme: danh sách theme. Chọn theme thì app áp dụng và lưu ngay.
fn render_themes(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    let count = app.themes.len();
    let visible = area.height as usize;
    if visible == 0 {
        return;
    }
    // Giữ theme đang dùng trong vùng nhìn thấy.
    if app.theme < app.theme_scroll {
        app.theme_scroll = app.theme;
    } else if app.theme >= app.theme_scroll + visible {
        app.theme_scroll = app.theme + 1 - visible;
    }
    app.theme_scroll = app.theme_scroll.min(count.saturating_sub(visible));
    let width = area.width.min(36);
    for (row, index) in (app.theme_scroll..count).take(visible).enumerate() {
        let line = Rect::new(area.x, area.y + row as u16, width, 1);
        let style = if index == app.theme {
            st.selected
        } else if app.hovered(line) {
            st.text.add_modifier(Modifier::REVERSED)
        } else {
            st.text
        };
        let mark = if index == app.theme { "●" } else { " " };
        let name = format!(" {mark} {}", app.themes[index].name);
        frame.render_widget(Paragraph::new(name).style(style), line);
        app.hits.push((line, Action::ThemePick(index)));
    }
}

/// Một mục của footer: phím, việc của phím, và hành động khi bấm chuột vào mục.
pub(super) type FooterItem = (&'static str, &'static str, Option<Action>);

/// Khoảng cách giữa hai mục của footer.
const FOOTER_GAP: u16 = 3;

/// Các mục của footer: phím riêng của tab đang hiện, rồi phím chung của mọi tab.
fn footer_items(app: &App, tab: Tab) -> Vec<FooterItem> {
    use CalendarAction as C;
    let cal = |c: CalendarAction| Some(Action::Calendar(c));
    let page = app.page.as_ref();
    if tab == Tab::Calendars {
        // Form và câu hỏi xác nhận nhận mọi phím, nên chúng có footer riêng.
        if page.is_some_and(|p| p.has_form()) {
            return vec![
                ("Enter", "Lưu", cal(C::FormSave)),
                ("Tab", "Trường sau", cal(C::FormNext(1))),
                ("Esc", "Đóng form", Some(Action::Close)),
            ];
        }
        if page.is_some_and(|p| p.confirming()) {
            return vec![
                ("y", "Xóa", cal(C::Confirm(true))),
                ("Esc", "Hủy", cal(C::Confirm(false))),
            ];
        }
    }
    let mut items: Vec<FooterItem> = match tab {
        Tab::Calendars => {
            let cursor = page.map_or(0, |p| p.cursor);
            vec![
                ("Space", "Bật/tắt", cal(C::Toggle(cursor))),
                ("a", "Thêm", cal(C::Add)),
                ("d", "Xóa", cal(C::Delete)),
                ("r", "Cập nhật", cal(C::Refresh)),
                ("R", "Cập nhật tất cả", cal(C::RefreshAll)),
            ]
        }
        Tab::Options => vec![(
            "Space",
            "Đổi",
            Some(Action::OptionToggle(app.option_cursor)),
        )],
        Tab::Theme => vec![("↑↓", "Thay đổi", None)],
        Tab::Keys | Tab::About => Vec::new(),
    };
    items.push(("Tab", "Chuyển tab", Some(Action::NextTab(1))));
    items.push(("Esc", "Đóng", Some(Action::Close)));
    items
}

fn item_width(item: &FooterItem) -> u16 {
    (item.0.chars().count() + 1 + item.1.chars().count()) as u16
}

/// Chia các mục của footer thành các dòng rộng không quá `width`.
pub(super) fn footer_rows(items: &[FooterItem], width: u16) -> Vec<Vec<FooterItem>> {
    let mut rows: Vec<Vec<FooterItem>> = Vec::new();
    let mut used = 0;
    for &item in items {
        let w = item_width(&item);
        match rows.last_mut() {
            Some(row) if used + FOOTER_GAP + w <= width => {
                row.push(item);
                used += FOOTER_GAP + w;
            }
            _ => {
                rows.push(vec![item]);
                used = w;
            }
        }
    }
    rows
}

/// Vẽ đường kẻ ở dòng `top` và các dòng của footer bên dưới nó.
pub(super) fn render_footer(
    frame: &mut Frame,
    app: &mut App,
    st: &Styles,
    inner: Rect,
    top: u16,
    rows: Vec<Vec<FooterItem>>,
) {
    let rule = Rect::new(inner.x, top, inner.width, 1);
    frame.render_widget(
        Paragraph::new("─".repeat(inner.width as usize)).style(st.border),
        rule,
    );
    for (i, row) in rows.into_iter().enumerate() {
        let y = top + 1 + i as u16;
        let mut x = inner.x + 1;
        for item in row {
            let rect = Rect::new(x, y, item_width(&item), 1).intersection(inner);
            let hovered = item.2.is_some() && app.hovered(rect);
            let (key_style, text_style) = if hovered {
                (st.button_hover, st.button_hover)
            } else {
                (st.special.add_modifier(Modifier::BOLD), st.hint)
            };
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(item.0, key_style),
                    Span::styled(format!(" {}", item.1), text_style),
                ])),
                rect,
            );
            if let Some(action) = item.2 {
                app.hits.push((rect, action));
            }
            x += item_width(&item) + FOOTER_GAP;
        }
    }
}

/// Bảng phím của tab Phím tắt.
const KEYS: [(&str, &[(&str, &str)]); 6] = [
    (
        "Màn hình chính (mọi khung)",
        &[
            ("Tab", "khung sau"),
            ("Shift+Tab", "khung trước"),
            ("Home, .", "về hôm nay"),
            ("g", "đi đến ngày"),
            ("Chuột", "click vào một khung để khung đó active"),
            ("q", "thoát"),
        ],
    ),
    (
        "Lịch tháng (khi active)",
        &[
            ("← →", "ngày trước / ngày sau"),
            ("↑ ↓", "tuần trước / tuần sau"),
            ("Shift+↑ ↓", "tháng trước / tháng sau"),
            ("Shift+← →", "năm trước / năm sau"),
            ("Chuột", "bấm nút, bấm ô ngày, cuộn để đổi tháng"),
            ("Esc", "thoát"),
        ],
    ),
    (
        "Sự kiện (khi active)",
        &[
            ("↑ ↓, k j", "chọn sự kiện"),
            ("PgUp PgDn", "nhảy một trang"),
            ("Enter, click", "mở Chi tiết sự kiện"),
            ("Esc", "về lịch tháng"),
            ("1-9", "mở link (trong Chi tiết sự kiện)"),
            ("y", "copy (trong Chi tiết sự kiện)"),
        ],
    ),
    (
        "Chi tiết ngày (khi active)",
        &[
            ("↑ ↓, k j", "cuộn 1 dòng"),
            ("PgUp PgDn", "cuộn 1 trang"),
            ("Esc", "về lịch tháng"),
        ],
    ),
    (
        "Mở Cài đặt",
        &[
            ("o", "tab Tùy chọn"),
            ("c", "tab Lịch"),
            ("t", "tab Theme"),
            ("i", "tab Giới thiệu"),
        ],
    ),
    (
        "Trong Cài đặt",
        &[
            ("Tab", "tab sau"),
            ("Shift+Tab", "tab trước"),
            ("o c t i", "đến tab tương ứng"),
            ("↑ ↓", "di chuyển trong tab"),
            ("q, Esc", "đóng Cài đặt"),
        ],
    ),
];

fn key_lines(st: &Styles, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for (i, (heading, rows)) in KEYS.iter().enumerate() {
        if i > 0 {
            lines.push(Line::raw(""));
        }
        lines.push(Line::styled(*heading, st.subtitle));
        for (key, what) in rows.iter() {
            // Việc của phím dài thì xuống dòng, thụt vào thẳng cột.
            lines.extend(detail::wrap(
                vec![
                    Span::styled(format!("  {key:<11} "), st.special),
                    Span::styled(*what, st.text),
                ],
                width,
                14,
            ));
        }
    }
    lines
}

/// Đường dẫn để hiện ra: thư mục home được viết là `~`.
pub(super) fn display_path(path: &std::path::Path) -> String {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|h| !h.is_empty())
        .map(std::path::PathBuf::from);
    match home.as_deref().and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) => std::path::Path::new("~").join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}

/// Nội dung của tab Giới thiệu.
pub(super) fn about_lines(app: &App, st: &Styles, width: usize) -> Vec<Line<'static>> {
    let text = |s: &str| vec![Span::styled(s.to_string(), st.text)];
    let path = |p: Option<&std::path::Path>| match p {
        Some(p) => vec![Span::styled(display_path(p), st.text)],
        None => vec![Span::styled("không có".to_string(), st.hint)],
    };
    let mut lines = vec![
        Line::from(vec![
            Span::styled("lich ", st.title),
            Span::styled(env!("CARGO_PKG_VERSION"), st.special),
        ]),
        Line::styled("Âm dương lịch Việt Nam trên terminal.", st.text),
        Line::raw(""),
    ];
    let rows = [
        ("Tác giả", text("Võ Quang Hoà")),
        ("Giấy phép", text(env!("CARGO_PKG_LICENSE"))),
        ("Mã nguồn", text(env!("CARGO_PKG_REPOSITORY"))),
        ("Cấu hình", path(app.config.path())),
        ("Cache", path(app.cache.as_deref())),
    ];
    for (label, value) in rows {
        lines.extend(detail::labelled(st, label, value, width));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled("Ghi công", st.subtitle));
    for credit in [
        "Thuật toán âm lịch của Hồ Ngọc Đức.",
        "Ý tưởng từ lich.day.",
    ] {
        lines.extend(detail::wrap(
            vec![Span::styled(format!("• {credit}"), st.text)],
            width,
            2,
        ));
    }
    lines.push(Line::raw(""));
    lines.extend(detail::wrap(
        vec![Span::styled(
            "Giấy phép của các thư viện bên thứ ba có trong file THIRD-PARTY-LICENSES của bản phát hành.",
            st.hint,
        )],
        width,
        0,
    ));
    // App giữ những gì người dùng sửa bằng tay trong file, nhưng chỉ áp dụng
    // chúng khi khởi động.
    if app.config.path().is_some() {
        lines.extend(detail::wrap(
            vec![Span::styled(
                "Sau khi sửa file cấu hình bằng tay, hãy mở lại lich để áp dụng thay đổi."
                    .to_string(),
                st.hint,
            )],
            width,
            0,
        ));
    }
    lines
}

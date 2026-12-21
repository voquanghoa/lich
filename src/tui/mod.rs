//! Chế độ tương tác: lưới tháng, khung chi tiết, bộ chọn theme, phím và chuột.

mod calendar_page;
mod detail;
mod options;

use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use ratatui::Frame;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::{Alignment, Constraint, Layout, Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Padding, Paragraph};

pub use calendar_page::CalendarAction;
use calendar_page::CalendarPage;

use crate::calendars::{Calendars, UpdateResult};
use crate::config::Config;
use crate::lunar::{SolarDate, days_in_month, solar_to_lunar};
use crate::nav;
use crate::print::{PrintOptions, WeekStart};
use crate::theme::{Pair, Theme};

/// Kích thước terminal nhỏ nhất.
const MIN_WIDTH: u16 = 50;
const MIN_HEIGHT: u16 = 21;
/// Chiều rộng nhỏ nhất để đặt lưới và khung chi tiết cạnh nhau.
const SIDE_BY_SIDE_WIDTH: u16 = 100;
/// Chiều rộng của bộ chọn theme.
const PICKER_WIDTH: u16 = 32;

/// Một hành động của người dùng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Days(i64),
    Months(i32),
    Years(i32),
    Today,
    Select(SolarDate),
    ScrollDetail(i32),
    ToggleHelp,
    OpenPicker,
    /// Di chuyển trong bộ chọn theme và xem trước theme.
    PickerMove(i32),
    /// Chọn (xem trước) theme thứ `n` trong bộ chọn.
    PickerPick(usize),
    /// Áp dụng và lưu theme đang xem trước.
    PickerApply,
    /// Đóng hẳn hộp thoại đang mở (bấm bên ngoài hộp thoại).
    CloseDialog,
    OpenCalendars,
    OpenOptions,
    /// Di chuyển con trỏ trong màn hình tùy chọn.
    OptionCursor(i32),
    /// Đổi tùy chọn thứ `n`.
    OptionToggle(usize),
    Calendar(CalendarAction),
    /// `Esc`: đóng màn hình phụ, hoặc thoát nếu không có màn hình phụ.
    Close,
    Quit,
}

/// Bộ chọn theme đang mở.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Picker {
    /// Theme đang dùng khi mở bộ chọn; `Esc` quay lại theme này.
    original: usize,
    /// Dòng đầu tiên đang hiện trong danh sách.
    scroll: usize,
}

/// Trạng thái của chế độ tương tác.
pub struct App {
    pub selected: SolarDate,
    pub opts: PrintOptions,
    pub help: bool,
    pub quit: bool,
    pub calendars: Calendars,
    pub config: Config,
    /// Thư mục cache lịch, nếu có.
    pub cache: Option<PathBuf>,
    /// Các đợt tải lịch đang chạy trong nền.
    updates: Vec<Receiver<UpdateResult>>,
    /// Khóa các lịch đang tải theo yêu cầu của người dùng (`r`, `R`).
    manual: Vec<String>,
    page: Option<CalendarPage>,
    /// Màn hình tùy chọn đang mở; giá trị là dòng đang chọn.
    options: Option<usize>,
    /// `--no-cjk`: tắt chữ Hán cho lần chạy này, dù tùy chọn đã lưu là bật.
    pub no_cjk_flag: bool,
    themes: Vec<Theme>,
    /// Theme đang dùng (hoặc đang xem trước), là chỉ số trong `themes`.
    theme: usize,
    picker: Option<Picker>,
    detail_scroll: u16,
    detail_lines: u16,
    hover: Option<Position>,
    /// Vùng của hộp thoại đang mở, tính lại mỗi lần vẽ.
    dialog: Option<Rect>,
    /// Vùng bấm được trên màn hình, tính lại mỗi lần vẽ.
    hits: Vec<(Rect, Action)>,
    detail_area: Rect,
}

impl App {
    /// `opts.theme` phải là một trong `themes`.
    pub fn new(
        opts: PrintOptions,
        themes: Vec<Theme>,
        calendars: Calendars,
        config: Config,
        cache: Option<PathBuf>,
    ) -> Self {
        let theme = themes
            .iter()
            .position(|t| t.id == opts.theme.id)
            .unwrap_or(0);
        Self {
            selected: opts.today,
            opts,
            help: false,
            quit: false,
            calendars,
            config,
            cache,
            updates: Vec::new(),
            manual: Vec::new(),
            page: None,
            options: None,
            no_cjk_flag: false,
            themes,
            theme,
            picker: None,
            detail_scroll: 0,
            detail_lines: 0,
            hover: None,
            dialog: None,
            hits: Vec::new(),
            detail_area: Rect::default(),
        }
    }

    /// Tải trong nền các lịch đang bật mà cache đã cũ (nếu tự cập nhật đang bật).
    pub fn start_auto_updates(&mut self) {
        if !self.config.auto_update() {
            return;
        }
        let Some(dir) = self.cache.clone() else {
            return;
        };
        let due: Vec<_> = self
            .calendars
            .list
            .iter()
            .filter(|c| c.enabled && crate::calendars::is_due(&dir, &c.key))
            .cloned()
            .collect();
        self.update_calendars(due, false);
    }

    /// Nhận các lịch đã tải xong trong nền và kết quả của form thêm lịch.
    pub fn receive_updates(&mut self) {
        let mut results = Vec::new();
        self.updates.retain(|rx| {
            loop {
                match rx.try_recv() {
                    Ok(result) => results.push(result),
                    Err(mpsc::TryRecvError::Empty) => break true,
                    Err(mpsc::TryRecvError::Disconnected) => break false,
                }
            }
        });
        for (key, result) in results {
            // Tải thất bại (ví dụ không có mạng) thì giữ dữ liệu cũ; chỉ báo khi tải thủ công.
            if let Ok(text) = &result {
                self.calendars.set_text(&key, text);
            }
            self.report_update(&key, &result);
        }
        self.receive_form();
    }

    /// Theme đang dùng.
    pub fn theme(&self) -> &Theme {
        &self.themes[self.theme]
    }

    fn set_theme(&mut self, index: usize) {
        self.theme = index.min(self.themes.len() - 1);
        self.opts.theme = self.themes[self.theme].clone();
    }

    pub fn apply(&mut self, action: Action) {
        let s = self.selected;
        match action {
            Action::Days(n) => self.select(nav::add_days(s, n)),
            Action::Months(n) => self.select(nav::add_months(s, n)),
            Action::Years(n) => self.select(nav::add_years(s, n)),
            Action::Today => self.select(self.opts.today),
            Action::Select(date) => self.select(date),
            Action::ScrollDetail(n) => {
                let max = self.detail_lines.saturating_sub(1) as i32;
                self.detail_scroll = (self.detail_scroll as i32 + n).clamp(0, max) as u16;
            }
            Action::ToggleHelp => self.help = !self.help,
            Action::OpenPicker => {
                self.help = false;
                self.picker = Some(Picker {
                    original: self.theme,
                    scroll: 0,
                });
            }
            Action::PickerMove(n) => {
                let last = self.themes.len() as i64 - 1;
                let index = (self.theme as i64 + n as i64).clamp(0, last);
                self.set_theme(index as usize);
            }
            Action::PickerPick(index) => self.set_theme(index),
            Action::PickerApply => {
                if self.picker.take().is_some() {
                    // Lưu thất bại thì theme vẫn dùng được cho lần chạy này.
                    let _ = self.config.set_theme(self.theme().id);
                }
            }
            Action::OpenOptions => {
                self.help = false;
                self.options = Some(0);
            }
            Action::OptionCursor(n) => {
                if let Some(cursor) = self.options.as_mut() {
                    *cursor = (*cursor as i32 + n).clamp(0, options::COUNT as i32 - 1) as usize;
                }
            }
            Action::OptionToggle(index) => self.toggle_option(index),
            Action::OpenCalendars => {
                self.help = false;
                self.page = Some(CalendarPage::default());
            }
            Action::Calendar(action) => self.apply_calendar(action),
            Action::Close => {
                if let Some(picker) = self.picker.take() {
                    self.set_theme(picker.original);
                } else if self.options.take().is_some() || self.close_calendar_layer() {
                } else if self.help {
                    self.help = false;
                } else {
                    self.quit = true;
                }
            }
            Action::CloseDialog => {
                if let Some(picker) = self.picker.take() {
                    self.set_theme(picker.original);
                }
                self.options = None;
                self.page = None;
                self.help = false;
            }
            Action::Quit => self.quit = true,
        }
    }

    fn select(&mut self, date: SolarDate) {
        if date != self.selected {
            self.selected = date;
            self.detail_scroll = 0;
        }
    }

    /// Hành động của một phím.
    pub fn key_action(&self, key: KeyEvent) -> Option<Action> {
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            return Some(Action::Quit);
        }
        if let Some(cursor) = self.options {
            return options::key(cursor, key);
        }
        if let Some(page) = &self.page {
            return self.calendar_key(page, key);
        }
        if self.picker.is_some() {
            return match key.code {
                KeyCode::Up | KeyCode::Char('k') => Some(Action::PickerMove(-1)),
                KeyCode::Down | KeyCode::Char('j') => Some(Action::PickerMove(1)),
                KeyCode::Home => Some(Action::PickerMove(-(self.themes.len() as i32))),
                KeyCode::End => Some(Action::PickerMove(self.themes.len() as i32)),
                KeyCode::Enter => Some(Action::PickerApply),
                KeyCode::Esc | KeyCode::Char('q' | 't' | 'T') => Some(Action::Close),
                _ => None,
            };
        }
        Some(match key.code {
            KeyCode::Left if shift => Action::Years(-1),
            KeyCode::Right if shift => Action::Years(1),
            KeyCode::Up if shift => Action::Months(-1),
            KeyCode::Down if shift => Action::Months(1),
            KeyCode::Left => Action::Days(-1),
            KeyCode::Right => Action::Days(1),
            KeyCode::Up => Action::Days(-7),
            KeyCode::Down => Action::Days(7),
            KeyCode::Home | KeyCode::Char('.') => Action::Today,
            KeyCode::Char('?') => Action::ToggleHelp,
            KeyCode::Char('t' | 'T') => Action::OpenPicker,
            KeyCode::Char('c') => Action::OpenCalendars,
            KeyCode::Char('o') => Action::OpenOptions,
            KeyCode::Char('q') => Action::Quit,
            KeyCode::Esc => Action::Close,
            _ => return None,
        })
    }

    /// Hành động của một sự kiện chuột (không gồm di chuột).
    pub fn mouse_action(&self, mouse: MouseEvent) -> Option<Action> {
        let pos = Position::new(mouse.column, mouse.row);
        let dialog_open =
            self.help || self.picker.is_some() || self.options.is_some() || self.page.is_some();
        if dialog_open
            && mouse.kind == MouseEventKind::Down(MouseButton::Left)
            && self.dialog.is_some_and(|rect| !rect.contains(pos))
        {
            return Some(Action::CloseDialog);
        }
        if self.help {
            return match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => self.hit(pos),
                _ => None,
            };
        }
        if self.options.is_some() {
            return match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => self.hit(pos),
                MouseEventKind::ScrollUp => Some(Action::OptionCursor(-1)),
                MouseEventKind::ScrollDown => Some(Action::OptionCursor(1)),
                _ => None,
            };
        }
        if self.page.is_some() {
            return match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => self.hit(pos),
                MouseEventKind::ScrollUp => Some(Action::Calendar(CalendarAction::Cursor(-1))),
                MouseEventKind::ScrollDown => Some(Action::Calendar(CalendarAction::Cursor(1))),
                _ => None,
            };
        }
        if self.picker.is_some() {
            return match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => self.hit(pos),
                MouseEventKind::ScrollUp => Some(Action::PickerMove(-1)),
                MouseEventKind::ScrollDown => Some(Action::PickerMove(1)),
                _ => None,
            };
        }
        let in_detail = self.detail_area.contains(pos);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => self.hit(pos),
            MouseEventKind::ScrollUp if in_detail => Some(Action::ScrollDetail(-1)),
            MouseEventKind::ScrollDown if in_detail => Some(Action::ScrollDetail(1)),
            MouseEventKind::ScrollUp => Some(Action::Months(-1)),
            MouseEventKind::ScrollDown => Some(Action::Months(1)),
            _ => None,
        }
    }

    /// Vùng bấm trên cùng tại `pos`.
    fn hit(&self, pos: Position) -> Option<Action> {
        self.hits
            .iter()
            .rev()
            .find(|(rect, _)| rect.contains(pos))
            .map(|&(_, action)| action)
    }

    fn hovered(&self, rect: Rect) -> bool {
        self.hover.is_some_and(|p| rect.contains(p))
    }
}

/// Chạy chế độ tương tác cho đến khi người dùng thoát.
pub fn run(app: &mut App) -> io::Result<()> {
    let mut terminal = ratatui::init();
    execute!(io::stdout(), EnableMouseCapture)?;
    let result: io::Result<()> = (|| {
        while !app.quit {
            terminal.draw(|frame| render(frame, app))?;
            // Chờ phím hoặc chuột, nhưng vẫn kiểm tra lịch tải xong trong nền.
            if !event::poll(Duration::from_millis(250))? {
                app.receive_updates();
                continue;
            }
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    if let Some(action) = app.key_action(key) {
                        app.apply(action);
                    }
                }
                Event::Mouse(mouse) => {
                    if mouse.kind == MouseEventKind::Moved {
                        app.hover = Some(Position::new(mouse.column, mouse.row));
                    } else if let Some(action) = app.mouse_action(mouse) {
                        app.apply(action);
                    }
                }
                _ => {}
            }
            app.receive_updates();
        }
        Ok(())
    })();
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

/// Các style của theme đang dùng.
struct Styles {
    title: Style,
    subtitle: Style,
    text: Style,
    border: Style,
    hint: Style,
    saturday: Style,
    sunday: Style,
    lunar: Style,
    special: Style,
    today: Style,
    selected: Style,
    button: Style,
    button_hover: Style,
}

impl Styles {
    fn new(theme: &Theme, truecolor: bool) -> Self {
        let fg = |c: crate::colour::Colour| Style::new().fg(c.to_ratatui(truecolor));
        let pair = |p: Pair| {
            Style::new()
                .fg(p.fg.to_ratatui(truecolor))
                .bg(p.bg.to_ratatui(truecolor))
        };
        Styles {
            title: fg(theme.title).add_modifier(Modifier::BOLD),
            subtitle: fg(theme.subtitle),
            text: fg(theme.text),
            border: fg(theme.border),
            hint: fg(theme.hint).add_modifier(Modifier::DIM),
            saturday: fg(theme.saturday),
            sunday: fg(theme.sunday).add_modifier(Modifier::BOLD),
            lunar: fg(theme.lunar),
            special: fg(theme.special),
            today: theme.today.map(pair).unwrap_or_else(|| {
                fg(theme.accent).add_modifier(Modifier::BOLD | Modifier::REVERSED)
            }),
            selected: pair(theme.selected),
            button: pair(theme.button),
            button_hover: pair(theme.button_hover),
        }
    }
}

pub fn render(frame: &mut Frame, app: &mut App) {
    app.hits.clear();
    app.detail_area = Rect::default();
    app.dialog = None;
    let st = Styles::new(app.theme(), app.opts.truecolor);
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let text = format!("Cửa sổ quá nhỏ (cần ≥ {MIN_WIDTH}×{MIN_HEIGHT})");
        let y = area.y + area.height / 2;
        let line = Rect::new(area.x, y, area.width, 1);
        frame.render_widget(Paragraph::new(text).alignment(Alignment::Center), line);
        return;
    }

    // Khung ngoài cùng: đường mảnh, màu nhạt, để không lấn các panel viền đôi.
    let outer = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Plain)
        .border_style(st.hint);
    let area = {
        let inner = outer.inner(area);
        frame.render_widget(outer, area);
        inner
    };
    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);

    let weeks = week_count(app.selected, app.opts.week_start);
    if body.width >= SIDE_BY_SIDE_WIDTH {
        // Lưới và sự kiện ở bên trái, chi tiết ở bên phải.
        let cell_width = ((body.width * 52 / 100).saturating_sub(2) / 7).clamp(7, 12);
        // Khung "Sự kiện" cần ít nhất 5 dòng (viền, dòng trống, 2 dòng chữ).
        // Không đủ chỗ thì bỏ khung đó, và khung lịch tháng kéo dài tới đáy.
        let natural = grid_height(weeks, 3);
        let grid_rows = if body.height >= natural + EVENTS_MIN_HEIGHT {
            natural
        } else {
            body.height
        };
        let [left, _, right] = Layout::horizontal([
            Constraint::Length(cell_width * 7 + 1),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .areas(body);
        let [grid, events] =
            Layout::vertical([Constraint::Length(grid_rows), Constraint::Min(0)]).areas(left);
        render_grid(frame, app, &st, grid);
        render_events(frame, app, &st, events);
        render_detail(frame, app, &st, right, false);
    } else {
        // Màn hình hẹp: khung chi tiết ở dưới, và bảng phủ hết chiều rộng.
        // Đủ chỗ thì có đường kẻ giữa các tuần và chừa ít nhất 12 dòng cho
        // khung chi tiết. Khung chi tiết cần ít nhất 5 dòng; không đủ thì bỏ
        // khung đó, và bảng kéo dài tới đáy.
        let grid_rows = if body.height >= grid_height(weeks, 3) + 12 {
            grid_height(weeks, 3)
        } else if body.height >= grid_height(weeks, 2) + DETAIL_MIN_HEIGHT {
            grid_height(weeks, 2)
        } else {
            body.height
        };
        let [grid, detail] =
            Layout::vertical([Constraint::Length(grid_rows), Constraint::Min(0)]).areas(body);
        render_grid(frame, app, &st, grid);
        render_detail(frame, app, &st, detail, true);
    }

    render_footer(frame, app, &st, footer);

    if app.help {
        app.hits.clear();
        render_help(frame, app, &st, area);
    }
    if app.picker.is_some() {
        // Bộ chọn theme nhận mọi cú bấm.
        app.hits.clear();
        render_picker(frame, app, &st, area);
    }
    if app.options.is_some() {
        // Màn hình tùy chọn nhận mọi cú bấm.
        app.hits.clear();
        options::render(frame, app, &st, area);
    }
    if app.page.is_some() {
        // Trang cấu hình lịch nhận mọi cú bấm.
        app.hits.clear();
        calendar_page::render(frame, app, &st, area);
    }
}

/// Vẽ một hàng nút ở giữa `area` và ghi vùng bấm của mỗi nút.
fn render_button_row(
    frame: &mut Frame,
    app: &mut App,
    st: &Styles,
    area: Rect,
    items: &[(String, Action, bool)],
) {
    let gap = 1u16;
    let widths: Vec<u16> = items
        .iter()
        .map(|(label, _, _)| label.chars().count() as u16)
        .collect();
    let total = widths.iter().sum::<u16>() + gap * (items.len() as u16).saturating_sub(1);
    let mut x = area.x + area.width.saturating_sub(total) / 2;
    for ((label, action, active), width) in items.iter().zip(widths) {
        let rect = Rect::new(x, area.y, width, 1).intersection(area);
        let style = if *active || app.hovered(rect) {
            st.button_hover
        } else {
            st.button
        };
        frame.render_widget(Paragraph::new(label.as_str()).style(style), rect);
        app.hits.push((rect, *action));
        x += width + gap;
    }
}

/// Hàng nút ở cuối màn hình: các màn hình phụ, trợ giúp và thoát.
fn render_footer(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    let items = [
        (" c Lịch ", Action::OpenCalendars),
        (" o Tùy chọn ", Action::OpenOptions),
        (" t Theme ", Action::OpenPicker),
        (" ? Trợ giúp ", Action::ToggleHelp),
        (" q Thoát ", Action::Quit),
    ]
    .map(|(label, action)| (label.to_string(), action, false));
    render_button_row(frame, app, st, area, &items);
}

/// Hàng điều hướng ở đầu khung lịch tháng: « ‹ Tháng 12/2026 › » và Hôm nay.
fn render_nav(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    let label = format!("Tháng {:02}/{}", app.selected.month, app.selected.year);
    let parts: [(String, Option<Action>); 7] = [
        (" « ".into(), Some(Action::Years(-1))),
        (" ‹ ".into(), Some(Action::Months(-1))),
        (format!("  {label}  "), None),
        (" › ".into(), Some(Action::Months(1))),
        (" » ".into(), Some(Action::Years(1))),
        ("   ".into(), None),
        (" Hôm nay ".into(), Some(Action::Today)),
    ];
    let total: u16 = parts
        .iter()
        .map(|(t, _)| t.chars().count() as u16)
        .sum::<u16>()
        + 2;
    let mut x = area.x + area.width.saturating_sub(total) / 2;
    for (i, (text, action)) in parts.iter().enumerate() {
        let width = text.chars().count() as u16;
        let rect = Rect::new(x, area.y, width, 1).intersection(area);
        let style = match action {
            Some(_) if app.hovered(rect) => st.button_hover,
            Some(_) => st.button,
            None => st.title,
        };
        frame.render_widget(Paragraph::new(text.as_str()).style(style), rect);
        if let Some(action) = action {
            app.hits.push((rect, *action));
        }
        // Một cột trống giữa « và ‹, giữa › và ».
        x += width + u16::from(i == 0 || i == 3);
    }
}

/// Cột (0..7) của ngày trong tuần (0 = Thứ Hai).
fn column(weekday: u8, start: WeekStart) -> u16 {
    match start {
        WeekStart::Monday => weekday as u16,
        WeekStart::Sunday => ((weekday + 1) % 7) as u16,
    }
}

/// Chiều cao nhỏ nhất của khung "Sự kiện".
const EVENTS_MIN_HEIGHT: u16 = 5;
/// Chiều cao nhỏ nhất của khung "Chi tiết" khi nó ở dưới bảng.
const DETAIL_MIN_HEIGHT: u16 = 5;

/// Chiều cao khung lịch tháng: viền trên, một dòng trống, hàng điều hướng, một dòng trống, đường kẻ, hàng thứ,
/// đường kẻ, các tuần (mỗi tuần 2 dòng), viền dưới. `cell_height` 3: có đường
/// kẻ giữa các tuần; 2: không có (khi thiếu chỗ).
fn grid_height(weeks: u16, cell_height: u16) -> u16 {
    if cell_height >= 3 {
        7 + weeks * 3
    } else {
        8 + weeks * 2
    }
}

fn week_count(date: SolarDate, start: WeekStart) -> u16 {
    let first = SolarDate::new(date.year, date.month, 1);
    let offset = column(first.weekday(), start);
    (offset + days_in_month(date.year, date.month) as u16).div_ceil(7)
}

fn weekday_style(st: &Styles, weekday: u8) -> Style {
    match weekday {
        5 => st.saturday,
        6 => st.sunday,
        _ => st.text,
    }
}

/// Một đường kẻ ngang của bảng: `left`, rồi 7 ô nối bằng `mid`, rồi `right`.
fn grid_rule(left: char, fill: char, mid: char, right: char, widths: &[u16; 7]) -> String {
    let mut line = String::from(left);
    for (i, w) in widths.iter().enumerate() {
        line.push_str(&fill.to_string().repeat(*w as usize));
        line.push(if i < 6 { mid } else { right });
    }
    line
}

fn render_grid(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    const NAMES: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];
    let start = app.opts.week_start;
    let (year, month) = (app.selected.year, app.selected.month);
    let weeks = week_count(app.selected, start);
    // Bảng phủ hết chiều rộng: 8 đường kẻ dọc, phần còn lại chia cho 7 cột;
    // cột dư chia cho các cột đầu.
    let inner = area.width.saturating_sub(8);
    let cell = inner / 7;
    let widths: [u16; 7] = std::array::from_fn(|c| cell + u16::from((c as u16) < inner % 7));
    // Cột `c` bắt đầu ở `xs[c] + 1`; `xs[c]` là đường kẻ bên trái của nó.
    let mut xs = [area.x; 8];
    for c in 0..7 {
        xs[c + 1] = xs[c] + widths[c] + 1;
    }
    // Thiếu chỗ thì bỏ hai dòng trống quanh hàng điều hướng.
    let spaced = area.height >= grid_height(weeks, 2);
    if cell < 5 || area.height + 2 < grid_height(weeks, 2) {
        return;
    }
    let gap = u16::from(spaced);
    // Các dòng cho tuần: phần còn lại sau các dòng đầu và viền dưới.
    let avail = area.height - (6 + 2 * gap);
    let ruled = avail >= weeks * 3 - 1;
    let separators = if ruled { weeks - 1 } else { 0 };
    // Mỗi tuần ít nhất 2 dòng; dòng dư chia đều cho các tuần đầu.
    let per_week = (avail - separators) / weeks;
    let extra = (avail - separators) % weeks;
    let week_height = |week: u16| per_week + u16::from(week < extra);
    let width = xs[7] - area.x + 1;
    let x0 = area.x;
    let buf = frame.buffer_mut();
    let mut y = area.y;
    // Viền ngoài là đường đôi, đường kẻ bên trong là đường đơn.
    let mut rule = |y: u16, l: char, f: char, m: char, r: char| {
        buf.set_string(x0, y, grid_rule(l, f, m, r, &widths), st.border);
    };

    // Viền trên và hàng điều hướng (không chia cột).
    rule(y, '╔', '═', '═', '╗');
    // Tiêu đề ở bên trái viền trên, như khung "Chi tiết" và "Sự kiện".
    let name = " Lịch âm dương ";
    let title_at = (width > name.chars().count() as u16 + 2).then_some(x0 + 1);
    // Một dòng trống giữa tiêu đề và hàng điều hướng, và một dòng trống
    // giữa hàng điều hướng và bảng ngày (khi đủ chỗ).
    let nav_y = y + 1 + gap;
    let mut framed_rows = vec![nav_y];
    if spaced {
        framed_rows.extend([nav_y - 1, nav_y + 1]);
    }
    let header_y = nav_y + 2 + gap;
    rule(header_y - 1, '╟', '─', '┬', '╢');
    rule(header_y + 1, '╟', '─', '┼', '╢');
    y = header_y + 2;
    let first_row = y;
    // Dòng đầu của mỗi tuần, và các dòng kẻ giữa các tuần.
    let mut week_top = Vec::new();
    let mut rules = vec![header_y + 1];
    let mut row = first_row;
    for week in 0..weeks {
        if ruled && week > 0 {
            rule(row, '╟', '─', '┼', '╢');
            rules.push(row);
            row += 1;
        }
        week_top.push(row);
        row += week_height(week);
    }
    let bottom = row;
    rule(bottom, '╚', '═', '╧', '╝');
    // Đường kẻ dọc.
    let buf = frame.buffer_mut();
    if let Some(x) = title_at {
        buf.set_string(x, area.y, name, st.title);
    }
    for row in framed_rows {
        buf.set_string(x0, row, "║", st.border);
        buf.set_string(x0 + width - 1, row, "║", st.border);
    }
    for row in header_y..bottom {
        if rules.contains(&row) {
            continue;
        }
        for col in 0..=7u16 {
            let line = if col == 0 || col == 7 { "║" } else { "│" };
            buf.set_string(xs[col as usize], row, line, st.border);
        }
    }
    render_nav(frame, app, st, Rect::new(x0 + 1, nav_y, width - 2, 1));

    for col in 0..7u16 {
        let weekday = match start {
            WeekStart::Monday => col as u8,
            WeekStart::Sunday => ((col + 6) % 7) as u8,
        };
        let rect = Rect::new(xs[col as usize] + 1, header_y, widths[col as usize], 1);
        let style = weekday_style(st, weekday).add_modifier(Modifier::BOLD);
        frame.render_widget(
            Paragraph::new(NAMES[weekday as usize])
                .style(style)
                .alignment(Alignment::Center),
            rect,
        );
    }

    let offset = column(SolarDate::new(year, month, 1).weekday(), start);
    for day in 1..=days_in_month(year, month) {
        let date = SolarDate::new(year, month, day);
        let index = offset + day as u16 - 1;
        let (row, col) = (index / 7, index % 7);
        let rect = Rect::new(
            xs[col as usize] + 1,
            week_top[row as usize],
            widths[col as usize],
            week_height(row),
        );
        render_day_cell(frame, app, st, rect, date);
    }
}

/// Một ô ngày: số ngày (ở giữa) và chấm sự kiện (bên phải) ở dòng đầu, ngày âm ở dòng sau.
fn render_day_cell(frame: &mut Frame, app: &mut App, st: &Styles, cell: Rect, date: SolarDate) {
    let lunar = solar_to_lunar(date);
    let mark = match lunar.day {
        1 => "★",
        15 => "✦",
        _ => "",
    };
    let leap = if lunar.leap { "n" } else { "" };
    let lunar_text = format!("{}/{}{leap}{mark}", lunar.day, lunar.month);
    let base = if app.calendars.is_day_off(date) {
        st.sunday
    } else {
        weekday_style(st, date.weekday())
    };
    let cell_style = if date == app.selected {
        Some(st.selected)
    } else if date == app.opts.today {
        Some(st.today)
    } else if app.hovered(cell) {
        Some(Style::new().add_modifier(Modifier::REVERSED))
    } else {
        None
    };
    let lunar_style = if !mark.is_empty() {
        st.special
    } else if date.weekday() >= 5 {
        base
    } else {
        st.lunar
    };
    let (day_style, lunar_style) = match cell_style {
        Some(_) => (Style::new().add_modifier(Modifier::BOLD), Style::new()),
        None => (base.add_modifier(Modifier::BOLD), lunar_style),
    };

    let width = cell.width as usize;
    let number_at = width.saturating_sub(2) / 2;
    let dots = app.calendars.dots(date);
    let room = width.saturating_sub(number_at + 3);
    let dots = &dots[..dots.len().min(room)];
    // Chấm đứng ngay sau số ngày, cách một cột.
    let dots_at = (number_at + 3).min(width - dots.len());
    let mut first = vec![
        Span::raw(" ".repeat(number_at)),
        Span::styled(format!("{:02}", date.day), day_style),
        Span::raw(" ".repeat(dots_at.saturating_sub(number_at + 2))),
    ];
    for colour in dots {
        let style = match cell_style {
            Some(_) => Style::new(),
            None => Style::new().fg(colour.to_ratatui(app.opts.truecolor)),
        };
        first.push(Span::styled("•", style));
    }
    // Ô có thể cao hơn 2 dòng khi khung lịch kéo dài: tô nền cả ô.
    if let Some(style) = cell_style {
        frame.render_widget(Block::new().style(style), cell);
    }
    let top = Rect::new(cell.x, cell.y, cell.width, 1);
    let bottom = Rect::new(cell.x, cell.y + 1, cell.width, 1);
    let mut number = Paragraph::new(Line::from(first));
    let mut lunar_line =
        Paragraph::new(Span::styled(lunar_text, lunar_style)).alignment(Alignment::Center);
    if let Some(style) = cell_style {
        number = number.style(style);
        lunar_line = lunar_line.style(style);
    }
    frame.render_widget(number, top);
    frame.render_widget(lunar_line, bottom);
    app.hits.push((cell, Action::Select(date)));
}

fn render_events(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    if area.height < 3 {
        return;
    }
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(st.border)
        .title(Span::styled(" Sự kiện ", st.title))
        .padding(Padding::new(1, 1, 1, 0));
    let inner = block.inner(area);
    let lines = detail::event_lines(app, st, inner.width as usize);
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// Khung "Chi tiết". `with_events`: thêm sự kiện vào cuối (khi màn hình hẹp).
fn render_detail(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect, with_events: bool) {
    if area.height < 3 {
        return;
    }
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(st.border)
        .title(Span::styled(" Chi tiết ", st.title))
        .padding(Padding::new(1, 1, 1, 0));
    let inner = block.inner(area);
    let width = inner.width as usize;
    let mut lines = detail::almanac_lines(app, st, width);
    if with_events {
        lines.push(Line::raw(""));
        lines.push(Line::styled("Sự kiện", st.title));
        lines.extend(detail::event_lines(app, st, width));
    }
    app.detail_lines = (lines.len() as u16)
        .saturating_sub(inner.height)
        .saturating_add(1);
    app.detail_area = area;
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .scroll((app.detail_scroll, 0)),
        area,
    );
}

/// Một hình chữ nhật cỡ `width`×`height` ở giữa `area`.
fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

/// Vẽ khung của một hộp thoại: nền trống, viền đôi, tiêu đề bên trái và nút
/// `[x]` bên phải. Ghi lại vùng của hộp thoại: bấm bên ngoài thì đóng nó.
/// Trả về vùng bên trong.
fn dialog_frame(frame: &mut Frame, app: &mut App, st: &Styles, rect: Rect, title: &str) -> Rect {
    frame.render_widget(Clear, rect);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(st.border)
        .title(Span::styled(format!(" {title} "), st.title));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if rect.width >= title.chars().count() as u16 + 10 {
        let close = Rect::new(rect.x + rect.width - 5, rect.y, 3, 1);
        let style = if app.hovered(close) {
            st.button_hover
        } else {
            st.title
        };
        frame.render_widget(Paragraph::new("[x]").style(style), close);
        app.hits.push((close, Action::Close));
    }
    app.dialog = Some(rect);
    inner
}

fn render_help(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    let rows = [
        ("← →", "ngày trước / ngày sau"),
        ("↑ ↓", "tuần trước / tuần sau"),
        ("Shift+↑ ↓", "tháng trước / tháng sau"),
        ("Shift+← →", "năm trước / năm sau"),
        ("Home, .", "về hôm nay"),
        ("t", "chọn theme"),
        ("c", "cấu hình lịch"),
        ("o", "tùy chọn"),
        ("Chuột", "bấm nút, bấm ô ngày, cuộn để đổi tháng"),
        ("?", "đóng trợ giúp"),
        ("Esc", "đóng hộp thoại; thoát khi không có hộp thoại"),
        ("q", "thoát"),
    ];
    let lines: Vec<Line> = rows
        .iter()
        .map(|(key, what)| {
            Line::from(vec![
                Span::styled(format!("{key:>10}  "), st.special),
                Span::styled(*what, st.text),
            ])
        })
        .collect();
    let rect = centered(area, 56, lines.len() as u16 + 2);
    let inner = dialog_frame(frame, app, st, rect, "Trợ giúp");
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_picker(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    let count = app.themes.len();
    // Viền (2) + dòng nút (1).
    let rect = centered(area, PICKER_WIDTH, count as u16 + 3);
    let visible = rect.height.saturating_sub(3) as usize;
    if visible == 0 {
        return;
    }
    let Some(picker) = app.picker.as_mut() else {
        return;
    };
    // Giữ theme đang chọn trong vùng nhìn thấy.
    if app.theme < picker.scroll {
        picker.scroll = app.theme;
    } else if app.theme >= picker.scroll + visible {
        picker.scroll = app.theme + 1 - visible;
    }
    let scroll = picker.scroll;

    let inner = dialog_frame(frame, app, st, rect, "Theme");

    for (row, index) in (scroll..count).take(visible).enumerate() {
        let line = Rect::new(inner.x, inner.y + row as u16, inner.width, 1);
        let style = if index == app.theme {
            st.selected
        } else if app.hovered(line) {
            st.text.add_modifier(Modifier::REVERSED)
        } else {
            st.text
        };
        let name = format!(" {}", app.themes[index].name);
        frame.render_widget(Paragraph::new(name).style(style), line);
        app.hits.push((line, Action::PickerPick(index)));
    }

    let buttons = Rect::new(inner.x, inner.y + inner.height - 1, inner.width, 1);
    let items = [(" Enter Áp dụng ".to_string(), Action::PickerApply, false)];
    render_button_row(frame, app, st, buttons, &items);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyEventState, MouseEvent};

    fn app() -> App {
        App::new(
            PrintOptions {
                color: false,
                cjk: true,
                week_start: WeekStart::Monday,
                today: SolarDate::new(2026, 12, 21),
                theme: theme::load(theme::DEFAULT_THEME).unwrap(),
                truecolor: true,
            },
            theme::all(),
            Calendars::empty(),
            Config::in_memory(),
            None,
        )
    }

    fn key(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent {
            code,
            modifiers,
            kind: KeyEventKind::Press,
            state: KeyEventState::NONE,
        }
    }

    fn press(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
        if let Some(action) = app.key_action(key(code, modifiers)) {
            app.apply(action);
        }
    }

    fn draw(app: &mut App, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| render(frame, app)).unwrap();
        let buffer = terminal.backend().buffer().clone();
        (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn click(app: &mut App, action: Action) {
        let (rect, _) = *app.hits.iter().rev().find(|(_, a)| *a == action).unwrap();
        let event = MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        };
        let action = app.mouse_action(event).unwrap();
        app.apply(action);
    }

    #[test]
    fn arrows_move_through_the_grid() {
        let mut app = app();
        let none = KeyModifiers::NONE;
        press(&mut app, KeyCode::Right, none);
        assert_eq!(app.selected, SolarDate::new(2026, 12, 22));
        press(&mut app, KeyCode::Down, none);
        press(&mut app, KeyCode::Down, none);
        assert_eq!(app.selected, SolarDate::new(2027, 1, 5));
        press(&mut app, KeyCode::Up, none);
        assert_eq!(app.selected, SolarDate::new(2026, 12, 29));
        press(&mut app, KeyCode::Char('.'), none);
        assert_eq!(app.selected, SolarDate::new(2026, 12, 21));
    }

    #[test]
    fn shift_arrows_change_month_and_year() {
        let mut app = app();
        app.apply(Action::Select(SolarDate::new(2026, 1, 31)));
        press(&mut app, KeyCode::Down, KeyModifiers::SHIFT);
        assert_eq!(app.selected, SolarDate::new(2026, 2, 28));
        press(&mut app, KeyCode::Right, KeyModifiers::SHIFT);
        assert_eq!(app.selected, SolarDate::new(2027, 2, 28));
        press(&mut app, KeyCode::Up, KeyModifiers::SHIFT);
        assert_eq!(app.selected, SolarDate::new(2027, 1, 28));
    }

    #[test]
    fn esc_closes_help_before_quitting() {
        let mut app = app();
        press(&mut app, KeyCode::Char('?'), KeyModifiers::NONE);
        assert!(app.help);
        press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert!(!app.help && !app.quit);
        press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert!(app.quit);
    }

    #[test]
    fn picker_previews_applies_and_cancels() {
        let mut app = app();
        let none = KeyModifiers::NONE;
        assert_eq!(app.theme().id, "parallax");

        // Esc quay lại theme cũ.
        press(&mut app, KeyCode::Char('t'), none);
        press(&mut app, KeyCode::Down, none);
        assert_eq!(app.theme().id, "prism");
        assert_eq!(app.selected, SolarDate::new(2026, 12, 21));
        press(&mut app, KeyCode::Esc, none);
        assert_eq!(app.theme().id, "parallax");
        assert!(!app.quit && app.config.theme().is_none());

        // Enter áp dụng và yêu cầu lưu.
        press(&mut app, KeyCode::Char('T'), none);
        press(&mut app, KeyCode::Up, none);
        press(&mut app, KeyCode::Enter, none);
        assert_eq!(app.theme().id, "nord");
        assert_eq!(app.config.theme(), Some("nord"));
        assert_eq!(app.opts.theme.id, "nord");
    }

    #[test]
    fn picker_with_mouse() {
        let mut app = app();
        draw(&mut app, 120, 40);
        click(&mut app, Action::OpenPicker);
        let screen = draw(&mut app, 120, 40);
        assert!(screen.contains(" Parallax"));
        assert!(screen.contains("Enter Áp dụng"));
        // Bấm ngoài bộ chọn không làm gì.
        assert!(!app.hits.iter().any(|(_, a)| matches!(a, Action::Select(_))));
        click(&mut app, Action::PickerPick(0));
        assert_eq!(app.theme().id, "acid");
        draw(&mut app, 120, 40);
        click(&mut app, Action::PickerApply);
        assert_eq!(app.config.theme(), Some("acid"));
    }

    #[test]
    fn renders_side_by_side_and_clicks() {
        let mut app = app();
        let screen = draw(&mut app, 120, 30);
        assert!(screen.contains("╔ Lịch âm dương ═"));
        assert!(screen.contains("Tháng 12/2026"));
        assert!(screen.contains(" Hôm nay "));
        assert!(screen.contains("Chi tiết"));
        assert!(screen.contains("Ngày Kỷ Tỵ"));

        click(&mut app, Action::Select(SolarDate::new(2026, 12, 24)));
        assert_eq!(app.selected, SolarDate::new(2026, 12, 24));
        click(&mut app, Action::Months(1));
        assert_eq!(app.selected, SolarDate::new(2027, 1, 24));
    }

    #[test]
    fn renders_stacked_when_narrow() {
        let mut app = app();
        let screen = draw(&mut app, 70, 40);
        assert!(screen.contains("Chi tiết"));
        let grid_row = screen.lines().position(|l| l.contains("T2")).unwrap();
        let detail_row = screen.lines().position(|l| l.contains("Chi tiết")).unwrap();
        assert!(detail_row > grid_row + 5);
    }

    #[test]
    fn too_small() {
        let mut app = app();
        let screen = draw(&mut app, 40, 15);
        assert!(screen.contains("Cửa sổ quá nhỏ (cần ≥ 50×21)"));
    }

    #[test]
    fn every_theme_renders() {
        let mut app = app();
        for index in 0..app.themes.len() {
            app.apply(Action::PickerPick(index));
            draw(&mut app, 100, 30);
        }
    }

    fn app_with_calendars() -> App {
        let config = Config::in_memory();
        let list = crate::calendars::configured(&config);
        let mut app = app();
        app.calendars = Calendars::load(list, None);
        app.config = config;
        app
    }

    fn type_text(app: &mut App, text: &str) {
        for c in text.chars() {
            press(app, KeyCode::Char(c), KeyModifiers::NONE);
        }
    }

    #[test]
    fn calendar_page_toggle_add_delete() {
        let none = KeyModifiers::NONE;
        let mut app = app_with_calendars();
        let builtins = app.calendars.list.len();
        press(&mut app, KeyCode::Char('c'), none);
        let screen = draw(&mut app, 100, 30);
        assert!(screen.contains("Có sẵn") && screen.contains("Của bạn"));
        assert!(screen.contains("Ngày lễ"));
        assert!(screen.contains("chưa tải · calendar.google.com"));

        // Tắt rồi bật lại lịch có sẵn đầu tiên.
        press(&mut app, KeyCode::Char(' '), none);
        assert_eq!(app.config.disabled_builtin(), vec!["ngay-le"]);
        assert!(!app.calendars.list[0].enabled);
        press(&mut app, KeyCode::Char(' '), none);
        assert!(app.config.disabled_builtin().is_empty());

        // Thêm một lịch từ file.
        let dir = std::env::temp_dir().join(format!("lich-page-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("gia-dinh.ics");
        std::fs::write(
            &file,
            "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nDTSTART;VALUE=DATE:20261224\r\nSUMMARY:Tiệc\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        )
        .unwrap();
        press(&mut app, KeyCode::Char('a'), none);
        press(&mut app, KeyCode::Enter, none);
        let screen = draw(&mut app, 100, 30);
        assert!(screen.contains("Cần URL hoặc đường dẫn file"));
        type_text(&mut app, "Gia đình");
        press(&mut app, KeyCode::Tab, none);
        type_text(&mut app, file.to_str().unwrap());
        press(&mut app, KeyCode::Enter, none);
        for _ in 0..200 {
            app.receive_updates();
            if app.calendars.list.len() > builtins {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(app.calendars.list.len(), builtins + 1);
        let user = &app.config.user_calendars()[0];
        assert_eq!(user.name, "Gia đình");
        assert!(user.color.is_some());
        assert_eq!(app.calendars.on(SolarDate::new(2026, 12, 24)).len(), 1);
        let screen = draw(&mut app, 100, 30);
        assert!(
            screen.contains("Đã đọc 1 sự kiện từ 'Gia đình'"),
            "{screen}"
        );

        // Không xóa được lịch có sẵn; xóa được lịch người dùng sau khi xác nhận.
        app.apply(Action::Calendar(CalendarAction::Cursor(-99)));
        press(&mut app, KeyCode::Char('d'), none);
        assert_eq!(app.calendars.list.len(), builtins + 1);
        app.apply(Action::Calendar(CalendarAction::Cursor(99)));
        press(&mut app, KeyCode::Char('d'), none);
        press(&mut app, KeyCode::Char('n'), none);
        assert_eq!(app.calendars.list.len(), builtins + 1);
        press(&mut app, KeyCode::Char('d'), none);
        press(&mut app, KeyCode::Char('y'), none);
        assert_eq!(app.calendars.list.len(), builtins);
        assert!(app.config.user_calendars().is_empty());

        // Esc đóng trang, Esc lần nữa thoát.
        press(&mut app, KeyCode::Esc, none);
        assert!(app.page.is_none() && !app.quit);
    }

    #[test]
    fn form_rejects_bad_colour_and_duplicates() {
        let none = KeyModifiers::NONE;
        let mut app = app_with_calendars();
        let existing = app.calendars.list[0].source.clone();
        press(&mut app, KeyCode::Char('c'), none);
        press(&mut app, KeyCode::Char('a'), none);
        press(&mut app, KeyCode::Tab, none);
        type_text(&mut app, &existing);
        press(&mut app, KeyCode::Enter, none);
        let screen = draw(&mut app, 100, 30);
        assert!(screen.contains("Lịch này đã có"), "{screen}");
        press(&mut app, KeyCode::Tab, none);
        type_text(&mut app, "xanh");
        press(&mut app, KeyCode::Backspace, none);
        press(&mut app, KeyCode::Tab, none);
        press(&mut app, KeyCode::Tab, none);
        type_text(&mut app, "x");
        press(&mut app, KeyCode::Enter, none);
        // Nguồn giờ khác (thêm "x"), nhưng màu "xan" không hợp lệ.
        assert!(draw(&mut app, 100, 30).contains("Màu không hợp lệ"));
        // Esc chỉ đóng form.
        press(&mut app, KeyCode::Esc, none);
        assert!(app.page.is_some());
    }

    #[test]
    fn options_screen() {
        let none = KeyModifiers::NONE;
        let mut app = app();
        press(&mut app, KeyCode::Char('o'), none);
        let screen = draw(&mut app, 100, 30);
        assert!(screen.contains("Ngày đầu tuần") && screen.contains("‹ Thứ Hai ›"));

        // Ngày đầu tuần: Chủ nhật, lưới đổi ngay.
        press(&mut app, KeyCode::Right, none);
        assert_eq!(app.opts.week_start, WeekStart::Sunday);
        assert!(app.config.week_starts_sunday());
        let screen = draw(&mut app, 100, 30);
        let header = screen.lines().find(|l| l.contains("CN")).unwrap();
        assert!(header.find("CN").unwrap() < header.find("T2").unwrap());

        // Chữ Hán và tự cập nhật.
        press(&mut app, KeyCode::Down, none);
        press(&mut app, KeyCode::Char(' '), none);
        assert!(!app.opts.cjk && !app.config.show_cjk());
        press(&mut app, KeyCode::Down, none);
        press(&mut app, KeyCode::Enter, none);
        assert!(!app.config.auto_update());

        // Bấm chuột vào dòng đầu tiên.
        draw(&mut app, 100, 30);
        click(&mut app, Action::OptionToggle(0));
        assert_eq!(app.opts.week_start, WeekStart::Monday);

        press(&mut app, KeyCode::Esc, none);
        assert!(app.options.is_none() && !app.quit);
    }

    #[test]
    fn no_cjk_flag_wins_for_this_run() {
        let mut app = app();
        app.no_cjk_flag = true;
        app.opts.cjk = false;
        app.apply(Action::OpenOptions);
        // Tắt rồi bật lại tùy chọn: cờ --no-cjk vẫn giữ chữ Hán tắt.
        app.apply(Action::OptionToggle(1));
        app.apply(Action::OptionToggle(1));
        assert!(app.config.show_cjk() && !app.opts.cjk);
        assert!(draw(&mut app, 100, 30).contains("--no-cjk"));
    }

    #[test]
    #[ignore = "in màn hình để xem bằng mắt"]
    fn snapshot() {
        let dir = std::env::temp_dir().join(format!("lich-snap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("demo.ics");
        std::fs::write(&file, "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nDTSTART;VALUE=DATE:20261224\r\nSUMMARY:Đêm Giáng sinh\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:2\r\nDTSTART:20261222T090000\r\nDTEND:20261222T103000\r\nSUMMARY:Họp nhóm\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let mut config = Config::in_memory();
        config
            .add_user_calendar(&crate::config::UserCalendar {
                name: "Demo".into(),
                source: file.to_string_lossy().into(),
                color: Some("#e5c07b".into()),
                enabled: true,
            })
            .unwrap();
        let mut app = app();
        app.calendars = Calendars::load(crate::calendars::configured(&config), None);
        std::fs::remove_dir_all(&dir).unwrap();
        app.selected = SolarDate::new(2026, 12, 22);
        if std::env::var("OPEN").is_ok() {
            app.apply(Action::OpenOptions);
        }
        let w: u16 = std::env::var("W")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(160);
        let h: u16 = std::env::var("H")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(40);
        println!("{}", draw(&mut app, w, h));
    }

    #[test]
    fn month_label_has_two_digits_and_buttons_stay_put() {
        let mut app = app();
        let column_of = |screen: &str, needle: &str| {
            let line = screen.lines().find(|l| l.contains("Hôm nay")).unwrap();
            line.find(needle).unwrap()
        };
        app.selected = SolarDate::new(2026, 9, 15);
        let september = draw(&mut app, 110, 36);
        assert!(september.contains("Tháng 09/2026"));
        app.selected = SolarDate::new(2026, 10, 15);
        let october = draw(&mut app, 110, 36);
        assert_eq!(column_of(&september, "»"), column_of(&october, "»"));
        assert_eq!(
            column_of(&september, "Hôm nay"),
            column_of(&october, "Hôm nay")
        );
    }

    #[test]
    fn left_and_right_panels_end_on_the_same_row() {
        for height in MIN_HEIGHT..=40 {
            for date in [SolarDate::new(2026, 12, 22), SolarDate::new(2026, 8, 15)] {
                let mut app = app();
                app.selected = date;
                let screen = draw(&mut app, 110, height);
                let lines: Vec<&str> = screen.lines().collect();
                // Góc dưới trái của cột trái và góc dưới phải của khung "Chi tiết".
                let left = lines
                    .iter()
                    .rposition(|l| l.chars().take(50).any(|c| c == '╚'))
                    .unwrap();
                let right = lines
                    .iter()
                    .rposition(|l| l.trim_end().ends_with("╝│"))
                    .unwrap();
                assert_eq!(left, right, "cao {height}, ngày {date:?}\n{screen}");
            }
        }
    }

    #[test]
    fn narrow_layout_fills_width_and_height() {
        for width in MIN_WIDTH..SIDE_BY_SIDE_WIDTH {
            for height in [MIN_HEIGHT, 26, 40] {
                let mut app = app();
                app.selected = SolarDate::new(2026, 8, 15);
                let screen = draw(&mut app, width, height);
                let lines: Vec<&str> = screen.lines().collect();
                // Bảng nằm sát hai cạnh của khung ngoài.
                let top = lines.iter().find(|l| l.contains("Lịch âm dương")).unwrap();
                let inside: String = top.chars().skip(1).take(width as usize - 2).collect();
                assert!(
                    inside.starts_with('╔') && inside.ends_with('╗'),
                    "rộng {width}, cao {height}\n{screen}"
                );
                // Khung cuối cùng (bảng hoặc chi tiết) chạm đáy, ngay trên hàng nút.
                let last_box = lines[height as usize - 3];
                assert!(
                    last_box.chars().nth(1) == Some('╚'),
                    "rộng {width}, cao {height}\n{screen}"
                );
            }
        }
    }

    fn click_at(app: &mut App, column: u16, row: u16) {
        let event = MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column,
            row,
            modifiers: KeyModifiers::NONE,
        };
        if let Some(action) = app.mouse_action(event) {
            app.apply(action);
        }
    }

    fn dialog_is_open(app: &App) -> bool {
        app.help || app.picker.is_some() || app.options.is_some() || app.page.is_some()
    }

    #[test]
    fn dialogs_close_with_x_or_outside_click() {
        let openers = [
            Action::ToggleHelp,
            Action::OpenPicker,
            Action::OpenOptions,
            Action::OpenCalendars,
        ];
        for open in openers {
            // Nút [x].
            let mut app = app();
            app.apply(open);
            let screen = draw(&mut app, 120, 40);
            assert!(screen.contains("[x]"), "{open:?}");
            assert!(!screen.contains("Esc Đóng") && !screen.contains("Esc Hủy"));
            click(&mut app, Action::Close);
            assert!(!dialog_is_open(&app) && !app.quit, "{open:?} [x]");

            // Bấm bên trong không đóng; bấm bên ngoài thì đóng.
            app.apply(open);
            draw(&mut app, 120, 40);
            let rect = app.dialog.unwrap();
            click_at(&mut app, rect.x + 1, rect.y + rect.height / 2);
            assert!(dialog_is_open(&app), "{open:?} bên trong");
            draw(&mut app, 120, 40);
            click_at(&mut app, 0, 0);
            assert!(!dialog_is_open(&app) && !app.quit, "{open:?} bên ngoài");
        }
    }

    #[test]
    fn outside_click_cancels_theme_preview() {
        let mut app = app();
        let original = app.theme().id;
        app.apply(Action::OpenPicker);
        app.apply(Action::PickerMove(1));
        assert_ne!(app.theme().id, original);
        draw(&mut app, 120, 40);
        click_at(&mut app, 0, 0);
        assert_eq!(app.theme().id, original);
        assert!(app.config.theme().is_none());
    }
}

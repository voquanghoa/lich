//! Chế độ tương tác: lưới tháng, khung chi tiết, màn hình Cài đặt, phím và chuột.

mod calendar_page;
mod detail;
mod event_popup;
mod goto;
mod options;
mod settings;
mod system;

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
use ratatui::widgets::{
    Block, BorderType, Borders, Clear, Padding, Paragraph, Scrollbar, ScrollbarOrientation,
    ScrollbarState,
};

pub use calendar_page::CalendarAction;
use calendar_page::CalendarPage;
use event_popup::EventPopup;
use goto::GoTo;
pub use goto::GoToAction;
pub use settings::Tab;

use crate::calendars::{Calendars, UpdateResult};
use crate::config::Config;
use crate::lunar::{MAX_YEAR, MIN_YEAR, SolarDate, days_in_month, solar_to_lunar};
use crate::nav;
use crate::print::{PrintOptions, WeekStart};
use crate::theme::{Pair, Theme};

/// Kích thước terminal nhỏ nhất.
const MIN_WIDTH: u16 = 50;
const MIN_HEIGHT: u16 = 21;
/// Chiều rộng nhỏ nhất để đặt lưới và khung chi tiết cạnh nhau.
const SIDE_BY_SIDE_WIDTH: u16 = 100;

/// Một hành động của người dùng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Days(i64),
    Months(i32),
    Years(i32),
    Today,
    Select(SolarDate),
    ScrollDetail(i32),
    /// Mở màn hình Cài đặt ở một tab, hoặc chuyển sang tab đó.
    OpenSettings(Tab),
    /// Chuyển sang tab sau (`1`) hoặc tab trước (`-1`).
    NextTab(i32),
    /// Cuộn tab Phím tắt hoặc Giới thiệu.
    ScrollSettings(i32),
    /// Chọn theme cách theme đang dùng `n` bước, và lưu ngay.
    ThemeMove(i32),
    /// Chọn theme thứ `n` và lưu ngay.
    ThemePick(usize),
    /// Đóng hẳn màn hình Cài đặt (bấm bên ngoài màn hình).
    CloseSettings,
    /// `Tab` (`1`) hoặc `Shift+Tab` (`-1`): chuyển khung active theo vòng.
    CyclePanel(i32),
    /// Chọn sự kiện cách sự kiện đang chọn `n` bước.
    EventCursor(i32),
    /// Mở Chi tiết sự kiện của sự kiện thứ `n` trong danh sách.
    OpenEvent(usize),
    /// Mở hộp Đi đến.
    OpenGoTo,
    /// Hành động trong hộp Đi đến.
    GoTo(GoToAction),
    /// Cuộn hộp Chi tiết sự kiện.
    PopupScroll(i32),
    /// Mở link thứ `n` (từ 0) của hộp Chi tiết sự kiện.
    OpenLink(usize),
    /// Copy mọi trường của hộp Chi tiết sự kiện.
    Copy,
    /// Đóng hộp Chi tiết sự kiện (bấm bên ngoài hộp).
    ClosePopup,
    /// Di chuyển con trỏ trong tab Tùy chọn.
    OptionCursor(i32),
    /// Đổi tùy chọn thứ `n`.
    OptionToggle(usize),
    Calendar(CalendarAction),
    /// `Esc`: đóng form hoặc màn hình Cài đặt, hoặc thoát nếu không có màn hình nào.
    Close,
    Quit,
}

/// Một khung của màn hình chính. Khung active nhận phím riêng của khung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Panel {
    #[default]
    Grid,
    Events,
    Detail,
}

impl Panel {
    /// Thứ tự của `Tab`, giống nhau ở mọi bố cục.
    const ORDER: [Panel; 3] = [Panel::Grid, Panel::Events, Panel::Detail];
}

/// Trạng thái của chế độ tương tác.
pub struct App {
    pub selected: SolarDate,
    pub opts: PrintOptions,
    pub quit: bool,
    pub calendars: Calendars,
    pub config: Config,
    /// Thư mục cache lịch, nếu có.
    pub cache: Option<PathBuf>,
    /// Các đợt tải lịch đang chạy trong nền.
    updates: Vec<Receiver<UpdateResult>>,
    /// Khóa các lịch đang tải theo yêu cầu của người dùng (`r`, `R`).
    manual: Vec<String>,
    /// Khung active: lưới tháng, Sự kiện hoặc Chi tiết ngày.
    pub active: Panel,
    /// Sự kiện đang chọn trong danh sách.
    event_cursor: usize,
    /// Dòng đầu tiên đang hiện trong khung Sự kiện.
    event_scroll: u16,
    /// Hộp Chi tiết sự kiện, nếu đang mở.
    popup: Option<EventPopup>,
    /// Hộp Đi đến, nếu đang mở.
    goto: Option<GoTo>,
    /// Nội dung copy cuối cùng và link mở cuối cùng (để test).
    last_copy: Option<String>,
    last_opened: Option<String>,
    /// Vùng của khung Sự kiện, tính lại mỗi lần vẽ.
    events_area: Rect,
    /// Vùng của lưới tháng, tính lại mỗi lần vẽ.
    grid_area: Rect,
    /// Số sự kiện của một trang (`PgUp`, `PgDn`), tính lại mỗi lần vẽ.
    events_page: usize,
    /// Số dòng của một trang trong Chi tiết ngày, tính lại mỗi lần vẽ.
    detail_page: u16,
    /// Màn hình đã được vẽ ít nhất một lần.
    drawn: bool,
    /// Tab đang hiện của màn hình Cài đặt, nếu màn hình đang mở.
    settings: Option<Tab>,
    /// Trạng thái của tab Lịch; có khi màn hình Cài đặt đang mở.
    page: Option<CalendarPage>,
    /// Dòng đang chọn trong tab Tùy chọn.
    option_cursor: usize,
    /// Dòng đầu tiên đang hiện trong tab Theme.
    theme_scroll: usize,
    /// Vị trí cuộn của tab Phím tắt hoặc Giới thiệu, và vị trí lớn nhất.
    text_scroll: u16,
    text_max: u16,
    /// `--no-cjk`: tắt chữ Hán cho lần chạy này, dù tùy chọn đã lưu là bật.
    pub no_cjk_flag: bool,
    themes: Vec<Theme>,
    /// Theme đang dùng, là chỉ số trong `themes`.
    theme: usize,
    detail_scroll: u16,
    detail_lines: u16,
    hover: Option<Position>,
    /// Vùng của màn hình Cài đặt, tính lại mỗi lần vẽ.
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
            quit: false,
            calendars,
            config,
            cache,
            updates: Vec::new(),
            manual: Vec::new(),
            active: Panel::Grid,
            event_cursor: 0,
            event_scroll: 0,
            grid_area: Rect::default(),
            events_page: 1,
            detail_page: 1,
            drawn: false,
            popup: None,
            goto: None,
            last_copy: None,
            last_opened: None,
            events_area: Rect::default(),
            settings: None,
            page: None,
            option_cursor: 0,
            theme_scroll: 0,
            text_scroll: 0,
            text_max: 0,
            no_cjk_flag: false,
            themes,
            theme,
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
            Action::Select(date) => {
                self.active = Panel::Grid;
                self.select(date);
            }
            Action::ScrollDetail(n) => {
                let max = self.detail_lines.saturating_sub(1) as i32;
                self.detail_scroll = (self.detail_scroll as i32 + n).clamp(0, max) as u16;
            }
            Action::CyclePanel(n) => self.cycle_panel(n),
            Action::OpenSettings(tab) => self.open_settings(tab),
            Action::NextTab(n) => {
                if let Some(tab) = self.settings {
                    self.open_settings(tab.step(n));
                }
            }
            Action::ScrollSettings(n) => self.scroll_settings(n),
            Action::ThemeMove(n) => {
                let last = self.themes.len() as i64 - 1;
                let index = (self.theme as i64 + n as i64).clamp(0, last);
                self.choose_theme(index as usize);
            }
            Action::ThemePick(index) => self.choose_theme(index),
            Action::OptionCursor(n) => {
                self.option_cursor =
                    (self.option_cursor as i32 + n).clamp(0, options::COUNT as i32 - 1) as usize;
            }
            Action::OptionToggle(index) => self.toggle_option(index),
            Action::Calendar(action) => self.apply_calendar(action),
            Action::OpenGoTo => self.goto = Some(GoTo::new(self.selected)),
            Action::GoTo(action) => self.apply_goto(action),
            Action::Close if self.goto.is_some() => self.goto = None,
            Action::Close if self.popup.is_some() => self.popup = None,
            Action::Close if self.settings.is_none() && self.active != Panel::Grid => {
                self.active = Panel::Grid;
            }
            Action::Close => match self.settings {
                // Trong tab Lịch, `Esc` đóng form hoặc câu hỏi xác nhận trước.
                Some(tab) => {
                    if tab != Tab::Calendars || !self.close_calendar_layer() {
                        self.close_settings();
                    }
                }
                None => self.quit = true,
            },
            Action::CloseSettings => self.close_settings(),
            Action::EventCursor(n) => {
                let count = self.event_count();
                if count > 0 {
                    self.active = Panel::Events;
                    self.event_cursor =
                        (self.event_cursor as i64 + n as i64).clamp(0, count as i64 - 1) as usize;
                }
            }
            Action::OpenEvent(index) => self.open_event(index),
            Action::PopupScroll(n) => {
                if let Some(popup) = self.popup.as_mut() {
                    popup.scroll_by(n);
                }
            }
            Action::OpenLink(n) => {
                if let Some(url) = self.popup.as_ref().and_then(|p| p.links.get(n)).cloned() {
                    let opened = cfg!(test) || system::open(&url);
                    let text = if opened {
                        format!("Đang mở {url}")
                    } else {
                        format!("Không mở được {url}")
                    };
                    self.last_opened = Some(url);
                    if let Some(popup) = self.popup.as_mut() {
                        popup.show_toast(text);
                    }
                }
            }
            Action::Copy => {
                if let Some(text) = self.popup.as_ref().map(EventPopup::copy_all) {
                    self.copy(text);
                }
            }
            Action::ClosePopup => self.popup = None,
            Action::Quit => self.quit = true,
        }
    }

    fn select(&mut self, date: SolarDate) {
        if date != self.selected {
            self.selected = date;
            self.detail_scroll = 0;
            self.event_cursor = 0;
            self.event_scroll = 0;
            if self.active == Panel::Events && self.event_count() == 0 {
                self.active = Panel::Grid;
            }
        }
    }

    /// Khung `panel` có trên màn hình không.
    /// Trước lần vẽ đầu tiên, app coi mọi khung là có trên màn hình.
    fn on_screen(&self, panel: Panel) -> bool {
        match panel {
            Panel::Grid => true,
            Panel::Events => !self.drawn || self.events_area != Rect::default(),
            Panel::Detail => !self.drawn || self.detail_area != Rect::default(),
        }
    }

    /// `Tab` dừng ở khung `panel` không: khung phải có trên màn hình, và khung
    /// Sự kiện phải có sự kiện.
    fn tab_stop(&self, panel: Panel) -> bool {
        self.on_screen(panel) && (panel != Panel::Events || self.event_count() > 0)
    }

    /// Chuyển khung active `n` bước (`1` hoặc `-1`) theo thứ tự của `Tab`,
    /// bỏ qua khung mà `Tab` không dừng.
    fn cycle_panel(&mut self, n: i32) {
        let order = Panel::ORDER;
        let mut at = order.iter().position(|&p| p == self.active).unwrap_or(0);
        for _ in 0..order.len() {
            at = (at as i32 + n.signum()).rem_euclid(order.len() as i32) as usize;
            if self.tab_stop(order[at]) {
                break;
            }
        }
        self.active = order[at];
    }

    /// Số sự kiện chọn được trong khung Sự kiện.
    fn event_count(&self) -> usize {
        let (today, next) = detail::event_entries(self);
        today.len() + next.len()
    }

    fn open_event(&mut self, index: usize) {
        let (today, next) = detail::event_entries(self);
        let Some(entry) = today.iter().chain(next.iter()).nth(index) else {
            return;
        };
        let popup = EventPopup::new(entry, self.opts.today);
        self.popup = Some(popup);
        self.active = Panel::Events;
        self.event_cursor = index;
    }

    /// Copy `text` vào clipboard và báo trong hộp Chi tiết sự kiện.
    fn copy(&mut self, text: String) {
        if !cfg!(test) {
            system::copy(&text);
        }
        self.last_copy = Some(text);
        if let Some(popup) = self.popup.as_mut() {
            popup.show_toast("Đã copy".to_string());
        }
    }

    /// Hành động của một phím.
    pub fn key_action(&self, key: KeyEvent) -> Option<Action> {
        let key = self.fold_case(key);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            return Some(Action::Quit);
        }
        if self.goto.is_some() {
            return goto::key(key);
        }
        if let Some(popup) = &self.popup {
            return event_popup::key(popup, key);
        }
        if let Some(tab) = self.settings {
            return self.settings_key(tab, key);
        }
        let own = match self.active {
            Panel::Grid => self.grid_key(key),
            Panel::Events => self.events_key(key),
            Panel::Detail => self.detail_key(key),
        };
        own.or_else(|| global_key(key))
    }

    /// Phím tắt không phân biệt hoa thường, để Caps Lock không làm mất phím tắt.
    /// Form thêm lịch giữ nguyên chữ người dùng gõ. `R` của tab Lịch là một
    /// phím tắt riêng.
    fn fold_case(&self, mut key: KeyEvent) -> KeyEvent {
        let calendars = self.settings == Some(Tab::Calendars);
        let typing = calendars && self.page.as_ref().is_some_and(CalendarPage::busy);
        if let KeyCode::Char(c) = key.code
            && !typing
            && !(calendars && c == 'R')
        {
            key.code = KeyCode::Char(c.to_ascii_lowercase());
        }
        key
    }

    /// Phím riêng của lưới tháng.
    fn grid_key(&self, key: KeyEvent) -> Option<Action> {
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        Some(match key.code {
            KeyCode::Left if shift => Action::Years(-1),
            KeyCode::Right if shift => Action::Years(1),
            KeyCode::Up if shift => Action::Months(-1),
            KeyCode::Down if shift => Action::Months(1),
            KeyCode::Left => Action::Days(-1),
            KeyCode::Right => Action::Days(1),
            KeyCode::Up => Action::Days(-7),
            KeyCode::Down => Action::Days(7),
            KeyCode::Esc => Action::Close,
            _ => return None,
        })
    }

    /// Phím riêng của khung Sự kiện.
    fn events_key(&self, key: KeyEvent) -> Option<Action> {
        let page = self.events_page.max(1) as i32;
        Some(match key.code {
            KeyCode::Up | KeyCode::Char('k') => Action::EventCursor(-1),
            KeyCode::Down | KeyCode::Char('j') => Action::EventCursor(1),
            KeyCode::PageUp => Action::EventCursor(-page),
            KeyCode::PageDown => Action::EventCursor(page),
            KeyCode::Enter => Action::OpenEvent(self.event_cursor),
            KeyCode::Esc => Action::Close,
            _ => return None,
        })
    }

    /// Phím riêng của khung Chi tiết ngày.
    fn detail_key(&self, key: KeyEvent) -> Option<Action> {
        let page = self.detail_page.max(1) as i32;
        Some(match key.code {
            KeyCode::Up | KeyCode::Char('k') => Action::ScrollDetail(-1),
            KeyCode::Down | KeyCode::Char('j') => Action::ScrollDetail(1),
            KeyCode::PageUp => Action::ScrollDetail(-page),
            KeyCode::PageDown => Action::ScrollDetail(page),
            KeyCode::Esc => Action::Close,
            _ => return None,
        })
    }

    /// Hành động của một sự kiện chuột (không gồm di chuột).
    pub fn mouse_action(&self, mouse: MouseEvent) -> Option<Action> {
        let pos = Position::new(mouse.column, mouse.row);
        if self.goto.is_some() {
            return match mouse.kind {
                MouseEventKind::Down(MouseButton::Left)
                    if self.dialog.is_some_and(|rect| !rect.contains(pos)) =>
                {
                    Some(Action::Close)
                }
                MouseEventKind::Down(MouseButton::Left) => self.hit(pos),
                _ => None,
            };
        }
        if self.popup.is_some() {
            return match mouse.kind {
                MouseEventKind::Down(MouseButton::Left)
                    if self.dialog.is_some_and(|rect| !rect.contains(pos)) =>
                {
                    Some(Action::ClosePopup)
                }
                MouseEventKind::Down(MouseButton::Left) => self.hit(pos),
                MouseEventKind::ScrollUp => Some(Action::PopupScroll(-1)),
                MouseEventKind::ScrollDown => Some(Action::PopupScroll(1)),
                _ => None,
            };
        }
        if let Some(tab) = self.settings {
            return match mouse.kind {
                MouseEventKind::Down(MouseButton::Left)
                    if self.dialog.is_some_and(|rect| !rect.contains(pos)) =>
                {
                    Some(Action::CloseSettings)
                }
                MouseEventKind::Down(MouseButton::Left) => self.hit(pos),
                MouseEventKind::ScrollUp => Some(self.settings_scroll(tab, -1)),
                MouseEventKind::ScrollDown => Some(self.settings_scroll(tab, 1)),
                _ => None,
            };
        }
        let in_detail = self.detail_area.contains(pos);
        let in_events = self.events_area.contains(pos);
        match mouse.kind {
            MouseEventKind::ScrollUp if in_events => Some(Action::EventCursor(-1)),
            MouseEventKind::ScrollDown if in_events => Some(Action::EventCursor(1)),
            MouseEventKind::Down(MouseButton::Left) => self.hit(pos),
            MouseEventKind::ScrollUp if in_detail => Some(Action::ScrollDetail(-1)),
            MouseEventKind::ScrollDown if in_detail => Some(Action::ScrollDetail(1)),
            MouseEventKind::ScrollUp => Some(Action::Months(-1)),
            MouseEventKind::ScrollDown => Some(Action::Months(1)),
            _ => None,
        }
    }

    /// Xử lý một sự kiện chuột (không gồm di chuột). Trên màn hình chính, click
    /// vào một khung làm khung đó active, rồi app làm việc của chỗ được click.
    pub fn mouse(&mut self, mouse: MouseEvent) {
        let pos = Position::new(mouse.column, mouse.row);
        let main_screen = self.goto.is_none() && self.popup.is_none() && self.settings.is_none();
        if main_screen && mouse.kind == MouseEventKind::Down(MouseButton::Left) {
            let panel = [
                (self.grid_area, Panel::Grid),
                (self.events_area, Panel::Events),
                (self.detail_area, Panel::Detail),
            ]
            .into_iter()
            .find(|(area, _)| area.contains(pos))
            .map(|(_, panel)| panel);
            if let Some(panel) = panel.filter(|&p| self.on_screen(p)) {
                self.active = panel;
            }
        }
        if let Some(action) = self.mouse_action(mouse) {
            self.apply(action);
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

/// Phím chung của màn hình chính: có tác dụng ở mọi khung active.
fn global_key(key: KeyEvent) -> Option<Action> {
    Some(match key.code {
        KeyCode::Tab => Action::CyclePanel(1),
        KeyCode::BackTab => Action::CyclePanel(-1),
        KeyCode::Home | KeyCode::Char('.') => Action::Today,
        KeyCode::Char(c) if let Some(tab) = Tab::from_key(c) => Action::OpenSettings(tab),
        KeyCode::Char('g') => Action::OpenGoTo,
        KeyCode::Char('q') => Action::Quit,
        _ => return None,
    })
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
                    } else {
                        app.mouse(mouse);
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
    app.events_area = Rect::default();
    app.grid_area = Rect::default();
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

    // Đang mở popup thì màn hình phía dưới không phản ứng với con trỏ chuột.
    let hover = app.hover;
    if app.settings.is_some() || app.popup.is_some() || app.goto.is_some() {
        app.hover = None;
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
        // Lưới và Chi tiết ngày ở bên trái, Sự kiện ở bên phải.
        let cell_width = ((body.width * 52 / 100).saturating_sub(2) / 7).clamp(7, 12);
        // Khung Chi tiết ngày cần ít nhất 5 dòng. Không đủ chỗ thì bỏ khung đó,
        // và khung lịch tháng kéo dài tới đáy.
        let natural = grid_height(weeks, 3);
        let grid_rows = if body.height >= natural + DETAIL_MIN_HEIGHT {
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
        let [grid, detail] =
            Layout::vertical([Constraint::Length(grid_rows), Constraint::Min(0)]).areas(left);
        render_grid(frame, app, &st, grid);
        render_detail(frame, app, &st, detail);
        render_events(frame, app, &st, right);
    } else {
        // Màn hình hẹp: lưới, rồi Sự kiện, rồi Chi tiết ngày; bảng phủ hết
        // chiều rộng. Đủ chỗ thì có đường kẻ giữa các tuần và chừa ít nhất 12
        // dòng cho hai khung dưới.
        let grid_rows = if body.height >= grid_height(weeks, 3) + 12 {
            grid_height(weeks, 3)
        } else if body.height >= grid_height(weeks, 2) + EVENTS_MIN_HEIGHT {
            grid_height(weeks, 2)
        } else {
            body.height
        };
        let [grid, rest] =
            Layout::vertical([Constraint::Length(grid_rows), Constraint::Min(0)]).areas(body);
        render_grid(frame, app, &st, grid);
        if rest.height >= EVENTS_MIN_HEIGHT + DETAIL_MIN_HEIGHT {
            // Khung Sự kiện vừa đủ cho các sự kiện, nhưng không cao quá 1/3.
            let width = rest.width.saturating_sub(4) as usize;
            let wanted = detail::event_lines(app, &st, width).0.len() as u16 + 3;
            let events_rows = wanted
                .min(rest.height / 3)
                .max(EVENTS_MIN_HEIGHT)
                .min(rest.height - DETAIL_MIN_HEIGHT);
            let [events, detail] =
                Layout::vertical([Constraint::Length(events_rows), Constraint::Min(0)]).areas(rest);
            render_events(frame, app, &st, events);
            render_detail(frame, app, &st, detail);
        } else {
            render_events(frame, app, &st, rest);
        }
    }

    // Khung active không còn trên màn hình (cửa sổ đổi cỡ): lưới thành khung active.
    app.drawn = true;
    if !app.on_screen(app.active) {
        app.active = Panel::Grid;
    }
    render_footer(frame, app, &st, footer);
    app.hover = hover;

    if app.settings.is_some() {
        // Màn hình Cài đặt nhận mọi cú bấm.
        app.hits.clear();
        settings::render(frame, app, &st, area);
    }
    if app.popup.is_some() {
        // Hộp Chi tiết sự kiện nhận mọi cú bấm.
        app.hits.clear();
        event_popup::render(frame, app, &st, area);
    }
    if app.goto.is_some() {
        // Hộp Đi đến nhận mọi cú bấm.
        app.hits.clear();
        goto::render(frame, app, &st, area);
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

/// Footer của màn hình chính: phím của khung active ở bên trái, các nút phím
/// chung ở bên phải. Khi thiếu chỗ, app bỏ phần phím của khung và đặt các nút ở giữa.
fn render_footer(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    let items = [
        (" . Hôm nay ", Action::Today),
        (" o Tùy chọn ", Action::OpenSettings(Tab::Options)),
        (" c Lịch ", Action::OpenSettings(Tab::Calendars)),
        (" t Theme ", Action::OpenSettings(Tab::Theme)),
        (" q Thoát ", Action::Quit),
    ]
    .map(|(label, action)| (label.to_string(), action, false));
    let hints = panel_keys(app.active);
    let hints_width: u16 = hints
        .iter()
        .map(|(key, what, _)| (key.chars().count() + 1 + what.chars().count()) as u16 + 3)
        .sum();
    let buttons_width = items
        .iter()
        .map(|(label, _, _)| label.chars().count() as u16 + 1)
        .sum::<u16>()
        .saturating_sub(1);
    if hints_width + buttons_width + 2 > area.width {
        // Cửa sổ hẹp: bỏ phím của khung, và bỏ khoảng trống hai bên nhãn nếu cần.
        let items = if buttons_width > area.width {
            items.map(|(label, action, on)| (label.trim().to_string(), action, on))
        } else {
            items
        };
        render_button_row(frame, app, st, area, &items);
        return;
    }
    let mut x = area.x + 1;
    for (key, what, action) in hints {
        let width = (key.chars().count() + 1 + what.chars().count()) as u16;
        let rect = Rect::new(x, area.y, width, 1);
        let (key_style, text_style) = if action.is_some() && app.hovered(rect) {
            (st.button_hover, st.button_hover)
        } else {
            (st.special.add_modifier(Modifier::BOLD), st.hint)
        };
        let line = Line::from(vec![
            Span::styled(key, key_style),
            Span::styled(format!(" {what}"), text_style),
        ]);
        frame.render_widget(Paragraph::new(line), rect);
        if let Some(action) = action {
            app.hits.push((rect, action));
        }
        x += width + 3;
    }
    let right = Rect::new(area.right() - buttons_width - 1, area.y, buttons_width, 1);
    render_button_row(frame, app, st, right, &items);
}

/// Phím riêng của khung `panel`, cho footer.
fn panel_keys(panel: Panel) -> Vec<(&'static str, &'static str, Option<Action>)> {
    let mut keys = match panel {
        Panel::Grid => vec![("←↑↓→", "Ngày", None)],
        Panel::Events => vec![("↑↓", "Chọn", None), ("Enter", "Mở", None)],
        Panel::Detail => vec![("↑↓", "Cuộn", None)],
    };
    keys.push(("Tab", "Khung", Some(Action::CyclePanel(1))));
    keys
}

/// Hàng điều hướng ở đầu khung lịch tháng: « ‹ Tháng 12/2026 › » và Hôm nay.
fn render_nav(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    let label = format!("Tháng {:02}/{}", app.selected.month, app.selected.year);
    // Đủ cả khoảng trống cần 52 cột.
    let compact = area.width < 52;
    let (pad, gap) = if compact { ("", " ") } else { ("  ", "   ") };
    let parts: [(String, Option<Action>); 9] = [
        (" « ".into(), Some(Action::Years(-1))),
        (" ‹ ".into(), Some(Action::Months(-1))),
        (format!("{pad}{label}{pad}"), None),
        (" › ".into(), Some(Action::Months(1))),
        (" » ".into(), Some(Action::Years(1))),
        (gap.into(), None),
        (" Hôm nay ".into(), Some(Action::Today)),
        (" ".into(), None),
        (" Đi đến ".into(), Some(Action::OpenGoTo)),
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
/// Chiều cao nhỏ nhất của khung "Chi tiết ngày" khi nó ở dưới bảng.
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
    app.grid_area = Rect::new(x0, area.y, width, area.height);
    // Viền ngoài là đường đôi có màu nổi bật khi lưới active, hoặc đường đậm
    // màu nhạt khi không. Đường kẻ bên trong là đường đơn.
    let active = app.active == Panel::Grid;
    let edge = if active { st.special } else { st.border };
    let heavy = |c: char| match c {
        _ if active => c,
        '╔' => '┏',
        '╗' => '┓',
        '╚' => '┗',
        '╝' => '┛',
        '═' => '━',
        '║' => '┃',
        '╟' => '┠',
        '╢' => '┨',
        '╧' => '┷',
        _ => c,
    };
    let buf = frame.buffer_mut();
    let mut y = area.y;
    // Viền trên và viền dưới có màu của viền ngoài. Ở đường kẻ bên trong, chỉ
    // hai đầu nối với viền ngoài có màu đó.
    let mut rule = |y: u16, l: char, f: char, m: char, r: char| {
        let outer = l != '╟';
        let line = grid_rule(heavy(l), heavy(f), heavy(m), heavy(r), &widths);
        buf.set_string(x0, y, &line, if outer { edge } else { st.border });
        if !outer {
            buf.set_string(x0, y, heavy(l).to_string(), edge);
            buf.set_string(x0 + width - 1, y, heavy(r).to_string(), edge);
        }
    };

    // Viền trên và hàng điều hướng (không chia cột).
    rule(y, '╔', '═', '═', '╗');
    // Tiêu đề ở bên trái viền trên, như khung "Chi tiết ngày" và "Sự kiện".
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
    let side = heavy('║').to_string();
    if let Some(x) = title_at {
        let title = if active {
            st.title.add_modifier(Modifier::BOLD)
        } else {
            st.title
        };
        buf.set_string(x, area.y, name, title);
    }
    for row in framed_rows {
        buf.set_string(x0, row, &side, edge);
        buf.set_string(x0 + width - 1, row, &side, edge);
    }
    for row in header_y..bottom {
        if rules.contains(&row) {
            continue;
        }
        for col in 0..=7u16 {
            if col == 0 || col == 7 {
                buf.set_string(xs[col as usize], row, &side, edge);
            } else {
                buf.set_string(xs[col as usize], row, "│", st.border);
            }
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

    let first = SolarDate::new(year, month, 1);
    let offset = column(first.weekday(), start);
    for index in 0..weeks * 7 {
        let date = SolarDate::from_jd(first.jd() + i64::from(index) - i64::from(offset));
        if date.month != month
            && !(app.opts.outside_days && (MIN_YEAR..=MAX_YEAR).contains(&date.year))
        {
            continue;
        }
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
    // Ngày ngoài tháng dùng một màu nhạt cho cả ô; hôm nay vẫn giữ màu hôm nay.
    let outside = date.month != app.selected.month;
    let base = if outside {
        st.hint
    } else if app.calendars.is_day_off(date) {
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
    let lunar_style = if outside {
        st.hint
    } else if !mark.is_empty() {
        st.special
    } else if date.weekday() >= 5 {
        base
    } else {
        st.lunar
    };
    let (day_style, lunar_style) = match cell_style {
        Some(_) => (Style::new().add_modifier(Modifier::BOLD), Style::new()),
        None if outside => (st.hint, lunar_style),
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
            None if outside => st.hint,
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

/// Khung "Sự kiện": danh sách chọn được. Khi khung này active, sự kiện đang chọn
/// có màu nền. Danh sách cuộn để sự kiện đang chọn luôn hiện ra.
fn render_events(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    if area.height < 3 {
        return;
    }
    let focused = app.active == Panel::Events;
    let block = panel_block(st, " Sự kiện ", focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    app.events_area = area;
    let (mut lines, rows) = detail::event_lines(app, st, inner.width as usize);
    app.event_cursor = app.event_cursor.min(rows.len().saturating_sub(1));

    // Giữ sự kiện đang chọn trong vùng nhìn thấy.
    let visible = inner.height as usize;
    if let Some(&(first, count)) = rows.get(app.event_cursor) {
        let scroll = app.event_scroll as usize;
        if first < scroll {
            app.event_scroll = first as u16;
        } else if first + count > scroll + visible {
            app.event_scroll = (first + count).saturating_sub(visible) as u16;
        }
        if focused {
            for line in &mut lines[first..first + count] {
                *line = std::mem::take(line).style(st.selected);
            }
        }
    }
    app.event_scroll = app
        .event_scroll
        .min(lines.len().saturating_sub(visible) as u16);
    let scroll = app.event_scroll as usize;
    for (index, &(first, count)) in rows.iter().enumerate() {
        for k in first..first + count {
            if k >= scroll && k < scroll + visible {
                let r = Rect::new(inner.x, inner.y + (k - scroll) as u16, inner.width, 1);
                app.hits.push((r, Action::OpenEvent(index)));
            }
        }
    }
    // Sự kiện dưới con trỏ chuột: tô như ô ngày dưới con trỏ. Sự kiện đang chọn giữ màu chọn.
    let hovered = app
        .hover
        .filter(|&p| inner.contains(p))
        .map(|p| scroll + (p.y - inner.y) as usize)
        .and_then(|k| {
            rows.iter()
                .position(|&(first, count)| (first..first + count).contains(&k))
        });
    if let Some(index) = hovered.filter(|&i| !(focused && i == app.event_cursor)) {
        let (first, count) = rows[index];
        for line in &mut lines[first..first + count] {
            *line = std::mem::take(line).patch_style(Modifier::REVERSED);
        }
    }
    // Số sự kiện hiện trọn trong khung: một trang của PgUp, PgDn.
    app.events_page = rows
        .iter()
        .filter(|&&(first, count)| first >= scroll && first + count <= scroll + visible)
        .count()
        .max(1);
    let total = lines.len();
    frame.render_widget(Paragraph::new(lines).scroll((app.event_scroll, 0)), inner);
    render_scrollbar(frame, st, area, focused, total, visible, scroll);
}

/// Khung có viền: viền đôi, màu nổi bật và tiêu đề in đậm khi khung active;
/// viền đậm màu nhạt khi không.
fn panel_block<'a>(st: &Styles, title: &'a str, active: bool) -> Block<'a> {
    let (border_type, border, title_style) = if active {
        (
            BorderType::Double,
            st.special,
            st.title.add_modifier(Modifier::BOLD),
        )
    } else {
        (BorderType::Thick, st.border, st.title)
    };
    Block::new()
        .borders(Borders::ALL)
        .border_type(border_type)
        .border_style(border)
        .title(Span::styled(title, title_style))
        .padding(Padding::new(1, 1, 1, 0))
}

/// Thanh cuộn trên viền phải của khung `area`, khi `total` dòng dài hơn
/// `visible` dòng đang hiện. `scroll` là dòng đầu tiên đang hiện.
fn render_scrollbar(
    frame: &mut Frame,
    st: &Styles,
    area: Rect,
    active: bool,
    total: usize,
    visible: usize,
    scroll: usize,
) {
    if total <= visible || area.height < 4 {
        return;
    }
    let (track, style) = if active {
        ("║", st.special)
    } else {
        ("┃", st.border)
    };
    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .begin_symbol(Some("▲"))
        .end_symbol(Some("▼"))
        .track_symbol(Some(track))
        .thumb_symbol("█")
        .style(style);
    // Thanh cuộn chiếm viền phải, trừ hai góc.
    let bar = Rect::new(area.x, area.y + 1, area.width, area.height - 2);
    let mut state = ScrollbarState::new(total - visible + 1)
        .viewport_content_length(visible)
        .position(scroll);
    frame.render_stateful_widget(scrollbar, bar, &mut state);
}

/// Khung "Chi tiết ngày", cuộn được.
fn render_detail(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    if area.height < 3 {
        return;
    }
    let active = app.active == Panel::Detail;
    let block = panel_block(st, " Chi tiết ngày ", active);
    let inner = block.inner(area);
    let lines = detail::almanac_lines(app, st, inner.width as usize);
    let total = lines.len();
    app.detail_page = inner.height.saturating_sub(1).max(1);
    app.detail_lines = (lines.len() as u16)
        .saturating_sub(inner.height)
        .saturating_add(1);
    app.detail_scroll = app.detail_scroll.min(app.detail_lines.saturating_sub(1));
    app.detail_area = area;
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .scroll((app.detail_scroll, 0)),
        area,
    );
    let (visible, scroll) = (inner.height as usize, app.detail_scroll as usize);
    render_scrollbar(frame, st, area, active, total, visible, scroll);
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

/// Vẽ khung của màn hình Cài đặt: nền trống, viền đôi, tiêu đề bên trái và nút
/// `[x]` bên phải. Ghi lại vùng của khung: bấm bên ngoài thì đóng nó.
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
                outside_days: false,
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
        assert!(app.mouse_action(event).is_some());
        app.mouse(event);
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
    fn shortcuts_ignore_case() {
        let shift = KeyModifiers::SHIFT;
        let mut app = app_with_calendars();
        for (key, tab) in [
            ('C', Tab::Calendars),
            ('O', Tab::Options),
            ('I', Tab::About),
        ] {
            press(&mut app, KeyCode::Char(key), shift);
            assert_eq!(app.settings, Some(tab), "{key}");
            press(&mut app, KeyCode::Char('Q'), shift);
            assert_eq!(app.settings, None, "{key}");
        }
        press(&mut app, KeyCode::Char('G'), shift);
        assert!(app.goto.is_some());
        press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        press(&mut app, KeyCode::Char('Q'), shift);
        assert!(app.quit);
    }

    #[test]
    fn arrows_left_right_do_nothing_in_options() {
        let none = KeyModifiers::NONE;
        let mut app = app();
        press(&mut app, KeyCode::Char('o'), none);
        let week = app.opts.week_start;
        press(&mut app, KeyCode::Left, none);
        press(&mut app, KeyCode::Right, none);
        assert_eq!(app.opts.week_start, week);
        press(&mut app, KeyCode::Char(' '), none);
        assert_ne!(app.opts.week_start, week);
    }

    #[test]
    fn popups_block_the_screen_below() {
        let none = KeyModifiers::NONE;
        let buffer = |app: &mut App| {
            let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
            terminal.draw(|frame| render(frame, app)).unwrap();
            terminal.backend().buffer().clone()
        };
        let openers: [fn(&mut App); 3] = [
            |app| app.apply(Action::OpenSettings(Tab::Options)),
            |app| app.apply(Action::OpenEvent(0)),
            |app| app.apply(Action::OpenGoTo),
        ];
        for open in openers {
            let mut app = app_with_events();
            buffer(&mut app);
            let below = app.hits.clone();
            open(&mut app);
            buffer(&mut app);
            let dialog = app.dialog.unwrap();
            let (selected, active) = (app.selected, app.active);

            // Phím và con lăn không đổi ngày chọn hay khung active.
            for code in [
                KeyCode::Up,
                KeyCode::Down,
                KeyCode::Left,
                KeyCode::Right,
                KeyCode::Home,
                KeyCode::PageDown,
            ] {
                press(&mut app, code, none);
                press(&mut app, code, KeyModifiers::SHIFT);
            }
            app.mouse(MouseEvent {
                kind: MouseEventKind::ScrollDown,
                column: 1,
                row: 1,
                modifiers: none,
            });
            assert_eq!((app.selected, app.active), (selected, active));

            // Con trỏ trên phần phía dưới không tô gì cả.
            let still_after_keys = buffer(&mut app);
            for (rect, _) in below.iter().filter(|(r, _)| !r.intersects(dialog)) {
                app.hover = Some(Position::new(rect.x, rect.y));
                assert_eq!(buffer(&mut app), still_after_keys, "{rect:?}");
            }
        }
    }

    #[test]
    fn esc_closes_settings_before_quitting() {
        let mut app = app();
        // `?` không còn là phím tắt.
        press(&mut app, KeyCode::Char('?'), KeyModifiers::NONE);
        assert_eq!(app.settings, None);
        press(&mut app, KeyCode::Char('c'), KeyModifiers::NONE);
        assert_eq!(app.settings, Some(Tab::Calendars));
        press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert!(app.settings.is_none() && !app.quit);
        press(&mut app, KeyCode::Esc, KeyModifiers::NONE);
        assert!(app.quit);
    }

    #[test]
    fn shortcuts_open_and_switch_tabs() {
        let none = KeyModifiers::NONE;
        let mut app = app();
        for (key, tab) in [
            ('c', Tab::Calendars),
            ('o', Tab::Options),
            ('t', Tab::Theme),
            ('T', Tab::Theme),
            ('i', Tab::About),
        ] {
            let mut app = app_with_calendars();
            press(&mut app, KeyCode::Char(key), none);
            assert_eq!(app.settings, Some(tab), "{key}");
        }

        // Trong Cài đặt: phím tắt nhảy đến tab; phím của tab đang hiện không làm gì.
        press(&mut app, KeyCode::Char('o'), none);
        press(&mut app, KeyCode::Char('o'), none);
        assert_eq!(app.settings, Some(Tab::Options));
        press(&mut app, KeyCode::Char('i'), none);
        assert_eq!(app.settings, Some(Tab::About));
        // Tab và Shift+Tab chuyển tab, quay vòng. Tab đầu tiên là Tùy chọn.
        press(&mut app, KeyCode::Tab, none);
        assert_eq!(app.settings, Some(Tab::Options));
        press(&mut app, KeyCode::BackTab, KeyModifiers::SHIFT);
        assert_eq!(app.settings, Some(Tab::About));
        press(&mut app, KeyCode::BackTab, KeyModifiers::SHIFT);
        assert_eq!(app.settings, Some(Tab::Keys));
        draw(&mut app, 120, 40);
        app.apply(Action::ScrollSettings(99));
        let screen = draw(&mut app, 120, 40);
        assert!(screen.contains("Shift+Tab") && screen.contains("tab Giới thiệu"));

        // Bấm vào tên tab.
        click(&mut app, Action::OpenSettings(Tab::Theme));
        assert_eq!(app.settings, Some(Tab::Theme));
    }

    #[test]
    fn form_keeps_letters_and_tab() {
        let none = KeyModifiers::NONE;
        let mut app = app_with_calendars();
        press(&mut app, KeyCode::Char('c'), none);
        press(&mut app, KeyCode::Char('a'), none);
        // Trong form, `o`, `t`, `i`, `q` là chữ, và Tab chuyển trường.
        type_text(&mut app, "otiq");
        press(&mut app, KeyCode::Tab, none);
        assert_eq!(app.settings, Some(Tab::Calendars));
        let screen = draw(&mut app, 100, 30);
        assert!(screen.contains("otiq"), "{screen}");
        // Esc đóng form trước, rồi đóng Cài đặt.
        press(&mut app, KeyCode::Esc, none);
        assert_eq!(app.settings, Some(Tab::Calendars));
        press(&mut app, KeyCode::Esc, none);
        assert!(app.settings.is_none() && !app.quit);
    }

    #[test]
    fn theme_tab_saves_at_once() {
        let mut app = app();
        let none = KeyModifiers::NONE;
        assert_eq!(app.theme().id, "parallax");
        press(&mut app, KeyCode::Char('t'), none);
        press(&mut app, KeyCode::Down, none);
        assert_eq!(app.theme().id, "prism");
        assert_eq!(app.config.theme(), Some("prism"));
        assert_eq!(app.opts.theme.id, "prism");
        assert_eq!(app.selected, SolarDate::new(2026, 12, 21));
        // Esc giữ theme đã chọn.
        press(&mut app, KeyCode::Esc, none);
        assert_eq!(app.theme().id, "prism");

        // Chuột: bấm vào tên theme.
        app.apply(Action::OpenSettings(Tab::Theme));
        let screen = draw(&mut app, 120, 40);
        assert!(screen.contains("Parallax") && screen.contains("↑↓ Thay đổi"));
        assert!(!app.hits.iter().any(|(_, a)| matches!(a, Action::Select(_))));
        click(&mut app, Action::ThemePick(0));
        assert_eq!(app.config.theme(), Some("acid"));
    }

    #[test]
    fn about_tab() {
        let mut app = app();
        app.apply(Action::OpenSettings(Tab::About));
        let screen = draw(&mut app, 120, 40);
        assert!(screen.contains(&format!("lich {}", env!("CARGO_PKG_VERSION"))));
        assert!(screen.contains("MIT") && screen.contains("Hồ Ngọc Đức"));
        assert!(screen.contains("Cấu hình") && screen.contains("không có"));
        assert!(!screen.contains("vtop"));
        // Tab đầu tiên là Tùy chọn, rồi đến Lịch.
        let tabs = screen.lines().find(|l| l.contains("Giới thiệu")).unwrap();
        assert!(tabs.find("Tùy chọn").unwrap() < tabs.find("Lịch").unwrap());
        // Màn hình nhỏ: nội dung cuộn được.
        draw(&mut app, MIN_WIDTH, MIN_HEIGHT);
        assert!(app.text_max > 0);
        app.apply(Action::ScrollSettings(99));
        assert_eq!(app.text_scroll, app.text_max);
        assert!(draw(&mut app, MIN_WIDTH, MIN_HEIGHT).contains("THIRD-PARTY"));
    }

    #[test]
    fn settings_fit_the_smallest_window() {
        for tab in Tab::ALL {
            let mut app = app_with_calendars();
            app.apply(Action::OpenSettings(tab));
            let screen = draw(&mut app, MIN_WIDTH, MIN_HEIGHT);
            for name in ["Lịch", "Tùy chọn", "Theme", "Phím tắt", "Giới thiệu"] {
                assert!(screen.contains(name), "{tab:?} {name}\n{screen}");
            }
            assert!(screen.contains("[x]"), "{tab:?}\n{screen}");
        }
    }

    #[test]
    fn settings_footer_shows_the_keys_of_each_tab() {
        let footer = |app: &mut App, w: u16, h: u16| {
            let screen = draw(app, w, h);
            let rect = app.dialog.unwrap();
            let lines: Vec<String> = screen.lines().map(String::from).collect();
            // Các dòng dưới đường kẻ cuối cùng của khung.
            let bottom = (rect.y + rect.height - 1) as usize;
            let rule = (rect.y as usize..bottom)
                .rev()
                .find(|&y| lines[y].contains("║──"))
                .unwrap();
            lines[rule + 1..bottom].join("\n")
        };
        let mut app = app_with_calendars();
        for (tab, own) in [
            (
                Tab::Calendars,
                vec!["Space Bật/tắt", "a Thêm", "R Cập nhật tất cả"],
            ),
            (Tab::Options, vec!["Space Đổi"]),
            (Tab::Theme, vec!["↑↓ Thay đổi"]),
            (Tab::Keys, vec![]),
            (Tab::About, vec![]),
        ] {
            app.apply(Action::OpenSettings(tab));
            for (w, h) in [(120, 40), (MIN_WIDTH, MIN_HEIGHT)] {
                let text = footer(&mut app, w, h);
                for item in own.iter().chain(&["Tab Chuyển tab", "Esc Đóng"]) {
                    assert!(text.contains(item), "{tab:?} {w}: {item}\n{text}");
                }
            }
            if tab != Tab::Theme {
                assert!(!footer(&mut app, 120, 40).contains("Thay đổi"));
            }
        }
        // Form thêm lịch có footer riêng; bấm "Esc Đóng form" đóng form.
        app.apply(Action::OpenSettings(Tab::Calendars));
        app.apply(Action::Calendar(CalendarAction::Add));
        let text = footer(&mut app, 120, 40);
        assert!(
            text.contains("Enter Lưu") && text.contains("Esc Đóng form"),
            "{text}"
        );
        click(&mut app, Action::Close);
        assert_eq!(app.settings, Some(Tab::Calendars));
        // Bấm "Tab Chuyển tab".
        draw(&mut app, 120, 40);
        click(&mut app, Action::NextTab(1));
        assert_eq!(app.settings, Some(Tab::Theme));
    }

    #[test]
    fn about_tab_shows_the_config_file_and_its_limit() {
        let mut app = app_with_calendars();
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        let path = home
            .clone()
            .unwrap_or_else(std::env::temp_dir)
            .join(".config/lich/config.toml");
        app.config = Config::empty_at(path.clone());
        let shown = settings::display_path(&path);
        if home.is_some() && !cfg!(windows) {
            assert_eq!(shown, "~/.config/lich/config.toml");
        }
        app.apply(Action::OpenSettings(Tab::About));
        let screen = draw(&mut app, 120, 40);
        assert!(screen.contains(&shown), "{screen}");
        assert!(screen.contains("hãy mở lại lich để áp dụng"), "{screen}");
        // Lưu ý này là dòng cuối, ngay sau dòng về giấy phép.
        let rows: Vec<&str> = screen.lines().collect();
        let license = rows.iter().position(|l| l.contains("THIRD-PARTY")).unwrap();
        let note = rows
            .iter()
            .position(|l| l.contains("Sau khi sửa file cấu hình"))
            .unwrap();
        assert!(note > license && note <= license + 2, "{screen}");
        // Tab Lịch không hiện file cấu hình.
        app.apply(Action::OpenSettings(Tab::Calendars));
        let screen = draw(&mut app, 120, 40);
        assert!(!screen.contains(&shown) && !screen.contains("[[calendars]]"));
    }

    #[test]
    fn footer_has_the_common_buttons() {
        let mut app = app();
        let screen = draw(&mut app, MIN_WIDTH, MIN_HEIGHT);
        let footer = screen.lines().nth(MIN_HEIGHT as usize - 2).unwrap();
        for label in [". Hôm nay", "c Lịch", "o Tùy chọn", "t Theme", "q Thoát"] {
            assert!(footer.contains(label), "{footer}");
        }
        assert!(footer.find("Tùy chọn").unwrap() < footer.find("Lịch").unwrap());
        assert!(!screen.contains("Trợ giúp"));
    }

    #[test]
    fn renders_side_by_side_and_clicks() {
        let mut app = app();
        // Đủ cao để khung Chi tiết ngày (dưới lưới) hiện hết.
        let screen = draw(&mut app, 120, 60);
        // Lưới là khung active: viền đôi. Chi tiết ngày có viền đậm.
        assert!(screen.contains("╔ Lịch âm dương ═"));
        assert!(screen.contains("Tháng 12/2026"));
        assert!(screen.contains(" Hôm nay "));
        assert!(screen.contains("┏ Chi tiết ngày ━"));
        assert!(screen.contains("Ngày Kỷ Tỵ"));
        // 21/12/2026: Giờ tốt có chữ Hán, và phần mặt trăng.
        assert!(
            screen.contains("丑") && screen.contains("Giờ tốt"),
            "{screen}"
        );
        assert!(screen.contains("Mặt trăng") && screen.contains("Trăng khuyết đầu tháng"));
        assert!(screen.contains("trăng tròn sau 3 ngày"));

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
            app.apply(Action::ThemePick(index));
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

    /// App với một lịch có 3 sự kiện: hai sự kiện ngày 21/12/2026 (hôm nay
    /// của test) và một sự kiện sắp tới. Sự kiện đầu có địa điểm, link và mô tả HTML.
    fn app_with_events() -> App {
        let dir = std::env::temp_dir().join(format!(
            "lich-events-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("demo.ics");
        std::fs::write(
            &file,
            "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nDTSTART:20261221T090000\r\n\
DTEND:20261221T103000\r\nSUMMARY:Họp nhóm\r\nLOCATION:Phòng 3\\, tầng 2\r\n\
URL:https://meet.example/abc\r\nDESCRIPTION:Tài liệu: <a href=\"https://docs.example/x\">\r\n \
bản nháp</a><br>Gọi lại sau.\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:2\r\n\
DTSTART;VALUE=DATE:20261221\r\nSUMMARY:Ngày hội\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\n\
UID:3\r\nDTSTART;VALUE=DATE:20261224\r\nSUMMARY:Đêm Giáng sinh\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n",
        )
        .unwrap();
        let mut config = Config::in_memory();
        // Lịch có sẵn có bản nhúng: tắt nó để danh sách chỉ có sự kiện của test.
        config.set_builtin_enabled("ngay-le", false).unwrap();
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
        app.config = config;
        std::fs::remove_dir_all(&dir).unwrap();
        app
    }

    #[test]
    fn tab_makes_the_event_list_active() {
        let none = KeyModifiers::NONE;
        let mut app = app_with_events();
        // Hai sự kiện trong ngày và một sự kiện sắp tới.
        assert_eq!(app.event_count(), 3);
        press(&mut app, KeyCode::Tab, none);
        assert_eq!(app.active, Panel::Events);
        // Mũi tên lên xuống chọn sự kiện, không đổi ngày.
        press(&mut app, KeyCode::Down, none);
        press(&mut app, KeyCode::Down, none);
        press(&mut app, KeyCode::Down, none);
        assert_eq!(app.event_cursor, 2);
        assert_eq!(app.selected, SolarDate::new(2026, 12, 21));
        press(&mut app, KeyCode::Left, none);
        assert_eq!(app.selected, SolarDate::new(2026, 12, 21));
        // Enter mở Chi tiết sự kiện; Esc đóng hộp, rồi đưa khung active về lưới, rồi thoát.
        press(&mut app, KeyCode::Enter, none);
        let screen = draw(&mut app, 120, 40);
        assert!(screen.contains("Chi tiết sự kiện") && screen.contains("Đêm Giáng sinh"));
        press(&mut app, KeyCode::Esc, none);
        assert!(app.popup.is_none() && app.active == Panel::Events);
        press(&mut app, KeyCode::Esc, none);
        assert!(app.active == Panel::Grid && !app.quit);
        press(&mut app, KeyCode::Esc, none);
        assert!(app.quit);
    }

    #[test]
    fn changing_day_resets_the_event_cursor() {
        let none = KeyModifiers::NONE;
        let mut app = app_with_events();
        press(&mut app, KeyCode::Tab, none);
        press(&mut app, KeyCode::Down, none);
        assert_eq!(app.event_cursor, 1);
        // Ngày 22/12 chỉ có sự kiện sắp tới.
        app.apply(Action::Days(1));
        assert_eq!(app.event_cursor, 0);
        // Một ngày không có sự kiện nào: khung active về lưới, và Tab bỏ qua khung Sự kiện.
        app.apply(Action::Years(1));
        assert_eq!(app.active, Panel::Grid);
        press(&mut app, KeyCode::Tab, none);
        assert_eq!(app.active, Panel::Detail);
    }

    #[test]
    fn mouse_opens_events_and_returns_to_the_grid() {
        let mut app = app_with_events();
        let screen = draw(&mut app, 120, 40);
        assert!(screen.contains("Họp nhóm") && screen.contains("Ngày hội"));
        click(&mut app, Action::OpenEvent(1));
        assert!(app.popup.is_some() && app.active == Panel::Events);
        assert_eq!(app.event_cursor, 1);
        // Bấm bên ngoài hộp thì đóng hộp.
        draw(&mut app, 120, 40);
        click_at(&mut app, 0, 0);
        assert!(app.popup.is_none());
        // Bấm vào một ô ngày: lưới thành khung active.
        draw(&mut app, 120, 40);
        click(&mut app, Action::Select(SolarDate::new(2026, 12, 24)));
        assert_eq!(app.active, Panel::Grid);
        assert_eq!(app.selected, SolarDate::new(2026, 12, 24));
    }

    #[test]
    fn tab_cycles_through_the_panels() {
        let none = KeyModifiers::NONE;
        let mut app = app_with_events();
        draw(&mut app, 120, 40);
        assert_eq!(app.active, Panel::Grid);
        for want in [Panel::Events, Panel::Detail, Panel::Grid] {
            press(&mut app, KeyCode::Tab, none);
            assert_eq!(app.active, want);
        }
        for want in [Panel::Detail, Panel::Events, Panel::Grid] {
            press(&mut app, KeyCode::BackTab, KeyModifiers::SHIFT);
            assert_eq!(app.active, want);
        }
        // Khung không có trên màn hình thì Tab bỏ qua: ở 120×25, Chi tiết ngày không vừa.
        draw(&mut app, 120, 25);
        assert!(app.detail_area == Rect::default());
        press(&mut app, KeyCode::Tab, none);
        press(&mut app, KeyCode::Tab, none);
        assert_eq!(app.active, Panel::Grid);
    }

    #[test]
    fn keys_act_on_the_active_panel_only() {
        let none = KeyModifiers::NONE;
        let mut app = app_with_events();
        draw(&mut app, 120, 40);
        app.active = Panel::Detail;
        let day = app.selected;
        // Mũi tên không đổi ngày; chúng cuộn Chi tiết ngày.
        press(&mut app, KeyCode::Left, none);
        press(&mut app, KeyCode::Down, none);
        press(&mut app, KeyCode::Char('j'), none);
        assert_eq!((app.selected, app.detail_scroll), (day, 2));
        press(&mut app, KeyCode::Char('k'), none);
        assert_eq!(app.detail_scroll, 1);
        press(&mut app, KeyCode::PageDown, none);
        assert_eq!(app.detail_scroll, 1 + app.detail_page);
        press(&mut app, KeyCode::PageUp, none);
        press(&mut app, KeyCode::PageUp, none);
        assert_eq!(app.detail_scroll, 0);
        // Enter chỉ có tác dụng ở khung Sự kiện.
        press(&mut app, KeyCode::Enter, none);
        assert!(app.popup.is_none());
        // Phím chung có tác dụng ở mọi khung.
        app.apply(Action::Days(3));
        press(&mut app, KeyCode::Char('.'), none);
        assert_eq!(app.selected, app.opts.today);
        assert_eq!(app.active, Panel::Detail);
        // Esc đưa khung active về lưới, rồi thoát.
        press(&mut app, KeyCode::Esc, none);
        assert!(app.active == Panel::Grid && !app.quit);
        press(&mut app, KeyCode::Esc, none);
        assert!(app.quit);
    }

    #[test]
    fn page_keys_move_through_the_event_list() {
        let none = KeyModifiers::NONE;
        let mut app = app_with_events();
        draw(&mut app, 120, 40);
        press(&mut app, KeyCode::Tab, none);
        press(&mut app, KeyCode::PageDown, none);
        assert_eq!(app.event_cursor, 2);
        press(&mut app, KeyCode::PageUp, none);
        assert_eq!(app.event_cursor, 0);
    }

    #[test]
    fn a_click_makes_its_panel_active() {
        let mut app = app_with_events();
        draw(&mut app, 120, 40);
        let detail = app.detail_area;
        click_at(&mut app, detail.x + 3, detail.y + 2);
        assert_eq!(app.active, Panel::Detail);
        // Nút điều hướng ở trong lưới: lưới thành khung active, và tháng đổi.
        draw(&mut app, 120, 40);
        click(&mut app, Action::Months(1));
        assert_eq!(app.active, Panel::Grid);
        assert_eq!(app.selected.month, 1);
        // Click vào "Tab Khung" ở footer chuyển khung.
        let screen = draw(&mut app, 120, 40);
        assert!(screen.contains("←↑↓→ Ngày   Tab Khung"));
        click(&mut app, Action::CyclePanel(1));
        assert_eq!(
            app.active,
            Panel::Detail,
            "tháng 1/2027 không có sự kiện hôm nay"
        );
    }

    #[test]
    fn a_click_anywhere_in_a_panel_makes_it_active() {
        // Ngày không có sự kiện nào trong ngày hay sắp tới: khung Sự kiện trống
        // nhưng click vẫn làm nó active.
        let mut app = app();
        for (width, height) in [(120, 40), (80, 44)] {
            draw(&mut app, width, height);
            for (area, panel) in [
                (app.events_area, Panel::Events),
                (app.detail_area, Panel::Detail),
                (app.grid_area, Panel::Grid),
            ] {
                assert!(area != Rect::default(), "{panel:?}");
                // Bốn góc, giữa và một điểm trên viền phải.
                let points = [
                    (area.x, area.y),
                    (area.right() - 1, area.y),
                    (area.x, area.bottom() - 1),
                    (area.right() - 1, area.bottom() - 1),
                    (area.x + area.width / 2, area.y + area.height / 2),
                    (area.right() - 1, area.y + area.height / 2),
                ];
                for (x, y) in points {
                    app.active = if panel == Panel::Grid {
                        Panel::Detail
                    } else {
                        Panel::Grid
                    };
                    click_at(&mut app, x, y);
                    assert_eq!(app.active, panel, "{width}×{height} ({x},{y})");
                    assert!(app.popup.is_none());
                    draw(&mut app, width, height);
                }
            }
        }
    }

    #[test]
    fn active_panel_has_a_double_border_and_its_own_footer() {
        let mut app = app_with_events();
        app.active = Panel::Events;
        let screen = draw(&mut app, 120, 40);
        assert!(screen.contains("╔ Sự kiện ═") && screen.contains("┏ Lịch âm dương ━"));
        assert!(screen.contains("┏ Chi tiết ngày ━"));
        assert!(screen.contains("↑↓ Chọn   Enter Mở   Tab Khung"));
        assert!(screen.contains(". Hôm nay"));
        app.active = Panel::Detail;
        let screen = draw(&mut app, 120, 40);
        assert!(screen.contains("╔ Chi tiết ngày ═") && screen.contains("↑↓ Cuộn   Tab Khung"));
    }

    #[test]
    fn scrollbar_shows_only_when_the_text_overflows() {
        let mut app = app_with_events();
        let column = |screen: &str, x: usize| -> String {
            screen
                .lines()
                .map(|l| l.chars().nth(x).unwrap_or(' '))
                .collect()
        };
        // 120×36: Chi tiết ngày dài hơn khung; Sự kiện vừa khung.
        let screen = draw(&mut app, 120, 36);
        let (detail, events) = (app.detail_area, app.events_area);
        let right = column(&screen, (detail.x + detail.width - 1) as usize);
        assert!(
            right.contains('▲') && right.contains('█') && right.contains('▼'),
            "{right}"
        );
        let thumb = right.find('█').unwrap();
        assert!(
            thumb < right.len() / 2 + detail.y as usize,
            "con chạy ở đầu: {right}"
        );
        let side = column(&screen, (events.x + events.width - 1) as usize);
        assert!(!side.contains('▲') && !side.contains('█'), "{side}");
        // Cuộn đến cuối: con chạy chạm ▼.
        app.apply(Action::ScrollDetail(1000));
        let screen = draw(&mut app, 120, 36);
        let right: Vec<char> = column(&screen, (detail.x + detail.width - 1) as usize)
            .chars()
            .collect();
        let end = right.iter().position(|&c| c == '▼').unwrap();
        assert_eq!(right[end - 1], '█', "{right:?}");
    }

    #[test]
    fn hovering_an_event_highlights_it() {
        let mut app = app_with_events();
        draw(&mut app, 120, 40);
        let (rect, _) = *app
            .hits
            .iter()
            .find(|(_, a)| *a == Action::OpenEvent(1))
            .unwrap();
        let reversed = |app: &mut App| {
            let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
            terminal.draw(|frame| render(frame, app)).unwrap();
            let buffer = terminal.backend().buffer().clone();
            (rect.x..rect.x + rect.width)
                .any(|x| buffer[(x, rect.y)].modifier.contains(Modifier::REVERSED))
        };
        assert!(!reversed(&mut app));
        app.hover = Some(Position::new(rect.x + 2, rect.y));
        assert!(reversed(&mut app));
        // Sự kiện đang chọn (khi khung Sự kiện active) giữ màu chọn.
        app.active = Panel::Events;
        app.event_cursor = 1;
        assert!(!reversed(&mut app));
    }

    #[test]
    fn event_popup_fields_links_and_copy() {
        let mut app = app_with_events();
        // Sự kiện cả ngày "Ngày hội" đứng đầu; "Họp nhóm" là sự kiện thứ hai.
        app.apply(Action::OpenEvent(1));
        let screen = draw(&mut app, 120, 40);
        for text in [
            "Họp nhóm",
            "Demo",
            "Thứ Hai, 21/12/2026 · 09:00–10:30",
            "hôm nay",
            "13/11 năm Bính Ngọ",
            "Phòng 3, tầng 2",
            // Địa điểm là chữ thường, với link bản đồ [1].
            "Phòng 3, tầng 2 [1]",
            "https://meet.example/abc [2]",
            "bản nháp (https://docs.example/x) [3]",
            "Gọi lại sau.",
            // Ba link: phím 1 đến 3.
            "1-3 Mở link",
            "y Copy ",
        ] {
            assert!(screen.contains(text), "{text}\n{screen}");
        }

        // Phím 3 mở link thứ ba; bấm vào link thứ hai.
        press(&mut app, KeyCode::Char('3'), KeyModifiers::NONE);
        assert_eq!(app.last_opened.as_deref(), Some("https://docs.example/x"));
        draw(&mut app, 120, 40);
        click(&mut app, Action::OpenLink(1));
        assert_eq!(app.last_opened.as_deref(), Some("https://meet.example/abc"));
        // Bấm vào chữ của địa điểm: tìm trên Google Maps.
        let screen = draw(&mut app, 120, 40);
        let line = screen.lines().find(|l| l.contains("Phòng 3")).unwrap();
        let row = screen.lines().position(|l| l.contains("Phòng 3")).unwrap() as u16;
        let col = line.split("Phòng").next().unwrap().chars().count() as u16;
        click_at(&mut app, col + 1, row);
        assert_eq!(
            app.last_opened.as_deref(),
            Some("https://www.google.com/maps/search/Ph%C3%B2ng+3%2C+t%E1%BA%A7ng+2")
        );
        // Phím 9: không có link thứ 9.
        assert_eq!(
            app.key_action(key(KeyCode::Char('9'), KeyModifiers::NONE)),
            None
        );

        // Không còn nút copy từng trường.
        assert!(!screen.contains("⧉"));
        // Phím y, hoặc bấm "y Copy" ở footer: copy mọi trường.
        draw(&mut app, 120, 40);
        click(&mut app, Action::Copy);
        assert!(draw(&mut app, 120, 40).contains("Đã copy"));
        app.last_copy = None;
        press(&mut app, KeyCode::Char('y'), KeyModifiers::NONE);
        let all = app.last_copy.clone().unwrap();
        assert!(all.starts_with("Họp nhóm\nLịch: Demo\nThời gian: Thứ Hai, 21/12/2026"));
        assert!(all.contains("Địa điểm: Phòng 3, tầng 2"));
        assert!(all.contains("Mô tả:\nTài liệu: bản nháp (https://docs.example/x)\nGọi lại sau."));
        assert!(!all.contains("hôm nay"));
    }

    #[test]
    fn event_panel_position_follows_the_width() {
        let mut app = app_with_events();
        // Rộng: Sự kiện ở bên phải, cùng hàng với tiêu đề của lưới.
        let screen = draw(&mut app, 120, 40);
        let top = screen.lines().nth(1).unwrap();
        assert!(top.contains("Lịch âm dương") && top.contains("Sự kiện"));
        let detail = screen
            .lines()
            .position(|l| l.contains("Chi tiết ngày"))
            .unwrap();
        assert!(detail > 20);
        // Hẹp: lưới, rồi Sự kiện, rồi Chi tiết ngày.
        let screen = draw(&mut app, 70, 45);
        let row = |name: &str| screen.lines().position(|l| l.contains(name)).unwrap();
        assert!(row("Lịch âm dương") < row(" Sự kiện "));
        assert!(row(" Sự kiện ") < row(" Chi tiết ngày "));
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
        assert!(screen.contains("Ngày nghỉ ở Việt Nam"));
        assert!(screen.contains("chưa tải · raw.githubusercontent.com"));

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

        // Esc đóng Cài đặt.
        press(&mut app, KeyCode::Esc, none);
        assert!(app.settings.is_none() && app.page.is_none() && !app.quit);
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
    fn outside_days_are_off_by_default_and_a_click_changes_month() {
        let mut app = app();
        app.apply(Action::Select(SolarDate::new(2026, 12, 15)));
        let next = Action::Select(SolarDate::new(2027, 1, 1));
        draw(&mut app, 120, 40);
        assert!(!app.hits.iter().any(|(_, a)| *a == next));

        app.apply(Action::OpenSettings(Tab::Options));
        app.apply(Action::OptionToggle(3));
        app.apply(Action::CloseSettings);
        assert!(app.config.show_outside_days());
        draw(&mut app, 120, 40);
        click(&mut app, next);
        assert_eq!(app.selected, SolarDate::new(2027, 1, 1));
    }

    #[test]
    fn go_to_solar_lunar_and_offset() {
        let mut app = app();
        app.apply(Action::Select(SolarDate::new(2026, 12, 21)));
        let none = KeyModifiers::NONE;
        let typed = |app: &mut App, text: &str| {
            for c in text.chars() {
                press(app, KeyCode::Char(c), none);
            }
        };

        // Dương lịch: chữ số đầu tiên thay giá trị điền sẵn.
        press(&mut app, KeyCode::Char('g'), none);
        typed(&mut app, "31");
        press(&mut app, KeyCode::Tab, none);
        typed(&mut app, "2");
        press(&mut app, KeyCode::Enter, none);
        assert!(app.goto.is_some(), "31/02 không tồn tại");
        assert!(draw(&mut app, 50, 21).contains("Ngày không tồn tại"));
        press(&mut app, KeyCode::BackTab, none);
        typed(&mut app, "5");
        press(&mut app, KeyCode::Enter, none);
        assert!(app.goto.is_none());
        assert_eq!(app.selected, SolarDate::new(2026, 2, 5));

        // Âm lịch: đổi chế độ giữ ngày đích; mùng 1 Tết Đinh Mùi.
        press(&mut app, KeyCode::Char('g'), none);
        press(&mut app, KeyCode::Right, none);
        typed(&mut app, "1");
        press(&mut app, KeyCode::Tab, none);
        typed(&mut app, "1");
        press(&mut app, KeyCode::Tab, none);
        typed(&mut app, "2027");
        press(&mut app, KeyCode::Enter, none);
        assert_eq!(app.selected, SolarDate::new(2027, 2, 6));

        // Số ngày chênh lệch, tính từ ngày được chọn.
        press(&mut app, KeyCode::Char('g'), none);
        press(&mut app, KeyCode::Left, none);
        typed(&mut app, "-37");
        press(&mut app, KeyCode::Enter, none);
        assert_eq!(app.selected, SolarDate::new(2026, 12, 31));

        // Ngoài phạm vi: báo lỗi; `Esc` đóng hộp và không đổi ngày.
        press(&mut app, KeyCode::Char('g'), none);
        press(&mut app, KeyCode::Left, none);
        typed(&mut app, "99999");
        assert!(draw(&mut app, 120, 40).contains("App chỉ hỗ trợ năm 1900–2100"));
        press(&mut app, KeyCode::Esc, none);
        assert!(app.goto.is_none() && !app.quit);
        assert_eq!(app.selected, SolarDate::new(2026, 12, 31));
    }

    #[test]
    fn go_to_button_fits_and_the_box_takes_the_mouse() {
        let mut app = app();
        for (width, height) in [(MIN_WIDTH, MIN_HEIGHT), (120, 40)] {
            let screen = draw(&mut app, width, height);
            assert!(
                screen.contains(" Hôm nay   Đi đến "),
                "{width}x{height}\n{screen}"
            );
            click(&mut app, Action::OpenGoTo);
            draw(&mut app, width, height);
            click(&mut app, Action::GoTo(GoToAction::Submit));
            assert!(app.goto.is_none());
            draw(&mut app, width, height);
            click(&mut app, Action::OpenGoTo);
            draw(&mut app, width, height);
            click_at(&mut app, 0, 0);
            assert!(app.goto.is_none());
        }
    }

    #[test]
    fn options_screen() {
        let none = KeyModifiers::NONE;
        let mut app = app();
        press(&mut app, KeyCode::Char('o'), none);
        let screen = draw(&mut app, 100, 30);
        assert!(screen.contains("Ngày đầu tuần") && screen.contains("‹ Thứ Hai ›"));

        // Ngày đầu tuần: Chủ nhật, lưới đổi ngay.
        press(&mut app, KeyCode::Char(' '), none);
        assert_eq!(app.opts.week_start, WeekStart::Sunday);
        assert!(app.config.week_starts_sunday());
        // Khung Cài đặt che lưới: đóng nó để xem lưới, rồi mở lại.
        press(&mut app, KeyCode::Esc, none);
        let screen = draw(&mut app, 100, 30);
        let header = screen.lines().find(|l| l.contains("CN")).unwrap();
        assert!(header.find("CN").unwrap() < header.find("T2").unwrap());
        press(&mut app, KeyCode::Char('o'), none);
        press(&mut app, KeyCode::Down, none);

        // Chữ Hán và tự cập nhật.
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
        assert!(app.settings.is_none() && !app.quit);
    }

    #[test]
    fn no_cjk_flag_wins_for_this_run() {
        let mut app = app();
        app.no_cjk_flag = true;
        app.opts.cjk = false;
        app.apply(Action::OpenSettings(Tab::Options));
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
        // OPEN=c|o|t|i mở tab tương ứng; OPEN=k mở tab Phím tắt; OPEN=e mở sự kiện đầu tiên.
        if let Ok(open) = std::env::var("OPEN") {
            if open == "e" {
                app.apply(Action::OpenEvent(0));
            }
            let tab = match open.chars().next() {
                Some('e') => None,
                Some('k') => Some(Tab::Keys),
                Some(c) => Tab::from_key(c),
                None => None,
            };
            if let Some(tab) = tab {
                app.apply(Action::OpenSettings(tab));
            }
        }
        // ACTIVE=e|d: khung Sự kiện hoặc Chi tiết ngày là khung active.
        match std::env::var("ACTIVE").as_deref() {
            Ok("e") => app.active = Panel::Events,
            Ok("d") => app.active = Panel::Detail,
            _ => {}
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
                // Góc dưới trái của cột trái và góc dưới phải của khung "Chi tiết ngày".
                let left = lines
                    .iter()
                    .rposition(|l| l.chars().take(50).any(|c| c == '╚' || c == '┗'))
                    .unwrap();
                let right = lines
                    .iter()
                    .rposition(|l| l.trim_end().ends_with("╝│") || l.trim_end().ends_with("┛│"))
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
                    matches!(last_box.chars().nth(1), Some('╚' | '┗')),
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
        app.mouse(event);
    }

    fn dialog_is_open(app: &App) -> bool {
        app.settings.is_some()
    }

    #[test]
    fn settings_close_with_x_or_outside_click() {
        for tab in Tab::ALL {
            let open = Action::OpenSettings(tab);
            // Nút [x].
            let mut app = app();
            app.apply(open);
            let screen = draw(&mut app, 120, 40);
            assert!(screen.contains("[x]"), "{open:?}");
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
    fn outside_click_keeps_the_chosen_theme() {
        let mut app = app();
        let original = app.theme().id;
        app.apply(Action::OpenSettings(Tab::Theme));
        app.apply(Action::ThemeMove(1));
        let chosen = app.theme().id;
        assert_ne!(chosen, original);
        draw(&mut app, 120, 40);
        click_at(&mut app, 0, 0);
        assert!(app.settings.is_none());
        assert_eq!(app.theme().id, chosen);
        assert_eq!(app.config.theme(), Some(chosen));
    }
}

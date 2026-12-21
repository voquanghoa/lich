//! Chế độ tương tác: lưới tháng, khung chi tiết, phím và chuột.

use std::io;

use ratatui::Frame;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::{Alignment, Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

use crate::canchi;
use crate::lunar::{SolarDate, days_in_month, solar_to_lunar};
use crate::nav;
use crate::print::{self, PrintOptions, WeekStart};

/// Kích thước terminal nhỏ nhất.
const MIN_WIDTH: u16 = 50;
const MIN_HEIGHT: u16 = 20;
/// Chiều rộng nhỏ nhất để đặt lưới và khung chi tiết cạnh nhau.
const SIDE_BY_SIDE_WIDTH: u16 = 100;

/// Một hành động của người dùng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Days(i64),
    Months(i32),
    Years(i32),
    Today,
    Month(u32),
    Select(SolarDate),
    ScrollDetail(i32),
    ToggleHelp,
    /// `Esc`: đóng màn hình phụ, hoặc thoát nếu không có màn hình phụ.
    Close,
    Quit,
}

/// Trạng thái của chế độ tương tác.
pub struct App {
    pub selected: SolarDate,
    pub opts: PrintOptions,
    pub help: bool,
    pub quit: bool,
    detail_scroll: u16,
    detail_lines: u16,
    hover: Option<Position>,
    /// Vùng bấm được trên màn hình, tính lại mỗi lần vẽ.
    hits: Vec<(Rect, Action)>,
    detail_area: Rect,
}

impl App {
    pub fn new(opts: PrintOptions) -> Self {
        Self {
            selected: opts.today,
            opts,
            help: false,
            quit: false,
            detail_scroll: 0,
            detail_lines: 0,
            hover: None,
            hits: Vec::new(),
            detail_area: Rect::default(),
        }
    }

    pub fn apply(&mut self, action: Action) {
        let s = self.selected;
        match action {
            Action::Days(n) => self.select(nav::add_days(s, n)),
            Action::Months(n) => self.select(nav::add_months(s, n)),
            Action::Years(n) => self.select(nav::add_years(s, n)),
            Action::Today => self.select(self.opts.today),
            Action::Month(m) => self.select(nav::with_month(s, m)),
            Action::Select(date) => self.select(date),
            Action::ScrollDetail(n) => {
                let max = self.detail_lines.saturating_sub(1) as i32;
                self.detail_scroll = (self.detail_scroll as i32 + n).clamp(0, max) as u16;
            }
            Action::ToggleHelp => self.help = !self.help,
            Action::Close if self.help => self.help = false,
            Action::Close | Action::Quit => self.quit = true,
        }
    }

    fn select(&mut self, date: SolarDate) {
        if date != self.selected {
            self.selected = date;
            self.detail_scroll = 0;
        }
    }

    /// Hành động của một phím.
    pub fn key_action(key: KeyEvent) -> Option<Action> {
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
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
            KeyCode::Char('c') if ctrl => Action::Quit,
            KeyCode::Char('q') => Action::Quit,
            KeyCode::Esc => Action::Close,
            _ => return None,
        })
    }

    /// Hành động của một sự kiện chuột (không gồm di chuột).
    pub fn mouse_action(&self, mouse: MouseEvent) -> Option<Action> {
        let pos = Position::new(mouse.column, mouse.row);
        let in_detail = self.detail_area.contains(pos);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => self
                .hits
                .iter()
                .find(|(rect, _)| rect.contains(pos))
                .map(|&(_, action)| action),
            MouseEventKind::ScrollUp if in_detail => Some(Action::ScrollDetail(-1)),
            MouseEventKind::ScrollDown if in_detail => Some(Action::ScrollDetail(1)),
            MouseEventKind::ScrollUp => Some(Action::Months(-1)),
            MouseEventKind::ScrollDown => Some(Action::Months(1)),
            _ => None,
        }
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
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    if let Some(action) = App::key_action(key) {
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
        }
        Ok(())
    })();
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

// Màu cố định. Bước theme sẽ thay các màu này.
const TITLE: Style = Style::new().fg(Color::Green).add_modifier(Modifier::BOLD);
const SUBTITLE: Style = Style::new().fg(Color::Green);
const SATURDAY: Style = Style::new().fg(Color::Red);
const SUNDAY: Style = Style::new()
    .fg(Color::LightRed)
    .add_modifier(Modifier::BOLD);
const SPECIAL: Style = Style::new().fg(Color::Cyan);
const TODAY: Style = Style::new().fg(Color::Black).bg(Color::Yellow);
const SELECTED: Style = Style::new().fg(Color::Black).bg(Color::Cyan);
const DIM: Style = Style::new().add_modifier(Modifier::DIM);
const BUTTON: Style = Style::new().fg(Color::White).bg(Color::DarkGray);
const BUTTON_HOVER: Style = Style::new().fg(Color::Black).bg(Color::Cyan);

pub fn render(frame: &mut Frame, app: &mut App) {
    app.hits.clear();
    app.detail_area = Rect::default();
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let text = format!("Cửa sổ quá nhỏ (cần ≥ {MIN_WIDTH}×{MIN_HEIGHT})");
        let y = area.y + area.height / 2;
        let line = Rect::new(area.x, y, area.width, 1);
        frame.render_widget(Paragraph::new(text).alignment(Alignment::Center), line);
        return;
    }

    let [title, buttons, months, body, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);

    render_title(frame, app, title);
    render_buttons(frame, app, buttons);
    render_months(frame, app, months);

    let weeks = week_count(app.selected, app.opts.week_start);
    if body.width >= SIDE_BY_SIDE_WIDTH {
        let grid_width = ((body.width - 2) * 55 / 100 / 7).clamp(7, 14) * 7;
        let [grid, _, detail] = Layout::horizontal([
            Constraint::Length(grid_width),
            Constraint::Length(2),
            Constraint::Min(0),
        ])
        .areas(body);
        render_grid(frame, app, grid);
        render_detail(frame, app, detail);
    } else {
        let cell_height = if body.height >= 1 + weeks * 3 + 6 {
            3
        } else {
            2
        };
        let [grid, detail] = Layout::vertical([
            Constraint::Length(1 + weeks * cell_height),
            Constraint::Min(0),
        ])
        .areas(body);
        render_grid(frame, app, grid);
        render_detail(frame, app, detail);
    }

    let hints = if footer.width >= 90 {
        "←↑↓→ ngày · Shift+↑↓ tháng · Shift+←→ năm · . hôm nay · ? trợ giúp · q thoát"
    } else {
        "? trợ giúp · q thoát"
    };
    frame.render_widget(
        Paragraph::new(hints)
            .style(DIM)
            .alignment(Alignment::Center),
        footer,
    );

    if app.help {
        render_help(frame, area);
    }
}

fn render_title(frame: &mut Frame, app: &App, area: Rect) {
    let s = app.selected;
    let lunar = solar_to_lunar(s);
    let leap = if lunar.leap { " nhuận" } else { "" };
    let lines = vec![
        Line::styled(
            format!("LỊCH ÂM DƯƠNG - THÁNG {}/{}", s.month, s.year),
            TITLE,
        ),
        Line::styled(
            format!(
                "Âm lịch {}/{}{leap} · Ngày {}, năm {}",
                lunar.day,
                lunar.month,
                canchi::day(s.jd()).vi(),
                canchi::year(lunar.year).vi()
            ),
            SUBTITLE,
        ),
    ];
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center), area);
}

/// Vẽ một hàng nút ở giữa `area` và ghi vùng bấm của mỗi nút.
fn render_button_row(
    frame: &mut Frame,
    app: &mut App,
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
            BUTTON_HOVER
        } else {
            BUTTON
        };
        frame.render_widget(Paragraph::new(label.as_str()).style(style), rect);
        app.hits.push((rect, *action));
        x += width + gap;
    }
}

fn render_buttons(frame: &mut Frame, app: &mut App, area: Rect) {
    let items = [
        (" « Năm ", Action::Years(-1)),
        (" ‹ Tháng ", Action::Months(-1)),
        (" Hôm nay ", Action::Today),
        (" Tháng › ", Action::Months(1)),
        (" Năm » ", Action::Years(1)),
    ]
    .map(|(label, action)| (label.to_string(), action, false));
    render_button_row(frame, app, area, &items);
}

fn render_months(frame: &mut Frame, app: &mut App, area: Rect) {
    let items: Vec<(String, Action, bool)> = (1..=12)
        .map(|m| {
            let label = format!("{:^4}", format!("T{m}"));
            (label, Action::Month(m), m == app.selected.month)
        })
        .collect();
    render_button_row(frame, app, area, &items);
}

/// Cột (0..7) của ngày trong tuần (0 = Thứ Hai).
fn column(weekday: u8, start: WeekStart) -> u16 {
    match start {
        WeekStart::Monday => weekday as u16,
        WeekStart::Sunday => ((weekday + 1) % 7) as u16,
    }
}

fn week_count(date: SolarDate, start: WeekStart) -> u16 {
    let first = SolarDate::new(date.year, date.month, 1);
    let offset = column(first.weekday(), start);
    (offset + days_in_month(date.year, date.month) as u16).div_ceil(7)
}

fn weekday_style(weekday: u8) -> Style {
    match weekday {
        5 => SATURDAY,
        6 => SUNDAY,
        _ => Style::new(),
    }
}

fn render_grid(frame: &mut Frame, app: &mut App, area: Rect) {
    const NAMES: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];
    let start = app.opts.week_start;
    let cell_width = area.width / 7;
    let weeks = week_count(app.selected, start);
    let cell_height = (area.height.saturating_sub(1) / weeks).clamp(2, 3);

    for col in 0..7u16 {
        let weekday = match start {
            WeekStart::Monday => col as u8,
            WeekStart::Sunday => ((col + 6) % 7) as u8,
        };
        let rect = Rect::new(area.x + col * cell_width, area.y, cell_width, 1);
        let style = weekday_style(weekday).add_modifier(Modifier::BOLD);
        frame.render_widget(
            Paragraph::new(NAMES[weekday as usize])
                .style(style)
                .alignment(Alignment::Center),
            rect,
        );
    }

    let (year, month) = (app.selected.year, app.selected.month);
    let offset = column(SolarDate::new(year, month, 1).weekday(), start);
    for day in 1..=days_in_month(year, month) {
        let date = SolarDate::new(year, month, day);
        let index = offset + day as u16 - 1;
        let (row, col) = (index / 7, index % 7);
        let cell = Rect::new(
            area.x + col * cell_width,
            area.y + 1 + row * cell_height,
            cell_width.saturating_sub(1),
            cell_height,
        )
        .intersection(area);

        let lunar = solar_to_lunar(date);
        let mark = match lunar.day {
            1 => "★",
            15 => "✦",
            _ => "",
        };
        let leap = if lunar.leap { "n" } else { "" };
        let lunar_text = format!("{}/{}{leap}{mark}", lunar.day, lunar.month);
        let base = weekday_style(date.weekday());
        let cell_style = if date == app.selected {
            Some(SELECTED)
        } else if date == app.opts.today {
            Some(TODAY)
        } else if app.hovered(cell) {
            Some(Style::new().add_modifier(Modifier::REVERSED))
        } else {
            None
        };
        let lunar_style = if mark.is_empty() { base } else { SPECIAL };
        let lines = vec![
            Line::styled(format!("{day:02}"), base.add_modifier(Modifier::BOLD)),
            Line::styled(lunar_text, cell_style.map_or(lunar_style, |_| Style::new())),
        ];
        let mut paragraph = Paragraph::new(lines).alignment(Alignment::Center);
        if let Some(style) = cell_style {
            paragraph = paragraph.style(style);
        }
        frame.render_widget(paragraph, cell);
        app.hits.push((cell, Action::Select(date)));
    }
}

fn render_detail(frame: &mut Frame, app: &mut App, area: Rect) {
    if area.height < 3 {
        return;
    }
    let opts = PrintOptions {
        color: false,
        ..app.opts
    };
    let text = print::day(app.selected, &opts);
    let lines: Vec<Line> = text.lines().map(|l| Line::raw(l.to_string())).collect();
    app.detail_lines = lines.len() as u16;
    app.detail_area = area;
    let block = Block::new()
        .borders(Borders::ALL)
        .title(Span::styled(" Chi tiết ", TITLE));
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .wrap(Wrap { trim: false })
            .scroll((app.detail_scroll, 0)),
        area,
    );
}

fn render_help(frame: &mut Frame, area: Rect) {
    let rows = [
        ("← →", "ngày trước / ngày sau"),
        ("↑ ↓", "tuần trước / tuần sau"),
        ("Shift+↑ ↓", "tháng trước / tháng sau"),
        ("Shift+← →", "năm trước / năm sau"),
        ("Home, .", "về hôm nay"),
        ("Chuột", "bấm nút, bấm ô ngày, cuộn để đổi tháng"),
        ("?", "đóng trợ giúp"),
        ("q, Esc", "thoát"),
    ];
    let lines: Vec<Line> = rows
        .iter()
        .map(|(key, what)| {
            Line::from(vec![
                Span::styled(format!("{key:>10}  "), SPECIAL),
                Span::raw(*what),
            ])
        })
        .collect();
    let width = 56.min(area.width);
    let height = (lines.len() as u16 + 2).min(area.height);
    let rect = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, rect);
    let block = Block::new()
        .borders(Borders::ALL)
        .title(Span::styled(" Trợ giúp ", TITLE));
    frame.render_widget(Paragraph::new(lines).block(block), rect);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyEventState, MouseEvent};

    fn app() -> App {
        App::new(PrintOptions {
            color: false,
            cjk: true,
            week_start: WeekStart::Monday,
            today: SolarDate::new(2026, 12, 21),
        })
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
        if let Some(action) = App::key_action(key(code, modifiers)) {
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
    fn renders_side_by_side_and_clicks() {
        let mut app = app();
        let screen = draw(&mut app, 120, 30);
        assert!(screen.contains("LỊCH ÂM DƯƠNG - THÁNG 12/2026"));
        assert!(screen.contains(" Hôm nay "));
        assert!(screen.contains("Chi tiết"));
        assert!(screen.contains("Ngày Kỷ Tỵ"));

        // Bấm vào ô ngày 24/12 (Thứ Năm).
        let (rect, _) = *app
            .hits
            .iter()
            .find(|(_, a)| *a == Action::Select(SolarDate::new(2026, 12, 24)))
            .unwrap();
        let click = MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x + 1,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        };
        let action = app.mouse_action(click).unwrap();
        app.apply(action);
        assert_eq!(app.selected, SolarDate::new(2026, 12, 24));

        // Bấm nút "Tháng ›".
        let (rect, _) = *app
            .hits
            .iter()
            .find(|(_, a)| *a == Action::Months(1))
            .unwrap();
        let click = MouseEvent {
            column: rect.x,
            row: rect.y,
            ..click
        };
        app.apply(app.mouse_action(click).unwrap());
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
        assert!(screen.contains("Cửa sổ quá nhỏ (cần ≥ 50×20)"));
    }
}

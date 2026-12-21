//! Màn hình tùy chọn (`o`): ngày đầu tuần, chữ Hán, tự cập nhật lịch.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};

use super::{Action, App, Styles, centered, render_button_row};
use crate::print::WeekStart;

/// Số tùy chọn.
pub(super) const COUNT: usize = 3;

/// Phím khi màn hình tùy chọn đang mở.
pub(super) fn key(cursor: usize, key: KeyEvent) -> Option<Action> {
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => Some(Action::OptionCursor(-1)),
        KeyCode::Down | KeyCode::Char('j') => Some(Action::OptionCursor(1)),
        KeyCode::Char(' ') | KeyCode::Enter | KeyCode::Left | KeyCode::Right => {
            Some(Action::OptionToggle(cursor))
        }
        KeyCode::Esc | KeyCode::Char('q' | 'o') => Some(Action::Close),
        _ => None,
    }
}

impl App {
    /// Đổi tùy chọn thứ `index`, áp dụng ngay và lưu vào config.
    pub(super) fn toggle_option(&mut self, index: usize) {
        if let Some(cursor) = self.options.as_mut() {
            *cursor = index;
        }
        // Lưu thất bại thì thay đổi vẫn áp dụng cho lần chạy này.
        match index {
            0 => {
                let sunday = self.opts.week_start == WeekStart::Monday;
                self.opts.week_start = if sunday {
                    WeekStart::Sunday
                } else {
                    WeekStart::Monday
                };
                let _ = self.config.set_week_starts_sunday(sunday);
            }
            1 => {
                let show = !self.config.show_cjk();
                let _ = self.config.set_show_cjk(show);
                self.opts.cjk = show && !self.no_cjk_flag;
            }
            2 => {
                let on = !self.config.auto_update();
                let _ = self.config.set_auto_update(on);
                if on {
                    self.start_auto_updates();
                }
            }
            _ => {}
        }
    }
}

pub(super) fn render(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    let cursor = app.options.unwrap_or(0);
    let check = |on: bool| if on { "[x]" } else { "[ ]" };
    let week = match app.opts.week_start {
        WeekStart::Monday => "‹ Thứ Hai ›",
        WeekStart::Sunday => "‹ Chủ nhật ›",
    };
    let cjk_note = if app.no_cjk_flag {
        " (--no-cjk: tắt lần này)"
    } else {
        ""
    };
    let rows = [
        ("Ngày đầu tuần", week.to_string()),
        (
            "Hiện chữ Hán",
            format!("{}{cjk_note}", check(app.config.show_cjk())),
        ),
        (
            "Tự cập nhật lịch",
            check(app.config.auto_update()).to_string(),
        ),
    ];

    let rect = centered(area, 52, rows.len() as u16 + 5);
    frame.render_widget(Clear, rect);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(st.border)
        .title(Span::styled(" Tùy chọn ", st.title));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if inner.height < rows.len() as u16 + 2 {
        return;
    }

    for (i, (label, value)) in rows.iter().enumerate() {
        let r = Rect::new(inner.x, inner.y + 1 + i as u16, inner.width, 1);
        let style = if i == cursor { st.selected } else { st.text };
        let width = inner.width as usize;
        let pad = width.saturating_sub(label.chars().count() + value.chars().count() + 3);
        frame.render_widget(
            Paragraph::new(Line::from(vec![Span::styled(
                format!(" {label}{}{value}  ", " ".repeat(pad)),
                style,
            )])),
            r,
        );
        app.hits.push((r, Action::OptionToggle(i)));
    }

    let buttons = Rect::new(inner.x, inner.y + inner.height - 1, inner.width, 1);
    let items = [
        (
            " Space Đổi ".to_string(),
            Action::OptionToggle(cursor),
            false,
        ),
        (" Esc Đóng ".to_string(), Action::Close, false),
    ];
    render_button_row(frame, app, st, buttons, &items);
}

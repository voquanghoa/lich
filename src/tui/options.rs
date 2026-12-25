//! Tab Tùy chọn (`o`): ngày đầu tuần, chữ Hán, tự cập nhật lịch, ngày ngoài tháng.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::{Action, App, Styles};
use crate::print::WeekStart;

/// Số tùy chọn.
pub(super) const COUNT: usize = 4;

/// Phím của tab Tùy chọn.
pub(super) fn key(cursor: usize, key: KeyEvent) -> Option<Action> {
    match key.code {
        KeyCode::Up | KeyCode::Char('k') => Some(Action::OptionCursor(-1)),
        KeyCode::Down | KeyCode::Char('j') => Some(Action::OptionCursor(1)),
        KeyCode::Char(' ') | KeyCode::Enter | KeyCode::Left | KeyCode::Right => {
            Some(Action::OptionToggle(cursor))
        }
        _ => None,
    }
}

impl App {
    /// Đổi tùy chọn thứ `index`, áp dụng ngay và lưu vào config.
    pub(super) fn toggle_option(&mut self, index: usize) {
        self.option_cursor = index;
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
            3 => {
                let show = !self.opts.outside_days;
                self.opts.outside_days = show;
                let _ = self.config.set_show_outside_days(show);
            }
            _ => {}
        }
    }
}

/// Vẽ tab Tùy chọn trong `inner`.
pub(super) fn render(frame: &mut Frame, app: &mut App, st: &Styles, inner: Rect) {
    let cursor = app.option_cursor;
    let check = |on: bool| if on { "[✓]" } else { "[ ]" };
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
        (
            "Hiện ngày ngoài tháng",
            check(app.opts.outside_days).to_string(),
        ),
    ];

    if inner.height < rows.len() as u16 {
        return;
    }
    // Các dòng tùy chọn không rộng quá 60 cột, để nhãn và giá trị không xa nhau.
    let width = inner.width.min(60);

    for (i, (label, value)) in rows.iter().enumerate() {
        let r = Rect::new(inner.x, inner.y + i as u16, width, 1);
        let style = if i == cursor { st.selected } else { st.text };
        let width = width as usize;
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
}

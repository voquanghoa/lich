//! Trang cấu hình lịch (`c`): bật/tắt, thêm, xóa và cập nhật lịch.

use std::sync::mpsc::{self, Receiver};

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};

use super::{Action, App, Styles, centered, render_button_row};
use crate::calendars::{self, CalendarInfo, Calendars};
use crate::colour::Colour;
use crate::config::UserCalendar;

const FIELD_LABELS: [&str; 3] = ["Tên", "Nguồn", "Màu"];
const FIELD_HINTS: [&str; 3] = [
    "để trống = tên host hoặc tên file",
    "URL https://… hoặc đường dẫn file .ics",
    "#rrggbb hoặc tên màu; để trống = ngẫu nhiên",
];

/// Form thêm lịch người dùng.
#[derive(Default)]
pub(super) struct Form {
    fields: [String; 3],
    focus: usize,
    error: Option<String>,
    /// Đang tải và đọc thử nguồn lịch.
    checking: Option<Receiver<Result<(String, usize), String>>>,
}

/// Trạng thái của trang cấu hình lịch.
#[derive(Default)]
pub(super) struct CalendarPage {
    pub(super) cursor: usize,
    form: Option<Form>,
    /// Lịch người dùng đang chờ xác nhận xóa.
    confirm_delete: Option<usize>,
    /// Thông báo ở cuối trang; `true` nếu là lỗi.
    status: Option<(String, bool)>,
}

/// Hành động của trang cấu hình lịch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarAction {
    Cursor(i32),
    /// Chọn và bật/tắt lịch thứ `n`.
    Toggle(usize),
    Add,
    Delete,
    Confirm(bool),
    Refresh,
    RefreshAll,
    FormFocus(usize),
    FormNext(i32),
    FormInput(char),
    FormBackspace,
    FormSave,
}

impl App {
    /// Phím khi trang cấu hình lịch đang mở.
    pub(super) fn calendar_key(&self, page: &CalendarPage, key: KeyEvent) -> Option<Action> {
        use CalendarAction as C;
        let a = |c: CalendarAction| Some(Action::Calendar(c));
        if page.form.is_some() {
            return match key.code {
                KeyCode::Esc => Some(Action::Close),
                KeyCode::Enter => a(C::FormSave),
                KeyCode::Tab | KeyCode::Down => a(C::FormNext(1)),
                KeyCode::BackTab | KeyCode::Up => a(C::FormNext(-1)),
                KeyCode::Backspace => a(C::FormBackspace),
                KeyCode::Char(c)
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    a(C::FormInput(c))
                }
                _ => None,
            };
        }
        if page.confirm_delete.is_some() {
            return a(C::Confirm(matches!(
                key.code,
                KeyCode::Char('y' | 'Y') | KeyCode::Enter
            )));
        }
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => a(C::Cursor(-1)),
            KeyCode::Down | KeyCode::Char('j') => a(C::Cursor(1)),
            KeyCode::Char(' ') | KeyCode::Enter => a(C::Toggle(page.cursor)),
            KeyCode::Char('a') => a(C::Add),
            KeyCode::Char('d') | KeyCode::Delete => a(C::Delete),
            KeyCode::Char('r') => a(C::Refresh),
            KeyCode::Char('R') => a(C::RefreshAll),
            KeyCode::Esc | KeyCode::Char('q' | 'c') => Some(Action::Close),
            _ => None,
        }
    }

    /// Đọc lại danh sách lịch từ config và nạp lại sự kiện.
    pub(super) fn reload_calendars(&mut self) {
        let list = calendars::configured(&self.config);
        self.calendars = Calendars::load(list, self.cache.as_deref());
    }

    fn set_status(&mut self, text: String, error: bool) {
        if let Some(page) = self.page.as_mut() {
            page.status = Some((text, error));
        }
    }

    /// Tải các lịch trong nền. `manual`: báo kết quả trên trang cấu hình lịch.
    pub(super) fn update_calendars(&mut self, list: Vec<CalendarInfo>, manual: bool) {
        let Some(dir) = self.cache.clone() else {
            return;
        };
        let list: Vec<CalendarInfo> = list.into_iter().filter(|c| c.is_remote()).collect();
        if list.is_empty() {
            return;
        }
        if manual {
            self.manual.extend(list.iter().map(|c| c.key.clone()));
        }
        self.updates.push(calendars::spawn_updates(list, dir));
    }

    /// Kết quả tải thủ công của lịch `key`.
    pub(super) fn report_update(&mut self, key: &str, result: &Result<String, String>) {
        let Some(pos) = self.manual.iter().position(|k| k == key) else {
            return;
        };
        self.manual.remove(pos);
        let name = self
            .calendars
            .list
            .iter()
            .find(|c| c.key == key)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        match result {
            Ok(_) => self.set_status(format!("Đã cập nhật '{name}'"), false),
            Err(e) => self.set_status(format!("'{name}': {e}"), true),
        }
    }

    /// Kiểm tra kết quả của form thêm lịch, nếu đang chờ.
    pub(super) fn receive_form(&mut self) {
        let Some(form) = self.page.as_mut().and_then(|p| p.form.as_mut()) else {
            return;
        };
        let Some(result) = form.checking.as_ref().and_then(|rx| rx.try_recv().ok()) else {
            return;
        };
        form.checking = None;
        match result {
            Err(e) => form.error = Some(e),
            Ok((text, count)) => {
                let fields = form.fields.clone();
                self.finish_add(&fields, &text, count);
            }
        }
    }

    fn finish_add(&mut self, fields: &[String; 3], text: &str, count: usize) {
        let source = fields[1].trim().to_string();
        let probe = CalendarInfo {
            key: String::new(),
            name: String::new(),
            source: source.clone(),
            colour: Colour::Default,
            day_off: false,
            builtin: false,
            enabled: true,
        };
        let name = match fields[0].trim() {
            "" if probe.is_remote() => probe.host(),
            "" => std::path::Path::new(&source)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| source.clone()),
            name => name.to_string(),
        };
        let color = match fields[2].trim() {
            "" => {
                let used: Vec<Colour> = self.calendars.list.iter().map(|c| c.colour).collect();
                calendars::pick_colour(&used).to_string()
            }
            c => c.to_string(),
        };
        let cal = UserCalendar {
            name: name.clone(),
            source: source.clone(),
            color: Some(color),
            enabled: true,
        };
        let saved = self.config.add_user_calendar(&cal);
        if probe.is_remote()
            && let Some(dir) = &self.cache
        {
            let _ = calendars::store(dir, &calendars::user_key(&source), text);
        }
        self.reload_calendars();
        if let Some(page) = self.page.as_mut() {
            page.form = None;
            page.cursor = self.calendars.list.len().saturating_sub(1);
        }
        match saved {
            Ok(()) => self.set_status(format!("Đã đọc {count} sự kiện từ '{name}'"), false),
            Err(e) => self.set_status(
                format!("Đã thêm '{name}' nhưng không lưu được config: {e}"),
                true,
            ),
        }
    }

    pub(super) fn apply_calendar(&mut self, action: CalendarAction) {
        use CalendarAction as C;
        let count = self.calendars.list.len();
        let Some(page) = self.page.as_mut() else {
            return;
        };
        match action {
            C::Cursor(n) => {
                let last = count.saturating_sub(1) as i64;
                page.cursor = (page.cursor as i64 + n as i64).clamp(0, last.max(0)) as usize;
            }
            C::Toggle(index) => {
                page.cursor = index;
                page.confirm_delete = None;
                self.toggle(index);
            }
            C::Add => {
                page.form = Some(Form::default());
                page.status = None;
            }
            C::Delete => {
                let cursor = page.cursor;
                match self.calendars.list.get(cursor) {
                    Some(cal) if !cal.builtin => {
                        let text =
                            format!("Xóa lịch '{}'? Bấm y để xóa, phím khác để hủy.", cal.name);
                        page.confirm_delete = Some(cursor);
                        page.status = Some((text, false));
                    }
                    Some(_) => {
                        page.status =
                            Some(("Không xóa được lịch có sẵn; bấm Space để tắt.".into(), true))
                    }
                    None => {}
                }
            }
            C::Confirm(yes) => {
                let target = page.confirm_delete.take();
                page.status = None;
                if let (true, Some(index)) = (yes, target) {
                    self.delete(index);
                }
            }
            C::Refresh => {
                let cursor = page.cursor;
                if let Some(cal) = self.calendars.list.get(cursor).cloned() {
                    if !cal.enabled {
                        self.set_status(format!("'{}' đang tắt", cal.name), true);
                    } else if cal.is_remote() {
                        self.set_status(format!("Đang cập nhật '{}'…", cal.name), false);
                        self.update_calendars(vec![cal], true);
                    } else {
                        self.reload_calendars();
                        self.set_status(format!("Đã đọc lại '{}'", cal.name), false);
                    }
                }
            }
            C::RefreshAll => {
                let list: Vec<CalendarInfo> = self
                    .calendars
                    .list
                    .iter()
                    .filter(|c| c.enabled)
                    .cloned()
                    .collect();
                self.reload_calendars();
                self.set_status("Đang cập nhật mọi lịch đang bật…".into(), false);
                self.update_calendars(list, true);
            }
            C::FormFocus(i) => {
                if let Some(form) = page.form.as_mut() {
                    form.focus = i.min(2);
                }
            }
            C::FormNext(n) => {
                if let Some(form) = page.form.as_mut() {
                    form.focus = (form.focus as i32 + n).rem_euclid(3) as usize;
                }
            }
            C::FormInput(c) => {
                if let Some(form) = page.form.as_mut() {
                    form.fields[form.focus].push(c);
                }
            }
            C::FormBackspace => {
                if let Some(form) = page.form.as_mut() {
                    form.fields[form.focus].pop();
                }
            }
            C::FormSave => self.save_form(),
        }
    }

    fn save_form(&mut self) {
        let sources: Vec<String> = self
            .calendars
            .list
            .iter()
            .map(|c| c.source.clone())
            .collect();
        let Some(form) = self.page.as_mut().and_then(|p| p.form.as_mut()) else {
            return;
        };
        if form.checking.is_some() {
            return;
        }
        let source = form.fields[1].trim().to_string();
        let color = form.fields[2].trim();
        form.error = if source.is_empty() {
            Some("Cần URL hoặc đường dẫn file".into())
        } else if sources.contains(&source) {
            Some("Lịch này đã có".into())
        } else if !color.is_empty() && Colour::parse(color) == Colour::Default {
            Some("Màu không hợp lệ".into())
        } else {
            None
        };
        if form.error.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(calendars::check_source(&source));
        });
        form.checking = Some(rx);
    }

    fn toggle(&mut self, index: usize) {
        let Some(cal) = self.calendars.list.get(index).cloned() else {
            return;
        };
        let enabled = !cal.enabled;
        let saved = match cal.builtin_id() {
            Some(id) => self.config.set_builtin_enabled(id, enabled),
            None => self.config.set_user_enabled(&cal.source, enabled),
        };
        self.reload_calendars();
        let state = if enabled { "Đã bật" } else { "Đã tắt" };
        match saved {
            Ok(()) => self.set_status(format!("{state} '{}'", cal.name), false),
            Err(e) => self.set_status(
                format!("{state} '{}' nhưng không lưu được config: {e}", cal.name),
                true,
            ),
        }
        // Bật lại: hiện ngay bản cache, rồi cập nhật trong nền nếu cache đã cũ.
        if enabled
            && self.config.auto_update()
            && let Some(dir) = &self.cache
            && calendars::is_due(dir, &cal.key)
        {
            let cal = self.calendars.list[index].clone();
            self.update_calendars(vec![cal], false);
        }
    }

    fn delete(&mut self, index: usize) {
        let Some(cal) = self.calendars.list.get(index).cloned() else {
            return;
        };
        let saved = self.config.remove_user_calendar(&cal.source);
        if let Some(dir) = &self.cache {
            calendars::remove_cache(dir, &cal.key);
        }
        self.reload_calendars();
        let last = self.calendars.list.len().saturating_sub(1);
        if let Some(page) = self.page.as_mut() {
            page.cursor = page.cursor.min(last);
        }
        match saved {
            Ok(()) => self.set_status(format!("Đã xóa '{}'", cal.name), false),
            Err(e) => self.set_status(
                format!("Đã xóa '{}' nhưng không lưu được config: {e}", cal.name),
                true,
            ),
        }
    }

    /// Đóng form, hộp xác nhận, hoặc trang. Trả về `false` nếu trang không mở.
    pub(super) fn close_calendar_layer(&mut self) -> bool {
        let Some(page) = self.page.as_mut() else {
            return false;
        };
        if page.form.take().is_some() || page.confirm_delete.take().is_some() {
            page.status = None;
        } else {
            self.page = None;
        }
        true
    }

    /// Mô tả trạng thái cập nhật của một lịch, ví dụ "21/12 17:20 · calendar.google.com".
    fn calendar_state(&self, index: usize) -> (String, bool) {
        let cal = &self.calendars.list[index];
        if let Some(error) = &self.calendars.errors[index] {
            return (format!("lỗi: {error}"), true);
        }
        let when = if !cal.enabled {
            "đã tắt".to_string()
        } else if self.manual.contains(&cal.key) {
            "đang tải…".to_string()
        } else if !cal.is_remote() {
            "đọc khi mở app".to_string()
        } else {
            self.cache
                .as_deref()
                .and_then(|dir| calendars::last_updated(dir, &cal.key))
                .and_then(|secs| chrono::DateTime::from_timestamp(secs as i64, 0))
                .map(|t| {
                    t.with_timezone(&chrono::Local)
                        .format("cập nhật %d/%m %H:%M")
                        .to_string()
                })
                .unwrap_or_else(|| "chưa tải".to_string())
        };
        (format!("{when} · {}", cal.host()), false)
    }
}

/// Cắt chuỗi để vừa `width` ký tự, giữ phần cuối.
fn tail(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count <= width {
        return text.to_string();
    }
    let skip = count - width + 1;
    format!("…{}", text.chars().skip(skip).collect::<String>())
}

fn row_line(app: &App, st: &Styles, index: usize, width: usize, selected: bool) -> Line<'static> {
    let cal = &app.calendars.list[index];
    let check = if cal.enabled { "[x]" } else { "[ ]" };
    let (state, error) = app.calendar_state(index);
    let name_width = width.saturating_sub(state.chars().count() + 9).max(8);
    let name = tail(&cal.name, name_width);
    let pad = width.saturating_sub(4 + 2 + name.chars().count() + state.chars().count() + 1);
    let base = if selected { st.selected } else { st.text };
    let dot = Style::new().fg(cal.colour.to_ratatui(app.opts.truecolor));
    let dot = if selected { base } else { dot };
    let state_style = match (selected, error) {
        (true, _) => base,
        (false, true) => st.sunday,
        (false, false) => st.hint,
    };
    Line::from(vec![
        Span::styled(format!(" {check} "), base),
        Span::styled("● ", dot),
        Span::styled(name, base),
        Span::styled(" ".repeat(pad), base),
        Span::styled(state, state_style),
        Span::styled(" ", base),
    ])
}

pub(super) fn render(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    let count = app.calendars.list.len();
    let builtins = app.calendars.list.iter().filter(|c| c.builtin).count();
    let users = count - builtins;
    let has_form = app.page.as_ref().is_some_and(|p| p.form.is_some());
    let body_rows = if has_form {
        9
    } else {
        count + 4 + usize::from(users == 0)
    };
    let rect = centered(area, 78, body_rows as u16 + 5);
    frame.render_widget(Clear, rect);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(st.border)
        .title(Span::styled(" Lịch ", st.title));
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if inner.height < 4 {
        return;
    }
    let width = inner.width as usize;
    let mut y = inner.y;
    let bottom = inner.y + inner.height;
    let mut line = |frame: &mut Frame, content: Line<'static>| -> Option<Rect> {
        if y + 2 >= bottom {
            return None;
        }
        let r = Rect::new(inner.x, y, inner.width, 1);
        frame.render_widget(Paragraph::new(content), r);
        y += 1;
        Some(r)
    };

    if has_form {
        render_form(frame, app, st, inner);
    } else {
        let cursor = app.page.as_ref().map_or(0, |p| p.cursor);
        line(frame, Line::styled("Có sẵn", st.subtitle));
        for i in 0..builtins {
            let content = row_line(app, st, i, width, i == cursor);
            if let Some(r) = line(frame, content) {
                app.hits
                    .push((r, Action::Calendar(CalendarAction::Toggle(i))));
            }
        }
        line(frame, Line::raw(""));
        line(frame, Line::styled("Của bạn", st.subtitle));
        if users == 0 {
            line(
                frame,
                Line::styled(
                    "  Chưa có lịch nào. Bấm a để thêm lịch ICS (URL hoặc file).",
                    st.hint,
                ),
            );
        }
        for i in builtins..count {
            let content = row_line(app, st, i, width, i == cursor);
            if let Some(r) = line(frame, content) {
                app.hits
                    .push((r, Action::Calendar(CalendarAction::Toggle(i))));
            }
        }

        if let Some((text, error)) = app.page.as_ref().and_then(|p| p.status.clone()) {
            let style = if error { st.sunday } else { st.special };
            let r = Rect::new(inner.x, bottom - 2, inner.width, 1);
            frame.render_widget(Paragraph::new(Span::styled(tail(&text, width), style)), r);
        }
        let buttons = Rect::new(inner.x, bottom - 1, inner.width, 1);
        let items: Vec<(String, Action, bool)> = [
            (" Space Bật/tắt ", CalendarAction::Toggle(cursor)),
            (" a Thêm ", CalendarAction::Add),
            (" d Xóa ", CalendarAction::Delete),
            (" r Cập nhật ", CalendarAction::Refresh),
            (" R Tất cả ", CalendarAction::RefreshAll),
        ]
        .into_iter()
        .map(|(label, a)| (label.to_string(), Action::Calendar(a), false))
        .chain([(" Esc Đóng ".to_string(), Action::Close, false)])
        .collect();
        render_button_row(frame, app, st, buttons, &items);
    }
}

fn render_form(frame: &mut Frame, app: &mut App, st: &Styles, inner: Rect) {
    let Some(form) = app.page.as_ref().and_then(|p| p.form.as_ref()) else {
        return;
    };
    let width = inner.width as usize;
    let fields = form.fields.clone();
    let (focus, checking) = (form.focus, form.checking.is_some());
    let error = form.error.clone();
    let mut y = inner.y;
    let title = Rect::new(inner.x, y, inner.width, 1);
    frame.render_widget(
        Paragraph::new(Span::styled("Thêm lịch người dùng (chỉ đọc)", st.subtitle)),
        title,
    );
    y += 2;
    for (i, label) in FIELD_LABELS.iter().enumerate() {
        let r = Rect::new(inner.x, y, inner.width, 1);
        let field_width = width.saturating_sub(10);
        let cursor = if i == focus { "▏" } else { "" };
        let value = tail(&format!("{}{cursor}", fields[i]), field_width);
        let style = if i == focus { st.selected } else { st.text };
        let pad = field_width.saturating_sub(value.chars().count());
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!(" {label:<7} "), st.special),
                Span::styled(format!("{value}{}", " ".repeat(pad)), style),
            ])),
            r,
        );
        app.hits
            .push((r, Action::Calendar(CalendarAction::FormFocus(i))));
        let hint = Rect::new(inner.x, y + 1, inner.width, 1);
        frame.render_widget(
            Paragraph::new(Span::styled(
                format!("         {}", FIELD_HINTS[i]),
                st.hint,
            )),
            hint,
        );
        y += 2;
    }
    let message = if checking {
        Some(("Đang đọc thử lịch…".to_string(), st.special))
    } else {
        error.map(|e| (e, st.sunday))
    };
    if let Some((text, style)) = message {
        let r = Rect::new(inner.x, inner.y + inner.height - 2, inner.width, 1);
        frame.render_widget(
            Paragraph::new(Span::styled(format!(" {}", tail(&text, width - 1)), style)),
            r,
        );
    }
    let buttons = Rect::new(inner.x, inner.y + inner.height - 1, inner.width, 1);
    let items = [
        (
            " Enter Lưu ".to_string(),
            Action::Calendar(CalendarAction::FormSave),
            false,
        ),
        (" Esc Hủy ".to_string(), Action::Close, false),
    ];
    render_button_row(frame, app, st, buttons, &items);
}

//! Hộp Đi đến (`g`): nhập một ngày dương, một ngày âm hoặc số ngày chênh lệch,
//! rồi chọn ngày đó.

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::{Action, App, Panel, Styles, centered, dialog_frame, render_button_row};
use crate::lunar::{MAX_YEAR, MIN_YEAR, SolarDate, lunar_to_solar, solar_to_lunar};
use crate::print::WEEKDAY_LONG;

/// Kích thước của hộp.
const WIDTH: u16 = 46;
const HEIGHT: u16 = 9;

/// Cách nhập ngày đích.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Solar,
    Lunar,
    Offset,
}

impl Mode {
    const ALL: [Mode; 3] = [Mode::Solar, Mode::Lunar, Mode::Offset];

    fn label(self) -> &'static str {
        match self {
            Mode::Solar => " Dương lịch ",
            Mode::Lunar => " Âm lịch ",
            Mode::Offset => " Số ngày ",
        }
    }

    /// Nhãn và độ rộng (số ký tự nhập được) của các ô.
    fn fields(self) -> &'static [(&'static str, usize)] {
        match self {
            Mode::Solar | Mode::Lunar => &[("Ngày", 2), ("Tháng", 2), ("Năm", 4)],
            Mode::Offset => &[("Số ngày", 6)],
        }
    }
}

/// Hành động trong hộp Đi đến.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoToAction {
    Mode(Mode),
    /// Chế độ sau (`1`) hoặc trước (`-1`).
    CycleMode(i32),
    Focus(usize),
    /// Ô sau (`1`) hoặc ô trước (`-1`).
    NextField(i32),
    Input(char),
    Backspace,
    Submit,
}

/// Trạng thái của hộp Đi đến đang mở.
pub(super) struct GoTo {
    mode: Mode,
    fields: Vec<String>,
    focus: usize,
    /// Ký tự tiếp theo thay cả giá trị của ô đang chọn.
    fresh: bool,
}

/// Giá trị điền sẵn của các ô, sao cho ngày đích là `date`.
fn filled(mode: Mode, base: SolarDate, date: SolarDate) -> Vec<String> {
    let dmy = |d: u32, m: u32, y: i32| vec![d.to_string(), m.to_string(), y.to_string()];
    match mode {
        Mode::Solar => dmy(date.day, date.month, date.year),
        Mode::Lunar => {
            let l = solar_to_lunar(date);
            dmy(l.day, l.month, l.year)
        }
        Mode::Offset => vec![(date.jd() - base.jd()).to_string()],
    }
}

impl GoTo {
    pub(super) fn new(base: SolarDate) -> Self {
        GoTo {
            mode: Mode::Solar,
            fields: filled(Mode::Solar, base, base),
            focus: 0,
            fresh: true,
        }
    }

    /// Ngày đích của giá trị đang nhập; `base` là ngày được chọn.
    fn target(&self, base: SolarDate) -> Result<SolarDate, String> {
        let out_of_range = || format!("App chỉ hỗ trợ năm {MIN_YEAR}–{MAX_YEAR}");
        let number = |i: usize| self.fields[i].parse::<i64>().ok();
        let first = SolarDate::new(MIN_YEAR, 1, 1).jd();
        let last = SolarDate::new(MAX_YEAR, 12, 31).jd();
        let in_range = |jd: i64| {
            (first..=last)
                .contains(&jd)
                .then(|| SolarDate::from_jd(jd))
                .ok_or_else(out_of_range)
        };
        if self.mode == Mode::Offset {
            let days = number(0).ok_or("Nhập số ngày, ví dụ 30 hoặc -30")?;
            return in_range(base.jd() + days);
        }
        let (Some(day), Some(month), Some(year)) = (number(0), number(1), number(2)) else {
            return Err("Nhập đủ ngày, tháng, năm".into());
        };
        // Các ô chỉ nhận chữ số, và dài nhất 4 ký tự.
        let (day, month, year) = (day as u32, month as u32, year as i32);
        let missing = || "Ngày không tồn tại".to_string();
        // Ngày âm cuối năm 1899 nằm trong năm dương 1900.
        let first_year = MIN_YEAR - i32::from(self.mode == Mode::Lunar);
        if !(first_year..=MAX_YEAR).contains(&year) {
            return Err(out_of_range());
        }
        let date = if self.mode == Mode::Lunar {
            lunar_to_solar(year, month, day).ok_or_else(missing)?
        } else {
            let date = SolarDate::new(year, month, day);
            date.is_valid().then_some(date).ok_or_else(missing)?
        };
        in_range(date.jd())
    }

    /// Đổi chế độ, giữ ngày đích đang xem trước nếu nó hợp lệ.
    fn set_mode(&mut self, mode: Mode, base: SolarDate) {
        if mode == self.mode {
            return;
        }
        let date = self.target(base).unwrap_or(base);
        self.mode = mode;
        self.fields = filled(mode, base, date);
        self.focus = self.focus.min(self.fields.len() - 1);
        self.fresh = true;
    }

    fn focus(&mut self, field: usize) {
        self.focus = field.min(self.fields.len() - 1);
        self.fresh = true;
    }

    fn input(&mut self, c: char) {
        let sign = self.mode == Mode::Offset && (c == '-' || c == '+');
        if !c.is_ascii_digit() && !sign {
            return;
        }
        let max = self.mode.fields()[self.focus].1;
        let value = &mut self.fields[self.focus];
        if self.fresh {
            value.clear();
            self.fresh = false;
        }
        // Dấu chỉ đứng đầu.
        if value.len() < max && (!sign || value.is_empty()) {
            value.push(c);
        }
    }
}

/// Phím của hộp Đi đến.
pub(super) fn key(key: KeyEvent) -> Option<Action> {
    use GoToAction as G;
    let action = match key.code {
        KeyCode::Esc => return Some(Action::Close),
        KeyCode::Enter => G::Submit,
        KeyCode::Tab | KeyCode::Down => G::NextField(1),
        KeyCode::BackTab | KeyCode::Up => G::NextField(-1),
        KeyCode::Left => G::CycleMode(-1),
        KeyCode::Right => G::CycleMode(1),
        KeyCode::Backspace => G::Backspace,
        KeyCode::Char(c)
            if !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
        {
            G::Input(c)
        }
        _ => return None,
    };
    Some(Action::GoTo(action))
}

impl App {
    pub(super) fn apply_goto(&mut self, action: GoToAction) {
        use GoToAction as G;
        let base = self.selected;
        let Some(goto) = self.goto.as_mut() else {
            return;
        };
        match action {
            G::Mode(mode) => goto.set_mode(mode, base),
            G::CycleMode(n) => {
                let at = Mode::ALL.iter().position(|&m| m == goto.mode).unwrap_or(0);
                let next = (at as i32 + n).rem_euclid(Mode::ALL.len() as i32);
                goto.set_mode(Mode::ALL[next as usize], base);
            }
            G::Focus(field) => goto.focus(field),
            G::NextField(n) => {
                let count = goto.fields.len() as i32;
                goto.focus((goto.focus as i32 + n).rem_euclid(count) as usize);
            }
            G::Input(c) => goto.input(c),
            G::Backspace => {
                goto.fresh = false;
                goto.fields[goto.focus].pop();
            }
            // Ngày không hợp lệ: hộp vẫn mở, và dòng xem trước hiện lỗi.
            G::Submit => {
                if let Ok(date) = goto.target(base) {
                    self.goto = None;
                    self.active = Panel::Grid;
                    self.select(date);
                }
            }
        }
    }
}

/// Vẽ hộp Đi đến ở giữa `area`.
pub(super) fn render(frame: &mut Frame, app: &mut App, st: &Styles, area: Rect) {
    let base = app.selected;
    let Some(goto) = app.goto.as_ref() else {
        return;
    };
    let (mode, focus) = (goto.mode, goto.focus);
    let fields = goto.fields.clone();
    let target = goto.target(base);

    let inner = dialog_frame(frame, app, st, centered(area, WIDTH, HEIGHT), "Đi đến");
    let row = |n: u16| Rect::new(inner.x, inner.y + n, inner.width, 1).intersection(inner);

    let modes = Mode::ALL.map(|m| {
        let action = Action::GoTo(GoToAction::Mode(m));
        (m.label().to_string(), action, m == mode)
    });
    render_button_row(frame, app, st, row(0), &modes);

    let mut x = inner.x + 1;
    for (i, (&(label, max), value)) in mode.fields().iter().zip(&fields).enumerate() {
        let style = if i == focus { st.selected } else { st.button };
        let label_width = label.chars().count() as u16 + 1;
        let width = label_width + max as u16 + 2;
        let rect = Rect::new(x, row(2).y, width, 1).intersection(row(2));
        let line = Line::from(vec![
            Span::styled(format!("{label} "), st.text),
            Span::styled(format!(" {value:>max$} "), style),
        ]);
        frame.render_widget(Paragraph::new(line), rect);
        app.hits.push((rect, Action::GoTo(GoToAction::Focus(i))));
        x += width + 2;
    }

    let (preview, style) = match target {
        Ok(date) => {
            let l = solar_to_lunar(date);
            let leap = if l.leap { "n" } else { "" };
            let text = format!(
                "→ {}, {:02}/{:02}/{} · âm {}/{}{leap}",
                WEEKDAY_LONG[date.weekday() as usize],
                date.day,
                date.month,
                date.year,
                l.day,
                l.month,
            );
            (text, st.special)
        }
        Err(error) => (error, st.sunday),
    };
    frame.render_widget(
        Paragraph::new(Span::styled(format!(" {preview}"), style)),
        row(4),
    );

    let ok = [(
        "   OK   ".to_string(),
        Action::GoTo(GoToAction::Submit),
        false,
    )];
    render_button_row(frame, app, st, row(6), &ok);
}

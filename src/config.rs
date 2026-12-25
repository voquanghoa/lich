//! File cấu hình `config.toml`.
//!
//! Đường dẫn:
//! - Linux và macOS: `$XDG_CONFIG_HOME/lich/config.toml`, rồi `~/.config/lich/config.toml`.
//! - Windows: `%APPDATA%\lich\config.toml`.
//!
//! App sửa file bằng `toml_edit`, nên comment và thứ tự trong file được giữ nguyên.

use std::io;
use std::path::PathBuf;

use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, value};

/// Thư mục cấu hình của app.
pub fn config_dir() -> Option<PathBuf> {
    let env = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let base = if cfg!(windows) {
        env("APPDATA")?
    } else {
        env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|home| home.join(".config")))?
    };
    Some(base.join("lich"))
}

/// Một lịch người dùng trong `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserCalendar {
    pub name: String,
    /// URL `http(s)://` hoặc đường dẫn file `.ics`.
    pub source: String,
    pub color: Option<String>,
    pub enabled: bool,
}

/// Nội dung của `config.toml`.
pub struct Config {
    path: Option<PathBuf>,
    doc: DocumentMut,
    /// `false` khi file có nhưng không đọc được: app không ghi đè file đó.
    writable: bool,
}

impl Config {
    /// Đọc `config.toml`. Trả về cảnh báo khi file có nhưng không đọc được.
    pub fn load() -> (Self, Option<String>) {
        let path = config_dir().map(|dir| dir.join("config.toml"));
        let Some(file) = path.clone() else {
            return (Self::empty(None), None);
        };
        match std::fs::read_to_string(&file) {
            Ok(text) => match text.parse::<DocumentMut>() {
                Ok(doc) => (
                    Config {
                        path,
                        doc,
                        writable: true,
                    },
                    None,
                ),
                Err(error) => {
                    let warning = format!(
                        "không đọc được {}: {error}. App sẽ không ghi vào file này.",
                        file.display()
                    );
                    let mut config = Self::empty(path);
                    config.writable = false;
                    (config, Some(warning))
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => (Self::empty(path), None),
            Err(error) => {
                let mut config = Self::empty(path);
                config.writable = false;
                (
                    config,
                    Some(format!("không đọc được {}: {error}", file.display())),
                )
            }
        }
    }

    /// Một cấu hình trống, không gắn với file nào (thay đổi chỉ có trong bộ nhớ).
    pub fn in_memory() -> Self {
        Self::empty(None)
    }

    /// Config trống gắn với file `path`; chỉ để test.
    #[cfg(test)]
    pub(crate) fn empty_at(path: PathBuf) -> Self {
        Self::empty(Some(path))
    }

    fn empty(path: Option<PathBuf>) -> Self {
        Config {
            path,
            doc: DocumentMut::new(),
            writable: true,
        }
    }

    /// Đường dẫn của `config.toml`, nếu có.
    pub fn path(&self) -> Option<&std::path::Path> {
        self.path.as_deref()
    }

    /// Theme đã lưu.
    pub fn theme(&self) -> Option<&str> {
        self.doc.get("theme")?.as_str()
    }

    /// `id` của các lịch có sẵn mà người dùng đã tắt.
    pub fn disabled_builtin(&self) -> Vec<String> {
        self.doc
            .get("disabled_builtin")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Các lịch người dùng trong `[[calendars]]`, theo thứ tự trong file.
    pub fn user_calendars(&self) -> Vec<UserCalendar> {
        let Some(tables) = self
            .doc
            .get("calendars")
            .and_then(|v| v.as_array_of_tables())
        else {
            return Vec::new();
        };
        tables
            .iter()
            .filter_map(|t| {
                let text = |k: &str| t.get(k).and_then(|v| v.as_str()).map(String::from);
                Some(UserCalendar {
                    name: text("name").unwrap_or_default(),
                    source: text("source")?,
                    color: text("color"),
                    enabled: t.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true),
                })
            })
            .collect()
    }

    /// Tự cập nhật lịch trong nền (mặc định: bật).
    pub fn auto_update(&self) -> bool {
        self.doc
            .get("auto_update")
            .and_then(|v| v.as_bool())
            .unwrap_or(true)
    }

    /// Bật hoặc tắt lịch có sẵn `id` (danh sách `disabled_builtin`).
    pub fn set_builtin_enabled(&mut self, id: &str, enabled: bool) -> io::Result<()> {
        self.refresh();
        let mut ids = self.disabled_builtin();
        ids.retain(|x| x != id);
        if !enabled {
            ids.push(id.to_string());
        }
        if ids.is_empty() {
            self.doc.remove("disabled_builtin");
        } else {
            let array: Array = ids.iter().map(String::as_str).collect();
            self.doc["disabled_builtin"] = value(array);
        }
        self.save()
    }

    fn user_tables(&mut self) -> Option<&mut ArrayOfTables> {
        self.doc
            .get_mut("calendars")
            .and_then(|v| v.as_array_of_tables_mut())
    }

    /// Thêm một lịch người dùng vào cuối `[[calendars]]`.
    pub fn add_user_calendar(&mut self, cal: &UserCalendar) -> io::Result<()> {
        self.refresh();
        let mut table = Table::new();
        table["name"] = value(cal.name.as_str());
        table["source"] = value(cal.source.as_str());
        if let Some(color) = &cal.color {
            table["color"] = value(color.as_str());
        }
        table["enabled"] = value(cal.enabled);
        match self.user_tables() {
            Some(tables) => tables.push(table),
            None => {
                let mut tables = ArrayOfTables::new();
                tables.push(table);
                self.doc["calendars"] = Item::ArrayOfTables(tables);
            }
        }
        self.save()
    }

    /// Bật hoặc tắt lịch người dùng có nguồn `source`.
    pub fn set_user_enabled(&mut self, source: &str, enabled: bool) -> io::Result<()> {
        self.refresh();
        if let Some(tables) = self.user_tables() {
            for table in tables.iter_mut() {
                if table.get("source").and_then(|v| v.as_str()) == Some(source) {
                    table["enabled"] = value(enabled);
                }
            }
        }
        self.save()
    }

    /// Xóa lịch người dùng có nguồn `source`.
    pub fn remove_user_calendar(&mut self, source: &str) -> io::Result<()> {
        self.refresh();
        if let Some(tables) = self.user_tables() {
            tables.retain(|t| t.get("source").and_then(|v| v.as_str()) != Some(source));
            if tables.is_empty() {
                self.doc.remove("calendars");
            }
        }
        self.save()
    }

    /// Tuần bắt đầu từ Chủ nhật (mặc định: Thứ Hai).
    pub fn week_starts_sunday(&self) -> bool {
        self.doc.get("week_start").and_then(|v| v.as_str()) == Some("sunday")
    }

    /// Hiện chữ Hán (mặc định: bật).
    pub fn show_cjk(&self) -> bool {
        self.doc
            .get("show_cjk")
            .and_then(|v| v.as_bool())
            .unwrap_or(true)
    }

    /// Hiện ngày ngoài tháng trên lưới tháng (mặc định: tắt).
    pub fn show_outside_days(&self) -> bool {
        self.doc
            .get("show_outside_days")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    pub fn set_show_outside_days(&mut self, show: bool) -> io::Result<()> {
        self.refresh();
        self.doc["show_outside_days"] = value(show);
        self.save()
    }

    pub fn set_week_starts_sunday(&mut self, sunday: bool) -> io::Result<()> {
        self.refresh();
        self.doc["week_start"] = value(if sunday { "sunday" } else { "monday" });
        self.save()
    }

    pub fn set_show_cjk(&mut self, show: bool) -> io::Result<()> {
        self.refresh();
        self.doc["show_cjk"] = value(show);
        self.save()
    }

    pub fn set_auto_update(&mut self, on: bool) -> io::Result<()> {
        self.refresh();
        self.doc["auto_update"] = value(on);
        self.save()
    }

    /// Lưu theme vào file.
    pub fn set_theme(&mut self, id: &str) -> io::Result<()> {
        self.refresh();
        self.doc["theme"] = value(id);
        self.save()
    }

    /// Đọc lại file ngay trước khi đổi một giá trị, để giữ những gì người dùng
    /// đã sửa bằng tay trong lúc app đang mở.
    /// - File đọc được: app dùng nội dung mới của file.
    /// - File có nhưng không đọc được: app không ghi đè file đó.
    /// - File không còn: app giữ nội dung đang có và tạo lại file khi lưu.
    fn refresh(&mut self) {
        let Some(path) = self.path.as_ref() else {
            return;
        };
        match std::fs::read_to_string(path) {
            Ok(text) => match text.parse::<DocumentMut>() {
                Ok(doc) => {
                    self.doc = doc;
                    self.writable = true;
                }
                Err(_) => self.writable = false,
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => self.writable = true,
            Err(_) => self.writable = false,
        }
    }

    fn save(&self) -> io::Result<()> {
        if !self.writable {
            return Err(io::Error::other(
                "file cấu hình không đọc được nên không ghi đè",
            ));
        }
        // Không có thư mục cấu hình (ví dụ không có HOME): thay đổi chỉ có trong bộ nhớ.
        let Some(path) = self.path.as_ref() else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.doc.to_string())
    }

    #[cfg(test)]
    fn at(path: PathBuf, text: &str) -> Self {
        Config {
            path: Some(path),
            doc: text.parse().unwrap(),
            writable: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_hand_edits_made_while_the_app_runs() {
        let dir = std::env::temp_dir().join(format!("lich-refresh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        std::fs::write(&file, "theme = \"nord\"\n").unwrap();
        let mut config = Config::at(file.clone(), "theme = \"nord\"\n");

        // Người dùng thêm một lịch bằng tay; app đổi theme sau đó.
        let hand = "# lịch của tôi\ntheme = \"nord\"\n\n[[calendars]]\nname = \"Tay\"\nsource = \"/tmp/tay.ics\"\n";
        std::fs::write(&file, hand).unwrap();
        config.set_theme("acid").unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("# lịch của tôi") && text.contains("theme = \"acid\""));
        assert_eq!(config.user_calendars()[0].name, "Tay");

        // File hỏng: app không ghi đè, và báo lỗi.
        std::fs::write(&file, "theme = [").unwrap();
        assert!(config.set_show_cjk(false).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "theme = [");

        // File được sửa lại: app ghi được tiếp.
        std::fs::write(&file, "theme = \"dark\"\n").unwrap();
        config.set_show_cjk(false).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("theme = \"dark\"") && text.contains("show_cjk = false"));

        // File bị xóa: app tạo lại file từ nội dung đang có.
        std::fs::remove_file(&file).unwrap();
        config.set_auto_update(false).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("theme = \"dark\"") && text.contains("auto_update = false"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn edits_calendars() {
        let mut config = Config::in_memory();
        let cal = UserCalendar {
            name: "Gia đình".into(),
            source: "https://example.com/a.ics".into(),
            color: Some("#e5c07b".into()),
            enabled: true,
        };
        config.add_user_calendar(&cal).unwrap();
        assert_eq!(config.user_calendars(), vec![cal.clone()]);
        let _ = config.set_user_enabled(&cal.source, false);
        assert!(!config.user_calendars()[0].enabled);
        let _ = config.set_builtin_enabled("ngay-le", false);
        let _ = config.set_builtin_enabled("thien-van", false);
        let _ = config.set_builtin_enabled("ngay-le", true);
        assert_eq!(config.disabled_builtin(), vec!["thien-van"]);
        let _ = config.remove_user_calendar(&cal.source);
        assert!(config.user_calendars().is_empty());
        assert!(!config.doc.to_string().contains("calendars"));
    }

    #[test]
    fn reads_calendars() {
        let config = Config::at(
            PathBuf::from("x"),
            "disabled_builtin = [\"thien-van\"]\nauto_update = false\n\n[[calendars]]\nname = \"Gia đình\"\nsource = \"https://example.com/a.ics\"\ncolor = \"#e5c07b\"\n\n[[calendars]]\nsource = \"/tmp/b.ics\"\nenabled = false\n",
        );
        assert_eq!(config.disabled_builtin(), vec!["thien-van"]);
        assert!(!config.auto_update());
        let cals = config.user_calendars();
        assert_eq!(cals.len(), 2);
        assert_eq!(cals[0].name, "Gia đình");
        assert_eq!(cals[0].color.as_deref(), Some("#e5c07b"));
        assert!(cals[0].enabled && !cals[1].enabled);
    }

    #[test]
    fn keeps_comments_when_saving_theme() {
        let dir = std::env::temp_dir().join(format!("lich-test-{}", std::process::id()));
        let path = dir.join("config.toml");
        let mut config = Config::at(path.clone(), "# của tôi\ntheme = \"nord\" # đẹp\nx = 1\n");
        assert_eq!(config.theme(), Some("nord"));
        config.set_theme("matrix").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(text.starts_with("# của tôi\n"));
        assert!(text.contains("theme = \"matrix\""));
        assert!(text.contains("x = 1"));
    }
}

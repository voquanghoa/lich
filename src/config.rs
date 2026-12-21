//! File cấu hình `config.toml`.
//!
//! Đường dẫn:
//! - Linux và macOS: `$XDG_CONFIG_HOME/lich/config.toml`, rồi `~/.config/lich/config.toml`.
//! - Windows: `%APPDATA%\lich\config.toml`.
//!
//! App sửa file bằng `toml_edit`, nên comment và thứ tự trong file được giữ nguyên.

use std::io;
use std::path::PathBuf;

use toml_edit::{DocumentMut, value};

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

    fn empty(path: Option<PathBuf>) -> Self {
        Config {
            path,
            doc: DocumentMut::new(),
            writable: true,
        }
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

    /// Lưu theme vào file.
    pub fn set_theme(&mut self, id: &str) -> io::Result<()> {
        self.doc["theme"] = value(id);
        self.save()
    }

    fn save(&self) -> io::Result<()> {
        let Some(path) = self.path.as_ref().filter(|_| self.writable) else {
            return Err(io::Error::other("không có file cấu hình để ghi"));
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

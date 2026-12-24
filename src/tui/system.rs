//! Copy vào clipboard và mở link bằng chương trình của hệ thống.
//!
//! - Copy: app gửi mã OSC 52 cho terminal (dùng được cả qua SSH), rồi gọi thêm
//!   lệnh của hệ thống: `pbcopy` (macOS), `clip` (Windows), `wl-copy`, `xclip`
//!   hoặc `xsel` (Linux). Một số terminal, ví dụ Terminal.app, bỏ qua OSC 52.
//! - Mở link: `open` (macOS), `xdg-open` (Linux), `rundll32` (Windows). App chỉ
//!   mở link `http://` và `https://`, để một sự kiện không thể chạy file hoặc lệnh.

use std::io::Write;
use std::process::{Command, Stdio};

/// Copy `text` vào clipboard.
pub(super) fn copy(text: &str) {
    let mut out = std::io::stdout();
    let _ = write!(out, "\x1b]52;c;{}\x07", base64(text.as_bytes()));
    let _ = out.flush();

    let commands: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbcopy", &[])]
    } else if cfg!(windows) {
        &[("clip", &[])]
    } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        &[("wl-copy", &[])]
    } else {
        &[
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
        ]
    };
    // `clip` đọc UTF-16 có BOM; các lệnh khác đọc UTF-8.
    let bytes: Vec<u8> = if cfg!(windows) {
        let mut b = vec![0xFF, 0xFE];
        b.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        b
    } else {
        text.as_bytes().to_vec()
    };
    for (program, args) in commands {
        let child = Command::new(program)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else {
            continue;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(&bytes);
        }
        if child.wait().is_ok_and(|s| s.success()) {
            return;
        }
    }
}

/// `true` nếu app mở được `url`: chỉ link `http://` và `https://`.
pub(super) fn is_openable(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://"))
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Mở `url` bằng trình duyệt mặc định. Trả về `false` nếu link không được phép.
pub(super) fn open(url: &str) -> bool {
    if !is_openable(url) {
        return false;
    }
    let mut command = if cfg!(target_os = "macos") {
        Command::new("open")
    } else if cfg!(windows) {
        // Không dùng `cmd /C start`: cmd đọc `&` trong URL như một lệnh mới.
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        Command::new("xdg-open")
    };
    command
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .is_ok()
}

/// Mã hóa base64 (RFC 4648, có `=`), cho OSC 52.
fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(TABLE[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc_4648() {
        for (input, expected) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(input.as_bytes()), expected);
        }
        assert_eq!(base64("Tết".as_bytes()), "VOG6v3Q=");
    }

    #[test]
    fn only_web_links_open() {
        assert!(is_openable("https://example.com/a?b=1&c=2"));
        assert!(is_openable("HTTP://example.com"));
        assert!(!is_openable("file:///etc/passwd"));
        assert!(!is_openable("javascript:alert(1)"));
        assert!(!is_openable("https://example.com/a b"));
        assert!(!open("file:///Applications/Calculator.app"));
    }
}

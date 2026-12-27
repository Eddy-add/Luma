//! Input checks shared by settings, local imports and the optional one-shot HTTPS reader.
//! No authentication, redirects, legacy decimal/hex IP forms or UNC paths.
pub const MAX_DOCUMENT: usize = 8 * 1024 * 1024;

pub fn https_parts(url: &str) -> Option<(&str, &str)> {
    if url.len() > 4096 || url.chars().any(|c| c.is_control() || c.is_whitespace() || matches!(c, '\\' | '#' | '"')) {
        return None;
    }
    let rest = url.strip_prefix("https://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    if host.len() > 253 || !host.contains('.') || !host.rsplit('.').next()?.bytes().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    if host.split('.').any(|label| label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-') || !label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) {
        return None;
    }
    let lower = host.to_ascii_lowercase();
    if [".local", ".localhost", ".internal", ".lan", ".home"].iter().any(|x| lower.ends_with(x)) {
        return None;
    }
    Some((host, path))
}

pub fn disk_path(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 4 || !b[0].is_ascii_alphabetic() || b[1] != b':' || !matches!(b[2], b'/' | b'\\') || s.chars().any(char::is_control) {
        return false;
    }
    s[3..].split(['/', '\\']).all(|p| {
        let name = p.split('.').next().unwrap_or_default().trim().to_ascii_uppercase();
        let device = name.strip_prefix("COM").or_else(|| name.strip_prefix("LPT")).is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit() || matches!(n, "¹" | "²" | "³"));
        !device && !p.is_empty() && !p.ends_with([' ', '.']) && !p.contains([':', '*', '?', '"', '<', '>', '|']) && !matches!(name.as_str(), "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$")
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allow_explicit_https() {
        assert_eq!(https_parts("https://example.org/a?b=1"), Some(("example.org", "a?b=1")));
        for u in [
            "http://example.org/",
            "https://127.0.0.1/",
            "https://[::1]/",
            "https://a.com@b.com/a",
            "https://a.local/a",
            "https://name:p@evil.test/",
            "https://example.org:8080/",
            "https://a.test/\r\nX-test",
            "file://a.b/",
            "https://example.org\\host/",
            "https://a.b/a#ref",
            "https://a..org/",
        ] {
            assert!(https_parts(u).is_none(), "{u}");
        }
    }
    #[test]
    fn no_unc_or_devices() {
        assert!(disk_path(r"C:\Календарь\работа.ics"));
        assert!(disk_path("D:/folder/limit.json"));
        for p in [r"\\host\share\file", r"\\?\UNC\server", r"C:\..\x", r"C:\CON.json", r"C:\COM3.log", r"D:\lpt¹", r"C:\data.json:hidden", "file:///c:/data", "//remote/a", "C:relative"] {
            assert!(!disk_path(p), "{p}");
        }
    }
}

/// Only files under an app-generated hash directory may be deleted on expiry.
/// An edited stash manifest must not turn pruning into arbitrary file removal.
pub fn owned_png(base: &std::path::Path, file: &std::path::Path) -> bool {
    use std::path::Component;
    let Ok(tail) = file.strip_prefix(base) else { return false };
    if file.extension().is_none_or(|e| e != "png") {
        return false;
    }
    let mut parts = tail.components();
    let is_id = |s: &str| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit());
    let valid = match (parts.next(), parts.next(), parts.next()) {
        (Some(Component::Normal(id)), Some(Component::Normal(_)), None) => id.to_str().is_some_and(is_id),
        (Some(Component::Normal(_)), None, None) => file.file_stem().and_then(|n| n.to_str()).is_some_and(is_id),
        _ => false,
    };
    valid && base.canonicalize().ok().zip(file.canonicalize().ok()).is_some_and(|(b, p)| p.starts_with(b))
}

#[cfg(test)]
mod expiry {
    use super::*;
    #[test]
    fn confined_to_stash() {
        let base = std::env::temp_dir().join(format!("luma-{}-dir", std::process::id()));
        let path = base.join("0011223344556677/Кадр.png");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, []).unwrap();
        assert!(owned_png(&base, &path));
        for file in ["../secret.png", "0011223344556677/../safe.png", "file.json", "xyz/photo.png", "0011223344556677/readme.txt"] {
            assert!(!owned_png(&base, &base.join(file)));
        }
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(path.parent().unwrap()).unwrap();
        std::fs::remove_dir(base).unwrap();
    }
}

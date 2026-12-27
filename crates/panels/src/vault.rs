//! Sensitive lists use Windows Data Protection API, scoped to the current
//! Windows user. Failure to decrypt must never trigger plaintext fallback.
use serde::{de::DeserializeOwned, Serialize};
use std::io::{self, Read};
use std::path::Path;
use windows::core::w;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Cryptography::*;

const MAX: usize = 32 * 1024 * 1024;
const MAGIC: &[u8] = b"LUMA-DPAPI\x01";

fn transform(data: &[u8], decrypt: bool) -> io::Result<Vec<u8>> {
    if data.is_empty() || data.len() > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr().cast_mut() };
    let mut result = CRYPT_INTEGER_BLOB::default();
    // DPAPI reads input synchronously. The output is allocated by LocalAlloc
    // and is always freed here before returning.
    unsafe {
        let r = if decrypt {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut result)
        } else {
            CryptProtectData(&input, w!("Luma"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut result)
        };
        r.map_err(io::Error::other)?;
        if result.pbData.is_null() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let bytes = std::slice::from_raw_parts_mut(result.pbData, result.cbData as usize);
        let copy = (bytes.len() <= MAX).then(|| bytes.to_vec());
        if decrypt {
            for byte in bytes {
                std::ptr::write_volatile(byte, 0);
            }
        }
        let _ = LocalFree(Some(HLOCAL(result.pbData.cast())));
        copy.ok_or_else(|| io::ErrorKind::InvalidData.into())
    }
}
pub fn save<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let mut data = serde_json::to_vec(value)?;
    let sealed = transform(&data, false);
    for b in &mut data {
        unsafe { std::ptr::write_volatile(b, 0) }
    }
    let mut bytes = Vec::from(MAGIC);
    bytes.extend(sealed?);
    smooth_core::store::write_atomic(path, &bytes)
}
pub(super) fn read<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?.take((MAX + MAGIC.len() + 1) as u64).read_to_end(&mut bytes)?;
    let payload = bytes.strip_prefix(MAGIC).ok_or(io::ErrorKind::InvalidData)?;
    let mut plain = transform(payload, true)?;
    let value = serde_json::from_slice(&plain);
    for b in &mut plain {
        unsafe { std::ptr::write_volatile(b, 0) }
    }
    Ok(value?)
}
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    if !path.exists() {
        return T::default();
    }
    read(path).unwrap_or_else(|_| {
        // Preserve the ciphertext if a different account copied the profile here.
        let backup = path.with_extension(format!("{}.unreadable", smooth_platform::util::now()));
        let _ = std::fs::rename(path, backup);
        T::default()
    })
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Subscriptions {
    urls: Vec<String>,
    limits: Vec<String>,
    town: Option<smooth_core::feeds::Town>,
    github: String,
    name: String,
}

/// Keep TOML editable. Sensitive source addresses, location and names are
/// moved into a user-protected sidecar rather than written into the profile.
pub fn settings() -> smooth_core::config::Config {
    use crate::app::file;
    let mut cfg = smooth_core::config::Config::load(&file("config.toml"));
    let private: Subscriptions = load(&file("subscriptions.dat"));
    if cfg.feeds.calendars.is_empty() {
        cfg.feeds.calendars = private.urls;
    }
    if cfg.ai.sources.is_empty() {
        cfg.ai.sources = private.limits;
    }
    if cfg.weather.town.is_none() {
        cfg.weather.town = private.town;
    }
    if cfg.feeds.github.is_empty() {
        cfg.feeds.github = private.github;
    }
    if cfg.general.name.is_empty() {
        cfg.general.name = private.name;
    }
    cfg
}
pub fn save_settings(cfg: &smooth_core::config::Config) -> io::Result<()> {
    use crate::app::file;
    let (visible, private) = separate(cfg);
    save(&file("subscriptions.dat"), &private)?;
    visible.save(&file("config.toml"))
}
fn separate(cfg: &smooth_core::config::Config) -> (smooth_core::config::Config, Subscriptions) {
    use std::mem::take;
    let mut visible = cfg.clone();
    let private = Subscriptions {
        urls: take(&mut visible.feeds.calendars),
        limits: take(&mut visible.ai.sources),
        town: take(&mut visible.weather.town),
        github: take(&mut visible.feeds.github),
        name: take(&mut visible.general.name),
    };
    (visible, private)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_omits_personal_fields() {
        let mut cfg = smooth_core::config::Config::default();
        cfg.general.name = "PrivateName".into();
        cfg.feeds.calendars.push("https://example.org/private/secret".into());
        cfg.feeds.github = "AdaPrivate".into();
        cfg.ai.sources.push(r"C:\Users\PrivateUser\limits.json".into());
        cfg.weather.town = Some(smooth_core::feeds::Town { name: "PrivateTown".into(), region: "PrivateArea".into(), lat: 48.2, lon: 13.6 });
        let (ordinary, private) = separate(&cfg);
        let text = serde_json::to_string(&ordinary).unwrap();
        assert!(!text.to_lowercase().contains("private"));
        assert_eq!(cfg.feeds.calendars, private.urls);
        assert_eq!(cfg.ai.sources, private.limits);
        assert_eq!(cfg.general.name, private.name);
        assert_eq!(cfg.feeds.github, private.github);
        assert_eq!(cfg.weather.town, private.town);
    }
    #[test]
    fn encrypted_file_round_trip() {
        let path = std::env::temp_dir().join(format!("Luma-vault-{}.dat", std::process::id()));
        let secret = "hello-12345-private".to_owned();
        save(&path, &secret).unwrap();
        let data = std::fs::read(&path).unwrap();
        assert!(data.starts_with(MAGIC));
        assert!(!data.windows(secret.len()).any(|s| s == secret.as_bytes()));
        assert_eq!(read::<String>(&path).unwrap(), secret);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn dpapi_round_trip() {
        let original = "Пример закрытой записи 127".as_bytes();
        let blob = transform(original, false).unwrap();
        assert!(!blob.windows(original.len()).any(|x| x == original));
        assert_eq!(transform(&blob, true).unwrap(), original);
    }
    #[test]
    fn malformed_or_empty_values_are_not_plaintext() {
        assert!(transform(&[], true).is_err());
        assert!(transform(b"not a protected record", true).is_err());
    }
}

//! A single user-initiated download. There is no timer, retry mechanism,
//! update provider, background sync or persisted "online" permission.
use crate::{
    jobs::{Link, Msg},
    state::State,
};
use smooth_core::{
    feeds,
    i18n::{polish, russian},
    search::encode,
    sources::https_parts,
};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy)]
pub enum Fetch {
    Town,
    Forecast,
    Github,
    Calendars,
    Limits,
}

static BUSY: AtomicBool = AtomicBool::new(false);
// Only the results are cached, only in memory. Periodic reads never initiate I/O over HTTPS.
static CACHE: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
pub fn cached(url: &str) -> Option<String> {
    CACHE.lock().ok()?.get(url).cloned()
}
pub fn forget() {
    if let Ok(mut map) = CACHE.lock() {
        map.clear()
    }
}
pub const AVAILABLE: bool = cfg!(feature = "manual-https");

pub fn click(what: Fetch, st: &State, link: &Link) -> bool {
    if !AVAILABLE {
        return false;
    }
    let urls = match what {
        Fetch::Town => {
            let query = st.draft(crate::state::Field::Town).trim();
            if !(2..=96).contains(&query.chars().count()) {
                return false;
            }
            let lang = if russian() {
                "ru"
            } else if polish() {
                "pl"
            } else {
                "en"
            };
            vec![format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language={lang}&name={}", encode(query))]
        }
        Fetch::Forecast => {
            let Some(t) = &st.cfg.weather.town else { return false };
            if t.lat.abs() > 90. || t.lon.abs() > 180. || !t.lat.is_finite() || !t.lon.is_finite() {
                return false;
            }
            vec![format!("https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=7",t.lat,t.lon)]
        }
        Fetch::Github => {
            let user = &st.cfg.feeds.github;
            if user.is_empty() || user.len() > 39 || !user.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                return false;
            }
            vec![format!("https://github.com/users/{user}/contributions")]
        }
        Fetch::Calendars => st.cfg.feeds.calendars.clone(),
        Fetch::Limits => st.cfg.ai.sources.clone(),
    };
    let urls: Vec<_> = urls.into_iter().filter(|s| https_parts(s).is_some()).collect();
    if urls.is_empty() || urls.len() > 16 || BUSY.swap(true, Ordering::AcqRel) {
        return false;
    }
    let link = link.clone();
    smooth_platform::util::thread("manual HTTPS", move || {
        struct Done;
        impl Drop for Done {
            fn drop(&mut self) {
                BUSY.store(false, Ordering::Release)
            }
        }
        let _done = Done;
        let mut ok = true;
        for url in urls {
            let Some(body) = get(&url) else {
                ok = false;
                continue;
            };
            match what {
                Fetch::Town => {
                    let choices = feeds::towns(&body);
                    ok &= !choices.is_empty();
                    link.send(Msg::Towns(choices));
                }
                Fetch::Forecast => {
                    let data = feeds::weather(&body);
                    ok &= data.is_some();
                    if data.is_some() {
                        link.send(Msg::Weather(data));
                    }
                }
                Fetch::Github => {
                    let data = feeds::contributions(&body);
                    ok &= !data.is_empty();
                    link.send(Msg::Github(data));
                }
                Fetch::Calendars | Fetch::Limits => {
                    let valid = match what {
                        Fetch::Calendars => body.contains("BEGIN:VCALENDAR"),
                        _ => !smooth_core::usage::own(&body, "", 0).is_empty(),
                    };
                    if !valid {
                        ok = false;
                        continue;
                    }
                    if let Ok(mut cache) = CACHE.lock() {
                        if body.len() + cache.values().map(String::len).sum::<usize>() > 24 * 1024 * 1024 {
                            cache.clear()
                        }
                        cache.insert(url, body);
                    }
                }
            }
        }
        link.send(Msg::Downloaded(what, ok))
    });
    true
}

#[cfg(not(feature = "manual-https"))]
fn get(_: &str) -> Option<String> {
    None
}

#[cfg(feature = "manual-https")]
fn get(url: &str) -> Option<String> {
    use smooth_core::sources::MAX_DOCUMENT;
    use std::ffi::c_void;
    use windows::core::{w, HSTRING};
    use windows::Win32::Networking::WinHttp::*;
    struct Internet(*mut c_void);
    impl Drop for Internet {
        fn drop(&mut self) {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
    fn checked(h: *mut c_void) -> Option<Internet> {
        (!h.is_null()).then(|| Internet(h))
    }
    let (host, path) = https_parts(url)?;
    let host = HSTRING::from(host);
    let path = HSTRING::from(format!("/{path}"));
    // The UTF-16 names and all three handles live until completion. WinHTTP is
    // synchronous on this worker. Keep normal OS certificate and name validation.
    unsafe {
        let session = checked(WinHttpOpen(w!("Luma"), WINHTTP_ACCESS_TYPE_NO_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(session.0, 4000, 5000, 5000, 8000).ok()?;
        let conn = checked(WinHttpConnect(session.0, &host, 443, 0))?;
        let req = checked(WinHttpOpenRequest(conn.0, w!("GET"), &path, None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        let flags = WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS;
        WinHttpSetOption(Some(req.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&flags.to_ne_bytes())).ok()?;
        WinHttpSendRequest(req.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(req.0, std::ptr::null_mut()).ok()?;
        let mut code = 0u32;
        let mut n = 4u32;
        WinHttpQueryHeaders(req.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some((&mut code as *mut u32).cast()), &mut n, std::ptr::null_mut()).ok()?;
        if code != 200 {
            return None;
        }
        let mut out = Vec::new();
        let mut chunk = [0u8; 16384];
        let start = std::time::Instant::now();
        loop {
            let mut size = 0;
            WinHttpReadData(req.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut size).ok()?;
            if size == 0 {
                break;
            }
            if size as usize > MAX_DOCUMENT - out.len() || start.elapsed().as_secs() > 20 {
                return None;
            }
            out.extend_from_slice(chunk.get(..size as usize)?);
        }
        String::from_utf8(out).ok()
    }
}

use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use std::collections::HashMap;
use std::ffi::CStr;
use std::os::raw::c_char;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{LazyLock, Mutex};
use url::Url;

static URL_HANDLES: LazyLock<Mutex<HashMap<i64, Url>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_URL_HANDLE: AtomicI64 = AtomicI64::new(1);

/// Helper: parse URL string, return Url or None
fn parse_url(s: *const u8) -> Option<Url> {
    if s.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(s as *const c_char) };
    let s = s.to_str().ok()?.trim();
    Url::parse(s).ok()
}

/// Helper: alloc a string, return ptr (caller must free)
fn alloc_str(s: &str) -> *mut u8 {
    let bytes = s.as_bytes();
    let len = bytes.len();
    let ptr = crate::by_alloc((len + 1) as i64);
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, len);
        *ptr.add(len) = 0;
    }
    ptr
}

/// Handles are IDs rather than raw pointers so repeated free/use-after-free is
/// rejected safely instead of dereferencing freed memory.
fn handle_from_url(url: Option<Url>) -> i64 {
    let Some(url) = url else {
        return 0;
    };
    let handle = NEXT_URL_HANDLE.fetch_add(1, Ordering::Relaxed);
    if handle <= 0 {
        return 0;
    }
    URL_HANDLES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(handle, url);
    handle
}

fn with_url<T>(handle: i64, f: impl FnOnce(&mut Url) -> T) -> Option<T> {
    if handle == 0 {
        return None;
    }
    let mut handles = URL_HANDLES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    handles.get_mut(&handle).map(f)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_is_valid(handle: i64) -> i32 {
    i32::from(
        handle != 0
            && URL_HANDLES
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .contains_key(&handle),
    )
}

// ── Existing string-based URL functions (used by prelude) ──

#[unsafe(no_mangle)]
pub extern "C" fn by_url_scheme(url: *const u8) -> *mut u8 {
    parse_url(url)
        .map(|u| alloc_str(u.scheme()))
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_host(url: *const u8) -> *mut u8 {
    parse_url(url)
        .and_then(|u| u.host_str().map(alloc_str))
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_port(url: *const u8) -> i32 {
    parse_url(url)
        .and_then(|u| u.port())
        .map(|p| p as i32)
        .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_path(url: *const u8) -> *mut u8 {
    parse_url(url)
        .map(|u| alloc_str(u.path()))
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_query(url: *const u8) -> *mut u8 {
    parse_url(url)
        .map(|u| alloc_str(u.query().unwrap_or("")))
        .unwrap_or(std::ptr::null_mut())
}

// ── Handle-based URL functions (used by std.url module) ──

#[unsafe(no_mangle)]
pub extern "C" fn by_url_new() -> i64 {
    let Ok(url) = Url::parse("https://localhost") else {
        return 0;
    };
    handle_from_url(Some(url))
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_parse(s: *const u8) -> i64 {
    handle_from_url(parse_url(s))
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_free(h: i64) {
    URL_HANDLES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&h);
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_to_str(h: i64) -> *mut u8 {
    with_url(h, |u| alloc_str(u.as_str())).unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_get_scheme(h: i64) -> *mut u8 {
    with_url(h, |u| alloc_str(u.scheme())).unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_get_host(h: i64) -> *mut u8 {
    with_url(h, |u| match u.host_str() {
        Some(s) => alloc_str(s),
        None => std::ptr::null_mut(),
    })
    .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_get_port(h: i64) -> i32 {
    with_url(h, |u| u.port().map(|p| p as i32).unwrap_or(-1)).unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_get_path(h: i64) -> *mut u8 {
    with_url(h, |u| alloc_str(u.path())).unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_get_query(h: i64) -> *mut u8 {
    with_url(h, |u| alloc_str(u.query().unwrap_or(""))).unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_get_fragment(h: i64) -> *mut u8 {
    with_url(h, |u| alloc_str(u.fragment().unwrap_or(""))).unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_get_userinfo(h: i64) -> *mut u8 {
    with_url(h, |u| {
        let user = u.username();
        let pass = u.password().unwrap_or("");
        if pass.is_empty() {
            alloc_str(user)
        } else {
            alloc_str(&format!("{}:{}", user, pass))
        }
    })
    .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_get_query_value(h: i64, key: *const u8) -> *mut u8 {
    if key.is_null() {
        return std::ptr::null_mut();
    }
    let k = unsafe { CStr::from_ptr(key as *const c_char) };
    let k = k.to_str().unwrap_or("");
    with_url(h, |u| {
        for (name, value) in u.query_pairs() {
            if name == k {
                return alloc_str(&value);
            }
        }
        std::ptr::null_mut()
    })
    .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_set_scheme(h: i64, s: *const u8) -> i32 {
    if s.is_null() {
        return -1;
    }
    let val = unsafe { CStr::from_ptr(s as *const c_char) };
    let val = val.to_str().unwrap_or("");
    with_url(h, |u| match u.set_scheme(val) {
        Ok(()) => 0,
        Err(()) => -1,
    })
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_set_host(h: i64, s: *const u8) -> i32 {
    if s.is_null() {
        return -1;
    }
    let val = unsafe { CStr::from_ptr(s as *const c_char) };
    let val = val.to_str().unwrap_or("");
    with_url(h, |u| match u.set_host(Some(val)) {
        Ok(()) => 0,
        Err(_) => -1,
    })
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_set_port(h: i64, p: i32) -> i32 {
    if !(0..=u16::MAX as i32).contains(&p) {
        return -1;
    }
    with_url(h, |u| match u.set_port(Some(p as u16)) {
        Ok(()) => 0,
        Err(_) => -1,
    })
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_set_path(h: i64, s: *const u8) -> i32 {
    if s.is_null() {
        return -1;
    }
    let val = unsafe { CStr::from_ptr(s as *const c_char) };
    let val = val.to_str().unwrap_or("");
    with_url(h, |u| {
        u.set_path(val);
        0
    })
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_set_query(h: i64, s: *const u8) -> i32 {
    if s.is_null() {
        return -1;
    }
    let val = unsafe { CStr::from_ptr(s as *const c_char) };
    let val = val.to_str().unwrap_or("");
    with_url(h, |u| {
        u.set_query(Some(val));
        0
    })
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_encode(s: *const u8) -> *mut u8 {
    if s.is_null() {
        return std::ptr::null_mut();
    }
    let val = unsafe { CStr::from_ptr(s as *const c_char) };
    let val = val.to_str().unwrap_or("");
    let encoded: String = utf8_percent_encode(val, NON_ALPHANUMERIC).collect();
    alloc_str(&encoded)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_url_decode(s: *const u8) -> *mut u8 {
    if s.is_null() {
        return std::ptr::null_mut();
    }
    let val = unsafe { CStr::from_ptr(s as *const c_char) };
    let val = val.to_str().unwrap_or("");
    let decoded = percent_decode_str(val).decode_utf8().unwrap_or_default();
    alloc_str(&decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_handles_reject_invalid_ports_and_repeated_free_safely() {
        let handle = by_url_parse(
            c"https://example.com:8443/path?key=value"
                .as_ptr()
                .cast::<u8>(),
        );
        assert_ne!(handle, 0);
        assert_eq!(by_url_is_valid(handle), 1);
        assert_eq!(by_url_get_port(handle), 8443);

        assert_eq!(by_url_set_port(handle, 70_000), -1);
        assert_eq!(by_url_set_port(handle, -1), -1);
        assert_eq!(by_url_get_port(handle), 8443);

        by_url_free(handle);
        by_url_free(handle);
        assert_eq!(by_url_is_valid(handle), 0);
        assert!(by_url_to_str(handle).is_null());
        assert_eq!(
            by_url_set_path(handle, c"/unused".as_ptr().cast::<u8>()),
            -1
        );
    }

    #[test]
    fn invalid_url_inputs_produce_invalid_handles() {
        assert_eq!(by_url_parse(std::ptr::null()), 0);
        let handle = by_url_parse(c"relative/path".as_ptr().cast::<u8>());
        assert_eq!(handle, 0);
        assert_eq!(by_url_is_valid(handle), 0);
        by_url_free(handle);
    }
}

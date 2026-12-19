#![deny(clippy::not_unsafe_ptr_arg_deref)]

use std::path::PathBuf;

fn to_str(ptr: *const u8) -> String {
    if ptr.is_null() {
        return String::new();
    }
    unsafe { std::ffi::CStr::from_ptr(ptr as *const std::os::raw::c_char) }
        .to_str()
        .unwrap_or("")
        .to_owned()
}

fn alloc_str(s: &str) -> *mut u8 {
    let bytes = s.as_bytes();
    let out = crate::by_alloc((bytes.len() + 1) as i64);
    if out.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
        *out.add(bytes.len()) = 0;
    }
    out
}

/// Create a PathBuf from a string. Returns heap-allocated pointer as i64.
///
/// # Safety
/// `path` must be null or point to a readable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_path_new(path: *const u8) -> i64 {
    let pb = PathBuf::from(to_str(path));
    Box::into_raw(Box::new(pb)) as i64
}

/// Get parent directory. Returns heap-allocated string.
///
/// # Safety
/// `ptr` must be zero or a live handle returned by `by_path_new`/`by_path_join`
/// that has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_path_dirname(ptr: i64) -> *mut u8 {
    if ptr == 0 {
        return std::ptr::null_mut();
    }
    let pb = unsafe { &*(ptr as *const PathBuf) };
    let dir = pb
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    alloc_str(&dir)
}

/// Get file name (basename). Returns heap-allocated string.
///
/// # Safety
/// `ptr` must be zero or a live handle returned by `by_path_new`/`by_path_join`
/// that has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_path_basename(ptr: i64) -> *mut u8 {
    if ptr == 0 {
        return std::ptr::null_mut();
    }
    let pb = unsafe { &*(ptr as *const PathBuf) };
    let name = pb
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    alloc_str(&name)
}

/// Get file extension. Returns heap-allocated string.
///
/// # Safety
/// `ptr` must be zero or a live handle returned by `by_path_new`/`by_path_join`
/// that has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_path_extension(ptr: i64) -> *mut u8 {
    if ptr == 0 {
        return std::ptr::null_mut();
    }
    let pb = unsafe { &*(ptr as *const PathBuf) };
    let ext = pb
        .extension()
        .map(|e| e.to_string_lossy().to_string())
        .unwrap_or_default();
    alloc_str(&ext)
}

/// Join path with another component. Returns new heap-allocated PathBuf ptr.
///
/// # Safety
/// `ptr` must be zero or a live handle returned by `by_path_new`/`by_path_join`
/// that has not been freed. `other` must be null or a readable
/// NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_path_join(ptr: i64, other: *const u8) -> i64 {
    if ptr == 0 {
        return 0;
    }
    let pb = unsafe { &*(ptr as *const PathBuf) };
    let joined = pb.join(to_str(other));
    Box::into_raw(Box::new(joined)) as i64
}

/// Convert PathBuf to string. Returns heap-allocated C string.
///
/// # Safety
/// `ptr` must be zero or a live handle returned by `by_path_new`/`by_path_join`
/// that has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_path_to_str(ptr: i64) -> *mut u8 {
    if ptr == 0 {
        return std::ptr::null_mut();
    }
    let pb = unsafe { &*(ptr as *const PathBuf) };
    alloc_str(&pb.to_string_lossy())
}

/// Free a PathBuf.
///
/// # Safety
/// `ptr` must be zero or a live handle returned by `by_path_new`/`by_path_join`
/// that has not already been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_path_free(ptr: i64) {
    if ptr != 0 {
        unsafe {
            drop(Box::from_raw(ptr as *mut PathBuf));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::{CStr, CString};

    #[test]
    fn path_handles_create_join_inspect_and_free() {
        let input = CString::new("folder/file.by").unwrap();
        // SAFETY: `input` is NUL-terminated and every handle is used only
        // while live, then freed exactly once.
        unsafe {
            let base = by_path_new(input.as_ptr().cast());
            assert_ne!(base, 0);
            let joined = by_path_join(base, c"child.by".as_ptr().cast::<u8>());
            assert_ne!(joined, 0);

            let name = by_path_basename(joined);
            assert!(!name.is_null());
            assert_eq!(CStr::from_ptr(name.cast()).to_str().unwrap(), "child.by");
            crate::memory::free_owned(name);

            let rendered = by_path_to_str(joined);
            assert!(!rendered.is_null());
            assert!(
                CStr::from_ptr(rendered.cast())
                    .to_str()
                    .unwrap()
                    .ends_with("folder/file.by/child.by")
            );
            crate::memory::free_owned(rendered);

            by_path_free(joined);
            by_path_free(base);
        }
    }
}

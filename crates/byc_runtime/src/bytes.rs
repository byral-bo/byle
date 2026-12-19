#![deny(clippy::not_unsafe_ptr_arg_deref)]

use std::alloc::{Layout, alloc, dealloc};

/// Create a new byte buffer of given size. Returns pointer to the buffer.
/// The buffer is heap-allocated and must be freed with by_bytes_free.
#[unsafe(no_mangle)]
pub extern "C" fn by_bytes_new(size: i32) -> *mut u8 {
    if size <= 0 {
        return std::ptr::null_mut();
    }
    let Ok(layout) = Layout::from_size_align(size as usize, 1) else {
        return std::ptr::null_mut();
    };
    let ptr = unsafe { alloc(layout) };
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::write_bytes(ptr, 0, size as usize);
    }
    ptr
}

/// Free a byte buffer created by by_bytes_new.
///
/// # Safety
/// `ptr` must be a live buffer returned by `by_bytes_new` with the same `size`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_bytes_free(ptr: *mut u8, size: i32) {
    if ptr.is_null() || size <= 0 {
        return;
    }
    let Ok(layout) = Layout::from_size_align(size as usize, 1) else {
        return;
    };
    unsafe {
        dealloc(ptr, layout);
    }
}

/// Read a byte from a buffer at index.
///
/// # Safety
/// For non-null `ptr`, it must point to a readable allocation containing
/// `index + 1` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_bytes_get(ptr: *const u8, index: i32) -> i32 {
    if ptr.is_null() || index < 0 {
        return -1;
    }
    unsafe { *ptr.add(index as usize) as i32 }
}

/// Read a byte only when the index is inside the caller-provided buffer size.
/// Returns `-1` for null pointers, non-positive sizes, or out-of-range indices.
///
/// # Safety
/// A non-null `ptr` must point to a readable allocation of at least `size`
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_bytes_get_checked(ptr: *const u8, size: i32, index: i32) -> i32 {
    if ptr.is_null() || size <= 0 || index < 0 || index >= size {
        return -1;
    }
    unsafe { *ptr.add(index as usize) as i32 }
}

/// Write a byte to a buffer at index.
///
/// # Safety
/// For non-null `ptr`, it must point to a writable allocation containing
/// `index + 1` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_bytes_set(ptr: *mut u8, index: i32, val: i32) {
    if ptr.is_null() || index < 0 {
        return;
    }
    unsafe {
        *ptr.add(index as usize) = val as u8;
    }
}

/// Write a byte only when the index is inside the caller-provided buffer size.
/// Returns `0` on success and `-1` for null pointers, non-positive sizes, or
/// out-of-range indices.
///
/// # Safety
/// A non-null `ptr` must point to a writable allocation of at least `size`
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_bytes_set_checked(
    ptr: *mut u8,
    size: i32,
    index: i32,
    val: i32,
) -> i32 {
    if ptr.is_null() || size <= 0 || index < 0 || index >= size {
        return -1;
    }
    unsafe {
        *ptr.add(index as usize) = val as u8;
    }
    0
}

/// Convert byte buffer to hex string. Returns heap-allocated string.
///
/// # Safety
/// For non-null `ptr` and positive `size`, `ptr` must be readable for `size`
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_bytes_to_hex(ptr: *const u8, size: i32) -> *mut u8 {
    if ptr.is_null() || size <= 0 {
        return std::ptr::null_mut();
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr, size as usize) };
    let hex: String = slice.iter().map(|b| format!("{:02x}", b)).collect();
    let bytes = hex.as_bytes();
    let out_len = bytes.len();
    let out = crate::by_alloc((out_len + 1) as i64);
    if out.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, out_len);
        *out.add(out_len) = 0;
    }
    out
}

/// Convert hex string to byte buffer. Returns heap-allocated buffer, caller must by_bytes_free.
/// Returns null on error.
///
/// # Safety
/// `s` must point to a readable NUL-terminated byte string and `out_size` must
/// point to writable `i32` storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_bytes_from_hex(s: *const u8, out_size: *mut i32) -> *mut u8 {
    if s.is_null() || out_size.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { *out_size = 0 };
    let s = unsafe { std::ffi::CStr::from_ptr(s.cast()) };
    let s = match s.to_str() {
        Ok(s) => s,
        Err(_) => return std::ptr::null_mut(),
    };
    let mut clean = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch.is_ascii_hexdigit() {
            clean.push(ch);
        } else if ch.is_ascii_whitespace() || ch == '-' {
            continue;
        } else {
            return std::ptr::null_mut();
        }
    }
    if !clean.len().is_multiple_of(2) {
        return std::ptr::null_mut();
    }
    let out_len = clean.len() / 2;
    if out_len == 0 {
        return std::ptr::null_mut();
    }
    let Ok(layout) = Layout::from_size_align(out_len, 1) else {
        return std::ptr::null_mut();
    };
    let ptr = unsafe { alloc(layout) };
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    for i in 0..out_len {
        let byte_str = &clean[i * 2..i * 2 + 2];
        let byte = u8::from_str_radix(byte_str, 16).unwrap_or(0);
        unsafe {
            *ptr.add(i) = byte;
        }
    }
    if out_len > i32::MAX as usize {
        unsafe { dealloc(ptr, layout) };
        return std::ptr::null_mut();
    }
    unsafe {
        *out_size = out_len as i32;
    }
    ptr
}

/// Convert byte buffer to base64 string.
///
/// # Safety
/// For non-null `ptr` and positive `size`, `ptr` must be readable for `size`
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_bytes_to_base64(ptr: *const u8, size: i32) -> *mut u8 {
    if ptr.is_null() || size <= 0 {
        return std::ptr::null_mut();
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr, size as usize) };
    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, slice);
    let bytes = b64.as_bytes();
    let out_len = bytes.len();
    let out = crate::by_alloc((out_len + 1) as i64);
    if out.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, out_len);
        *out.add(out_len) = 0;
    }
    out
}

/// Decode base64 string to byte buffer. Returns heap-allocated buffer.
/// out_size receives the buffer size. Caller must by_bytes_free the result.
///
/// # Safety
/// `s` must point to a readable NUL-terminated byte string and `out_size` must
/// point to writable `i32` storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_bytes_from_base64(s: *const u8, out_size: *mut i32) -> *mut u8 {
    if s.is_null() || out_size.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { *out_size = 0 };
    let s = unsafe { std::ffi::CStr::from_ptr(s as *const std::os::raw::c_char) };
    let s = match s.to_str() {
        Ok(s) => s.trim(),
        Err(_) => return std::ptr::null_mut(),
    };
    let result = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, s);
    let bytes = match result {
        Ok(b) => b,
        Err(_) => return std::ptr::null_mut(),
    };
    let len = bytes.len();
    if len == 0 {
        return std::ptr::null_mut();
    }
    let Ok(layout) = Layout::from_size_align(len, 1) else {
        return std::ptr::null_mut();
    };
    let ptr = unsafe { alloc(layout) };
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    if len > i32::MAX as usize {
        unsafe { dealloc(ptr, layout) };
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, len);
        *out_size = len as i32;
    }
    ptr
}

// ── Endian conversion ──

fn alloc_n(n: usize) -> *mut u8 {
    let Ok(layout) = Layout::from_size_align(n, 1) else {
        return std::ptr::null_mut();
    };
    let ptr = unsafe { alloc(layout) };
    if !ptr.is_null() {
        unsafe {
            std::ptr::write_bytes(ptr, 0, n);
        }
    }
    ptr
}

#[unsafe(no_mangle)]
pub extern "C" fn by_bytes_to_be_i32(val: i32) -> *mut u8 {
    let ptr = alloc_n(4);
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::write_unaligned(ptr as *mut i32, val.to_be());
    }
    ptr
}

#[unsafe(no_mangle)]
pub extern "C" fn by_bytes_to_le_i32(val: i32) -> *mut u8 {
    let ptr = alloc_n(4);
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::write_unaligned(ptr as *mut i32, val.to_le());
    }
    ptr
}

#[unsafe(no_mangle)]
pub extern "C" fn by_bytes_to_be_i64(val: i64) -> *mut u8 {
    let ptr = alloc_n(8);
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::write_unaligned(ptr as *mut i64, val.to_be());
    }
    ptr
}

#[unsafe(no_mangle)]
pub extern "C" fn by_bytes_to_le_i64(val: i64) -> *mut u8 {
    let ptr = alloc_n(8);
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::write_unaligned(ptr as *mut i64, val.to_le());
    }
    ptr
}

#[unsafe(no_mangle)]
///
/// # Safety
/// For non-null `ptr`, at least four readable bytes must be available.
pub unsafe extern "C" fn by_bytes_from_be_i32(ptr: *const u8) -> i32 {
    if ptr.is_null() {
        return 0;
    }
    unsafe { i32::from_be(std::ptr::read_unaligned(ptr as *const i32)) }
}

#[unsafe(no_mangle)]
///
/// # Safety
/// For non-null `ptr`, at least four readable bytes must be available.
pub unsafe extern "C" fn by_bytes_from_le_i32(ptr: *const u8) -> i32 {
    if ptr.is_null() {
        return 0;
    }
    unsafe { i32::from_le(std::ptr::read_unaligned(ptr as *const i32)) }
}

#[unsafe(no_mangle)]
///
/// # Safety
/// For non-null `ptr`, at least eight readable bytes must be available.
pub unsafe extern "C" fn by_bytes_from_be_i64(ptr: *const u8) -> i64 {
    if ptr.is_null() {
        return 0;
    }
    unsafe { i64::from_be(std::ptr::read_unaligned(ptr as *const i64)) }
}

#[unsafe(no_mangle)]
///
/// # Safety
/// For non-null `ptr`, at least eight readable bytes must be available.
pub unsafe extern "C" fn by_bytes_from_le_i64(ptr: *const u8) -> i64 {
    if ptr.is_null() {
        return 0;
    }
    unsafe { i64::from_le(std::ptr::read_unaligned(ptr as *const i64)) }
}

#[unsafe(no_mangle)]
///
/// # Safety
/// For non-null `ptr` and non-negative `offset`, four readable bytes must be
/// available starting at that offset.
pub unsafe extern "C" fn by_bytes_from_be_i32_at(ptr: *const u8, offset: i32) -> i32 {
    if ptr.is_null() || offset < 0 {
        return 0;
    }
    unsafe {
        i32::from_be(std::ptr::read_unaligned(
            ptr.add(offset as usize) as *const i32
        ))
    }
}

#[unsafe(no_mangle)]
///
/// # Safety
/// For non-null `ptr` and non-negative `offset`, eight readable bytes must be
/// available starting at that offset.
pub unsafe extern "C" fn by_bytes_from_be_i64_at(ptr: *const u8, offset: i32) -> i64 {
    if ptr.is_null() || offset < 0 {
        return 0;
    }
    unsafe {
        i64::from_be(std::ptr::read_unaligned(
            ptr.add(offset as usize) as *const i64
        ))
    }
}

/// Read a big-endian i32 only if the full value fits in the declared buffer.
/// Returns `0` on success and `-1` for invalid pointers, sizes, or offsets.
///
/// # Safety
/// For non-null `ptr`, it must reference `size` readable bytes; `out` must be
/// writable for one `i32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_bytes_read_be_i32_checked(
    ptr: *const u8,
    size: i32,
    offset: i32,
    out: *mut i32,
) -> i32 {
    if ptr.is_null() || out.is_null() || size < 4 || offset < 0 {
        return -1;
    }
    let Some(end) = offset.checked_add(4) else {
        return -1;
    };
    if end > size {
        return -1;
    }
    unsafe {
        *out = i32::from_be(std::ptr::read_unaligned(
            ptr.add(offset as usize).cast::<i32>(),
        ));
    }
    0
}

/// Read a big-endian i64 only if the full value fits in the declared buffer.
/// Returns `0` on success and `-1` for invalid pointers, sizes, or offsets.
///
/// # Safety
/// For non-null `ptr`, it must reference `size` readable bytes; `out` must be
/// writable for one `i64`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_bytes_read_be_i64_checked(
    ptr: *const u8,
    size: i32,
    offset: i32,
    out: *mut i64,
) -> i32 {
    if ptr.is_null() || out.is_null() || size < 8 || offset < 0 {
        return -1;
    }
    let Some(end) = offset.checked_add(8) else {
        return -1;
    };
    if end > size {
        return -1;
    }
    unsafe {
        *out = i64::from_be(std::ptr::read_unaligned(
            ptr.add(offset as usize).cast::<i64>(),
        ));
    }
    0
}

/// Read a little-endian i32 only if the full value fits in the declared buffer.
/// Returns `0` on success and `-1` for invalid pointers, sizes, or offsets.
///
/// # Safety
/// For non-null `ptr`, it must reference `size` readable bytes; `out` must be
/// writable for one `i32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_bytes_read_le_i32_checked(
    ptr: *const u8,
    size: i32,
    offset: i32,
    out: *mut i32,
) -> i32 {
    if ptr.is_null() || out.is_null() || size < 4 || offset < 0 {
        return -1;
    }
    let Some(end) = offset.checked_add(4) else {
        return -1;
    };
    if end > size {
        return -1;
    }
    unsafe {
        *out = i32::from_le(std::ptr::read_unaligned(
            ptr.add(offset as usize).cast::<i32>(),
        ));
    }
    0
}

/// Read a little-endian i64 only if the full value fits in the declared buffer.
/// Returns `0` on success and `-1` for invalid pointers, sizes, or offsets.
///
/// # Safety
/// For non-null `ptr`, it must reference `size` readable bytes; `out` must be
/// writable for one `i64`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_bytes_read_le_i64_checked(
    ptr: *const u8,
    size: i32,
    offset: i32,
    out: *mut i64,
) -> i32 {
    if ptr.is_null() || out.is_null() || size < 8 || offset < 0 {
        return -1;
    }
    let Some(end) = offset.checked_add(8) else {
        return -1;
    };
    if end > size {
        return -1;
    }
    unsafe {
        *out = i64::from_le(std::ptr::read_unaligned(
            ptr.add(offset as usize).cast::<i64>(),
        ));
    }
    0
}

// ── Buffer for building binary data ──

struct BytesBuffer {
    data: Vec<u8>,
}

#[unsafe(no_mangle)]
pub extern "C" fn by_buffer_new(capacity: i32) -> i64 {
    let cap = if capacity < 64 { 64 } else { capacity as usize };
    let buf = Box::new(BytesBuffer {
        data: Vec::with_capacity(cap),
    });
    Box::into_raw(buf) as i64
}

#[unsafe(no_mangle)]
/// # Safety
/// `h` must be zero or a live handle returned by `by_buffer_new`, freed at
/// most once.
pub unsafe extern "C" fn by_buffer_free(h: i64) {
    if h == 0 {
        return;
    }
    unsafe {
        drop(Box::from_raw(h as *mut BytesBuffer));
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `h` must be zero or a live handle returned by `by_buffer_new` that has not
/// been freed.
pub unsafe extern "C" fn by_buffer_len(h: i64) -> i32 {
    if h == 0 {
        return 0;
    }
    let buf = unsafe { &*(h as *mut BytesBuffer) };
    buf.data.len() as i32
}

#[unsafe(no_mangle)]
/// # Safety
/// `h` must be zero or a live, exclusively accessed handle returned by
/// `by_buffer_new` that has not been freed.
pub unsafe extern "C" fn by_buffer_write_byte(h: i64, b: i32) {
    if h == 0 {
        return;
    }
    let buf = unsafe { &mut *(h as *mut BytesBuffer) };
    buf.data.push(b as u8);
}

#[unsafe(no_mangle)]
/// # Safety
/// `h` must be zero or a live, exclusively accessed handle returned by
/// `by_buffer_new` that has not been freed.
pub unsafe extern "C" fn by_buffer_write_be_i32(h: i64, val: i32) {
    if h == 0 {
        return;
    }
    let buf = unsafe { &mut *(h as *mut BytesBuffer) };
    buf.data.extend_from_slice(&val.to_be_bytes());
}

#[unsafe(no_mangle)]
/// # Safety
/// `h` must be zero or a live, exclusively accessed handle returned by
/// `by_buffer_new` that has not been freed.
pub unsafe extern "C" fn by_buffer_write_le_i32(h: i64, val: i32) {
    if h == 0 {
        return;
    }
    let buf = unsafe { &mut *(h as *mut BytesBuffer) };
    buf.data.extend_from_slice(&val.to_le_bytes());
}

#[unsafe(no_mangle)]
/// # Safety
/// `h` must be zero or a live, exclusively accessed handle returned by
/// `by_buffer_new` that has not been freed.
pub unsafe extern "C" fn by_buffer_write_be_i64(h: i64, val: i64) {
    if h == 0 {
        return;
    }
    let buf = unsafe { &mut *(h as *mut BytesBuffer) };
    buf.data.extend_from_slice(&val.to_be_bytes());
}

#[unsafe(no_mangle)]
/// # Safety
/// `h` must be zero or a live, exclusively accessed handle returned by
/// `by_buffer_new` that has not been freed.
pub unsafe extern "C" fn by_buffer_write_le_i64(h: i64, val: i64) {
    if h == 0 {
        return;
    }
    let buf = unsafe { &mut *(h as *mut BytesBuffer) };
    buf.data.extend_from_slice(&val.to_le_bytes());
}

#[unsafe(no_mangle)]
/// # Safety
/// `h` must be a live, exclusively accessed handle returned by
/// `by_buffer_new`; non-null `s` must point to a readable NUL-terminated byte
/// string.
pub unsafe extern "C" fn by_buffer_write_str(h: i64, s: *const u8) {
    if h == 0 || s.is_null() {
        return;
    }
    let buf = unsafe { &mut *(h as *mut BytesBuffer) };
    let cstr = unsafe { std::ffi::CStr::from_ptr(s as *const std::os::raw::c_char) };
    let s = cstr.to_bytes();
    buf.data.extend_from_slice(s);
}

#[unsafe(no_mangle)]
/// # Safety
/// `h` must be a live handle returned by `by_buffer_new`, and `out_size` must
/// point to writable `i32` storage.
pub unsafe extern "C" fn by_buffer_to_bytes(h: i64, out_size: *mut i32) -> *mut u8 {
    if h == 0 || out_size.is_null() {
        return std::ptr::null_mut();
    }
    let buf = unsafe { &*(h as *mut BytesBuffer) };
    let len = buf.data.len();
    if len == 0 {
        unsafe {
            *out_size = 0;
        }
        return std::ptr::null_mut();
    }
    let Ok(layout) = Layout::from_size_align(len, 1) else {
        return std::ptr::null_mut();
    };
    let ptr = unsafe { alloc(layout) };
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(buf.data.as_ptr(), ptr, len);
        *out_size = len as i32;
    }
    ptr
}

#[unsafe(no_mangle)]
pub extern "C" fn by_buffer_clear(h: i64) {
    if h == 0 {
        return;
    }
    let buf = unsafe { &mut *(h as *mut BytesBuffer) };
    buf.data.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn hex_decoder_accepts_documented_separators_and_rejects_bad_input() {
        // The CString fixtures are NUL-terminated and out_size points to a
        // live writable local for each decoder call.
        unsafe {
            let input = CString::new("0A-1b \nff").unwrap();
            let mut size = -1;
            let decoded = by_bytes_from_hex(input.as_ptr().cast(), &mut size);
            assert!(!decoded.is_null());
            assert_eq!(size, 3);
            assert_eq!(
                std::slice::from_raw_parts(decoded, size as usize),
                [10, 27, 255]
            );
            by_bytes_free(decoded, size);

            let invalid = CString::new("g00").unwrap();
            size = -1;
            assert!(by_bytes_from_hex(invalid.as_ptr().cast(), &mut size).is_null());
            assert_eq!(size, 0);

            let odd = CString::new("abc").unwrap();
            size = -1;
            assert!(by_bytes_from_hex(odd.as_ptr().cast(), &mut size).is_null());
            assert_eq!(size, 0);
        }
    }

    #[test]
    fn decoders_and_empty_buffer_never_allocate_zero_sized_layouts() {
        // The CString fixtures and output local satisfy the decoder contracts;
        // null out_size cases are explicitly rejected before dereferencing.
        unsafe {
            let empty = CString::new("").unwrap();
            let mut size = -1;
            assert!(by_bytes_from_hex(empty.as_ptr().cast(), &mut size).is_null());
            assert_eq!(size, 0);

            size = -1;
            assert!(by_bytes_from_base64(empty.as_ptr().cast(), &mut size).is_null());
            assert_eq!(size, 0);

            let invalid = CString::new("%%%").unwrap();
            size = -1;
            assert!(by_bytes_from_base64(invalid.as_ptr().cast(), &mut size).is_null());
            assert_eq!(size, 0);

            let handle = by_buffer_new(0);
            size = -1;
            assert!(by_buffer_to_bytes(handle, &mut size).is_null());
            assert_eq!(size, 0);
            assert!(by_buffer_to_bytes(handle, std::ptr::null_mut()).is_null());
            by_buffer_free(handle);

            assert!(by_bytes_from_hex(empty.as_ptr().cast(), std::ptr::null_mut()).is_null());
            assert!(by_bytes_from_base64(empty.as_ptr().cast(), std::ptr::null_mut()).is_null());
        }
    }

    #[test]
    fn checked_indexed_access_rejects_negative_and_out_of_bounds_indices() {
        // SAFETY: `buffer` is an allocation of exactly `size` bytes and remains
        // live throughout all checked access calls.
        unsafe {
            let size = 2;
            let buffer = by_bytes_new(size);
            assert!(!buffer.is_null());
            assert_eq!(by_bytes_set_checked(buffer, size, 1, 0xAB), 0);
            assert_eq!(by_bytes_get_checked(buffer, size, 1), 0xAB);

            for index in [-1, size] {
                assert_eq!(by_bytes_get_checked(buffer, size, index), -1);
                assert_eq!(by_bytes_set_checked(buffer, size, index, 0xCD), -1);
            }
            assert_eq!(by_bytes_get_checked(buffer, 0, 0), -1);
            assert_eq!(by_bytes_set_checked(buffer, 0, 0, 0xEF), -1);
            assert_eq!(by_bytes_get_checked(std::ptr::null(), size, 0), -1);
            assert_eq!(by_bytes_set_checked(std::ptr::null_mut(), size, 0, 0), -1);
            assert_eq!(by_bytes_get_checked(buffer, size, 1), 0xAB);
            by_bytes_free(buffer, size);
        }
    }

    #[test]
    fn checked_endian_reads_validate_complete_width_and_offset() {
        let bytes = [1_u8, 2, 3, 4, 5, 6, 7, 8];
        let mut value32 = 0;
        let mut value64 = 0;
        // SAFETY: `bytes` provides eight readable bytes and output variables
        // are writable for their declared integer widths.
        unsafe {
            assert_eq!(
                by_bytes_read_be_i32_checked(bytes.as_ptr(), 8, 4, &mut value32),
                0
            );
            assert_eq!(value32, 0x05060708);
            assert_eq!(
                by_bytes_read_be_i64_checked(bytes.as_ptr(), 8, 0, &mut value64),
                0
            );
            assert_eq!(value64, 0x0102030405060708);
            assert_eq!(
                by_bytes_read_le_i32_checked(bytes.as_ptr(), 8, 4, &mut value32),
                0
            );
            assert_eq!(value32, 0x08070605);
            assert_eq!(
                by_bytes_read_le_i64_checked(bytes.as_ptr(), 8, 0, &mut value64),
                0
            );
            assert_eq!(value64, 0x0807060504030201);

            value32 = 123;
            assert_eq!(
                by_bytes_read_be_i32_checked(bytes.as_ptr(), 8, 5, &mut value32),
                -1
            );
            assert_eq!(value32, 123);
            assert_eq!(
                by_bytes_read_be_i64_checked(bytes.as_ptr(), 8, 1, &mut value64),
                -1
            );
            value32 = 0x08070605;
            assert_eq!(
                by_bytes_read_le_i32_checked(bytes.as_ptr(), 8, 5, &mut value32),
                -1
            );
            assert_eq!(value32, 0x08070605);
            assert_eq!(
                by_bytes_read_le_i64_checked(bytes.as_ptr(), 8, 1, &mut value64),
                -1
            );
            assert_eq!(
                by_bytes_read_be_i32_checked(bytes.as_ptr(), 8, i32::MAX, &mut value32),
                -1
            );
            assert_eq!(
                by_bytes_read_be_i32_checked(bytes.as_ptr(), 3, 0, &mut value32),
                -1
            );
            assert_eq!(
                by_bytes_read_be_i32_checked(bytes.as_ptr(), 8, 0, std::ptr::null_mut()),
                -1
            );
        }
    }
}

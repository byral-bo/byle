#![deny(clippy::not_unsafe_ptr_arg_deref)]

use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;

/// Type alias for the internal dict representation.
pub type KlDict = HashMap<String, i64>;

#[unsafe(no_mangle)]
pub extern "C" fn by_dict_new() -> *mut std::ffi::c_void {
    let map = Box::new(HashMap::<String, i64>::new());
    Box::into_raw(map) as *mut std::ffi::c_void
}

#[unsafe(no_mangle)]
/// # Safety
/// `dict` must be null or a live dictionary handle, exclusively accessed for
/// mutation. A non-null `key` must point to a readable NUL-terminated string.
pub unsafe extern "C" fn by_dict_set(dict: *mut std::ffi::c_void, key: *const c_char, val: i64) {
    if dict.is_null() || key.is_null() {
        return;
    }
    let map = unsafe { &mut *(dict as *mut HashMap<String, i64>) };
    let key_str = unsafe { CStr::from_ptr(key) }
        .to_str()
        .unwrap_or("")
        .to_string();
    map.insert(key_str, val);
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `dict` must be a live dictionary handle not mutated concurrently;
/// a non-null `key` must point to a readable NUL-terminated string.
pub unsafe extern "C" fn by_dict_get(dict: *mut std::ffi::c_void, key: *const c_char) -> i64 {
    if dict.is_null() || key.is_null() {
        return 0;
    }
    let map = unsafe { &*(dict as *const HashMap<String, i64>) };
    let key_str = unsafe { CStr::from_ptr(key) }.to_str().unwrap_or("");
    map.get(key_str).copied().unwrap_or(0)
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `dict` must be a live dictionary handle not mutated concurrently.
pub unsafe extern "C" fn by_dict_len(dict: *mut std::ffi::c_void) -> i64 {
    if dict.is_null() {
        return 0;
    }
    let map = unsafe { &*(dict as *const HashMap<String, i64>) };
    map.len() as i64
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `dict` must be a live dictionary handle not mutated concurrently;
/// a non-null `key` must point to a readable NUL-terminated string.
pub unsafe extern "C" fn by_dict_contains(dict: *mut std::ffi::c_void, key: *const c_char) -> i32 {
    if dict.is_null() || key.is_null() {
        return 0;
    }
    let map = unsafe { &*(dict as *const HashMap<String, i64>) };
    let key_str = unsafe { CStr::from_ptr(key) }.to_str().unwrap_or("");
    if map.contains_key(key_str) { 1 } else { 0 }
}

#[unsafe(no_mangle)]
/// # Safety
/// `dict` must be null or a live dictionary handle, exclusively accessed for
/// mutation. A non-null `key` must point to a readable NUL-terminated string.
pub unsafe extern "C" fn by_dict_remove(dict: *mut std::ffi::c_void, key: *const c_char) -> i64 {
    if dict.is_null() || key.is_null() {
        return -1;
    }
    let map = unsafe { &mut *(dict as *mut HashMap<String, i64>) };
    let key_str = unsafe { CStr::from_ptr(key) }
        .to_str()
        .unwrap_or("")
        .to_string();
    if map.remove(&key_str).is_some() {
        0
    } else {
        -1
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `dict` must be null or a live handle returned by this module that has not
/// already been freed.
pub unsafe extern "C" fn by_dict_free(dict: *mut std::ffi::c_void) {
    if dict.is_null() {
        return;
    }
    unsafe {
        drop(Box::from_raw(dict as *mut HashMap<String, i64>));
    }
}

/// Create a dict and immediately populate it from a JSON string.
/// Returns a pointer to the dict, or null on parse error.
///
/// # Safety
/// A non-null `json` must point to a readable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_value_parse(json: *const u8) -> *mut std::ffi::c_void {
    if json.is_null() {
        return std::ptr::null_mut();
    }
    let raw = unsafe { CStr::from_ptr(json as *const c_char) };
    let Ok(s) = raw.to_str() else {
        return std::ptr::null_mut();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(s) else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(value)) as *mut std::ffi::c_void
}

/// Release a JSON value handle returned by `by_json_value_parse`,
/// `by_json_value_get`, or `by_json_value_at`.
///
/// # Safety
/// `value` must be null or a live JSON value handle returned by this module
/// that has not already been freed. JSON handles are distinct from dictionary
/// handles and must not be passed to `by_dict_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_value_free(value: *mut std::ffi::c_void) {
    if !value.is_null() {
        // SAFETY: guaranteed by this function's caller contract.
        unsafe { drop(Box::from_raw(value as *mut serde_json::Value)) };
    }
}

/// Return the kind of a JSON value: 0 null, 1 bool, 2 signed integer,
/// 3 unsigned integer, 4 floating-point number, 5 string, 6 array, 7 object.
/// Returns -1 for a null handle.
///
/// # Safety
/// `value` must be null or a live JSON handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_value_kind(value: *const std::ffi::c_void) -> i32 {
    if value.is_null() {
        return -1;
    }
    let value = unsafe { &*(value as *const serde_json::Value) };
    match value {
        serde_json::Value::Null => 0,
        serde_json::Value::Bool(_) => 1,
        serde_json::Value::Number(number) if number.is_i64() => 2,
        serde_json::Value::Number(number) if number.is_u64() => 3,
        serde_json::Value::Number(_) => 4,
        serde_json::Value::String(_) => 5,
        serde_json::Value::Array(_) => 6,
        serde_json::Value::Object(_) => 7,
    }
}

/// Return the number of object members or array elements, or -1 for other
/// values and null handles.
///
/// # Safety
/// `value` must be null or a live JSON handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_value_len(value: *const std::ffi::c_void) -> i64 {
    if value.is_null() {
        return -1;
    }
    let value = unsafe { &*(value as *const serde_json::Value) };
    match value {
        serde_json::Value::Array(items) => i64::try_from(items.len()).unwrap_or(i64::MAX),
        serde_json::Value::Object(members) => i64::try_from(members.len()).unwrap_or(i64::MAX),
        _ => -1,
    }
}

/// Return an independently owned clone of an object's member, or null when
/// the handle is not an object or the key is absent.
///
/// # Safety
/// `value` must be null or a live JSON handle. A non-null `key` must point to
/// a readable NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_value_get(
    value: *const std::ffi::c_void,
    key: *const c_char,
) -> *mut std::ffi::c_void {
    if value.is_null() || key.is_null() {
        return std::ptr::null_mut();
    }
    let Ok(key) = unsafe { CStr::from_ptr(key) }.to_str() else {
        return std::ptr::null_mut();
    };
    let value = unsafe { &*(value as *const serde_json::Value) };
    value
        .get(key)
        .cloned()
        .map(|member| Box::into_raw(Box::new(member)) as *mut std::ffi::c_void)
        .unwrap_or(std::ptr::null_mut())
}

/// Return an independently owned clone of an array element, or null when the
/// handle is not an array or the index is negative/out of range.
///
/// # Safety
/// `value` must be null or a live JSON handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_value_at(
    value: *const std::ffi::c_void,
    index: i64,
) -> *mut std::ffi::c_void {
    if value.is_null() {
        return std::ptr::null_mut();
    }
    let Ok(index) = usize::try_from(index) else {
        return std::ptr::null_mut();
    };
    let value = unsafe { &*(value as *const serde_json::Value) };
    value
        .get(index)
        .cloned()
        .map(|element| Box::into_raw(Box::new(element)) as *mut std::ffi::c_void)
        .unwrap_or(std::ptr::null_mut())
}

/// Return a signed integer, or zero when the value is not representable as i64.
/// Check `by_json_value_kind` first to distinguish a valid JSON zero from a type or
/// range mismatch.
///
/// # Safety
/// `value` must be null or a live JSON handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_value_as_i64(value: *const std::ffi::c_void) -> i64 {
    if value.is_null() {
        return 0;
    }
    unsafe { &*(value as *const serde_json::Value) }
        .as_i64()
        .unwrap_or(0)
}

/// Return an unsigned integer, or zero when the value is not representable as
/// u64. Check `by_json_value_kind` first when zero must be distinguished from a
/// mismatch.
///
/// # Safety
/// `value` must be null or a live JSON handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_value_as_u64(value: *const std::ffi::c_void) -> u64 {
    if value.is_null() {
        return 0;
    }
    unsafe { &*(value as *const serde_json::Value) }
        .as_u64()
        .unwrap_or(0)
}

/// Return a JSON number as f64, or zero for non-numbers. Check `by_json_value_kind`
/// first when zero must be distinguished from a type mismatch.
///
/// # Safety
/// `value` must be null or a live JSON handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_value_as_f64(value: *const std::ffi::c_void) -> f64 {
    if value.is_null() {
        return 0.0;
    }
    unsafe { &*(value as *const serde_json::Value) }
        .as_f64()
        .unwrap_or(0.0)
}

/// Return 1 or 0 for a JSON boolean, and -1 for other values/null handles.
///
/// # Safety
/// `value` must be null or a live JSON handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_value_as_bool(value: *const std::ffi::c_void) -> i32 {
    if value.is_null() {
        return -1;
    }
    unsafe { &*(value as *const serde_json::Value) }
        .as_bool()
        .map(i32::from)
        .unwrap_or(-1)
}

/// Return an allocated copy of a JSON string, or null for other value kinds.
/// Release the returned buffer with `by_free`.
///
/// # Safety
/// `value` must be null or a live JSON handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_value_as_string(value: *const std::ffi::c_void) -> *mut u8 {
    if value.is_null() {
        return std::ptr::null_mut();
    }
    let Some(string) = unsafe { &*(value as *const serde_json::Value) }.as_str() else {
        return std::ptr::null_mut();
    };
    json_to_c_string(string.to_owned())
}

fn json_to_c_string(json: String) -> *mut u8 {
    let Ok(c_string) = CString::new(json) else {
        return std::ptr::null_mut();
    };
    let bytes = c_string.into_bytes_with_nul();
    let Ok(size) = i64::try_from(bytes.len()) else {
        return std::ptr::null_mut();
    };
    let result = crate::by_alloc(size);
    if result.is_null() {
        return result;
    }
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), result, bytes.len()) };
    result
}

/// Legacy compiler builtin: parse a flat JSON object into a `str -> i64` dict.
/// Kept separate from the opaque JSON value API for ABI compatibility.
///
/// # Safety
/// `json` must be null or point to a readable NUL-terminated UTF-8 string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_parse(json: *const u8) -> *mut std::ffi::c_void {
    if json.is_null() {
        return std::ptr::null_mut();
    }
    let Ok(text) = unsafe { CStr::from_ptr(json.cast()) }.to_str() else {
        return std::ptr::null_mut();
    };
    let Ok(map) = serde_json::from_str::<HashMap<String, i64>>(text) else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(map)) as *mut std::ffi::c_void
}

/// Legacy compiler builtin: serialize a `str -> i64` dict as JSON.
///
/// # Safety
/// `dict` must be null or a live dictionary handle not mutated concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_stringify(dict: *mut std::ffi::c_void) -> *mut u8 {
    if dict.is_null() {
        return std::ptr::null_mut();
    }
    let map = unsafe { &*(dict as *const HashMap<String, i64>) };
    serde_json::to_string(map)
        .map(json_to_c_string)
        .unwrap_or(std::ptr::null_mut())
}

/// Legacy compiler builtin: pretty-serialize a `str -> i64` dict.
///
/// # Safety
/// `dict` must be null or a live dictionary handle not mutated concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_pretty(dict: *mut std::ffi::c_void) -> *mut u8 {
    if dict.is_null() {
        return std::ptr::null_mut();
    }
    let map = unsafe { &*(dict as *const HashMap<String, i64>) };
    serde_json::to_string_pretty(map)
        .map(json_to_c_string)
        .unwrap_or(std::ptr::null_mut())
}

/// Serialize a parsed JSON value to a JSON string.
/// Returns a heap-allocated C string (must be freed by caller with by_free).
///
/// # Safety
/// `dict` must be null or a live JSON value handle not mutated concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_value_stringify(dict: *mut std::ffi::c_void) -> *mut u8 {
    if dict.is_null() {
        return std::ptr::null_mut();
    }
    let value = unsafe { &*(dict as *const serde_json::Value) };
    serde_json::to_string(value)
        .map(json_to_c_string)
        .unwrap_or(std::ptr::null_mut())
}

/// Pretty-serialize a parsed JSON value.
///
/// # Safety
/// `dict` must be null or a live JSON value handle not mutated concurrently.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_value_pretty(dict: *mut std::ffi::c_void) -> *mut u8 {
    if dict.is_null() {
        return std::ptr::null_mut();
    }
    let value = unsafe { &*(dict as *const serde_json::Value) };
    serde_json::to_string_pretty(value)
        .map(json_to_c_string)
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
/// # Safety
/// `dict` must be null or a live dictionary handle not mutated concurrently.
pub unsafe extern "C" fn by_clone_dict(dict: *mut std::ffi::c_void) -> *mut std::ffi::c_void {
    if dict.is_null() {
        return std::ptr::null_mut();
    }
    let map = unsafe { &*(dict as *const HashMap<String, i64>) };
    let cloned = Box::new(map.clone());
    Box::into_raw(cloned) as *mut std::ffi::c_void
}

/// Serialize a dict to JSON treating all values as string pointers.
/// Each value is a pointer to a null-terminated string that gets dereferenced.
///
/// # Safety
/// `dict` must be null or a live dictionary handle not mutated concurrently;
/// each nonzero value must be a valid pointer to a readable NUL-terminated
/// string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_stringify_str(dict: *mut std::ffi::c_void) -> *mut u8 {
    if dict.is_null() {
        return std::ptr::null_mut();
    }
    let map = unsafe { &*(dict as *const HashMap<String, i64>) };
    let mut string_values = std::collections::BTreeMap::new();
    for (key, val) in map {
        // val is a pointer to a null-terminated string
        let v = *val;
        let s = if v != 0 {
            unsafe { CStr::from_ptr(v as *const c_char) }
                .to_str()
                .unwrap_or("")
        } else {
            ""
        };
        string_values.insert(key.clone(), s.to_string());
    }
    serde_json::to_string(&string_values)
        .map(json_to_c_string)
        .unwrap_or(std::ptr::null_mut())
}

/// Serialize a `final class` struct to JSON.
/// `ptr` points to the struct in memory.
/// `descriptor` is a null-terminated C string like "name:str,age:i32,active:bool"
/// Returns heap-allocated JSON string. Caller must by_free.
///
/// # Safety
/// `ptr` must address readable, contiguous field storage matching the
/// descriptor's packed field order (the descriptor format does not describe
/// C padding). A `str` field must contain null or a readable NUL-terminated
/// pointer. `descriptor` must be a readable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_struct_to_json(ptr: *const u8, descriptor: *const u8) -> *mut u8 {
    if ptr.is_null() || descriptor.is_null() {
        return std::ptr::null_mut();
    }
    let desc = unsafe { std::ffi::CStr::from_ptr(descriptor.cast()) };
    let desc_str = desc.to_str().unwrap_or("");
    if desc_str.is_empty() {
        return std::ptr::null_mut();
    }

    // Parse descriptor: "field1:type1,field2:type2,..."
    let mut result = String::from('{');
    let mut first = true;
    let mut offset: usize = 0;

    for field in desc_str.split(',') {
        let field = field.trim();
        if field.is_empty() {
            continue;
        }
        if let Some(col_pos) = field.find(':') {
            let name = field[..col_pos].trim();
            let ftype = field[col_pos + 1..].trim();

            if !first {
                result.push(',');
            }
            first = false;

            // Escape field name
            result.push_str(&serde_json::to_string(name).unwrap_or_default());
            result.push(':');

            match ftype {
                "str" => {
                    // Read string pointer (8 bytes at offset)
                    unsafe {
                        let str_ptr = std::ptr::read_unaligned(ptr.add(offset).cast::<*const u8>());
                        if str_ptr.is_null() {
                            result.push_str("null");
                        } else {
                            let c_str = std::ffi::CStr::from_ptr(str_ptr.cast());
                            let s = c_str.to_str().unwrap_or("");
                            result.push_str(&serde_json::to_string(s).unwrap_or_default());
                        }
                    }
                    offset += 8;
                }
                "bool" => {
                    unsafe {
                        let val = *ptr.add(offset);
                        result.push_str(if val != 0 { "true" } else { "false" });
                    }
                    offset += 1;
                }
                "i32" => {
                    unsafe {
                        let val = std::ptr::read_unaligned(ptr.add(offset).cast::<i32>());
                        result.push_str(&val.to_string());
                    }
                    offset += 4;
                }
                "i64" => {
                    unsafe {
                        let val = std::ptr::read_unaligned(ptr.add(offset).cast::<i64>());
                        result.push_str(&val.to_string());
                    }
                    offset += 8;
                }
                "f64" => {
                    unsafe {
                        let val = std::ptr::read_unaligned(ptr.add(offset).cast::<f64>());
                        result.push_str(&val.to_string());
                    }
                    offset += 8;
                }
                _ => {
                    // Unknown type — skip (assume 8 bytes)
                    offset += 8;
                }
            }
        }
    }

    result.push('}');

    // Return heap-allocated C string
    let c_str = std::ffi::CString::new(result).unwrap_or_default();
    let bytes = c_str.into_bytes_with_nul();
    let len = bytes.len();
    let buf = crate::by_alloc(len as i64);
    if buf.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf, len);
    }
    buf
}

/// Deserialize JSON to a struct buffer.
/// Writes field values directly into the struct memory.
/// Returns 0 on success, -1 on error.
///
/// # Safety
/// `json` and `descriptor` must point to readable NUL-terminated strings.
/// `out` must point to writable storage large enough for the descriptor's
/// complete field layout.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_json_to_struct(
    json: *const u8,
    descriptor: *const u8,
    out: *mut u8,
) -> i32 {
    if json.is_null() || descriptor.is_null() || out.is_null() {
        return -1;
    }
    let json_cstr = unsafe { std::ffi::CStr::from_ptr(json.cast()) };
    let json_str = match json_cstr.to_str() {
        Ok(s) => {
            // Debug: print first 50 chars
            let _preview: String = s.chars().take(50).collect();
            // Actually, for stdout debugging use eprintln
            s.trim().to_string()
        }
        Err(_) => return -1,
    };
    let desc_cstr = unsafe { std::ffi::CStr::from_ptr(descriptor.cast()) };
    let desc = match desc_cstr.to_str() {
        Ok(s) => s.to_string(),
        Err(_) => return -1,
    };

    // Simple JSON object parser
    if !json_str.starts_with('{') || !json_str.ends_with('}') {
        return -1;
    }
    let inner = json_str[1..json_str.len() - 1].trim().to_string();
    if inner.is_empty() {
        return 0;
    }

    // Parse JSON key:value pairs
    let mut json_pairs: Vec<(String, String)> = Vec::new();
    let mut pos: usize = 0;
    let chars: Vec<char> = inner.chars().collect();
    while pos < chars.len() {
        // Skip whitespace
        while pos < chars.len() && chars[pos].is_whitespace() {
            pos += 1;
        }
        if pos >= chars.len() {
            break;
        }

        // Find key (quoted)
        if chars[pos] != '"' {
            break;
        }
        pos += 1;
        let mut key = String::new();
        while pos < chars.len() && chars[pos] != '"' {
            key.push(chars[pos]);
            pos += 1;
        }
        if pos >= chars.len() {
            break;
        }
        pos += 1; // skip closing quote

        // Expect ':'
        while pos < chars.len() && chars[pos].is_whitespace() {
            pos += 1;
        }
        if pos >= chars.len() || chars[pos] != ':' {
            break;
        }
        pos += 1;
        while pos < chars.len() && chars[pos].is_whitespace() {
            pos += 1;
        }

        // Parse value
        if pos >= chars.len() {
            break;
        }
        let (val, new_pos) = if chars[pos] == '"' {
            pos += 1;
            let mut s = String::new();
            while pos < chars.len() && chars[pos] != '"' {
                s.push(chars[pos]);
                pos += 1;
            }
            pos += 1; // closing quote
            (s, pos)
        } else if pos + 4 <= chars.len() && &inner[pos..pos + 4] == "true" {
            ("true".to_string(), pos + 4)
        } else if pos + 5 <= chars.len() && &inner[pos..pos + 5] == "false" {
            ("false".to_string(), pos + 5)
        } else if pos + 4 <= chars.len() && &inner[pos..pos + 4] == "null" {
            ("null".to_string(), pos + 4)
        } else {
            // Number
            let start = pos;
            while pos < chars.len()
                && (chars[pos].is_ascii_digit() || chars[pos] == '.' || chars[pos] == '-')
            {
                pos += 1;
            }
            (inner[start..pos].to_string(), pos)
        };
        json_pairs.push((key, val));
        pos = new_pos;

        // Skip comma
        while pos < chars.len() && chars[pos].is_whitespace() {
            pos += 1;
        }
        if pos < chars.len() && chars[pos] == ',' {
            pos += 1;
        }
    }

    // Write fields to struct
    let mut offset: usize = 0;
    for field in desc.split(',') {
        let field = field.trim();
        if field.is_empty() {
            continue;
        }
        if let Some(col_pos) = field.find(':') {
            let name = field[..col_pos].trim();
            let ftype = field[col_pos + 1..].trim();

            // Find matching JSON key
            let json_val = json_pairs
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str());

            match ftype {
                "str" => {
                    if let Some(val) = json_val {
                        // Remove quotes if present
                        let clean = val.trim_matches('"');
                        // Allocate string via by_alloc
                        let bytes = clean.as_bytes();
                        let len = bytes.len();
                        let str_ptr = crate::by_alloc((len + 1) as i64);
                        if !str_ptr.is_null() {
                            unsafe {
                                std::ptr::copy_nonoverlapping(bytes.as_ptr(), str_ptr, len);
                                *str_ptr.add(len) = 0;
                                std::ptr::write_unaligned(
                                    out.add(offset).cast::<*mut u8>(),
                                    str_ptr,
                                );
                            }
                        }
                    }
                    offset += 8;
                }
                "bool" => {
                    if let Some(val) = json_val {
                        unsafe {
                            let b = *val.as_bytes().first().unwrap_or(&0) == b't';
                            *out.add(offset) = if b { 1 } else { 0 };
                        }
                    }
                    offset += 1;
                }
                "i32" => {
                    if let Some(val) = json_val
                        && let Ok(n) = val.parse::<i32>()
                    {
                        unsafe {
                            std::ptr::write_unaligned(out.add(offset).cast::<i32>(), n);
                        }
                    }
                    offset += 4;
                }
                "i64" => {
                    if let Some(val) = json_val
                        && let Ok(n) = val.parse::<i64>()
                    {
                        unsafe {
                            std::ptr::write_unaligned(out.add(offset).cast::<i64>(), n);
                        }
                    }
                    offset += 8;
                }
                "f64" => {
                    if let Some(val) = json_val
                        && let Ok(n) = val.parse::<f64>()
                    {
                        unsafe {
                            std::ptr::write_unaligned(out.add(offset).cast::<f64>(), n);
                        }
                    }
                    offset += 8;
                }
                _ => {
                    offset += 8;
                }
            }
        }
    }

    0
}

/// Returns a list of string keys from a dict.
/// Each key is a heap-allocated string (caller must free via by_free).
/// Returns pointer to KlList, or null if dict is null.
#[unsafe(no_mangle)]
/// # Safety
/// `dict` must be null or a live dictionary handle not mutated concurrently.
pub unsafe extern "C" fn by_dict_keys(dict: *mut std::ffi::c_void) -> *mut crate::list::KlList {
    if dict.is_null() {
        return std::ptr::null_mut();
    }
    let map = unsafe { &*(dict as *const HashMap<String, i64>) };
    let list = crate::list::by_list_new();
    if list.is_null() {
        return list;
    }
    for key in map.keys() {
        let bytes = key.as_bytes();
        let len = bytes.len();
        let buf = crate::memory::by_alloc((len + 1) as i64);
        if !buf.is_null() {
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf, len);
                *buf.add(len) = 0;
            }
            let ptr_val = buf as i64;
            // SAFETY: `list` was allocated above and is exclusively owned here.
            unsafe { crate::list::by_list_push(list, ptr_val) };
        }
    }
    list
}

/// Return a list of all values in the dict.
#[unsafe(no_mangle)]
/// # Safety
/// `dict` must be null or a live dictionary handle not mutated concurrently.
pub unsafe extern "C" fn by_dict_values(dict: *const std::ffi::c_void) -> *mut crate::list::KlList {
    if dict.is_null() {
        return crate::list::by_list_new();
    }
    let map = unsafe { &*(dict as *const KlDict) };
    let result = crate::list::by_list_new();
    for v in map.values() {
        // SAFETY: `result` was allocated above and is exclusively owned here.
        unsafe { crate::list::by_list_push(result, *v) };
    }
    result
}

/// Return a list of all key-value pairs (tuples) in the dict.
/// Each element is a pointer to a {key: i64, val: i64} struct.
#[unsafe(no_mangle)]
/// # Safety
/// `dict` must be null or a live dictionary handle not mutated concurrently.
pub unsafe extern "C" fn by_dict_items(dict: *const std::ffi::c_void) -> *mut crate::list::KlList {
    if dict.is_null() {
        return crate::list::by_list_new();
    }
    let map = unsafe { &*(dict as *const KlDict) };
    let result = crate::list::by_list_new();
    for (k, v) in map.iter() {
        let pair = crate::memory::by_alloc(16) as *mut i64;
        unsafe {
            *pair = k.as_ptr() as i64;
            *pair.add(1) = *v;
        }
        // SAFETY: `result` was allocated above and is exclusively owned here.
        unsafe { crate::list::by_list_push(result, pair as i64) };
    }
    result
}

#[cfg(test)]
mod json_tests {
    use super::{
        by_dict_free, by_dict_get, by_json_parse, by_json_pretty, by_json_stringify,
        by_json_to_struct, by_json_value_as_bool, by_json_value_as_f64, by_json_value_as_i64,
        by_json_value_as_string, by_json_value_as_u64, by_json_value_at, by_json_value_free,
        by_json_value_get, by_json_value_kind, by_json_value_len, by_json_value_parse,
        by_json_value_pretty, by_json_value_stringify, by_struct_to_json,
    };
    use std::ffi::{CStr, CString};

    unsafe fn c_string(ptr: *const u8) -> String {
        assert!(!ptr.is_null());
        let value = unsafe { CStr::from_ptr(ptr.cast()) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: `ptr` comes from the runtime-owned JSON serializer result;
        // this helper consumes exactly that returned reference.
        unsafe { crate::by_release(ptr.cast_mut()) };
        value
    }

    #[test]
    fn json_parse_and_serialize_nested_values() {
        // SAFETY: CString inputs, returned live JSON handles and
        // runtime-owned output buffers satisfy each called function's contract.
        unsafe {
            let json = CString::new(
                r#"{"count":7,"negative":-2,"ratio":1.5,"enabled":true,"name":"Byle","items":[null,{"n":3}]}"#,
            )
            .unwrap();
            let value = by_json_value_parse(json.as_ptr().cast());
            assert!(!value.is_null());

            let compact = c_string(by_json_value_stringify(value));
            let parsed: serde_json::Value = serde_json::from_str(&compact).unwrap();
            assert_eq!(parsed["count"], 7);
            assert_eq!(parsed["negative"], -2);
            assert_eq!(parsed["ratio"], 1.5);
            assert_eq!(parsed["enabled"], true);
            assert_eq!(parsed["name"], "Byle");
            assert_eq!(parsed["items"][0], serde_json::Value::Null);
            assert_eq!(parsed["items"][1]["n"], 3);

            let pretty = c_string(by_json_value_pretty(value));
            assert!(pretty.contains('\n'));
            let parsed_pretty: serde_json::Value = serde_json::from_str(&pretty).unwrap();
            assert_eq!(parsed_pretty, parsed);
            by_json_value_free(value);
        }
    }

    #[test]
    fn json_parser_rejects_invalid_json() {
        // SAFETY: each non-null input is a live NUL-terminated CString; null is
        // explicitly rejected before dereferencing.
        unsafe {
            for input in ["", "{broken}", "[1,", "undefined"] {
                let input = CString::new(input).unwrap();
                assert!(by_json_value_parse(input.as_ptr().cast()).is_null());
            }
            assert!(by_json_value_parse(std::ptr::null()).is_null());
        }
    }

    #[test]
    fn json_parser_accepts_any_root_and_number_boundaries() {
        // SAFETY: all inputs are live CStrings and each returned JSON handle
        // handle is released exactly once.
        unsafe {
            for input in [
                "{}",
                "[]",
                "null",
                "true",
                "\"text\"",
                r#"{"min":-9223372036854775808,"max":9223372036854775807,"unsigned":9223372036854775808}"#,
            ] {
                let input = CString::new(input).unwrap();
                let value = by_json_value_parse(input.as_ptr().cast());
                assert!(!value.is_null());
                let serialized = c_string(by_json_value_stringify(value));
                let original: serde_json::Value = serde_json::from_slice(input.as_bytes()).unwrap();
                let roundtrip: serde_json::Value = serde_json::from_str(&serialized).unwrap();
                assert_eq!(roundtrip, original);
                by_json_value_free(value);
            }
        }
    }

    #[test]
    fn json_value_accessors_return_independent_handles_and_typed_values() {
        // SAFETY: all input strings are live NUL-terminated CStrings. Every
        // returned JSON handle and string buffer is released exactly once.
        unsafe {
            let input = CString::new(
                r#"{"signed":-42,"unsigned":18446744073709551615,"float":2.5,"flag":true,"text":"byle","items":[null,9]}"#,
            )
            .unwrap();
            let root = by_json_value_parse(input.as_ptr().cast());
            assert!(!root.is_null());
            assert_eq!(by_json_value_kind(root), 7);
            assert_eq!(by_json_value_len(root), 6);

            let signed_key = CString::new("signed").unwrap();
            let signed = by_json_value_get(root, signed_key.as_ptr());
            assert!(!signed.is_null());
            assert_eq!(by_json_value_kind(signed), 2);
            assert_eq!(by_json_value_as_i64(signed), -42);

            let unsigned_key = CString::new("unsigned").unwrap();
            let unsigned = by_json_value_get(root, unsigned_key.as_ptr());
            assert_eq!(by_json_value_kind(unsigned), 3);
            assert_eq!(by_json_value_as_u64(unsigned), u64::MAX);

            let float_key = CString::new("float").unwrap();
            let float = by_json_value_get(root, float_key.as_ptr());
            assert_eq!(by_json_value_kind(float), 4);
            assert_eq!(by_json_value_as_f64(float), 2.5);

            let flag_key = CString::new("flag").unwrap();
            let flag = by_json_value_get(root, flag_key.as_ptr());
            assert_eq!(by_json_value_kind(flag), 1);
            assert_eq!(by_json_value_as_bool(flag), 1);

            let text_key = CString::new("text").unwrap();
            let text = by_json_value_get(root, text_key.as_ptr());
            let items_key = CString::new("items").unwrap();
            let items = by_json_value_get(root, items_key.as_ptr());
            assert!(by_json_value_get(root, CString::new("missing").unwrap().as_ptr()).is_null());
            let null_item = by_json_value_at(items, 0);
            let number_item = by_json_value_at(items, 1);
            assert!(by_json_value_at(items, -1).is_null());
            assert!(by_json_value_at(items, 2).is_null());

            // Derived handles are independent clones and remain usable after
            // releasing their source object.
            by_json_value_free(root);
            assert_eq!(by_json_value_kind(signed), 2);
            assert_eq!(by_json_value_as_i64(signed), -42);
            assert_eq!(by_json_value_kind(unsigned), 3);
            assert_eq!(by_json_value_as_u64(unsigned), u64::MAX);
            assert_eq!(by_json_value_kind(float), 4);
            assert_eq!(by_json_value_as_f64(float), 2.5);
            assert_eq!(by_json_value_kind(flag), 1);
            assert_eq!(by_json_value_as_bool(flag), 1);
            assert_eq!(by_json_value_kind(text), 5);
            assert_eq!(c_string(by_json_value_as_string(text)), "byle");
            assert_eq!(by_json_value_kind(items), 6);
            assert_eq!(by_json_value_len(items), 2);
            assert_eq!(by_json_value_kind(null_item), 0);
            assert_eq!(by_json_value_as_i64(number_item), 9);
            assert_eq!(by_json_value_kind(std::ptr::null()), -1);
            assert_eq!(by_json_value_len(std::ptr::null()), -1);
            assert_eq!(by_json_value_as_bool(signed), -1);

            for handle in [
                signed,
                unsigned,
                float,
                flag,
                text,
                null_item,
                number_item,
                items,
            ] {
                by_json_value_free(handle);
            }
        }
    }

    #[test]
    fn json_serializer_escapes_object_keys() {
        // SAFETY: CString input and returned handles/buffers are valid and
        // consumed exactly once.
        unsafe {
            let input = CString::new(r#"{"quoted\"key":5}"#).unwrap();
            let value = by_json_value_parse(input.as_ptr().cast());
            assert!(!value.is_null());
            let serialized = c_string(by_json_value_stringify(value));
            let parsed: serde_json::Value = serde_json::from_str(&serialized).unwrap();
            assert_eq!(parsed["quoted\"key"], 5);
            by_json_value_free(value);
        }
    }

    #[test]
    fn legacy_json_builtin_keeps_dictionary_handle_abi() {
        // SAFETY: inputs are NUL-terminated and the legacy parser returns a
        // dictionary handle, which is read and freed through dictionary APIs.
        unsafe {
            let input = CString::new(r#"{"legacy":9}"#).unwrap();
            let key = CString::new("legacy").unwrap();
            let dict = by_json_parse(input.as_ptr().cast());
            assert!(!dict.is_null());
            assert_eq!(by_dict_get(dict, key.as_ptr()), 9);
            let compact = c_string(by_json_stringify(dict));
            assert_eq!(compact, r#"{"legacy":9}"#);
            let pretty = c_string(by_json_pretty(dict));
            assert!(pretty.contains('\n'));
            by_dict_free(dict);
        }
    }

    #[test]
    fn struct_json_conversion_supports_unaligned_fields_and_escapes_strings() {
        let json = CString::new(r#"{"flag":true,"number":305419896}"#).unwrap();
        let descriptor = CString::new("flag:bool,number:i32").unwrap();
        let mut storage = [0_u8; 16];
        // SAFETY: descriptor describes five packed bytes; the one-byte offset
        // intentionally makes the i32 field unaligned but in-bounds.
        unsafe {
            let output = storage.as_mut_ptr().add(1);
            assert_eq!(
                by_json_to_struct(json.as_ptr().cast(), descriptor.as_ptr().cast(), output),
                0
            );
            assert_eq!(*output, 1);
            assert_eq!(
                std::ptr::read_unaligned(output.add(1).cast::<i32>()),
                305419896
            );

            let serialized = by_struct_to_json(output, descriptor.as_ptr().cast());
            let serialized = c_string(serialized);
            let parsed: serde_json::Value = serde_json::from_str(&serialized).unwrap();
            assert_eq!(parsed["flag"], true);
            assert_eq!(parsed["number"], 305419896);

            let label = CString::new("a\"b").unwrap();
            std::ptr::write_unaligned(output.cast::<*mut u8>(), label.as_ptr() as *mut u8);
            let string_descriptor = CString::new("label:str").unwrap();
            let serialized = by_struct_to_json(output, string_descriptor.as_ptr().cast());
            let serialized = c_string(serialized);
            let parsed: serde_json::Value = serde_json::from_str(&serialized).unwrap();
            assert_eq!(parsed["label"], "a\"b");
        }
    }
}

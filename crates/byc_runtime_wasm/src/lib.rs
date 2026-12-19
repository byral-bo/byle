#![no_std]

extern crate alloc;
#[cfg(test)]
extern crate std;
#[cfg(test)]
std::thread_local! {
    static DEALLOCATION_COUNT: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}
use alloc::alloc::{Layout, alloc, dealloc};
#[cfg(not(test))]
use core::panic::PanicInfo;
use core::ptr;

#[cfg(target_pointer_width = "32")]
type WasmAddress = u32;
#[cfg(target_pointer_width = "64")]
type WasmAddress = usize;

#[cfg(target_pointer_width = "32")]
fn address_to_usize(address: WasmAddress) -> usize {
    address as usize
}

#[cfg(target_pointer_width = "64")]
fn address_to_usize(address: WasmAddress) -> usize {
    address
}

fn address_to_ptr<T>(address: WasmAddress) -> *mut T {
    address_to_usize(address) as *mut T
}

#[panic_handler]
#[cfg(not(test))]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[cold]
fn assertion_failed(message: &str) -> ! {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = message;
        core::arch::wasm32::unreachable()
    }
    #[cfg(not(target_arch = "wasm32"))]
    panic!("{message}");
}

/// Assert a Byle condition, trapping the WebAssembly instance on failure.
#[unsafe(no_mangle)]
pub extern "C" fn by_assert(condition: i32) {
    if condition == 0 {
        assertion_failed("Byle assertion failed");
    }
}

/// Assert equality of two widened scalar values.
#[unsafe(no_mangle)]
pub extern "C" fn by_assert_eq(left: i64, right: i64) {
    if left != right {
        assertion_failed("Byle equality assertion failed");
    }
}

/// Assert inequality of two widened scalar values.
#[unsafe(no_mangle)]
pub extern "C" fn by_assert_ne(left: i64, right: i64) {
    if left == right {
        assertion_failed("Byle inequality assertion failed");
    }
}

#[global_allocator]
static ALLOCATOR: dlmalloc::GlobalDlmalloc = dlmalloc::GlobalDlmalloc;

const ALLOC_HEADER: usize = 16;

fn allocate_payload(size: usize) -> *mut u8 {
    let Some(total) = size.checked_add(ALLOC_HEADER) else {
        return core::ptr::null_mut();
    };
    let Ok(layout) = Layout::from_size_align(total, 16) else {
        return core::ptr::null_mut();
    };
    let base = unsafe { alloc(layout) };
    if base.is_null() {
        return base;
    }
    unsafe {
        (base as *mut usize).write(size);
        (base.add(core::mem::size_of::<usize>()) as *mut usize).write(16);
        base.add(ALLOC_HEADER)
    }
}

unsafe fn free_payload(payload: *mut u8) -> bool {
    if payload.is_null() {
        return false;
    }
    let base = unsafe { payload.sub(ALLOC_HEADER) };
    let size = unsafe { (base as *const usize).read() };
    let align = unsafe { (base.add(core::mem::size_of::<usize>()) as *const usize).read() };
    let Some(total) = size.checked_add(ALLOC_HEADER) else {
        return false;
    };
    if let Ok(layout) = Layout::from_size_align(total, align) {
        unsafe { dealloc(base, layout) };
        true
    } else {
        false
    }
}

/// Allocate memory (replacement for by_alloc)
#[unsafe(no_mangle)]
pub extern "C" fn by_alloc(size: i64) -> WasmAddress {
    if size <= 0 {
        return 0;
    }
    let Ok(size) = usize::try_from(size) else {
        return 0;
    };
    allocate_payload(size) as WasmAddress
}

/// Free memory (replacement for by_free)
///
/// # Safety
/// `ptr` must be null or a live pointer returned by this runtime's allocation
/// functions and not previously freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_free(ptr: WasmAddress) -> i32 {
    if ptr == 0 {
        return 0;
    }
    if unsafe { free_payload(address_to_ptr(ptr)) } {
        #[cfg(test)]
        DEALLOCATION_COUNT.with(|count| count.set(count.get() + 1));
        0
    } else {
        -1
    }
}

/// Read an i32 value from a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to four readable bytes in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_i32(ptr: WasmAddress) -> i32 {
    if ptr == 0 {
        return 0;
    }
    unsafe { address_to_ptr::<i32>(ptr).read_unaligned() }
}

/// Read an i8 value from a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to one readable byte in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_i8(ptr: WasmAddress) -> i8 {
    if ptr == 0 {
        return 0;
    }
    unsafe { address_to_ptr::<i8>(ptr).read_unaligned() }
}

/// Read an i16 value from a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to two readable bytes in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_i16(ptr: WasmAddress) -> i16 {
    if ptr == 0 {
        return 0;
    }
    unsafe { address_to_ptr::<i16>(ptr).read_unaligned() }
}

/// Read a pointer-sized address from a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to one readable Wasm address in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_ptr(ptr: WasmAddress) -> WasmAddress {
    if ptr == 0 {
        return 0;
    }
    unsafe { address_to_ptr::<WasmAddress>(ptr).read_unaligned() }
}

/// Write an i32 value to a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to four writable bytes in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_i32(ptr: WasmAddress, value: i32) {
    if ptr != 0 {
        unsafe { address_to_ptr::<i32>(ptr).write_unaligned(value) };
    }
}

/// Write an i8 value to a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to one writable byte in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_i8(ptr: WasmAddress, value: i8) {
    if ptr != 0 {
        unsafe { address_to_ptr::<i8>(ptr).write_unaligned(value) };
    }
}

/// Write an i16 value to a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to two writable bytes in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_i16(ptr: WasmAddress, value: i16) {
    if ptr != 0 {
        unsafe { address_to_ptr::<i16>(ptr).write_unaligned(value) };
    }
}

/// Write a pointer-sized address to a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to one writable Wasm address in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_ptr(ptr: WasmAddress, value: WasmAddress) {
    if ptr != 0 {
        unsafe { address_to_ptr::<WasmAddress>(ptr).write_unaligned(value) };
    }
}

/// Read an i64 value from a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to eight readable bytes in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_i64(ptr: WasmAddress) -> i64 {
    if ptr == 0 {
        return 0;
    }
    unsafe { address_to_ptr::<i64>(ptr).read_unaligned() }
}

/// Read an f64 value from a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to eight readable bytes in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_f64(ptr: WasmAddress) -> f64 {
    if ptr == 0 {
        return 0.0;
    }
    unsafe { address_to_ptr::<f64>(ptr).read_unaligned() }
}

/// Read an f32 value from a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to four readable bytes in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_f32(ptr: WasmAddress) -> f32 {
    if ptr == 0 {
        return 0.0;
    }
    unsafe { address_to_ptr::<f32>(ptr).read_unaligned() }
}

/// Write an i64 value to a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to eight writable bytes in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_i64(ptr: WasmAddress, value: i64) {
    if ptr != 0 {
        unsafe { address_to_ptr::<i64>(ptr).write_unaligned(value) };
    }
}

/// Write an f64 value to a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to eight writable bytes in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_f64(ptr: WasmAddress, value: f64) {
    if ptr != 0 {
        unsafe { address_to_ptr::<f64>(ptr).write_unaligned(value) };
    }
}

/// Write an f32 value to a caller-provided address.
///
/// # Safety
/// `ptr` must be zero or point to four writable bytes in linear memory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_f32(ptr: WasmAddress, value: f32) {
    if ptr != 0 {
        unsafe { address_to_ptr::<f32>(ptr).write_unaligned(value) };
    }
}

/// Release a discarded Result payload for the WASM runtime's currently
/// implemented string/list subset. Other success payload runtimes are not
/// available in this WASM crate yet.
///
/// # Safety
/// The active payload must be a live, uniquely owned value with the layout
/// selected by `discriminant` and `success_kind`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_result_drop(discriminant: i32, payload: i64, success_kind: i32) {
    let address = payload as WasmAddress;
    if address == 0 {
        return;
    }
    // SAFETY: caller guarantees the active Result payload is live and unique.
    unsafe {
        if discriminant == 1 {
            by_free(address);
        } else if discriminant == 0 {
            by_enum_drop_payload(0, 0, address_to_ptr::<u8>(address), success_kind);
        }
    }
}

/// Release an active enum payload slot for the destructor subset implemented
/// by the WASM runtime (strings and lists).
///
/// # Safety
/// If the discriminants match and the kind is supported, payload must be a
/// uniquely owned live handle returned by this runtime.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_enum_drop_payload(
    discriminant: i32,
    expected_variant: i32,
    payload: *mut u8,
    kind: i32,
) -> i64 {
    let address = payload as WasmAddress;
    if discriminant != expected_variant || address == 0 {
        return 0;
    }
    // SAFETY: caller guarantees that a matching active payload is uniquely
    // owned; only the supported string/list tags dispatch to a destructor.
    unsafe {
        match kind {
            1 => {
                by_free(address);
            }
            2 => {
                by_list_free(address);
            }
            nested_kind if nested_kind > 100 => {
                by_list_free_owned(address, nested_kind - 100);
            }
            _ => {}
        }
    }
    0
}

/// Drop an active enum payload using compiler-generated aggregate glue.
///
/// # Safety
/// When the discriminants match, `payload` must point to the uniquely owned
/// aggregate expected by `drop_callback`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_enum_drop_payload_with(
    discriminant: i32,
    expected_variant: i32,
    payload: *mut u8,
    drop_callback: Option<unsafe extern "C" fn(*mut u8)>,
) -> i64 {
    if discriminant != expected_variant || payload.is_null() {
        return 0;
    }
    if let Some(drop_callback) = drop_callback {
        // SAFETY: the caller guarantees this active payload matches the
        // generated destructor's aggregate representation.
        unsafe { drop_callback(payload) };
    }
    0
}

/// Print a string to console (delegates to JS via WASM import)
#[unsafe(no_mangle)]
pub extern "C" fn by_print(_s: WasmAddress, _len: i32) {
    // Will be implemented via JS import
}

/// Println — same as print for WASM
#[unsafe(no_mangle)]
pub extern "C" fn by_println(s: WasmAddress, len: i32) {
    by_print(s, len);
}

/// String length
///
/// # Safety
/// A nonzero address must point to a readable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_strlen(s: WasmAddress) -> i32 {
    if s == 0 {
        return 0;
    }
    let ptr = address_to_ptr::<u8>(s);
    let mut len: usize = 0;
    unsafe {
        while *ptr.add(len) != 0 {
            len += 1;
        }
    }
    len.min(i32::MAX as usize) as i32
}

/// Clone a NUL-terminated string into memory owned by the WASM runtime.
///
/// # Safety
/// A nonzero address must point to a readable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_clone_str(s: WasmAddress) -> WasmAddress {
    if s == 0 {
        return 0;
    }
    let len = unsafe { by_strlen(s) };
    if len < 0 {
        return 0;
    }
    let Some(size) = (len as usize).checked_add(1) else {
        return 0;
    };
    let clone = allocate_payload(size);
    if clone.is_null() {
        return 0;
    }
    unsafe { ptr::copy_nonoverlapping(address_to_ptr::<u8>(s), clone, size) };
    clone as WasmAddress
}

/// Compare two NUL-terminated strings byte-for-byte; returns 1 when equal.
///
/// # Safety
/// Each nonzero address must point to a readable NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_eq_str(a: WasmAddress, b: WasmAddress) -> i32 {
    if a == 0 || b == 0 {
        return 0;
    }
    let (a, b) = (address_to_ptr::<u8>(a), address_to_ptr::<u8>(b));
    let mut index = 0usize;
    loop {
        // SAFETY: the caller guarantees both pointers are readable C strings.
        let (left, right) = unsafe { (*a.add(index), *b.add(index)) };
        if left != right {
            return 0;
        }
        if left == 0 {
            return 1;
        }
        index += 1;
    }
}

/// i64 to string
#[unsafe(no_mangle)]
pub extern "C" fn by_i64_to_str(val: i64) -> WasmAddress {
    // Allocate a small buffer (21 bytes for i64 min + sign)
    let buf = allocate_payload(24);
    if buf.is_null() {
        return 0;
    }
    let mut v = val.unsigned_abs();
    let mut i = 23usize;
    unsafe {
        *buf.add(i) = 0;
        loop {
            i -= 1;
            *buf.add(i) = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        if val < 0 {
            i -= 1;
            *buf.add(i) = b'-';
        }
        ptr::copy(buf.add(i), buf, 24 - i);
    }
    buf as WasmAddress
}

/// Format an f64 using the same decimal spelling as the native runtime.
#[unsafe(no_mangle)]
pub extern "C" fn by_f64_to_str(val: f64) -> WasmAddress {
    let text = if val % 1.0 == 0.0 && val.is_finite() {
        alloc::format!("{:.6}", val)
    } else {
        alloc::format!("{}", val)
    };
    let bytes = text.as_bytes();
    let buf = allocate_payload(bytes.len() + 1);
    if buf.is_null() {
        return 0;
    }
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), buf, bytes.len());
        *buf.add(bytes.len()) = 0;
    }
    buf as WasmAddress
}

/// Encode one Unicode scalar as a UTF-8 string.
#[unsafe(no_mangle)]
pub extern "C" fn by_char_to_str(value: i32) -> WasmAddress {
    let scalar = char::from_u32(value as u32).unwrap_or('\u{FFFD}');
    let mut encoded = [0; 4];
    let bytes = scalar.encode_utf8(&mut encoded).as_bytes();
    let buf = allocate_payload(bytes.len() + 1);
    if buf.is_null() {
        return 0;
    }
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), buf, bytes.len());
        *buf.add(bytes.len()) = 0;
    }
    buf as WasmAddress
}

/// Boolean to lowercase `true`/`false` text.
#[unsafe(no_mangle)]
pub extern "C" fn by_bool_to_str(val: i32) -> WasmAddress {
    let bytes: &[u8] = if val != 0 { b"true" } else { b"false" };
    let buf = allocate_payload(bytes.len() + 1);
    if buf.is_null() {
        return 0;
    }
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), buf, bytes.len());
        *buf.add(bytes.len()) = 0;
    }
    buf as WasmAddress
}

/// i32 to string
#[unsafe(no_mangle)]
pub extern "C" fn by_i32_to_str(val: i32) -> WasmAddress {
    by_i64_to_str(val as i64)
}

/// String concatenation
///
/// # Safety
/// Each nonzero input address must be readable for its corresponding
/// nonnegative length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_concat(
    a: WasmAddress,
    a_len: i32,
    b: WasmAddress,
    b_len: i32,
) -> WasmAddress {
    if a_len < 0 || b_len < 0 || (a == 0 && a_len > 0) || (b == 0 && b_len > 0) {
        return 0;
    }
    let (a_len, b_len) = (a_len as usize, b_len as usize);
    let Some(total) = a_len.checked_add(b_len) else {
        return 0;
    };
    let Some(alloc_size) = total.checked_add(1) else {
        return 0;
    };
    let result = allocate_payload(alloc_size);
    if result.is_null() {
        return 0;
    }
    unsafe {
        if a_len > 0 {
            ptr::copy_nonoverlapping(address_to_ptr::<u8>(a), result, a_len);
        }
        if b_len > 0 {
            ptr::copy_nonoverlapping(address_to_ptr::<u8>(b), result.add(a_len), b_len);
        }
        *result.add(a_len + b_len) = 0;
    }
    result as WasmAddress
}

#[repr(C)]
struct ListHeader {
    data: *mut i64,
    length: i64,
    capacity: i64,
}

/// Create a new empty list.
#[unsafe(no_mangle)]
pub extern "C" fn by_list_new() -> WasmAddress {
    let header = unsafe { alloc(Layout::new::<ListHeader>()) as *mut ListHeader };
    if header.is_null() {
        return 0;
    }
    let Ok(data_layout) = Layout::array::<i64>(4) else {
        unsafe { dealloc(header as *mut u8, Layout::new::<ListHeader>()) };
        return 0;
    };
    let data = unsafe { alloc(data_layout) as *mut i64 };
    if data.is_null() {
        unsafe { dealloc(header as *mut u8, Layout::new::<ListHeader>()) };
        return 0;
    }
    unsafe {
        header.write(ListHeader {
            capacity: 4,
            length: 0,
            data,
        })
    };
    header as usize as WasmAddress
}

/// Append a value, preserving the list handle when its backing storage grows.
///
/// # Safety
/// `list` must be null or a live handle returned by `by_list_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_push(list: WasmAddress, val: i64) {
    if list == 0 {
        return;
    }
    let header = address_to_ptr::<ListHeader>(list);
    unsafe {
        let capacity = (*header).capacity;
        let length = (*header).length;
        if capacity < 0 || length < 0 || length > capacity {
            return;
        }
        if length == capacity {
            let Some(new_capacity) = capacity.checked_mul(2).filter(|new| *new > capacity) else {
                return;
            };
            let Ok(new_layout) = Layout::array::<i64>(new_capacity as usize) else {
                return;
            };
            let Ok(old_layout) = Layout::array::<i64>(capacity as usize) else {
                return;
            };
            let new_data = alloc(new_layout) as *mut i64;
            if new_data.is_null() {
                return;
            }
            ptr::copy_nonoverlapping((*header).data, new_data, length as usize);
            dealloc((*header).data as *mut u8, old_layout);
            (*header).capacity = new_capacity;
            (*header).data = new_data;
        }
        *(*header).data.add(length as usize) = val;
        (*header).length = length + 1;
    }
}

/// Read a list value by index, or return zero when out of range.
///
/// # Safety
/// `list` must be null or a live handle returned by `by_list_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_get(list: WasmAddress, idx: i64) -> i64 {
    if list == 0 {
        return 0;
    }
    let header = address_to_ptr::<ListHeader>(list);
    unsafe {
        if idx < 0 || idx >= (*header).length {
            return 0;
        }
        *(*header).data.add(idx as usize)
    }
}

/// Replace an owned string or list element. Invalid indices consume and drop
/// the incoming handle. Unsupported drop kinds leave it untouched.
///
/// # Safety
/// `list` must be null or a live, exclusively accessed list. For a valid
/// index, `val` must be a uniquely owned handle matching `drop_kind`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_set_owned(
    list: WasmAddress,
    idx: i64,
    val: WasmAddress,
    drop_kind: i32,
) -> bool {
    if !wasm_list_drop_kind_supported(drop_kind) {
        return false;
    }
    if list == 0 {
        unsafe {
            by_enum_drop_payload(0, 0, address_to_ptr::<u8>(val), drop_kind);
        }
        return false;
    }
    let header = address_to_ptr::<ListHeader>(list);
    unsafe {
        if idx < 0 || idx >= (*header).length {
            by_enum_drop_payload(0, 0, address_to_ptr::<u8>(val), drop_kind);
            return false;
        }
        let slot = (*header).data.add(idx as usize);
        let old = slot.read();
        let val = val as i64;
        if old == val {
            return true;
        }
        slot.write(val);
        by_enum_drop_payload(0, 0, address_to_ptr::<u8>(old as WasmAddress), drop_kind);
        true
    }
}

/// Replace an aggregate element using compiler-generated drop glue. The
/// callback consumes incoming and replaced elements according to its type.
///
/// # Safety
/// `list` must be null or a live list. `value` must be a uniquely owned
/// allocation matching `drop_element`'s layout; the callback must not unwind.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_set_with(
    list: WasmAddress,
    index: i64,
    value: WasmAddress,
    drop_element: unsafe extern "C" fn(WasmAddress),
) -> bool {
    if list == 0 {
        unsafe { drop_element(value) };
        return false;
    }
    let header = address_to_ptr::<ListHeader>(list);
    unsafe {
        if index < 0 || index >= (*header).length {
            drop_element(value);
            return false;
        }
        let slot = (*header).data.add(index as usize);
        let old = slot.read() as WasmAddress;
        if old == value {
            return true;
        }
        slot.write(value as i64);
        drop_element(old);
        true
    }
}

/// Return the number of elements in a list.
///
/// # Safety
/// `list` must be null or a live handle returned by `by_list_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_len(list: WasmAddress) -> i64 {
    if list == 0 {
        return 0;
    }
    unsafe { (*address_to_ptr::<ListHeader>(list)).length }
}

/// Free a list and its backing storage.
///
/// # Safety
/// `list` must be null or a live handle not previously freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_free(list: WasmAddress) {
    if list == 0 {
        return;
    }
    let header = address_to_ptr::<ListHeader>(list);
    unsafe {
        let capacity = (*header).capacity;
        let Ok(data_layout) = Layout::array::<i64>(capacity as usize) else {
            return;
        };
        dealloc((*header).data as *mut u8, data_layout);
        dealloc(header as *mut u8, Layout::new::<ListHeader>());
    }
}

/// Remove and return the last list element, transferring its ownership.
///
/// # Safety
/// `list` must be null or a live handle not concurrently accessed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_pop(list: WasmAddress) -> i64 {
    if list == 0 {
        return 0;
    }
    let header = address_to_ptr::<ListHeader>(list);
    unsafe {
        if (*header).length <= 0 {
            return 0;
        }
        (*header).length -= 1;
        (*header).data.add((*header).length as usize).read()
    }
}

/// Remove and return the first list element, transferring its ownership.
///
/// # Safety
/// `list` must be null or a live handle not concurrently accessed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_pop_first(list: WasmAddress) -> i64 {
    if list == 0 {
        return 0;
    }
    let header = address_to_ptr::<ListHeader>(list);
    unsafe {
        let length = (*header).length;
        if length <= 0 {
            return 0;
        }
        let value = (*header).data.read();
        for index in 1..length as usize {
            (*header)
                .data
                .add(index - 1)
                .write((*header).data.add(index).read());
        }
        (*header).length -= 1;
        value
    }
}

/// Remove and return the indexed list element, transferring its ownership.
///
/// # Safety
/// `list` must be null or a live handle not concurrently accessed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_remove_at(list: WasmAddress, index: i64) -> i64 {
    if list == 0 {
        return 0;
    }
    let header = address_to_ptr::<ListHeader>(list);
    unsafe {
        let length = (*header).length;
        if index < 0 || index >= length {
            return 0;
        }
        let index = index as usize;
        let value = (*header).data.add(index).read();
        for slot in index + 1..length as usize {
            (*header)
                .data
                .add(slot - 1)
                .write((*header).data.add(slot).read());
        }
        (*header).length -= 1;
        value
    }
}

/// Clear a list of non-owning scalar elements while retaining its allocation.
///
/// # Safety
/// `list` must be null or a live handle not concurrently accessed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_clear(list: WasmAddress) {
    if list == 0 {
        return;
    }
    unsafe { (*address_to_ptr::<ListHeader>(list)).length = 0 };
}

/// Destroy supported owned string/list elements, then release list storage.
/// Unsupported kinds still release the list buffer but cannot destroy its
/// elements in the current WASM runtime.
///
/// # Safety
/// `list` must be null or uniquely owned, and supported elements must be
/// uniquely owned handles matching `drop_kind`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_free_owned(list: WasmAddress, drop_kind: i32) {
    if list == 0 {
        return;
    }
    if !wasm_list_drop_kind_supported(drop_kind) {
        unsafe { by_list_free(list) };
        return;
    }
    let header = address_to_ptr::<ListHeader>(list);
    unsafe {
        for index in 0..(*header).length as usize {
            let element = (*header).data.add(index).read();
            by_enum_drop_payload(
                0,
                0,
                address_to_ptr::<u8>(element as WasmAddress),
                drop_kind,
            );
        }
        by_list_free(list);
    }
}

/// Destroy aggregate list elements with compiler-generated drop glue and
/// release the list storage.
///
/// # Safety
/// `list` must be null or uniquely owned; every element must match the
/// callback's layout and ownership contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_free_with(
    list: WasmAddress,
    drop_element: unsafe extern "C" fn(WasmAddress),
) {
    if list == 0 {
        return;
    }
    let header = address_to_ptr::<ListHeader>(list);
    unsafe {
        for index in 0..(*header).length as usize {
            drop_element((*header).data.add(index).read() as WasmAddress);
        }
        by_list_free(list);
    }
}

/// Destroy supported owned string/list elements while retaining list storage.
///
/// # Safety
/// `list` must be null or uniquely owned, and all supported elements must be
/// uniquely owned handles matching `drop_kind`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_clear_owned(list: WasmAddress, drop_kind: i32) {
    if list == 0 {
        return;
    }
    let header = address_to_ptr::<ListHeader>(list);
    if !wasm_list_drop_kind_supported(drop_kind) {
        // Preserve clear's logical behavior for runtime container kinds whose
        // element destructors are not implemented on WASM yet.
        unsafe { (*header).length = 0 };
        return;
    }
    unsafe {
        for index in 0..(*header).length as usize {
            let element = (*header).data.add(index).read();
            by_enum_drop_payload(
                0,
                0,
                address_to_ptr::<u8>(element as WasmAddress),
                drop_kind,
            );
        }
        (*header).length = 0;
    }
}

/// Destroy aggregate list elements with compiler-generated drop glue while
/// retaining list storage for reuse.
///
/// # Safety
/// `list` must be null or uniquely owned; every element must match the
/// callback's layout and ownership contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_clear_with(
    list: WasmAddress,
    drop_element: unsafe extern "C" fn(WasmAddress),
) {
    if list == 0 {
        return;
    }
    let header = address_to_ptr::<ListHeader>(list);
    unsafe {
        for index in 0..(*header).length as usize {
            drop_element((*header).data.add(index).read() as WasmAddress);
        }
        (*header).length = 0;
    }
}

fn wasm_list_drop_kind_supported(mut kind: i32) -> bool {
    let mut depth = 0;
    while kind > 100 {
        kind -= 100;
        depth += 1;
        if depth > 128 {
            return false;
        }
    }
    matches!(kind, 1 | 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(C)]
    struct OwnedRecord {
        text: WasmAddress,
        number: i64,
    }

    unsafe extern "C" fn drop_owned_record(record: WasmAddress) {
        if record == 0 {
            return;
        }
        unsafe {
            let value = address_to_ptr::<OwnedRecord>(record);
            by_free((*value).text);
            let _number = (*value).number;
            by_free(record);
        }
    }

    fn allocate_owned_record(number: i64) -> WasmAddress {
        let record = by_alloc(std::mem::size_of::<OwnedRecord>() as i64);
        let text = by_alloc(8);
        assert_ne!(record, 0);
        assert_ne!(text, 0);
        unsafe {
            address_to_ptr::<OwnedRecord>(record).write(OwnedRecord { text, number });
        }
        record
    }

    #[test]
    fn assertion_abi_accepts_valid_conditions() {
        by_assert(1);
        by_assert_eq(42, 42);
        by_assert_ne(42, 7);
    }
    use std::ffi::CStr;

    #[test]
    fn mutable_reference_helpers_preserve_wide_scalar_values() {
        let mut bytes = [0_u8; 24];
        let base = bytes.as_mut_ptr() as WasmAddress;
        unsafe {
            by_ptr_write_i64(base + 1, 0x1234_5678_9abc_def0);
            assert_eq!(by_ptr_read_i64(base + 1), 0x1234_5678_9abc_def0);
            by_ptr_write_f64(base + 3, -123.625);
            assert_eq!(by_ptr_read_f64(base + 3), -123.625);
            by_ptr_write_i8(base + 11, -100);
            assert_eq!(by_ptr_read_i8(base + 11), -100);
            by_ptr_write_i16(base + 13, -12_345);
            assert_eq!(by_ptr_read_i16(base + 13), -12_345);
            by_ptr_write_f32(base + 15, 3.125);
            assert_eq!(by_ptr_read_f32(base + 15), 3.125);
            by_ptr_write_i32(base + 11, 0x1234_5678);
            assert_eq!(by_ptr_read_i32(base + 11), 0x1234_5678);
        }
    }

    #[test]
    fn allocations_and_integer_strings_can_be_freed() {
        let allocation = by_alloc(37);
        assert_ne!(allocation, 0);
        unsafe { by_free(allocation) };
        for (value, expected) in [
            (0, "0"),
            (i64::MIN, "-9223372036854775808"),
            (i64::MAX, "9223372036854775807"),
        ] {
            let text = by_i64_to_str(value);
            assert_eq!(
                unsafe { CStr::from_ptr(text as usize as *const std::ffi::c_char) }
                    .to_str()
                    .unwrap(),
                expected
            );
            unsafe { by_free(text) };
        }
    }

    #[test]
    fn primitive_string_conversions_are_available_and_utf8_safe() {
        for (text, expected) in [
            (by_bool_to_str(0), "false"),
            (by_bool_to_str(1), "true"),
            (by_char_to_str('λ' as i32), "λ"),
            (by_f64_to_str(3.5), "3.5"),
        ] {
            assert_ne!(text, 0);
            assert_eq!(
                unsafe { CStr::from_ptr(address_to_ptr::<u8>(text).cast()) }
                    .to_str()
                    .unwrap(),
                expected
            );
            unsafe { by_free(text) };
        }
    }

    #[test]
    fn string_equality_compares_utf8_bytes_and_rejects_null() {
        let equal_left = b"same\0";
        let equal_right = b"same\0";
        let different = b"other\0";
        // SAFETY: the byte slices are NUL-terminated and remain live here.
        unsafe {
            assert_eq!(
                by_eq_str(
                    equal_left.as_ptr() as WasmAddress,
                    equal_right.as_ptr() as WasmAddress
                ),
                1
            );
            assert_eq!(
                by_eq_str(
                    equal_left.as_ptr() as WasmAddress,
                    different.as_ptr() as WasmAddress
                ),
                0
            );
            assert_eq!(by_eq_str(0, equal_right.as_ptr() as WasmAddress), 0);
        }
    }

    #[test]
    fn enum_drop_preserves_payloads_of_inactive_variants() {
        let allocation = by_alloc(8);
        assert_ne!(allocation, 0);
        let before = DEALLOCATION_COUNT.with(core::cell::Cell::get);
        unsafe { by_enum_drop_payload(1, 0, address_to_ptr(allocation), 1) };
        assert_eq!(DEALLOCATION_COUNT.with(core::cell::Cell::get), before);
        unsafe { by_free(allocation) };
    }

    #[test]
    fn enum_drop_frees_active_string_payload_exactly_once() {
        let allocation = by_alloc(8);
        assert_ne!(allocation, 0);
        let before = DEALLOCATION_COUNT.with(core::cell::Cell::get);
        unsafe { by_enum_drop_payload(0, 0, address_to_ptr(allocation), 1) };
        assert_eq!(DEALLOCATION_COUNT.with(core::cell::Cell::get), before + 1);
    }

    #[test]
    fn enum_drop_calls_aggregate_glue_only_for_the_active_variant() {
        unsafe extern "C" fn free_payload(payload: *mut u8) {
            // SAFETY: the test supplies a unique allocation from `by_alloc`.
            unsafe { by_free(payload as WasmAddress) };
        }

        let allocation = by_alloc(8);
        assert_ne!(allocation, 0);
        let before = DEALLOCATION_COUNT.with(core::cell::Cell::get);
        unsafe {
            by_enum_drop_payload_with(1, 0, address_to_ptr(allocation), Some(free_payload));
        }
        assert_eq!(DEALLOCATION_COUNT.with(core::cell::Cell::get), before);
        unsafe {
            by_enum_drop_payload_with(0, 0, address_to_ptr(allocation), Some(free_payload));
        }
        assert_eq!(DEALLOCATION_COUNT.with(core::cell::Cell::get), before + 1);
    }

    #[test]
    fn concatenation_honors_lengths_and_rejects_invalid_arguments() {
        let left = b"A\0";
        let right = b"BC";
        let result = unsafe {
            by_concat(
                left.as_ptr() as WasmAddress,
                2,
                right.as_ptr() as WasmAddress,
                2,
            )
        };
        assert_eq!(
            unsafe { core::slice::from_raw_parts(result as usize as *const u8, 5) },
            b"A\0BC\0"
        );
        unsafe { by_free(result) };
        assert_eq!(unsafe { by_concat(0, 1, 0, 0) }, 0);
        assert_eq!(unsafe { by_concat(0, -1, 0, 0) }, 0);
    }

    #[test]
    fn clone_str_returns_a_separately_owned_nul_terminated_copy() {
        let source = std::ffi::CString::new("Byle WASM").unwrap();
        let clone = unsafe { by_clone_str(source.as_ptr() as WasmAddress) };
        assert_ne!(clone, 0);
        assert_eq!(
            unsafe { CStr::from_ptr(clone as usize as *const std::ffi::c_char) }
                .to_str()
                .unwrap(),
            "Byle WASM"
        );
        unsafe { by_free(clone) };
    }

    #[test]
    fn list_handle_remains_valid_after_growth() {
        let list = by_list_new();
        assert_ne!(list, 0);
        for value in 0..40 {
            unsafe { by_list_push(list, value) };
        }
        assert_eq!(unsafe { by_list_len(list) }, 40);
        for value in 0..40 {
            assert_eq!(unsafe { by_list_get(list, value) }, value);
        }
        unsafe { by_list_free(list) };
    }

    #[test]
    fn list_pop_and_remove_transfer_owned_elements() {
        let list = by_list_new();
        let first = by_alloc(8);
        let middle = by_alloc(8);
        let last = by_alloc(8);
        assert_ne!(list, 0);
        assert_ne!(first, 0);
        assert_ne!(middle, 0);
        assert_ne!(last, 0);
        let before = DEALLOCATION_COUNT.with(core::cell::Cell::get);
        unsafe {
            by_list_push(list, first as i64);
            by_list_push(list, middle as i64);
            by_list_push(list, last as i64);
            assert_eq!(by_list_remove_at(list, -1), 0);
            assert_eq!(by_list_remove_at(list, 5), 0);
            assert_eq!(by_list_remove_at(list, 1), middle as i64);
            assert_eq!(by_list_pop_first(list), first as i64);
            assert_eq!(by_list_pop(list), last as i64);
            assert_eq!(by_list_len(list), 0);
            assert_eq!(by_list_pop_first(list), 0);
            assert_eq!(by_list_pop(list), 0);
            by_free(first);
            by_free(middle);
            by_free(last);
            by_list_free(list);
        }
        assert_eq!(DEALLOCATION_COUNT.with(core::cell::Cell::get), before + 3);
    }

    #[test]
    fn owned_list_replacement_updates_slot_and_consumes_invalid_value() {
        let list = by_list_new();
        let old = by_alloc(8);
        let new = by_alloc(8);
        let invalid = by_alloc(8);
        assert_ne!(list, 0);
        assert_ne!(old, 0);
        assert_ne!(new, 0);
        assert_ne!(invalid, 0);
        unsafe {
            by_list_push(list, old as i64);
            assert!(by_list_set_owned(list, 0, new, 1));
            assert_eq!(by_list_get(list, 0), new as i64);
            assert!(!by_list_set_owned(list, 3, invalid, 1));
            by_free(new);
            by_list_free(list);
        }
    }

    #[test]
    fn owned_list_clear_drops_strings_and_preserves_reusable_handle() {
        let list = by_list_new();
        let first = by_alloc(8);
        let second = by_alloc(8);
        assert_ne!(list, 0);
        assert_ne!(first, 0);
        assert_ne!(second, 0);
        let before = DEALLOCATION_COUNT.with(core::cell::Cell::get);
        unsafe {
            by_list_push(list, first as i64);
            by_list_push(list, second as i64);
            by_list_clear_owned(list, 1);
            assert_eq!(by_list_len(list), 0);
            assert_eq!(DEALLOCATION_COUNT.with(core::cell::Cell::get), before + 2);
            by_list_clear_owned(list, 1);
            assert_eq!(DEALLOCATION_COUNT.with(core::cell::Cell::get), before + 2);
            let replacement = by_alloc(8);
            assert_ne!(replacement, 0);
            by_list_push(list, replacement as i64);
            assert_eq!(by_list_get(list, 0), replacement as i64);
            by_list_free_owned(list, 1);
        }
        assert_eq!(DEALLOCATION_COUNT.with(core::cell::Cell::get), before + 3);
    }

    #[test]
    fn generated_drop_callback_cleans_replaced_cleared_and_reused_elements_once() {
        let list = by_list_new();
        assert_ne!(list, 0);
        let before = DEALLOCATION_COUNT.with(std::cell::Cell::get);
        unsafe {
            by_list_push(list, allocate_owned_record(1) as i64);
            assert!(by_list_set_with(
                list,
                0,
                allocate_owned_record(2),
                drop_owned_record,
            ));
            assert_eq!(DEALLOCATION_COUNT.with(std::cell::Cell::get), before + 2);

            by_list_clear_with(list, drop_owned_record);
            assert_eq!(by_list_len(list), 0);
            assert_eq!(DEALLOCATION_COUNT.with(std::cell::Cell::get), before + 4);

            by_list_push(list, allocate_owned_record(3) as i64);
            by_list_free_with(list, drop_owned_record);
        }
        assert_eq!(DEALLOCATION_COUNT.with(std::cell::Cell::get), before + 6);
    }

    #[test]
    fn owned_list_clear_recursively_drops_nested_string_lists() {
        let outer = by_list_new();
        let inner = by_list_new();
        let string = by_alloc(8);
        assert_ne!(outer, 0);
        assert_ne!(inner, 0);
        assert_ne!(string, 0);
        let before = DEALLOCATION_COUNT.with(core::cell::Cell::get);
        unsafe {
            by_list_push(inner, string as i64);
            by_list_push(outer, inner as i64);
            by_list_clear_owned(outer, 101);
            assert_eq!(by_list_len(outer), 0);
            assert_eq!(DEALLOCATION_COUNT.with(core::cell::Cell::get), before + 1);
            by_list_free(outer);
        }
        assert_eq!(DEALLOCATION_COUNT.with(core::cell::Cell::get), before + 1);
    }

    #[test]
    fn list_clear_retains_logical_behavior_for_unsupported_drop_kind() {
        let list = by_list_new();
        assert_ne!(list, 0);
        unsafe {
            by_list_push(list, 123);
            by_list_clear_owned(list, 3);
            assert_eq!(by_list_len(list), 0);
            by_list_free(list);
        }
    }

    #[test]
    fn owned_list_destruction_recurses_through_nested_string_lists() {
        let outer = by_list_new();
        let inner = by_list_new();
        let string = by_alloc(8);
        assert_ne!(outer, 0);
        assert_ne!(inner, 0);
        assert_ne!(string, 0);
        unsafe {
            by_list_push(inner, string as i64);
            by_list_push(outer, inner as i64);
            by_list_free_owned(outer, 101);
        }
    }

    #[test]
    fn owned_list_set_replaces_nested_string_list() {
        let outer = by_list_new();
        let old_inner = by_list_new();
        let new_inner = by_list_new();
        let old_string = by_alloc(8);
        let new_string = by_alloc(8);
        unsafe {
            by_list_push(old_inner, old_string as i64);
            by_list_push(new_inner, new_string as i64);
            by_list_push(outer, old_inner as i64);
            assert!(by_list_set_owned(outer, 0, new_inner, 101));
            let stored = by_list_get(outer, 0) as WasmAddress;
            assert_eq!(by_list_len(stored), 1);
            by_list_free_owned(outer, 101);
        }
    }
}

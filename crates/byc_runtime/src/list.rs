#![deny(clippy::not_unsafe_ptr_arg_deref)]

use crate::memory::{by_alloc, free_owned};

#[repr(C)]
pub struct KlList {
    data: *mut i64,
    len: i64,
    cap: i64,
}

const INITIAL_CAP: i64 = 4;

#[unsafe(no_mangle)]
pub extern "C" fn by_list_new() -> *mut KlList {
    let list = by_alloc(std::mem::size_of::<KlList>() as i64) as *mut KlList;
    if list.is_null() {
        return std::ptr::null_mut();
    }
    let data = by_alloc(INITIAL_CAP * std::mem::size_of::<i64>() as i64) as *mut i64;
    if data.is_null() {
        free_owned(list as *mut u8);
        return std::ptr::null_mut();
    }
    unsafe {
        (*list).data = data;
        (*list).len = 0;
        (*list).cap = INITIAL_CAP;
    }
    list
}

#[unsafe(no_mangle)]
/// # Safety
/// `list` must be null or a live list handle returned by this module, freed at
/// most once and not accessed after this call.
pub unsafe extern "C" fn by_list_free(list: *mut KlList) {
    if list.is_null() {
        return;
    }
    unsafe {
        if !(*list).data.is_null() {
            free_owned((*list).data as *mut u8);
        }
        free_owned(list as *mut u8);
    }
}

fn grow(list: *mut KlList) -> bool {
    unsafe {
        let Some(new_cap) = (*list).cap.checked_mul(2) else {
            return false;
        };
        let Some(bytes) = new_cap.checked_mul(std::mem::size_of::<i64>() as i64) else {
            return false;
        };
        let new_data = by_alloc(bytes) as *mut i64;
        if new_data.is_null() {
            return false;
        }
        for i in 0..(*list).len {
            std::ptr::write(
                new_data.add(i as usize),
                std::ptr::read((*list).data.add(i as usize)),
            );
        }
        free_owned((*list).data as *mut u8);
        (*list).data = new_data;
        (*list).cap = new_cap;
        true
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `list` must be null or a live list handle; it must not be accessed through
/// another alias while the operation mutates it.
pub unsafe extern "C" fn by_list_reserve(list: *mut KlList, capacity: i64) {
    if list.is_null() || capacity <= 0 {
        return;
    }
    unsafe {
        if capacity > (*list).cap {
            let Some(bytes) = capacity.checked_mul(std::mem::size_of::<i64>() as i64) else {
                return;
            };
            let new_data = by_alloc(bytes) as *mut i64;
            if new_data.is_null() {
                return;
            }
            std::ptr::copy_nonoverlapping((*list).data, new_data, (*list).len as usize);
            free_owned((*list).data as *mut u8);
            (*list).data = new_data;
            (*list).cap = capacity;
        }
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `list` must be null or a live list handle; it must not be accessed through
/// another alias while the operation mutates it.
pub unsafe extern "C" fn by_list_push(list: *mut KlList, val: i64) {
    if list.is_null() {
        return;
    }
    unsafe {
        if (*list).len >= (*list).cap && !grow(list) {
            return;
        }
        std::ptr::write((*list).data.add((*list).len as usize), val);
        (*list).len += 1;
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must point to a live list handle that is not being mutated
/// concurrently.
pub unsafe extern "C" fn by_list_get(list: *const KlList, index: i64) -> i64 {
    if list.is_null() {
        return 0;
    }
    unsafe {
        if index < 0 || index >= (*list).len {
            return 0;
        }
        std::ptr::read((*list).data.add(index as usize))
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `list` must be null or a live list handle; it must not be accessed through
/// another alias while the operation mutates it.
pub unsafe extern "C" fn by_list_set(list: *mut KlList, index: i64, val: i64) {
    if list.is_null() {
        return;
    }
    unsafe {
        if index < 0 || index >= (*list).len {
            return;
        }
        std::ptr::write((*list).data.add(index as usize), val);
    }
}

/// Replace one list element while transferring an owned resource into the
/// list. On success the previous element is destroyed according to
/// `drop_kind`; on failure (null list or out-of-range index), `val` is
/// destroyed because this operation consumes it. Passing the same handle
/// already stored at the index is a successful no-op.
///
/// `drop_kind` uses the `by_enum_drop_payload` ABI: 1=str, 2=list, 3=dict,
/// 4=set, 5=queue, 6=stack, 7=deque, 8=linked-list, 9=channel. It must match
/// the element type, and both the incoming and replaced non-null handles must
/// be uniquely owned runtime allocations of that type.
///
/// # Safety
/// `list` must be null or a live list handle not concurrently accessed. For a
/// valid index, `val` must satisfy the ownership and layout contract above.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_set_owned(
    list: *mut KlList,
    index: i64,
    val: *mut u8,
    drop_kind: i32,
) -> bool {
    if !list_drop_kind_supported(drop_kind) {
        return false;
    }
    if list.is_null() {
        unsafe { crate::memory::by_enum_drop_payload(0, 0, val, drop_kind) };
        return false;
    }
    unsafe {
        if index < 0 || index >= (*list).len {
            crate::memory::by_enum_drop_payload(0, 0, val, drop_kind);
            return false;
        }
        let slot = (*list).data.add(index as usize);
        let old = std::ptr::read(slot);
        let val = val as usize as i64;
        if old == val {
            return true;
        }
        std::ptr::write(slot, val);
        crate::memory::by_enum_drop_payload(0, 0, old as *mut u8, drop_kind);
        true
    }
}

/// Replace a list element using compiler-generated aggregate drop glue.
/// The callback consumes an element pointer on both successful replacement
/// and invalid-index failure, matching `by_list_set_owned`'s ownership rules.
///
/// # Safety
/// `list` must be null or a live list handle. `val` must be a uniquely owned
/// allocation with the layout expected by `drop_element`; the callback must
/// not unwind across the C ABI.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_set_with(
    list: *mut KlList,
    index: i64,
    val: *mut u8,
    drop_element: unsafe extern "C" fn(*mut u8),
) -> bool {
    if list.is_null() {
        unsafe { drop_element(val) };
        return false;
    }
    unsafe {
        if index < 0 || index >= (*list).len {
            drop_element(val);
            return false;
        }
        let slot = (*list).data.add(index as usize);
        let old = std::ptr::read(slot);
        if old == val as usize as i64 {
            return true;
        }
        std::ptr::write(slot, val as usize as i64);
        drop_element(old as usize as *mut u8);
        true
    }
}

/// Destroy each owned element using its runtime drop kind, then free the list.
///
/// # Safety
/// `list` must be null or a live, uniquely owned list whose elements all match
/// `drop_kind` and are uniquely owned handles.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_free_owned(list: *mut KlList, drop_kind: i32) {
    if list.is_null() || !list_drop_kind_supported(drop_kind) {
        return;
    }
    unsafe {
        for index in 0..(*list).len as usize {
            let element = std::ptr::read((*list).data.add(index));
            crate::memory::by_enum_drop_payload(0, 0, element as *mut u8, drop_kind);
        }
        by_list_free(list);
    }
}

/// Destroy every aggregate element with generated type-specific drop glue and
/// then free the list.
///
/// # Safety
/// `list` must be null or uniquely owned, and each element must satisfy the
/// callback's layout and ownership contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_free_with(
    list: *mut KlList,
    drop_element: unsafe extern "C" fn(*mut u8),
) {
    if list.is_null() {
        return;
    }
    unsafe {
        for index in 0..(*list).len as usize {
            let element = std::ptr::read((*list).data.add(index));
            drop_element(element as usize as *mut u8);
        }
        by_list_free(list);
    }
}

/// Destroy each owned element, preserving the list handle and its capacity.
///
/// # Safety
/// `list` must be null or uniquely owned, and all elements must be uniquely
/// owned handles matching `drop_kind`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_clear_owned(list: *mut KlList, drop_kind: i32) {
    if list.is_null() || !list_drop_kind_supported(drop_kind) {
        return;
    }
    unsafe {
        for index in 0..(*list).len as usize {
            let element = std::ptr::read((*list).data.add(index));
            crate::memory::by_enum_drop_payload(0, 0, element as *mut u8, drop_kind);
        }
        (*list).len = 0;
    }
}

/// Destroy every aggregate element with generated type-specific drop glue,
/// retaining the list handle and capacity for reuse.
///
/// # Safety
/// `list` must be null or uniquely owned, and each element must satisfy the
/// callback's layout and ownership contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_clear_with(
    list: *mut KlList,
    drop_element: unsafe extern "C" fn(*mut u8),
) {
    if list.is_null() {
        return;
    }
    unsafe {
        for index in 0..(*list).len as usize {
            let element = std::ptr::read((*list).data.add(index));
            drop_element(element as usize as *mut u8);
        }
        (*list).len = 0;
    }
}

fn list_drop_kind_supported(mut kind: i32) -> bool {
    let mut depth = 0;
    while kind > 100 {
        kind -= 100;
        depth += 1;
        if depth > 128 {
            return false;
        }
    }
    (1..=9).contains(&kind)
}

#[unsafe(no_mangle)]
/// # Safety
/// `list` must be null or a live list handle; it must not be accessed through
/// another alias while the operation mutates it.
pub unsafe extern "C" fn by_list_pop(list: *mut KlList) -> i64 {
    if list.is_null() {
        return 0;
    }
    unsafe {
        if (*list).len <= 0 {
            return 0;
        }
        (*list).len -= 1;
        std::ptr::read((*list).data.add((*list).len as usize))
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must point to a live list handle that is not being mutated
/// concurrently.
pub unsafe extern "C" fn by_list_len(list: *const KlList) -> i64 {
    if list.is_null() {
        return 0;
    }
    unsafe { (*list).len }
}

#[unsafe(no_mangle)]
pub extern "C" fn by_range(count: i64) -> *mut KlList {
    let list = by_list_new();
    if list.is_null() {
        return std::ptr::null_mut();
    }
    for i in 0..count {
        // SAFETY: `list` was just created and remains live here.
        unsafe { by_list_push(list, i) };
    }
    list
}

/// Create range [start, start+1, ..., end-1]
#[unsafe(no_mangle)]
pub extern "C" fn by_range_two(start: i64, end: i64) -> *mut KlList {
    let list = by_list_new();
    if list.is_null() {
        return std::ptr::null_mut();
    }
    for i in start..end {
        // SAFETY: `list` was just created and remains live here.
        unsafe { by_list_push(list, i) };
    }
    list
}

/// Convert C's argc/argv to a Byle list<str>.
/// Skips argv[0] (program name).
#[unsafe(no_mangle)]
/// # Safety
/// When `argc` is positive, `argv` must point to an array of at least `argc`
/// pointers; each non-null entry read by this function must be a readable
/// NUL-terminated string.
pub unsafe extern "C" fn by_init_args(argc: i32, argv: *mut *mut u8) -> *mut KlList {
    let list = by_list_new();
    if list.is_null() {
        return std::ptr::null_mut();
    }
    if argc > 1 && argv.is_null() {
        // SAFETY: `list` is the live list allocated immediately above.
        unsafe { by_list_free(list) };
        return std::ptr::null_mut();
    }
    for i in 1..argc {
        let cstr = unsafe { *argv.add(i as usize) };
        if cstr.is_null() {
            continue;
        }
        let len = unsafe {
            let mut n: i32 = 0;
            while *cstr.add(n as usize) != 0 {
                n += 1;
            }
            n
        };
        // Allocate Byle string (ptr + len layout: ptr to bytes, but we store null-terminated)
        let kstr = by_alloc(len as i64 + 1);
        if kstr.is_null() {
            continue;
        }
        for j in 0..len {
            unsafe {
                *kstr.add(j as usize) = *cstr.add(j as usize);
            }
        }
        unsafe {
            *kstr.add(len as usize) = 0;
        }
        // SAFETY: `list` was just created and remains live here.
        unsafe { by_list_push(list, kstr as i64) };
    }
    list
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must point to a live list handle that is not being mutated
/// concurrently.
pub unsafe extern "C" fn by_list_slice(list: *mut KlList, start: i64, end: i64) -> *mut KlList {
    if list.is_null() {
        return std::ptr::null_mut();
    }
    let result = by_list_new();
    if result.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let len = (*list).len;
        let s = if start < 0 {
            0
        } else if start > len {
            len
        } else {
            start
        };
        let e = if end < 0 || end > len { len } else { end };
        let s = s.min(e);
        for i in s..e {
            let val = std::ptr::read((*list).data.add(i as usize));
            by_list_push(result, val);
        }
    }
    result
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must point to a live list handle that is not being mutated
/// concurrently.
pub unsafe extern "C" fn by_clone_list(list: *const KlList) -> *mut KlList {
    if list.is_null() {
        return std::ptr::null_mut();
    }
    let result = by_list_new();
    if result.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let len = (*list).len;
        for i in 0..len {
            let val = std::ptr::read((*list).data.add(i as usize));
            by_list_push(result, val);
        }
    }
    result
}

#[unsafe(no_mangle)]
/// # Safety
/// Each non-null pointer must be a live list handle. `dest` must not be used
/// through another alias while mutated, and `src` must not be mutated
/// concurrently during the copy.
pub unsafe extern "C" fn by_list_extend(dest: *mut KlList, src: *mut KlList) {
    if dest.is_null() || src.is_null() {
        return;
    }
    unsafe {
        let src_len = (*src).len;
        for i in 0..src_len {
            let val = std::ptr::read((*src).data.add(i as usize));
            by_list_push(dest, val);
        }
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `list` must be null or a live list handle; it must not be accessed through
/// another alias while the operation mutates it.
pub unsafe extern "C" fn by_list_pop_first(list: *mut KlList) -> i64 {
    if list.is_null() {
        return 0;
    }
    unsafe {
        if (*list).len <= 0 {
            return 0;
        }
        let val = std::ptr::read((*list).data);
        let len = (*list).len as usize;
        // Shift all elements left by one
        for i in 1..len {
            let src = (*list).data.add(i);
            let dst = (*list).data.add(i - 1);
            std::ptr::write(dst, std::ptr::read(src));
        }
        (*list).len -= 1;
        val
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `list` must be null or a live list handle; it must not be accessed through
/// another alias while the operation mutates it.
pub unsafe extern "C" fn by_list_clear(list: *mut KlList) {
    if list.is_null() {
        return;
    }
    unsafe {
        (*list).len = 0;
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must point to a live list handle that is not being mutated
/// concurrently.
pub unsafe extern "C" fn by_list_contains(list: *const KlList, val: i64) -> i32 {
    if list.is_null() {
        return 0;
    }
    unsafe {
        let len = (*list).len;
        for i in 0..len {
            let v = std::ptr::read((*list).data.add(i as usize));
            if v == val {
                return 1;
            }
        }
        0
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `list` must be null or a live list handle; it must not be accessed through
/// another alias while the operation mutates it.
pub unsafe extern "C" fn by_list_insert(list: *mut KlList, index: i64, val: i64) {
    if list.is_null() {
        return;
    }
    unsafe {
        let len = (*list).len;
        let idx = if index < 0 {
            0
        } else if index > len {
            len
        } else {
            index
        };
        // Ensure capacity
        if len >= (*list).cap {
            let Some(new_cap) = (*list).cap.checked_mul(2) else {
                return;
            };
            let Some(bytes) = new_cap.checked_mul(std::mem::size_of::<i64>() as i64) else {
                return;
            };
            let new_data = by_alloc(bytes) as *mut i64;
            if new_data.is_null() {
                return;
            }
            std::ptr::copy_nonoverlapping((*list).data, new_data, len as usize);
            free_owned((*list).data as *mut u8);
            (*list).data = new_data;
            (*list).cap = new_cap;
        }
        // Shift elements right to make room
        for i in (idx as usize..len as usize).rev() {
            let src = (*list).data.add(i);
            let dst = (*list).data.add(i + 1);
            std::ptr::write(dst, std::ptr::read(src));
        }
        // Insert new value
        std::ptr::write((*list).data.add(idx as usize), val);
        (*list).len += 1;
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `list` must be null or a live list handle; it must not be accessed through
/// another alias while the operation mutates it.
pub unsafe extern "C" fn by_list_remove_at(list: *mut KlList, index: i64) -> i64 {
    if list.is_null() {
        return 0;
    }
    unsafe {
        let len = (*list).len;
        if len <= 0 || index < 0 || index >= len {
            return 0;
        }
        let idx = index as usize;
        let val = std::ptr::read((*list).data.add(idx));
        // Shift elements left
        for i in (idx + 1)..len as usize {
            let src = (*list).data.add(i);
            let dst = (*list).data.add(i - 1);
            std::ptr::write(dst, std::ptr::read(src));
        }
        (*list).len -= 1;
        val
    }
}

/// Remove first occurrence of `val` from the list (by value, not index).
/// Returns 1 if found and removed, 0 if not found.
///
/// # Safety
/// `list` must be null or a live list handle; it must not be accessed through
/// another alias while the operation mutates it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_list_remove_value(list: *mut KlList, val: i64) -> i32 {
    if list.is_null() {
        return 0;
    }
    unsafe {
        let len = (*list).len;
        for i in 0..len {
            let v = std::ptr::read((*list).data.add(i as usize));
            if v == val {
                // Found it — shift remaining elements left
                for j in (i as usize + 1)..len as usize {
                    let src = (*list).data.add(j);
                    let dst = (*list).data.add(j - 1);
                    std::ptr::write(dst, std::ptr::read(src));
                }
                (*list).len -= 1;
                return 1;
            }
        }
        0
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must point to a live list handle that is not being mutated
/// concurrently.
pub unsafe extern "C" fn by_list_sum(list: *const KlList) -> i64 {
    if list.is_null() {
        return 0;
    }
    unsafe {
        let len = (*list).len;
        let mut total: i64 = 0;
        for i in 0..len {
            total += std::ptr::read((*list).data.add(i as usize));
        }
        total
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must point to a live list handle that is not being mutated
/// concurrently.
pub unsafe extern "C" fn by_list_product(list: *const KlList) -> i64 {
    if list.is_null() {
        return 0;
    }
    unsafe {
        let len = (*list).len;
        let mut total: i64 = 1;
        for i in 0..len {
            total *= std::ptr::read((*list).data.add(i as usize));
        }
        total
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must point to a live list handle that is not being mutated
/// concurrently.
pub unsafe extern "C" fn by_list_max(list: *const KlList) -> i64 {
    if list.is_null() {
        return 0;
    }
    unsafe {
        let len = (*list).len;
        if len <= 0 {
            return 0;
        }
        let mut max = std::ptr::read((*list).data);
        for i in 1..len {
            let v = std::ptr::read((*list).data.add(i as usize));
            if v > max {
                max = v;
            }
        }
        max
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must point to a live list handle that is not being mutated
/// concurrently.
pub unsafe extern "C" fn by_list_min(list: *const KlList) -> i64 {
    if list.is_null() {
        return 0;
    }
    unsafe {
        let len = (*list).len;
        if len <= 0 {
            return 0;
        }
        let mut min = std::ptr::read((*list).data);
        for i in 1..len {
            let v = std::ptr::read((*list).data.add(i as usize));
            if v < min {
                min = v;
            }
        }
        min
    }
}

/// Type of a function pointer used by map/filter/fold.
type FnI64 = unsafe extern "C" fn(i64) -> i64;
type FnI64I64 = unsafe extern "C" fn(i64, i64) -> i64;

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must be live and not mutated concurrently. A non-null
/// callback must be a valid `extern "C"` function pointer that does not unwind
/// across the ABI boundary.
pub unsafe extern "C" fn by_list_map(list: *const KlList, fn_ptr: Option<FnI64>) -> *mut KlList {
    if list.is_null() || fn_ptr.is_none() {
        return std::ptr::null_mut();
    }
    let Some(f) = fn_ptr else {
        return std::ptr::null_mut();
    };
    let result = by_list_new();
    if result.is_null() {
        return result;
    }
    unsafe {
        let len = (*list).len;
        for i in 0..len {
            let val = std::ptr::read((*list).data.add(i as usize));
            let mapped = f(val);
            by_list_push(result, mapped);
        }
    }
    result
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must be live and not mutated concurrently. A non-null
/// callback must be a valid `extern "C"` function pointer that does not unwind
/// across the ABI boundary.
pub unsafe extern "C" fn by_list_filter(list: *const KlList, fn_ptr: Option<FnI64>) -> *mut KlList {
    if list.is_null() || fn_ptr.is_none() {
        return std::ptr::null_mut();
    }
    let Some(f) = fn_ptr else {
        return std::ptr::null_mut();
    };
    let result = by_list_new();
    if result.is_null() {
        return result;
    }
    unsafe {
        let len = (*list).len;
        for i in 0..len {
            let val = std::ptr::read((*list).data.add(i as usize));
            let keep = f(val);
            if keep != 0 {
                by_list_push(result, val);
            }
        }
    }
    result
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must be live and not mutated concurrently. A non-null
/// callback must be a valid `extern "C"` function pointer that does not unwind
/// across the ABI boundary.
pub unsafe extern "C" fn by_list_fold(
    list: *const KlList,
    init: i64,
    fn_ptr: Option<FnI64I64>,
) -> i64 {
    if list.is_null() || fn_ptr.is_none() {
        return init;
    }
    let Some(f) = fn_ptr else {
        return init;
    };
    let mut acc = init;
    unsafe {
        let len = (*list).len;
        for i in 0..len {
            let val = std::ptr::read((*list).data.add(i as usize));
            acc = f(acc, val);
        }
    }
    acc
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must be live and not mutated concurrently. A non-null
/// callback must be a valid `extern "C"` function pointer that does not unwind
/// across the ABI boundary.
pub unsafe extern "C" fn by_list_reduce(list: *const KlList, fn_ptr: Option<FnI64I64>) -> i64 {
    if list.is_null() || fn_ptr.is_none() {
        return 0;
    }
    let Some(f) = fn_ptr else {
        return 0;
    };
    unsafe {
        let len = (*list).len;
        if len <= 0 {
            return 0;
        }
        let mut acc = std::ptr::read((*list).data);
        for i in 1..len {
            let val = std::ptr::read((*list).data.add(i as usize));
            acc = f(acc, val);
        }
        acc
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `list` must be null or a live list handle; it must not be accessed through
/// another alias while the operation mutates it.
pub unsafe extern "C" fn by_list_reverse(list: *mut KlList) {
    if list.is_null() {
        return;
    }
    unsafe {
        let len = (*list).len;
        if len <= 1 {
            return;
        }
        let mut i = 0;
        let mut j = len - 1;
        while i < j {
            let tmp = std::ptr::read((*list).data.add(i as usize));
            std::ptr::write(
                (*list).data.add(i as usize),
                std::ptr::read((*list).data.add(j as usize)),
            );
            std::ptr::write((*list).data.add(j as usize), tmp);
            i += 1;
            j -= 1;
        }
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must point to a live list handle that is not being mutated
/// concurrently.
pub unsafe extern "C" fn by_list_index_of(list: *const KlList, val: i64) -> i64 {
    if list.is_null() {
        return -1;
    }
    unsafe {
        let len = (*list).len;
        let data = (*list).data;
        for i in 0..len {
            if *data.add(i as usize) == val {
                return i;
            }
        }
    }
    -1
}

#[unsafe(no_mangle)]
/// # Safety
/// `list` must be null or a live list handle; it must not be accessed through
/// another alias while the operation mutates it.
pub unsafe extern "C" fn by_list_sort(list: *mut KlList) {
    if list.is_null() {
        return;
    }
    unsafe {
        let len = (*list).len as usize;
        let data = (*list).data;
        if len <= 1 {
            return;
        }
        for i in 1..len {
            let key = *data.add(i);
            let mut j = i;
            while j > 0 && *data.add(j - 1) > key {
                *data.add(j) = *data.add(j - 1);
                j -= 1;
            }
            *data.add(j) = key;
        }
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// A non-null `list` must point to a live list handle that is not being mutated
/// concurrently.
pub unsafe extern "C" fn by_list_chunk(list: *const KlList, chunk_size: i64) -> *mut KlList {
    if list.is_null() || chunk_size <= 0 {
        return by_list_new();
    }
    let result = by_list_new();
    unsafe {
        let len = (*list).len;
        let data = (*list).data;
        let mut i = 0;
        while i < len {
            let chunk = by_list_new();
            let chunk_end = if i + chunk_size < len {
                i + chunk_size
            } else {
                len
            };
            for j in i..chunk_end {
                let val = *data.add(j as usize);
                by_list_push(chunk, val);
            }
            by_list_push(result, chunk as i64);
            i = chunk_end;
        }
    }
    result
}

// ============================================================
// Lazy Iterator API (Phase 10)
// ============================================================

/// Opaque iterator state stored as a heap-allocated i64 array:
///   [0] = source list ptr (i64)
///   [1] = current index
///   [2] = map fn ptr (0 = none)
///   [3] = filter fn ptr (0 = none)
#[repr(C)]
pub struct KlIter {
    pub source: i64,
    pub index: i64,
    pub map_fn: i64,
    pub filter_fn: i64,
}

/// Create a lazy iterator from a list.
/// Returns an opaque pointer to a KlIter (stored as i64 in Byle).
#[unsafe(no_mangle)]
pub extern "C" fn by_iter_new(list_ptr: i64) -> i64 {
    let boxed = Box::new(KlIter {
        source: list_ptr,
        index: 0,
        map_fn: 0,
        filter_fn: 0,
    });
    Box::into_raw(boxed) as i64
}

/// Get the next value from an iterator.
/// Returns the value, or i64::MIN when exhausted.
#[unsafe(no_mangle)]
pub extern "C" fn by_iter_next(iter_ptr: i64) -> i64 {
    if iter_ptr == 0 {
        return i64::MIN;
    }
    let iter = unsafe { &mut *(iter_ptr as *mut KlIter) };
    let list_ptr = iter.source as *const KlList;
    if list_ptr.is_null() {
        return i64::MIN;
    }
    unsafe {
        let list = &*list_ptr;
        loop {
            if iter.index >= list.len {
                return i64::MIN;
            }
            let raw_val = std::ptr::read(list.data.add(iter.index as usize));
            iter.index += 1;
            let mut val = raw_val;

            // Apply map FIRST (transform the raw value)
            if iter.map_fn != 0 {
                let map: FnI64 = std::mem::transmute(iter.map_fn);
                val = map(val);
            }

            // Apply filter AFTER map (filter on transformed value)
            if iter.filter_fn != 0 {
                let filter: FnI64 = std::mem::transmute(iter.filter_fn);
                if filter(val) == 0 {
                    continue; // skip, index already advanced past this element
                }
            }

            return val;
        }
    }
}

/// Create a mapped iterator (lazy, no allocation).
/// Returns a new KlIter that wraps the source with a map function.
#[unsafe(no_mangle)]
pub extern "C" fn by_iter_map(source_ptr: i64, fn_ptr: i64) -> i64 {
    if source_ptr == 0 {
        return 0;
    }
    let source = unsafe { &*(source_ptr as *const KlIter) };
    let boxed = Box::new(KlIter {
        source: source.source,
        index: source.index,
        map_fn: fn_ptr,
        filter_fn: source.filter_fn,
    });
    Box::into_raw(boxed) as i64
}

/// Create a filtered iterator (lazy, no allocation).
/// Returns a new KlIter that wraps the source with a filter function.
#[unsafe(no_mangle)]
pub extern "C" fn by_iter_filter(source_ptr: i64, fn_ptr: i64) -> i64 {
    if source_ptr == 0 {
        return 0;
    }
    let source = unsafe { &*(source_ptr as *const KlIter) };
    let boxed = Box::new(KlIter {
        source: source.source,
        index: source.index,
        map_fn: source.map_fn,
        filter_fn: fn_ptr,
    });
    Box::into_raw(boxed) as i64
}

/// Collect an iterator into a new list.
#[unsafe(no_mangle)]
pub extern "C" fn by_iter_collect(iter_ptr: i64) -> *mut KlList {
    if iter_ptr == 0 {
        return std::ptr::null_mut();
    }
    let result = by_list_new();
    if result.is_null() {
        return result;
    }
    loop {
        let val = by_iter_next(iter_ptr);
        if val == i64::MIN {
            break;
        }
        // SAFETY: `result` was allocated above and is exclusively owned here.
        unsafe { by_list_push(result, val) };
    }
    result
}

/// Free an iterator.
#[unsafe(no_mangle)]
pub extern "C" fn by_iter_free(iter_ptr: i64) {
    if iter_ptr == 0 {
        return;
    }
    unsafe {
        drop(Box::from_raw(iter_ptr as *mut KlIter));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::by_free;

    #[repr(C)]
    struct OwnedRecord {
        text: *mut u8,
        number: i64,
    }

    unsafe extern "C" fn drop_owned_record(record: *mut u8) {
        if record.is_null() {
            return;
        }
        unsafe {
            let value = record.cast::<OwnedRecord>();
            by_free((*value).text);
            let _number = (*value).number;
            by_free(record);
        }
    }

    fn allocate_owned_record(number: i64) -> *mut u8 {
        let record = by_alloc(std::mem::size_of::<OwnedRecord>() as i64);
        let text = by_alloc(8);
        assert!(!record.is_null() && !text.is_null());
        unsafe {
            record
                .cast::<OwnedRecord>()
                .write(OwnedRecord { text, number });
        }
        record
    }

    unsafe extern "C" fn double(value: i64) -> i64 {
        value * 2
    }

    unsafe extern "C" fn keep_even(value: i64) -> i64 {
        (value % 2 == 0) as i64
    }

    unsafe extern "C" fn add(acc: i64, value: i64) -> i64 {
        acc + value
    }

    #[test]
    fn list_mutations_and_queries_preserve_contents() {
        let list = by_list_new();
        assert!(!list.is_null());

        // SAFETY: the list is owned by this test and accessed exclusively until
        // it is freed once at the end.
        unsafe {
            by_list_push(list, 3);
            by_list_push(list, 1);
            by_list_push(list, 2);
            by_list_reserve(list, i64::MAX); // overflow must leave it intact
            assert_eq!(by_list_len(list), 3);
            assert_eq!(by_list_get(list, 0), 3);
            by_list_set(list, 0, 4);
            by_list_insert(list, 1, 7);
            assert_eq!(by_list_remove_at(list, 1), 7);
            assert_eq!(by_list_pop_first(list), 4);
            by_list_push(list, 0);
            by_list_sort(list);
            assert_eq!(by_list_get(list, 0), 0);
            assert_eq!(by_list_get(list, 1), 1);
            assert_eq!(by_list_get(list, 2), 2);
            assert_eq!(by_list_sum(list), 3);
            assert_eq!(by_list_product(list), 0);
            assert_eq!(by_list_min(list), 0);
            assert_eq!(by_list_max(list), 2);
            assert_eq!(by_list_index_of(list, 2), 2);
            assert_eq!(by_list_contains(list, 7), 0);
            assert_eq!(by_list_remove_value(list, 1), 1);
            by_list_reverse(list);
            assert_eq!(by_list_get(list, 0), 2);
            by_list_clear(list);
            assert_eq!(by_list_len(list), 0);
            by_list_free(list);
        }
    }

    #[test]
    fn removal_operations_transfer_owned_elements_without_dropping_them() {
        let list = by_list_new();
        let first = by_alloc(8);
        let middle = by_alloc(8);
        let last = by_alloc(8);
        assert!(!list.is_null() && !first.is_null() && !middle.is_null() && !last.is_null());
        let before = crate::memory::deallocation_count();
        unsafe {
            by_list_push(list, first as usize as i64);
            by_list_push(list, middle as usize as i64);
            by_list_push(list, last as usize as i64);
            assert_eq!(by_list_remove_at(list, -1), 0);
            assert_eq!(by_list_remove_at(list, 5), 0);
            assert_eq!(by_list_remove_at(list, 1), middle as usize as i64);
            assert_eq!(by_list_pop_first(list), first as usize as i64);
            assert_eq!(by_list_pop(list), last as usize as i64);
            assert_eq!(by_list_len(list), 0);
            assert_eq!(by_list_pop_first(list), 0);
            assert_eq!(by_list_pop(list), 0);
            by_free(first);
            by_free(middle);
            by_free(last);
            by_list_free(list);
        }
        assert_eq!(crate::memory::deallocation_count(), before + 5);
    }

    #[test]
    fn owned_replacement_releases_old_value_and_transfers_new_value() {
        let list = by_list_new();
        let old = by_alloc(8);
        let new = by_alloc(8);
        assert!(!list.is_null() && !old.is_null() && !new.is_null());
        let before = crate::memory::deallocation_count();
        // SAFETY: list is exclusively owned here, and both handles are unique
        // runtime allocations transferred to the list in sequence.
        unsafe {
            by_list_push(list, old as i64);
            assert!(by_list_set_owned(list, 0, new, 1));
            assert_eq!(by_list_get(list, 0), new as i64);
            assert_eq!(crate::memory::deallocation_count(), before + 1);
            assert!(by_list_set_owned(list, 0, new, 1));
            assert_eq!(
                crate::memory::deallocation_count(),
                before + 1,
                "self-replacement must not free the still-stored value"
            );
            by_list_free(list);
            by_free(new);
        }
    }

    #[test]
    fn owned_replacement_drops_incoming_value_when_index_is_invalid() {
        let list = by_list_new();
        let new = by_alloc(8);
        assert!(!list.is_null() && !new.is_null());
        let before = crate::memory::deallocation_count();
        // SAFETY: list is live and exclusive; the helper consumes `new` even
        // when the index is invalid, preventing a leak.
        unsafe {
            by_list_push(list, 17);
            assert!(!by_list_set_owned(list, 4, new, 1));
            assert_eq!(by_list_get(list, 0), 17);
            assert_eq!(crate::memory::deallocation_count(), before + 1);
            by_list_free(list);
        }
    }

    #[test]
    fn owned_replacement_rejects_unknown_drop_kind_without_consuming_value() {
        let list = by_list_new();
        let new = by_alloc(8);
        assert!(!list.is_null() && !new.is_null());
        // SAFETY: list is live and exclusive. Invalid drop kinds are rejected
        // before either list contents or incoming ownership can be changed.
        unsafe {
            by_list_push(list, 9);
            assert!(!by_list_set_owned(list, 0, new, 0));
            assert!(!by_list_set_owned(list, 0, new, 10));
            assert_eq!(by_list_get(list, 0), 9);
            by_free(new);
            by_list_free(list);
        }
    }

    #[test]
    fn owned_list_free_drops_each_element_once() {
        let list = by_list_new();
        let first = by_alloc(8);
        let second = by_alloc(8);
        assert!(!list.is_null() && !first.is_null() && !second.is_null());
        let before = crate::memory::deallocation_count();
        unsafe {
            by_list_push(list, first as usize as i64);
            by_list_push(list, second as usize as i64);
            by_list_free_owned(list, 1);
        }
        assert_eq!(crate::memory::deallocation_count(), before + 4);
    }

    #[test]
    fn owned_list_clear_drops_elements_once_and_keeps_list_reusable() {
        let list = by_list_new();
        let first = by_alloc(8);
        let second = by_alloc(8);
        assert!(!list.is_null() && !first.is_null() && !second.is_null());
        let before = crate::memory::deallocation_count();
        unsafe {
            by_list_push(list, first as usize as i64);
            by_list_push(list, second as usize as i64);
            by_list_clear_owned(list, 1);
            assert_eq!(by_list_len(list), 0);
            assert_eq!(crate::memory::deallocation_count(), before + 2);
            by_list_clear_owned(list, 1);
            assert_eq!(crate::memory::deallocation_count(), before + 2);
            let reusable = by_alloc(8);
            assert!(!reusable.is_null());
            by_list_push(list, reusable as usize as i64);
            assert_eq!(by_list_get(list, 0), reusable as usize as i64);
            by_list_free_owned(list, 1);
        }
        assert_eq!(crate::memory::deallocation_count(), before + 5);
    }

    #[test]
    fn generated_drop_callback_cleans_replaced_cleared_and_reused_elements_once() {
        let list = by_list_new();
        assert!(!list.is_null());
        let before = crate::memory::deallocation_count();
        unsafe {
            by_list_push(list, allocate_owned_record(1) as usize as i64);
            assert!(by_list_set_with(
                list,
                0,
                allocate_owned_record(2),
                drop_owned_record,
            ));
            assert_eq!(crate::memory::deallocation_count(), before + 2);

            by_list_clear_with(list, drop_owned_record);
            assert_eq!(by_list_len(list), 0);
            assert_eq!(crate::memory::deallocation_count(), before + 4);

            by_list_push(list, allocate_owned_record(3) as usize as i64);
            by_list_free_with(list, drop_owned_record);
        }
        assert_eq!(crate::memory::deallocation_count(), before + 8);
    }

    #[test]
    fn owned_list_clear_recursively_drops_nested_string_lists() {
        let outer = by_list_new();
        let inner = by_list_new();
        let string = by_alloc(8);
        assert!(!outer.is_null() && !inner.is_null() && !string.is_null());
        let before = crate::memory::deallocation_count();
        unsafe {
            by_list_push(inner, string as usize as i64);
            by_list_push(outer, inner as usize as i64);
            by_list_clear_owned(outer, 101);
            assert_eq!(by_list_len(outer), 0);
            assert_eq!(crate::memory::deallocation_count(), before + 3);
            by_list_free(outer);
        }
        assert_eq!(crate::memory::deallocation_count(), before + 5);
    }

    #[test]
    fn owned_list_free_recursively_drops_nested_string_lists() {
        let outer = by_list_new();
        let inner = by_list_new();
        let string = by_alloc(8);
        assert!(!outer.is_null() && !inner.is_null() && !string.is_null());
        let before = crate::memory::deallocation_count();
        unsafe {
            by_list_push(inner, string as usize as i64);
            by_list_push(outer, inner as usize as i64);
            by_list_free_owned(outer, 101);
        }
        assert_eq!(crate::memory::deallocation_count(), before + 5);
    }

    #[test]
    fn list_callbacks_and_chunks_return_owned_lists() {
        let list = by_list_new();
        assert!(!list.is_null());
        // SAFETY: all list handles are owned and used exclusively here; the
        // callback pointers have the declared ABI and do not unwind.
        unsafe {
            for value in 1..=4 {
                by_list_push(list, value);
            }
            let mapped = by_list_map(list, Some(double));
            let filtered = by_list_filter(mapped, Some(keep_even));
            assert_eq!(by_list_fold(filtered, 0, Some(add)), 20);
            assert_eq!(by_list_reduce(filtered, Some(add)), 20);

            let chunks = by_list_chunk(list, 2);
            assert_eq!(by_list_len(chunks), 2);
            let first = by_list_get(chunks, 0) as *mut KlList;
            let second = by_list_get(chunks, 1) as *mut KlList;
            assert_eq!(by_list_get(first, 1), 2);
            assert_eq!(by_list_get(second, 0), 3);

            by_list_free(first);
            by_list_free(second);
            by_list_free(chunks);
            by_list_free(filtered);
            by_list_free(mapped);
            by_list_free(list);
        }
    }

    #[test]
    fn argv_initializer_rejects_missing_argv_array() {
        // SAFETY: the null argv is intentionally invalid and the implementation
        // must reject it before attempting to read any entry.
        assert!(unsafe { by_init_args(2, std::ptr::null_mut()) }.is_null());
    }

    #[test]
    fn argv_initializer_skips_program_name_and_preserves_arguments() {
        use std::ffi::{CStr, CString};

        let program = CString::new("byle").unwrap();
        let first = CString::new("--port").unwrap();
        let second = CString::new("8080").unwrap();
        let mut argv = [
            program.as_ptr().cast_mut().cast::<u8>(),
            first.as_ptr().cast_mut().cast::<u8>(),
            std::ptr::null_mut(),
            second.as_ptr().cast_mut().cast::<u8>(),
        ];

        // SAFETY: argv points to four live C strings (one null entry), and all
        // strings remain alive until by_init_args has copied their contents.
        let list = unsafe { by_init_args(argv.len() as i32, argv.as_mut_ptr()) };
        assert!(!list.is_null());

        // SAFETY: list is live and exclusively owned by this test. The
        // initializer transfers separately allocated copies of its arguments.
        unsafe {
            assert_eq!(by_list_len(list), 2);
            let first_copy = by_list_get(list, 0) as *const std::ffi::c_char;
            let second_copy = by_list_get(list, 1) as *const std::ffi::c_char;
            assert_eq!(CStr::from_ptr(first_copy).to_str().unwrap(), "--port");
            assert_eq!(CStr::from_ptr(second_copy).to_str().unwrap(), "8080");
            free_owned(first_copy.cast_mut().cast());
            free_owned(second_copy.cast_mut().cast());
            by_list_free(list);
        }
    }
}

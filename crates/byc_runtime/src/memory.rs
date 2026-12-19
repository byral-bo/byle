#![deny(clippy::not_unsafe_ptr_arg_deref)]

use std::sync::atomic::{AtomicI64, Ordering};

#[cfg(feature = "allocator-stats")]
static ALLOCATION_COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg(feature = "allocator-stats")]
static ALLOCATOR_DEALLOCATION_COUNT: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

#[cfg(feature = "allocator-stats")]
#[unsafe(no_mangle)]
pub extern "C" fn by_allocator_allocation_count() -> i64 {
    ALLOCATION_COUNT.load(Ordering::Relaxed) as i64
}

#[cfg(feature = "allocator-stats")]
#[unsafe(no_mangle)]
pub extern "C" fn by_allocator_deallocation_count() -> i64 {
    ALLOCATOR_DEALLOCATION_COUNT.load(Ordering::Relaxed) as i64
}

#[cfg(test)]
thread_local! {
    static DEALLOCATION_COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn deallocation_count() -> usize {
    DEALLOCATION_COUNT.with(std::cell::Cell::get)
}

#[repr(C)]
struct Header {
    refcount: AtomicI64,
    size: i64,
}

const HEADER_SIZE: usize = std::mem::size_of::<Header>();

#[unsafe(no_mangle)]
pub extern "C" fn by_alloc(size: i64) -> *mut u8 {
    if size <= 0 {
        return std::ptr::null_mut();
    }
    let Ok(size) = usize::try_from(size) else {
        return std::ptr::null_mut();
    };
    let Some(total) = size.checked_add(HEADER_SIZE) else {
        return std::ptr::null_mut();
    };
    // Ensure alignment for Header (AtomicI64 requires 8-byte alignment on aarch64)
    let Ok(layout) = std::alloc::Layout::from_size_align(total, std::mem::align_of::<Header>())
    else {
        return std::ptr::null_mut();
    };
    let ptr = unsafe { std::alloc::alloc(layout) };
    if ptr.is_null() {
        return ptr;
    }
    #[cfg(feature = "allocator-stats")]
    ALLOCATION_COUNT.fetch_add(1, Ordering::Relaxed);
    let header = ptr as *mut Header;
    unsafe {
        (*header).refcount = AtomicI64::new(1);
        (*header).size = size as i64;
    }
    unsafe { ptr.add(HEADER_SIZE) }
}

#[unsafe(no_mangle)]
/// # Safety
/// `ptr` must be null or a live allocation returned by `by_alloc` that has
/// not already been freed or released to zero references. No aliases may be
/// used after this call.
pub unsafe extern "C" fn by_free(ptr: *mut u8) -> i32 {
    if ptr.is_null() {
        return 0;
    }
    unsafe {
        let header_ptr = ptr.sub(HEADER_SIZE) as *mut Header;
        let Ok(size) = usize::try_from((*header_ptr).size) else {
            return -1;
        };
        let Some(total) = size.checked_add(HEADER_SIZE) else {
            return -1;
        };
        if let Ok(layout) =
            std::alloc::Layout::from_size_align(total, std::mem::align_of::<Header>())
        {
            #[cfg(feature = "allocator-stats")]
            ALLOCATOR_DEALLOCATION_COUNT.fetch_add(1, Ordering::Relaxed);
            #[cfg(test)]
            DEALLOCATION_COUNT.with(|count| count.set(count.get() + 1));
            std::alloc::dealloc(header_ptr as *mut u8, layout);
            0
        } else {
            -1
        }
    }
}

/// Release an allocation owned by this runtime from Rust implementation code.
/// This is safe because callers must only pass pointers they obtained from
/// `by_alloc` and still own.
pub(crate) fn free_owned(ptr: *mut u8) {
    // SAFETY: upheld by this helper's ownership contract and its call sites.
    unsafe {
        by_free(ptr);
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `ptr` must be null or a live, unreleased allocation returned by `by_alloc`.
pub unsafe extern "C" fn by_retain(ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        let header = ptr.sub(HEADER_SIZE) as *mut Header;
        (*header).refcount.fetch_add(1, Ordering::Relaxed);
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// `ptr` must be null or a live reference to an allocation returned by
/// `by_alloc`; each retained reference must be released exactly once, and no
/// reference may be used after the final release.
pub unsafe extern "C" fn by_release(ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        let header = ptr.sub(HEADER_SIZE) as *mut Header;
        let prev = (*header).refcount.fetch_sub(1, Ordering::Release);
        if prev == 1 {
            std::sync::atomic::fence(Ordering::Acquire);
            by_free(ptr);
        }
    }
}

/// Free the active heap-owning payload of a discarded `Result<T, str>`.
/// Discriminant `1` is the error arm; `success_kind` identifies the static
/// type of the success payload (0 means no supported destructor is required).
///
/// # Safety
/// For the active variant, `payload` must be a live, uniquely owned handle
/// allocated by the matching Byle runtime allocator and compatible with the
/// selected destructor kind.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_result_drop(discriminant: i32, payload: i64, success_kind: i32) {
    if payload == 0 {
        return;
    }
    let ptr = payload as usize as *mut u8;
    // SAFETY: caller guarantees that the active tagged payload has the layout
    // and unique ownership required by its corresponding runtime destructor.
    unsafe {
        if discriminant == 1 {
            by_free(ptr);
        } else if discriminant == 0 {
            by_enum_drop_payload(0, 0, ptr, success_kind);
        }
    }
}

/// Drop one payload slot only when its enum variant is active.
///
/// `kind` uses the same runtime destructor tags as `by_result_drop`; zero is
/// a non-owning payload. Enum storage itself is inline and is not freed here.
///
/// # Safety
/// If `discriminant == expected_variant` and `kind` is nonzero, `payload` must
/// be a uniquely owned value allocated by the matching runtime allocator.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_enum_drop_payload(
    discriminant: i32,
    expected_variant: i32,
    payload: *mut u8,
    kind: i32,
) -> i64 {
    if discriminant != expected_variant || payload.is_null() || kind == 0 {
        return 0;
    }
    // SAFETY: the caller's contract guarantees this active slot owns a value
    // compatible with the selected destructor.
    unsafe {
        match kind {
            1 => {
                by_free(payload);
            }
            2 => {
                crate::list::by_list_free(payload.cast());
            }
            3 => {
                crate::dict::by_dict_free(payload.cast());
            }
            4 => {
                crate::set::by_set_free(payload.cast());
            }
            5 => {
                crate::queue::by_queue_free(payload.cast());
            }
            6 => {
                crate::stack::by_stack_free(payload.cast());
            }
            7 => {
                crate::deque::by_deque_free(payload.cast());
            }
            8 => {
                crate::linked_list::by_linked_list_free(payload.cast());
            }
            9 => {
                // SAFETY: this active enum payload owns a channel handle, and
                // drop glue invokes this destructor exactly for that payload.
                crate::channel::by_channel_free(payload as usize as i64);
            }
            kind if kind > 100 => {
                crate::list::by_list_free_owned(payload.cast(), kind - 100);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_allocation_is_freed_after_its_last_release() {
        let ptr = by_alloc(8);
        assert!(!ptr.is_null());

        // SAFETY: `ptr` is a live allocation from `by_alloc`, with an 8-byte
        // payload; retain/release operations are balanced below.
        unsafe {
            ptr.write(0x5a);
            by_retain(ptr);
            by_release(ptr);
            assert_eq!(ptr.read(), 0x5a);
            by_release(ptr);
        }
    }

    #[test]
    fn zero_sized_allocation_and_null_free_are_noops() {
        assert!(by_alloc(0).is_null());

        // SAFETY: null is explicitly accepted by `by_free`.
        unsafe { by_free(std::ptr::null_mut()) };
    }

    #[test]
    fn enum_drop_leaves_inactive_variant_payload_owned() {
        let ptr = by_alloc(8);
        assert!(!ptr.is_null());
        let before = DEALLOCATION_COUNT.with(std::cell::Cell::get);
        // SAFETY: the active discriminant does not match; the helper must not
        // inspect or release this still-live allocation.
        unsafe { by_enum_drop_payload(0, 1, ptr, 1) };
        assert_eq!(DEALLOCATION_COUNT.with(std::cell::Cell::get), before);
        // SAFETY: the allocation remains live because the variant was inactive.
        unsafe { by_free(ptr) };
    }

    #[test]
    fn enum_drop_frees_active_string_payload_exactly_once() {
        let ptr = by_alloc(8);
        assert!(!ptr.is_null());
        let before = DEALLOCATION_COUNT.with(std::cell::Cell::get);
        // SAFETY: the matching variant owns this unique runtime allocation.
        unsafe { by_enum_drop_payload(1, 1, ptr, 1) };
        assert_eq!(DEALLOCATION_COUNT.with(std::cell::Cell::get), before + 1);
    }

    #[test]
    fn enum_drop_calls_aggregate_glue_only_for_the_active_variant() {
        unsafe extern "C" fn free_payload(payload: *mut u8) {
            // SAFETY: the test supplies a unique allocation from `by_alloc`.
            unsafe { by_free(payload) };
        }

        let payload = by_alloc(8);
        assert!(!payload.is_null());
        let before = DEALLOCATION_COUNT.with(std::cell::Cell::get);
        // SAFETY: the payload is live, and the mismatched variant must leave
        // it untouched before the matching case invokes the destructor.
        unsafe {
            by_enum_drop_payload_with(1, 0, payload, Some(free_payload));
        }
        assert_eq!(DEALLOCATION_COUNT.with(std::cell::Cell::get), before);
        // SAFETY: the payload is still uniquely owned after the inactive call.
        unsafe { by_enum_drop_payload_with(0, 0, payload, Some(free_payload)) };
        assert_eq!(DEALLOCATION_COUNT.with(std::cell::Cell::get), before + 1);
    }
}

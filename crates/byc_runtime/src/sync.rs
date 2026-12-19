use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

// === Mutex<i64> ===

#[unsafe(no_mangle)]
pub extern "C" fn by_mutex_new(val: i64) -> i64 {
    let m = Mutex::new(val);
    Box::into_raw(Box::new(m)) as i64
}

#[unsafe(no_mangle)]
/// Read the mutex value while holding its lock.
///
/// # Safety
/// `ptr` must be zero or a live handle returned by `by_mutex_new`; it must not
/// be freed until this call returns.
pub unsafe extern "C" fn by_mutex_lock(ptr: i64) -> i64 {
    if ptr == 0 {
        return 0;
    }
    let m = unsafe { &*(ptr as *const Mutex<i64>) };
    match m.lock() {
        Ok(val) => *val,
        Err(_) => 0,
    }
}

#[unsafe(no_mangle)]
/// Replace the mutex value while holding its lock.
///
/// # Safety
/// `ptr` must be zero or a live handle returned by `by_mutex_new`; it must not
/// be freed until this call returns.
pub unsafe extern "C" fn by_mutex_store(ptr: i64, val: i64) {
    if ptr == 0 {
        return;
    }
    // SAFETY: the handle is created by `by_mutex_new` and remains live for
    // this call. Access through `Mutex::lock` serializes readers and writers;
    // constructing `&mut Mutex` from the shared opaque handle would violate
    // Rust aliasing rules and would not acquire the lock.
    let mutex = unsafe { &*(ptr as *const Mutex<i64>) };
    if let Ok(mut guard) = mutex.lock() {
        *guard = val;
    }
}

#[unsafe(no_mangle)]
/// Release a mutex handle.
///
/// # Safety
/// `ptr` must be zero or a live handle returned by `by_mutex_new`. No other
/// operation may be using the handle, and it must be freed at most once.
pub unsafe extern "C" fn by_mutex_free(ptr: i64) {
    if ptr != 0 {
        unsafe {
            drop(Box::from_raw(ptr as *mut Mutex<i64>));
        }
    }
}

// === AtomicI64 ===

#[unsafe(no_mangle)]
pub extern "C" fn by_atomic_i64_new(val: i64) -> i64 {
    let a = AtomicI64::new(val);
    Box::into_raw(Box::new(a)) as i64
}

#[unsafe(no_mangle)]
pub extern "C" fn by_atomic_i64_load(ptr: i64) -> i64 {
    if ptr == 0 {
        return 0;
    }
    let a = unsafe { &*(ptr as *const AtomicI64) };
    a.load(Ordering::SeqCst)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_atomic_i64_store(ptr: i64, val: i64) {
    if ptr == 0 {
        return;
    }
    let a = unsafe { &*(ptr as *const AtomicI64) };
    a.store(val, Ordering::SeqCst);
}

#[unsafe(no_mangle)]
pub extern "C" fn by_atomic_i64_add(ptr: i64, val: i64) -> i64 {
    if ptr == 0 {
        return 0;
    }
    let a = unsafe { &*(ptr as *const AtomicI64) };
    a.fetch_add(val, Ordering::SeqCst)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_atomic_i64_free(ptr: i64) {
    if ptr != 0 {
        unsafe {
            drop(Box::from_raw(ptr as *mut AtomicI64));
        }
    }
}

// === AtomicBool ===

#[unsafe(no_mangle)]
pub extern "C" fn by_atomic_bool_new(val: i32) -> i64 {
    let a = AtomicBool::new(val != 0);
    Box::into_raw(Box::new(a)) as i64
}

#[unsafe(no_mangle)]
pub extern "C" fn by_atomic_bool_load(ptr: i64) -> i32 {
    if ptr == 0 {
        return 0;
    }
    let a = unsafe { &*(ptr as *const AtomicBool) };
    if a.load(Ordering::SeqCst) { 1 } else { 0 }
}

#[unsafe(no_mangle)]
pub extern "C" fn by_atomic_bool_store(ptr: i64, val: i32) {
    if ptr == 0 {
        return;
    }
    let a = unsafe { &*(ptr as *const AtomicBool) };
    a.store(val != 0, Ordering::SeqCst);
}

#[unsafe(no_mangle)]
pub extern "C" fn by_atomic_bool_free(ptr: i64) {
    if ptr != 0 {
        unsafe {
            drop(Box::from_raw(ptr as *mut AtomicBool));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{by_mutex_free, by_mutex_lock, by_mutex_new, by_mutex_store};

    #[test]
    fn mutex_store_updates_value_through_the_lock() {
        let mutex = by_mutex_new(5);
        unsafe {
            by_mutex_store(mutex, 8);
            assert_eq!(by_mutex_lock(mutex), 8);
            by_mutex_free(mutex);
        }
    }
}

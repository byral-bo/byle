use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::thread::{self, JoinHandle};

static THREAD_HANDLES: LazyLock<Mutex<HashMap<i64, JoinHandle<i64>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static NEXT_THREAD_HANDLE: AtomicI64 = AtomicI64::new(1);

/// Spawn a thread running `func(arg)`. Returns an opaque i64 handle ID.
/// `func` must be an `extern "C" fn(i64) -> i64` — guaranteed by codegen.
#[unsafe(no_mangle)]
pub extern "C" fn by_spawn_thread(func: Option<unsafe extern "C" fn(i64) -> i64>, arg: i64) -> i64 {
    let Some(func) = func else {
        return 0;
    };
    let handle = NEXT_THREAD_HANDLE.fetch_add(1, Ordering::Relaxed);
    if handle <= 0 {
        return 0;
    }
    let join_handle = thread::spawn(move || unsafe { func(arg) });
    THREAD_HANDLES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(handle, join_handle);
    handle
}

/// Join a spawned thread, consuming its handle ID. Invalid/repeated IDs return 0.
#[unsafe(no_mangle)]
pub extern "C" fn by_join_thread(handle_ptr: i64) -> i64 {
    let Some(handle) = THREAD_HANDLES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&handle_ptr)
    else {
        return 0;
    };
    handle.join().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{by_join_thread, by_spawn_thread};
    use crate::async_::by_parallel_for;

    unsafe extern "C" fn increment(value: i64) -> i64 {
        value + 1
    }

    #[test]
    fn thread_handles_are_consumed_safely_by_join() {
        let handle = by_spawn_thread(Some(increment), 41);
        assert_ne!(handle, 0);
        assert_eq!(by_join_thread(handle), 42);
        assert_eq!(by_join_thread(handle), 0);
        assert_eq!(by_join_thread(0), 0);
        assert_eq!(by_spawn_thread(None, 1), 0);
    }
    use std::sync::atomic::{AtomicI64, Ordering};

    static PARALLEL_CALLS: AtomicI64 = AtomicI64::new(0);

    unsafe extern "C" fn count_iteration(_index: i64) -> i64 {
        PARALLEL_CALLS.fetch_add(1, Ordering::Relaxed);
        0
    }

    #[test]
    fn parallel_for_executes_each_index_once_and_handles_empty_ranges() {
        PARALLEL_CALLS.store(0, Ordering::Relaxed);
        assert_eq!(by_parallel_for(Some(count_iteration), -7, 93), 0);
        assert_eq!(PARALLEL_CALLS.load(Ordering::Relaxed), 100);
        assert_eq!(by_parallel_for(Some(count_iteration), 5, 5), 0);
        assert_eq!(PARALLEL_CALLS.load(Ordering::Relaxed), 100);
        assert_eq!(
            by_parallel_for(Some(count_iteration), i64::MIN, i64::MAX),
            -1
        );
    }
}

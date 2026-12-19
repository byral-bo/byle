use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

type TaskFn = Box<dyn FnOnce() + Send>;
type TaskResult = Arc<Mutex<Option<i64>>>;
type TaskRegistry = Mutex<HashMap<i64, TaskResult>>;

static EXECUTOR: OnceLock<Executor> = OnceLock::new();
static TASK_RESULTS: OnceLock<TaskRegistry> = OnceLock::new();
static NEXT_TASK_HANDLE: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(1);

fn task_results() -> &'static TaskRegistry {
    TASK_RESULTS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn next_task_handle() -> i64 {
    loop {
        let handle = NEXT_TASK_HANDLE.fetch_add(1, Ordering::Relaxed);
        if handle != 0 {
            return handle;
        }
    }
}

fn normalize_worker_count(count: usize) -> usize {
    count.max(1)
}

fn global_executor() -> &'static Executor {
    EXECUTOR.get_or_init(|| {
        let count = std::env::var("BYLE_WORKERS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| {
                std::thread::available_parallelism()
                    .map(|n| n.get())
                    .unwrap_or(4)
            });
        Executor::new(normalize_worker_count(count))
    })
}

pub struct Executor {
    running: Arc<AtomicBool>,
    task_sender: mpsc::Sender<TaskFn>,
    // Retain handles while the executor owns the workers; shutdown/join is not
    // exposed yet, so the handles are intentionally not read after creation.
    _workers: Vec<thread::JoinHandle<()>>,
}

impl Executor {
    fn new(worker_count: usize) -> Self {
        let (tx, rx) = mpsc::channel::<TaskFn>();
        let rx = Arc::new(Mutex::new(rx));
        let running = Arc::new(AtomicBool::new(true));
        let mut workers = Vec::with_capacity(worker_count);

        for _id in 0..worker_count {
            let rx = Arc::clone(&rx);
            let running = Arc::clone(&running);
            let handle = thread::spawn(move || {
                let rx = rx;
                loop {
                    if !running.load(Ordering::Relaxed) {
                        break;
                    }
                    match rx
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .recv()
                    {
                        Ok(f) => f(),
                        Err(_) => break,
                    }
                }
            });
            workers.push(handle);
        }
        Self {
            running,
            task_sender: tx,
            _workers: workers,
        }
    }

    fn spawn<F>(&self, f: F)
    where
        F: FnOnce() + Send + 'static,
    {
        let _ = self.task_sender.send(Box::new(f));
    }
}

impl Drop for Executor {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        drop(self.task_sender.clone());
    }
}

/// Spawn an async task on the global thread pool.
/// `func` is a C-callable function pointer.
/// `arg` is the single i64 value forwarded to `func` (or 0 for no-argument tasks).
/// The compiler rejects async functions with more than one explicit parameter.
/// Returns an opaque runtime task handle. Release it with `by_task_release`.
#[unsafe(no_mangle)]
pub extern "C" fn by_spawn_task(func: Option<unsafe extern "C" fn(i64) -> i64>, arg: i64) -> i64 {
    let result = Arc::new(Mutex::new(None::<i64>));
    let result_clone = Arc::clone(&result);
    let handle = next_task_handle();
    task_results()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(handle, result);

    let exec = global_executor();
    exec.spawn(move || {
        let val = func.map(|f| unsafe { f(arg) }).unwrap_or(0);
        let mut lock = result_clone
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *lock = Some(val);
    });

    handle
}

/// Await a task: blocks until completion, returns its result.
/// The handle remains valid until `by_task_release`, allowing repeated awaits.
#[unsafe(no_mangle)]
pub extern "C" fn by_await_task(handle: i64) -> i64 {
    if handle == 0 {
        return 0;
    }
    let Some(result) = task_results()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&handle)
        .cloned()
    else {
        return 0;
    };
    let mut lock = result
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    loop {
        if let Some(val) = *lock {
            // Keep value for subsequent awaits
            return val;
        }
        drop(lock);
        std::thread::yield_now();
        lock = result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
    }
}

/// Release a task handle. Releasing an unknown/already-released handle is safe
/// and returns 0; a live handle returns 1. Active workers retain their result
/// state until they finish.
#[unsafe(no_mangle)]
pub extern "C" fn by_task_release(handle: i64) -> i64 {
    if handle == 0 {
        return 0;
    }
    i64::from(
        task_results()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&handle)
            .is_some(),
    )
}

/// Cooperative yield hint.
#[unsafe(no_mangle)]
pub extern "C" fn by_yield() {
    std::thread::yield_now();
}

/// Parallel for loop: executes `func(i)` for each i in [start, end)
/// across all thread pool workers. Blocks until all iterations complete.
/// Returns 0 on success.
#[unsafe(no_mangle)]
pub extern "C" fn by_parallel_for(
    func: Option<unsafe extern "C" fn(i64) -> i64>,
    start: i64,
    end: i64,
) -> i64 {
    let Some(func) = func else {
        return 0;
    };
    let Some(n) = end.checked_sub(start) else {
        return -1;
    };
    if n <= 0 {
        return 0;
    }
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let chunk = std::cmp::max(1, n / workers as i64);
    let counter = Arc::new(std::sync::atomic::AtomicI64::new(0));
    let total = ((n + chunk - 1) / chunk) as i64;

    let mut s = start;
    while s < end {
        let batch_start = s;
        let batch_end = std::cmp::min(s + chunk, end);
        let counter = Arc::clone(&counter);
        let exec = global_executor();
        exec.spawn(move || {
            for i in batch_start..batch_end {
                unsafe {
                    func(i);
                }
            }
            counter.fetch_add(1, std::sync::atomic::Ordering::Release);
        });
        s = batch_end;
    }

    // Spin wait for completion (but yield occasionally)
    while counter.load(std::sync::atomic::Ordering::Acquire) < total {
        std::thread::yield_now();
    }
    0
}

#[cfg(test)]
mod tests {
    use super::{by_await_task, by_spawn_task, by_task_release, normalize_worker_count};

    unsafe extern "C" fn task_value(arg: i64) -> i64 {
        arg + 7
    }

    #[test]
    fn worker_pool_never_has_zero_workers() {
        assert_eq!(normalize_worker_count(0), 1);
        assert_eq!(normalize_worker_count(4), 4);
    }

    #[test]
    fn task_handles_can_be_awaited_repeatedly_then_released_safely() {
        let handle = by_spawn_task(Some(task_value), 35);
        assert_ne!(handle, 0);
        assert_eq!(by_await_task(handle), 42);
        assert_eq!(by_await_task(handle), 42);
        assert_eq!(by_task_release(handle), 1);
        assert_eq!(by_task_release(handle), 0);
        assert_eq!(by_await_task(handle), 0);
    }
}

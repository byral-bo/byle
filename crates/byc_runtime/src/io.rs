#![deny(clippy::not_unsafe_ptr_arg_deref)]

fn write_stdout(buf: &[u8]) {
    use std::io::Write;
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(buf);
    let _ = stdout.flush();
}

#[unsafe(no_mangle)]
/// # Safety
/// For positive `len`, `ptr` must point to at least `len` readable bytes.
pub unsafe extern "C" fn by_print(ptr: *const u8, len: i32) {
    if ptr.is_null() || len <= 0 {
        return;
    }
    unsafe {
        let slice = std::slice::from_raw_parts(ptr, len as usize);
        write_stdout(slice);
    }
}

#[unsafe(no_mangle)]
/// # Safety
/// For positive `len`, `ptr` must point to at least `len` readable bytes.
pub unsafe extern "C" fn by_println(ptr: *const u8, len: i32) {
    // SAFETY: the caller upholds the same pointer/length contract for this
    // forwarding call.
    unsafe { by_print(ptr, len) };
    write_stdout(b"\n");
}

/// Read a line from stdin, return heap-allocated null-terminated string.
/// Caller must free with by_free.
#[unsafe(no_mangle)]
pub extern "C" fn by_input() -> *mut u8 {
    // SAFETY: null with a zero length is explicitly supported by the callee.
    unsafe { by_input_with_prompt(std::ptr::null(), 0) }
}

/// Read a line from stdin with an optional prompt.
/// If prompt is non-null and prompt_len > 0, the prompt is printed first.
/// Returns heap-allocated null-terminated string (caller must by_free).
///
/// # Safety
/// When `prompt_len` is positive and `prompt` is non-null, `prompt` must be
/// readable for `prompt_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_input_with_prompt(prompt: *const u8, prompt_len: i32) -> *mut u8 {
    if !prompt.is_null() && prompt_len > 0 {
        let slice = unsafe { std::slice::from_raw_parts(prompt, prompt_len as usize) };
        write_stdout(slice);
    }
    let mut line = String::new();
    match std::io::stdin().read_line(&mut line) {
        Ok(_) => {
            let trimmed = line.trim_end_matches('\n');
            let len = trimmed.len();
            let ptr = crate::by_alloc((len + 1) as i64);
            if !ptr.is_null() {
                unsafe {
                    std::ptr::copy_nonoverlapping(trimmed.as_ptr(), ptr, len);
                    *ptr.add(len) = 0;
                }
            }
            ptr
        }
        Err(_) => std::ptr::null_mut(),
    }
}

// Platform-specific constants for open flags
#[cfg(unix)]
mod platform {
    pub const O_RDONLY: i32 = 0;
    pub const O_WRONLY: i32 = 1;
    pub const O_RDWR: i32 = 2;
    pub const O_CREAT: i32 = 64;
    pub const O_TRUNC: i32 = 512;
    pub const O_APPEND: i32 = 1024;

    pub fn open_file(path: *const u8, flags: i32, mode: i32) -> i32 {
        unsafe { libc::open(path as *const libc::c_char, flags, mode as libc::c_int) }
    }

    pub fn read_fd(fd: i32, buf: *mut u8, count: i64) -> i64 {
        unsafe { libc::read(fd, buf as *mut libc::c_void, count as usize) as i64 }
    }

    pub fn write_fd(fd: i64, buf: *const u8, count: i64) -> i64 {
        unsafe { libc::write(fd as i32, buf as *const libc::c_void, count as usize) as i64 }
    }

    pub fn close_fd(fd: i32) -> i32 {
        unsafe { libc::close(fd) }
    }
}

#[cfg(windows)]
mod platform {
    // Placeholder constants — exact values don't matter since fns return -1
    pub const O_RDONLY: i32 = 0;
    pub const O_WRONLY: i32 = 1;
    pub const O_RDWR: i32 = 2;
    pub const O_CREAT: i32 = 64;
    pub const O_TRUNC: i32 = 512;
    pub const O_APPEND: i32 = 1024;

    // Windows implementation — placeholder for Phase 7 Windows port
    pub fn open_file(_path: *const u8, _flags: i32, _mode: i32) -> i32 {
        -1
    }
    pub fn read_fd(_fd: i32, _buf: *mut u8, _count: i64) -> i64 {
        -1
    }
    pub fn write_fd(_fd: i64, _buf: *const u8, _count: i64) -> i64 {
        -1
    }
    pub fn close_fd(_fd: i32) -> i32 {
        -1
    }
}

fn mode_from_string(mode: *const u8) -> i32 {
    if mode.is_null() {
        return platform::O_RDONLY;
    }
    let c = unsafe { *mode };
    match c {
        b'r' => {
            let c2 = unsafe { *mode.add(1) };
            if c2 == b'+' {
                platform::O_RDWR
            } else {
                platform::O_RDONLY
            }
        }
        b'w' => {
            let c2 = unsafe { *mode.add(1) };
            if c2 == b'+' {
                platform::O_RDWR | platform::O_CREAT | platform::O_TRUNC
            } else {
                platform::O_WRONLY | platform::O_CREAT | platform::O_TRUNC
            }
        }
        b'a' => {
            let c2 = unsafe { *mode.add(1) };
            if c2 == b'+' {
                platform::O_RDWR | platform::O_CREAT | platform::O_APPEND
            } else {
                platform::O_WRONLY | platform::O_CREAT | platform::O_APPEND
            }
        }
        _ => platform::O_RDONLY,
    }
}

/// Open a file. Returns fd (>=0) or -1 on error.
#[unsafe(no_mangle)]
/// # Safety
/// `path` and `mode` must point to readable NUL-terminated strings.
pub unsafe extern "C" fn by_open(path: *const u8, mode: *const u8) -> i32 {
    if path.is_null() {
        return -1;
    }
    let flags = mode_from_string(mode);
    platform::open_file(path, flags, 0o644)
}

/// Read from a file descriptor into a heap-allocated null-terminated string.
/// Returns pointer to the string. Caller must free with by_free.
/// On error, returns null pointer.
#[unsafe(no_mangle)]
pub extern "C" fn by_read_str(fd: i32, count: i32) -> *mut u8 {
    if count <= 0 {
        return empty_read_result();
    }
    let Some(allocation_size) = (count as i64).checked_add(1) else {
        return std::ptr::null_mut();
    };
    let ptr = crate::by_alloc(allocation_size);
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    let n = platform::read_fd(fd, ptr, count as i64);
    if n < 0 {
        crate::memory::free_owned(ptr);
        return empty_read_result();
    }
    unsafe {
        *ptr.add(n as usize) = 0;
    }
    ptr
}

fn empty_read_result() -> *mut u8 {
    let ptr = crate::by_alloc(1);
    if !ptr.is_null() {
        unsafe { *ptr = 0 };
    }
    ptr
}

/// Write a null-terminated string to a file descriptor.
/// Uses C strlen to determine length. Returns bytes written or -1 on error.
///
/// # Safety
/// For non-null `buf`, it must point to a readable allocation containing a
/// NUL terminator.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_write_str(fd: i32, buf: *const u8) -> i32 {
    if buf.is_null() {
        return -1;
    }
    let mut len: i64 = 0;
    while unsafe { *buf.add(len as usize) } != 0 {
        len += 1;
    }
    let result = platform::write_fd(fd as i64, buf, len);
    result as i32
}

/// Close a file descriptor. Returns 0 on success, -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn by_close(fd: i32) -> i32 {
    platform::close_fd(fd)
}

/// Sleep for a given number of milliseconds.
#[unsafe(no_mangle)]
pub extern "C" fn by_sleep(ms: i32) {
    if ms <= 0 {
        return;
    }
    std::thread::sleep(std::time::Duration::from_millis(ms as u64));
}

/// Get current time in milliseconds since epoch.
#[unsafe(no_mangle)]
pub extern "C" fn by_now() -> i64 {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => d.as_millis() as i64,
        Err(_) => -1,
    }
}

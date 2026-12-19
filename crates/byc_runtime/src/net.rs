#![deny(clippy::not_unsafe_ptr_arg_deref)]

// ─── Platform-specific socket operations ────────────────────

#[cfg(unix)]
mod platform {
    use std::ffi::c_void;

    pub fn tcp_listen(port: i32) -> i32 {
        if !(0..=u16::MAX as i32).contains(&port) {
            return -1;
        }
        unsafe {
            let fd = libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0);
            if fd < 0 {
                return -1;
            }

            let optval: i32 = 1;
            libc::setsockopt(
                fd,
                libc::SOL_SOCKET,
                libc::SO_REUSEADDR,
                &optval as *const i32 as *const c_void,
                std::mem::size_of::<i32>() as u32,
            );

            let mut addr: libc::sockaddr_in = std::mem::zeroed();
            addr.sin_family = libc::AF_INET as libc::sa_family_t;
            #[cfg(any(
                target_os = "macos",
                target_os = "ios",
                target_os = "freebsd",
                target_os = "netbsd",
                target_os = "openbsd",
                target_os = "dragonfly"
            ))]
            {
                addr.sin_len = std::mem::size_of::<libc::sockaddr_in>() as u8;
            }
            addr.sin_port = (port as u16).to_be();
            addr.sin_addr.s_addr = 0;

            let bind_result = libc::bind(
                fd,
                &addr as *const libc::sockaddr_in as *const libc::sockaddr,
                std::mem::size_of::<libc::sockaddr_in>() as u32,
            );
            if bind_result < 0 {
                libc::close(fd);
                return -1;
            }

            let listen_result = libc::listen(fd, 128);
            if listen_result < 0 {
                libc::close(fd);
                return -1;
            }
            fd
        }
    }

    pub fn tcp_accept(fd: i32) -> i32 {
        unsafe {
            let mut addr: libc::sockaddr_in = std::mem::zeroed();
            let mut addrlen: libc::socklen_t =
                std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t;
            libc::accept(
                fd,
                &mut addr as *mut libc::sockaddr_in as *mut libc::sockaddr,
                &mut addrlen,
            )
        }
    }

    pub fn tcp_read(fd: i32, buf: *mut u8, count: usize) -> isize {
        unsafe { libc::read(fd, buf as *mut c_void, count) }
    }

    pub fn tcp_write(fd: i32, buf: *const u8, len: usize) -> isize {
        unsafe { libc::write(fd, buf as *const c_void, len) }
    }

    pub fn tcp_close(fd: i32) -> i32 {
        unsafe { libc::close(fd) }
    }
}

#[cfg(windows)]
mod platform {
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::Mutex;

    struct HandleEntry {
        listener: Option<TcpListener>,
        stream: Option<Mutex<TcpStream>>,
    }

    static HANDLES: std::sync::OnceLock<Mutex<HashMap<i32, HandleEntry>>> =
        std::sync::OnceLock::new();
    static NEXT_HANDLE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);

    fn handles() -> &'static Mutex<HashMap<i32, HandleEntry>> {
        HANDLES.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub fn tcp_listen(port: i32) -> i32 {
        let addr = format!("0.0.0.0:{}", port);
        match TcpListener::bind(&addr) {
            Ok(listener) => {
                let handle = NEXT_HANDLE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let mut map = handles()
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                map.insert(
                    handle,
                    HandleEntry {
                        listener: Some(listener),
                        stream: None,
                    },
                );
                handle
            }
            Err(_) => -1,
        }
    }

    pub fn tcp_accept(fd: i32) -> i32 {
        // Remove listener from table to avoid blocking while holding the lock
        let listener = {
            let mut map = handles()
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            map.remove(&fd).and_then(|entry| entry.listener)
        };

        match listener {
            Some(listener) => match listener.accept() {
                Ok((stream, _)) => {
                    let new_handle = NEXT_HANDLE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let mut map = handles()
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    map.insert(
                        fd,
                        HandleEntry {
                            listener: Some(listener),
                            stream: None,
                        },
                    );
                    map.insert(
                        new_handle,
                        HandleEntry {
                            listener: None,
                            stream: Some(Mutex::new(stream)),
                        },
                    );
                    new_handle
                }
                Err(_) => {
                    let mut map = handles()
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    map.insert(
                        fd,
                        HandleEntry {
                            listener: Some(listener),
                            stream: None,
                        },
                    );
                    -1
                }
            },
            None => -1,
        }
    }

    pub fn tcp_read(fd: i32, buf: *mut u8, count: usize) -> isize {
        let map = handles()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match map.get(&fd) {
            Some(entry) => match &entry.stream {
                Some(stream_mutex) => {
                    let mut stream = stream_mutex
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let slice = unsafe { std::slice::from_raw_parts_mut(buf, count) };
                    stream.read(slice).unwrap_or(0) as isize
                }
                None => -1,
            },
            None => -1,
        }
    }

    pub fn tcp_write(fd: i32, buf: *const u8, len: usize) -> isize {
        let map = handles()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match map.get(&fd) {
            Some(entry) => match &entry.stream {
                Some(stream_mutex) => {
                    let mut stream = stream_mutex
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    let slice = unsafe { std::slice::from_raw_parts(buf, len) };
                    stream.write(slice).unwrap_or(0) as isize
                }
                None => -1,
            },
            None => -1,
        }
    }

    pub fn tcp_close(fd: i32) -> i32 {
        let mut map = handles()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if map.remove(&fd).is_some() { 0 } else { -1 }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn by_tcp_listen(port: i32) -> i32 {
    platform::tcp_listen(port)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_tcp_accept(fd: i32) -> i32 {
    platform::tcp_accept(fd)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_tcp_read(fd: i32, count: i32) -> *mut u8 {
    if fd < 0 || count <= 0 {
        return std::ptr::null_mut();
    }
    let Some(buffer_size) = (count as usize).checked_add(1) else {
        return std::ptr::null_mut();
    };
    let buf = crate::by_alloc(buffer_size as i64);
    if buf.is_null() {
        return std::ptr::null_mut();
    }
    let n = platform::tcp_read(fd, buf, count as usize);
    if n <= 0 {
        crate::memory::free_owned(buf);
        return std::ptr::null_mut();
    }
    unsafe {
        *buf.add(n as usize) = 0;
    }
    buf
}

#[unsafe(no_mangle)]
/// # Safety
/// For positive `len`, `buf` must point to at least `len` readable bytes.
pub unsafe extern "C" fn by_tcp_write(fd: i32, buf: *const u8, len: i32) -> i32 {
    if fd < 0 || buf.is_null() || len <= 0 {
        return -1;
    }
    platform::tcp_write(fd, buf, len as usize) as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn by_tcp_close(fd: i32) -> i32 {
    platform::tcp_close(fd)
}

// ─── Memory access (cross-platform) ─────────────────────────

/// Read an i32 value from a memory address.
///
/// # Safety
/// `ptr` must be null or point to at least four readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_i32(ptr: *const u8) -> i32 {
    if ptr.is_null() {
        return 0;
    }
    unsafe { std::ptr::read_unaligned(ptr.cast::<i32>()) }
}

/// Read an i8 value from memory.
///
/// # Safety
/// `ptr` must be null or point to one readable byte.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_i8(ptr: *const u8) -> i8 {
    if ptr.is_null() {
        return 0;
    }
    unsafe { std::ptr::read_unaligned(ptr.cast::<i8>()) }
}

/// Read an i16 value from memory.
///
/// # Safety
/// `ptr` must be null or point to two readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_i16(ptr: *const u8) -> i16 {
    if ptr.is_null() {
        return 0;
    }
    unsafe { std::ptr::read_unaligned(ptr.cast::<i16>()) }
}

/// Read an i64 value from a memory address.
///
/// # Safety
/// `ptr` must be null or point to at least eight readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_i64(ptr: *const u8) -> i64 {
    if ptr.is_null() {
        return 0;
    }
    unsafe { std::ptr::read_unaligned(ptr.cast::<i64>()) }
}

/// Read an f64 value from a memory address.
///
/// # Safety
/// `ptr` must be null or point to at least eight readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_f64(ptr: *const u8) -> f64 {
    if ptr.is_null() {
        return 0.0;
    }
    unsafe { std::ptr::read_unaligned(ptr.cast::<f64>()) }
}

/// Read an f32 value from memory.
///
/// # Safety
/// `ptr` must be null or point to four readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_f32(ptr: *const u8) -> f32 {
    if ptr.is_null() {
        return 0.0;
    }
    unsafe { std::ptr::read_unaligned(ptr.cast::<f32>()) }
}

/// Read a pointer value from a memory address.
///
/// # Safety
/// `ptr` must be null or point to at least `size_of::<*mut u8>()` readable
/// bytes containing a valid pointer representation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_read_ptr(ptr: *const u8) -> *mut u8 {
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    unsafe { std::ptr::read_unaligned(ptr.cast::<*mut u8>()) }
}

/// Write i32 to memory.
///
/// # Safety
/// `ptr` must be null or point to at least four writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_i32(ptr: *mut u8, val: i32) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        std::ptr::write_unaligned(ptr.cast::<i32>(), val);
    }
}

/// Write i8 to memory.
///
/// # Safety
/// `ptr` must be null or point to one writable byte.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_i8(ptr: *mut u8, val: i8) {
    if ptr.is_null() {
        return;
    }
    unsafe { std::ptr::write_unaligned(ptr.cast::<i8>(), val) };
}

/// Write i16 to memory.
///
/// # Safety
/// `ptr` must be null or point to two writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_i16(ptr: *mut u8, val: i16) {
    if ptr.is_null() {
        return;
    }
    unsafe { std::ptr::write_unaligned(ptr.cast::<i16>(), val) };
}

/// Write i64 to memory.
///
/// # Safety
/// `ptr` must be null or point to at least eight writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_i64(ptr: *mut u8, val: i64) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        std::ptr::write_unaligned(ptr.cast::<i64>(), val);
    }
}

/// Write f64 to memory.
///
/// # Safety
/// `ptr` must be null or point to at least eight writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_f64(ptr: *mut u8, val: f64) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        std::ptr::write_unaligned(ptr.cast::<f64>(), val);
    }
}

/// Write f32 to memory.
///
/// # Safety
/// `ptr` must be null or point to four writable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_f32(ptr: *mut u8, val: f32) {
    if ptr.is_null() {
        return;
    }
    unsafe { std::ptr::write_unaligned(ptr.cast::<f32>(), val) };
}

/// Write pointer to memory.
///
/// # Safety
/// `ptr` must be null or point to at least `size_of::<*mut u8>()` writable
/// bytes. The storage must be suitable for retaining the pointer value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ptr_write_ptr(ptr: *mut u8, val: *mut u8) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        std::ptr::write_unaligned(ptr.cast::<*mut u8>(), val);
    }
}

// ─── Crypto & encoding (cross-platform) ─────────────────────

/// SHA-1 hash of a NUL-terminated byte string. Returns a runtime-owned,
/// NUL-terminated 20-byte digest buffer, or null on invalid input/allocation
/// failure. Release the returned pointer with `by_free`.
///
/// # Safety
/// A non-null `data` must point to a readable allocation containing a NUL
/// terminator.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_sha1(data: *const u8) -> *mut u8 {
    if data.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: non-null `data` is a readable NUL-terminated string per this
    // function's safety contract.
    let len = unsafe { crate::by_strlen(data) };
    let data_slice = unsafe { std::slice::from_raw_parts(data, len as usize) };
    let hash = ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, data_slice);
    let hash_bytes = hash.as_ref();
    let out_len = hash_bytes.len();
    let buf = crate::by_alloc((out_len + 1) as i64);
    if buf.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(hash_bytes.as_ptr(), buf, out_len);
        *buf.add(out_len) = 0;
    }
    buf
}

/// Base64-encode a NUL-terminated byte string. Returns a runtime-owned,
/// NUL-terminated string, or null on invalid input/allocation failure. Release
/// the returned pointer with `by_free`.
///
/// # Safety
/// A non-null `data` must point to a readable allocation containing a NUL
/// terminator.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_base64_encode(data: *const u8) -> *mut u8 {
    if data.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: non-null `data` is a readable NUL-terminated string per this
    // function's safety contract.
    let data_len = unsafe { crate::by_strlen(data) };
    let data_slice = unsafe { std::slice::from_raw_parts(data, data_len as usize) };
    use base64::Engine;
    let encoded = base64::engine::general_purpose::STANDARD.encode(data_slice);
    let bytes = encoded.as_bytes();
    let len = bytes.len();
    let buf = crate::by_alloc((len + 1) as i64);
    if buf.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf, len);
        *buf.add(len) = 0;
    }
    buf
}

/// Perform WebSocket server-side upgrade handshake.
/// `key` is the Sec-WebSocket-Key header value (null-terminated).
/// Returns accept value as heap-allocated string, or null on error.
///
/// # Safety
/// A non-null `key` must point to a readable allocation containing a NUL
/// terminator.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ws_accept(key: *const u8) -> *mut u8 {
    if key.is_null() {
        return std::ptr::null_mut();
    }
    let key_str = unsafe { std::ffi::CStr::from_ptr(key.cast()) }
        .to_str()
        .unwrap_or("");
    let concat = format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", key_str);
    let hash = ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, concat.as_bytes());
    use base64::Engine;
    let encoded = base64::engine::general_purpose::STANDARD.encode(hash.as_ref());
    let bytes = encoded.as_bytes();
    let len = bytes.len();
    let buf = crate::by_alloc((len + 1) as i64);
    if buf.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf, len);
        *buf.add(len) = 0;
    }
    buf
}

/// Read a WebSocket frame from a socket.
/// Returns a heap-allocated WsFrame struct (8 bytes: opcode + payload_len + payload_ptr),
/// or null on error.
/// Caller must by_free the returned struct.
#[unsafe(no_mangle)]
pub extern "C" fn by_ws_read_frame(fd: i32) -> *mut u8 {
    fn read_all(fd: i32, buf: &mut [u8]) -> bool {
        platform::tcp_read(fd, buf.as_mut_ptr(), buf.len()) == buf.len() as isize
    }

    // Read first 2 bytes
    let mut header = [0u8; 2];
    if !read_all(fd, &mut header) {
        return std::ptr::null_mut();
    }

    let fin = (header[0] & 0x80) != 0;
    let opcode = header[0] & 0x0F;
    let masked = (header[1] & 0x80) != 0;
    let mut payload_len = (header[1] & 0x7F) as u64;

    // Extended payload length
    if payload_len == 126 {
        let mut ext = [0u8; 2];
        if !read_all(fd, &mut ext) {
            return std::ptr::null_mut();
        }
        payload_len = u16::from_be_bytes(ext) as u64;
    } else if payload_len == 127 {
        let mut ext = [0u8; 8];
        if !read_all(fd, &mut ext) {
            return std::ptr::null_mut();
        }
        payload_len = u64::from_be_bytes(ext);
    }

    // Read mask key if present
    let mask_key = if masked {
        let mut mask_bytes = [0u8; 4];
        if !read_all(fd, &mut mask_bytes) {
            return std::ptr::null_mut();
        }
        u32::from_be_bytes(mask_bytes)
    } else {
        0
    };

    // Read payload
    let payload_size = payload_len as usize;
    let payload_buf = crate::by_alloc((payload_size + 1) as i64);
    if payload_buf.is_null() {
        return std::ptr::null_mut();
    }
    if payload_size > 0 {
        let n = platform::tcp_read(fd, payload_buf, payload_size);
        if n as usize != payload_size {
            crate::memory::free_owned(payload_buf);
            return std::ptr::null_mut();
        }
        // Unmask if needed
        if masked {
            for i in 0..payload_size {
                let key_byte = ((mask_key >> (24 - (i % 4) * 8)) & 0xFF) as u8;
                unsafe {
                    *payload_buf.add(i) ^= key_byte;
                }
            }
        }
    }
    unsafe {
        *payload_buf.add(payload_size) = 0;
    }

    // Allocate WsFrame struct: [opcode: i32, fin: i32, payload_len: i32, payload: ptr]
    let frame = crate::by_alloc(32) as *mut i32;
    if frame.is_null() {
        crate::memory::free_owned(payload_buf);
        return std::ptr::null_mut();
    }
    unsafe {
        *frame = opcode as i32;
        *frame.add(1) = if fin { 1 } else { 0 };
        *frame.add(2) = payload_size as i32;
        *(frame.add(3) as *mut *mut u8) = payload_buf;
    }
    frame as *mut u8
}

/// Send a WebSocket frame.
/// Returns bytes written or -1 on error.
///
/// # Safety
/// For positive `payload_len`, `payload` must point to at least that many
/// readable bytes. `fd` must be a live writable connection during the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_ws_send_frame(
    fd: i32,
    opcode: i32,
    payload: *const u8,
    payload_len: i32,
) -> i32 {
    if fd < 0 || !valid_ws_payload(payload, payload_len) {
        return -1;
    }
    let plen = payload_len as usize;
    let mut header_buf: Vec<u8> = Vec::new();
    header_buf.push(0x80 | (opcode as u8));
    if plen < 126 {
        header_buf.push(plen as u8);
    } else if plen < 65536 {
        header_buf.push(126);
        header_buf.extend_from_slice(&(plen as u16).to_be_bytes());
    } else {
        header_buf.push(127);
        header_buf.extend_from_slice(&(plen as u64).to_be_bytes());
    }

    // Write header + payload
    let n = platform::tcp_write(fd, header_buf.as_ptr(), header_buf.len());
    if n < 0 {
        return -1;
    }
    let mut written = n as i32;
    if plen > 0 && !payload.is_null() {
        let n2 = platform::tcp_write(fd, payload, plen);
        if n2 < 0 {
            return -1;
        }
        written += n2 as i32;
    }
    written
}

fn valid_ws_payload(payload: *const u8, payload_len: i32) -> bool {
    payload_len >= 0 && (payload_len == 0 || !payload.is_null())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tcp_listener_binds_an_ephemeral_port_and_closes() {
        let listener = by_tcp_listen(0);
        if listener < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::PermissionDenied {
                eprintln!("skipping TCP bind assertion: local sockets are denied by the sandbox");
                return;
            }
            panic!("ephemeral TCP listen failed: {error}");
        }
        assert_eq!(by_tcp_close(listener), 0);
        assert_eq!(by_tcp_close(listener), -1);
    }

    #[test]
    fn tcp_api_rejects_invalid_descriptors_and_port_ranges() {
        assert_eq!(by_tcp_listen(-1), -1);
        assert_eq!(by_tcp_listen(u16::MAX as i32 + 1), -1);
        assert_eq!(by_tcp_accept(-1), -1);
        assert!(by_tcp_read(-1, 16).is_null());
        // SAFETY: the pointer addresses four static readable bytes; the
        // invalid descriptor is rejected by the OS without accessing memory.
        assert_eq!(
            unsafe { by_tcp_write(-1, c"data".as_ptr() as *const u8, 4) },
            -1
        );
        assert_eq!(by_tcp_close(-1), -1);
    }

    #[test]
    fn raw_memory_helpers_support_unaligned_access() {
        let mut bytes = [0_u8; 24];
        // SAFETY: the selected byte ranges are within the initialized array.
        unsafe {
            by_ptr_write_i8(bytes.as_mut_ptr().add(1), -100);
            assert_eq!(by_ptr_read_i8(bytes.as_ptr().add(1)), -100);

            by_ptr_write_i16(bytes.as_mut_ptr().add(3), -12_345);
            assert_eq!(by_ptr_read_i16(bytes.as_ptr().add(3)), -12_345);

            by_ptr_write_i32(bytes.as_mut_ptr().add(1), 0x1234_5678);
            assert_eq!(by_ptr_read_i32(bytes.as_ptr().add(1)), 0x1234_5678);

            by_ptr_write_i64(bytes.as_mut_ptr().add(3), 0x1234_5678_9abc_def0);
            assert_eq!(
                by_ptr_read_i64(bytes.as_ptr().add(3)),
                0x1234_5678_9abc_def0
            );

            by_ptr_write_f64(bytes.as_mut_ptr().add(5), -123.625);
            assert_eq!(by_ptr_read_f64(bytes.as_ptr().add(5)), -123.625);

            by_ptr_write_f32(bytes.as_mut_ptr().add(9), 3.125);
            assert_eq!(by_ptr_read_f32(bytes.as_ptr().add(9)), 3.125);

            let value = bytes.as_mut_ptr();
            by_ptr_write_ptr(bytes.as_mut_ptr().add(5), value);
            assert_eq!(by_ptr_read_ptr(bytes.as_ptr().add(5)), value);
        }
    }

    #[test]
    fn websocket_payload_validation_rejects_negative_lengths_and_missing_data() {
        assert!(!valid_ws_payload(std::ptr::null(), -1));
        assert!(!valid_ws_payload(std::ptr::null(), 1));
        assert!(valid_ws_payload(std::ptr::null(), 0));
        assert!(valid_ws_payload(c"x".as_ptr() as *const u8, 1));
    }
}

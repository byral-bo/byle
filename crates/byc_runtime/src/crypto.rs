#![deny(clippy::not_unsafe_ptr_arg_deref)]

//! Cryptographic primitives backed by `ring` on every supported target.

use ring::rand::SecureRandom;

/// Compute SHA-256 into the caller-provided 32-byte output buffer.
/// Returns `out`, or null when the arguments are invalid.
///
/// # Safety
/// When `len` is positive, `data` must be readable for `len` bytes. For a
/// non-null `out`, it must be writable for at least 32 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_sha256(data: *const u8, len: i32, out: *mut u8) -> *mut u8 {
    if out.is_null() || len < 0 || (len > 0 && data.is_null()) {
        return std::ptr::null_mut();
    }

    let input = if len == 0 {
        &[]
    } else {
        unsafe { std::slice::from_raw_parts(data, len as usize) }
    };
    let digest = ring::digest::digest(&ring::digest::SHA256, input);
    unsafe { std::ptr::copy_nonoverlapping(digest.as_ref().as_ptr(), out, digest.as_ref().len()) };
    out
}

/// Fill a caller-owned buffer with bytes from the operating system CSPRNG.
/// Returns zero on success and -1 for invalid input or entropy-source failure.
///
/// # Safety
/// When `count` is positive, `buf` must be writable for `count` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn by_random_bytes(buf: *mut u8, count: i64) -> i32 {
    if count < 0 || (count > 0 && buf.is_null()) {
        return -1;
    }
    if count == 0 {
        return 0;
    }
    let Ok(count) = usize::try_from(count) else {
        return -1;
    };
    let output = unsafe { std::slice::from_raw_parts_mut(buf, count) };
    match ring::rand::SystemRandom::new().fill(output) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn sha256_matches_the_standard_abc_vector_and_accepts_empty_input() {
        // Input is a live NUL-terminated CString; output always has 32 bytes.
        unsafe {
            let input = CString::new("abc").unwrap();
            let mut output = [0_u8; 32];
            assert_eq!(
                by_sha256(input.as_ptr().cast(), 3, output.as_mut_ptr()),
                output.as_mut_ptr()
            );
            let hex: String = output.iter().map(|byte| format!("{byte:02x}")).collect();
            assert_eq!(
                hex,
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            );
            assert!(!by_sha256(std::ptr::null(), 0, output.as_mut_ptr()).is_null());
        }
    }

    #[test]
    fn sha256_rejects_invalid_ffi_arguments() {
        // Invalid arguments are rejected before any pointed-to memory is read
        // or written.
        unsafe {
            let mut output = [0_u8; 32];
            assert!(by_sha256(std::ptr::null(), 1, output.as_mut_ptr()).is_null());
            assert!(by_sha256(std::ptr::null(), -1, output.as_mut_ptr()).is_null());
            assert!(by_sha256(std::ptr::null(), 0, std::ptr::null_mut()).is_null());
        }
    }

    #[test]
    fn random_bytes_validates_arguments_and_fills_a_buffer() {
        // The valid output is a live array sized to count; invalid pointers and
        // counts are checked before access.
        unsafe {
            let mut output = [0_u8; 32];
            assert_eq!(by_random_bytes(output.as_mut_ptr(), output.len() as i64), 0);
            assert_eq!(by_random_bytes(std::ptr::null_mut(), 0), 0);
            assert_eq!(by_random_bytes(std::ptr::null_mut(), 8), -1);
            assert_eq!(by_random_bytes(output.as_mut_ptr(), -1), -1);
        }
    }
}

use std::time::Duration;

/// Create a duration from seconds.
#[unsafe(no_mangle)]
pub extern "C" fn by_duration_from_secs(secs: i64) -> i64 {
    let d = Duration::from_secs(if secs < 0 { 0 } else { secs as u64 });
    Box::into_raw(Box::new(d)) as i64
}

/// Create a duration from milliseconds.
#[unsafe(no_mangle)]
pub extern "C" fn by_duration_from_millis(ms: i64) -> i64 {
    let d = Duration::from_millis(if ms < 0 { 0 } else { ms as u64 });
    Box::into_raw(Box::new(d)) as i64
}

/// Create a duration from hours.
#[unsafe(no_mangle)]
pub extern "C" fn by_duration_from_hours(hours: i64) -> i64 {
    let secs = if hours < 0 {
        0
    } else {
        (hours as u64).saturating_mul(3600)
    };
    let d = Duration::from_secs(secs);
    Box::into_raw(Box::new(d)) as i64
}

/// Create a duration from days.
#[unsafe(no_mangle)]
pub extern "C" fn by_duration_from_days(days: i64) -> i64 {
    let secs = if days < 0 {
        0
    } else {
        (days as u64).saturating_mul(86400)
    };
    let d = Duration::from_secs(secs);
    Box::into_raw(Box::new(d)) as i64
}

/// Format duration as human-readable string.
/// Returns heap-allocated C string, caller must free with by_free.
#[unsafe(no_mangle)]
pub extern "C" fn by_duration_to_str(ptr: i64) -> *mut u8 {
    if ptr == 0 {
        return std::ptr::null_mut();
    }
    let d = unsafe { &*(ptr as *const Duration) };
    let total_secs = d.as_secs();
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;
    let s = if hours > 0 {
        format!("{}h {}m {}s", hours, minutes, seconds)
    } else if minutes > 0 {
        format!("{}m {}s", minutes, seconds)
    } else {
        format!("{}s", seconds)
    };
    let bytes = s.as_bytes();
    let out = crate::by_alloc((bytes.len() + 1) as i64);
    if out.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
        *out.add(bytes.len()) = 0;
    }
    out
}

/// Free a duration object.
#[unsafe(no_mangle)]
pub extern "C" fn by_duration_free(ptr: i64) {
    if ptr != 0 {
        unsafe {
            drop(Box::from_raw(ptr as *mut Duration));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    fn formatted_duration(handle: i64) -> String {
        let output = by_duration_to_str(handle);
        assert!(!output.is_null());
        let value = unsafe { CStr::from_ptr(output.cast()) }
            .to_str()
            .unwrap()
            .to_owned();
        unsafe { crate::by_free(output.cast()) };
        by_duration_free(handle);
        value
    }

    #[test]
    fn duration_constructors_format_and_release_handles() {
        assert_eq!(formatted_duration(by_duration_from_secs(3661)), "1h 1m 1s");
        assert_eq!(formatted_duration(by_duration_from_millis(59_999)), "59s");
        assert_eq!(formatted_duration(by_duration_from_hours(2)), "2h 0m 0s");
        assert_eq!(formatted_duration(by_duration_from_days(1)), "24h 0m 0s");

        for handle in [
            by_duration_from_secs(-1),
            by_duration_from_millis(-1),
            by_duration_from_hours(-1),
            by_duration_from_days(-1),
        ] {
            assert_eq!(formatted_duration(handle), "0s");
        }
    }

    #[test]
    fn large_hour_and_day_values_saturate_instead_of_overflowing() {
        let max_hours = by_duration_from_hours(i64::MAX);
        let max_days = by_duration_from_days(i64::MAX);

        let hours = formatted_duration(max_hours);
        let days = formatted_duration(max_days);
        assert_eq!(hours, days);
        assert_eq!(hours, "5124095576030431h 0m 15s");
        assert!(by_duration_to_str(0).is_null());
    }
}

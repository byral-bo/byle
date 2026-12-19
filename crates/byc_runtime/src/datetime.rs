use time::{Date, Month, OffsetDateTime, PrimitiveDateTime, Time, format_description};

fn datetime_from_millis(ms: i64) -> Option<OffsetDateTime> {
    // `-1` is the public error sentinel used by the Byle wrapper.
    if ms == -1 {
        return None;
    }
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms).checked_mul(1_000_000)?).ok()
}

fn timestamp_millis_from_nanos(nanos: i128) -> i64 {
    i64::try_from(nanos / 1_000_000).unwrap_or(-1)
}

fn format_allocated(
    value: &impl time::formatting::Formattable,
    date_time: OffsetDateTime,
) -> *mut u8 {
    let Ok(bytes) = date_time.format(value) else {
        return std::ptr::null_mut();
    };
    let bytes = bytes.as_bytes();
    let ptr = crate::by_alloc((bytes.len() + 1) as i64);
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
        *ptr.add(bytes.len()) = 0;
    }
    ptr
}

/// Get current UTC timestamp in milliseconds since epoch.
#[unsafe(no_mangle)]
pub extern "C" fn by_datetime_now() -> i64 {
    timestamp_millis_from_nanos(OffsetDateTime::now_utc().unix_timestamp_nanos())
}

/// Parse RFC 3339 or timezone-free ISO datetime strings (assumed UTC).
#[unsafe(no_mangle)]
pub extern "C" fn by_datetime_parse(ptr: *const u8) -> i64 {
    if ptr.is_null() {
        return -1;
    }
    let text = unsafe { std::ffi::CStr::from_ptr(ptr.cast()) };
    let Ok(text) = text.to_str() else {
        return -1;
    };
    let text = text.trim();
    if let Ok(date_time) =
        OffsetDateTime::parse(text, &time::format_description::well_known::Rfc3339)
    {
        return timestamp_millis_from_nanos(date_time.unix_timestamp_nanos());
    }
    for pattern in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%d %H:%M:%S"] {
        let Ok(format) = format_description::parse_strftime_borrowed(pattern) else {
            continue;
        };
        if let Ok(date_time) = PrimitiveDateTime::parse(text, &format) {
            return timestamp_millis_from_nanos(date_time.assume_utc().unix_timestamp_nanos());
        }
    }
    -1
}

/// Format a datetime (ms since epoch) with a strftime format. Returns a heap string.
#[unsafe(no_mangle)]
pub extern "C" fn by_datetime_format(ms: i64, fmt: *const u8) -> *mut u8 {
    if fmt.is_null() {
        return std::ptr::null_mut();
    }
    let fmt = unsafe { std::ffi::CStr::from_ptr(fmt.cast()) };
    let Ok(fmt) = fmt.to_str() else {
        return std::ptr::null_mut();
    };
    let (Some(date_time), Ok(format)) = (
        datetime_from_millis(ms),
        format_description::parse_strftime_borrowed(fmt),
    ) else {
        return std::ptr::null_mut();
    };
    format_allocated(&format, date_time)
}

macro_rules! datetime_component {
    ($name:ident, $method:ident) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn $name(ms: i64) -> i32 {
            datetime_from_millis(ms)
                .map(|date_time| date_time.$method() as i32)
                .unwrap_or(-1)
        }
    };
}

datetime_component!(by_datetime_year, year);
datetime_component!(by_datetime_month, month);
datetime_component!(by_datetime_day, day);
datetime_component!(by_datetime_hour, hour);
datetime_component!(by_datetime_minute, minute);
datetime_component!(by_datetime_second, second);

#[unsafe(no_mangle)]
pub extern "C" fn by_datetime_add_days(ms: i64, days: i32) -> i64 {
    datetime_from_millis(ms)
        .and_then(|date_time| date_time.checked_add(time::Duration::days(days as i64)))
        .map(|date_time| (date_time.unix_timestamp_nanos() / 1_000_000) as i64)
        .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_datetime_add_hours(ms: i64, hours: i32) -> i64 {
    datetime_from_millis(ms)
        .and_then(|date_time| date_time.checked_add(time::Duration::hours(hours as i64)))
        .map(|date_time| (date_time.unix_timestamp_nanos() / 1_000_000) as i64)
        .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_datetime_diff(ms1: i64, ms2: i64) -> i64 {
    if ms1 == -1 || ms2 == -1 {
        return -1;
    }
    ms1.saturating_sub(ms2)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_datetime_from_ymdhms(
    year: i32,
    month: i32,
    day: i32,
    hour: i32,
    min: i32,
    sec: i32,
) -> i64 {
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&min)
        || !(0..=59).contains(&sec)
    {
        return -1;
    }
    let (Ok(month), Ok(time)) = (
        Month::try_from(month as u8),
        Time::from_hms(hour as u8, min as u8, sec as u8),
    ) else {
        return -1;
    };
    let Ok(date) = Date::from_calendar_date(year, month, day as u8) else {
        return -1;
    };
    PrimitiveDateTime::new(date, time)
        .assume_utc()
        .unix_timestamp_nanos()
        .checked_div(1_000_000)
        .and_then(|millis| i64::try_from(millis).ok())
        .unwrap_or(-1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    #[test]
    fn datetime_construction_parse_arithmetic_and_format_are_consistent() {
        let leap_day = by_datetime_from_ymdhms(2024, 2, 29, 12, 30, 45);
        assert!(leap_day > 0);
        assert_eq!(by_datetime_year(leap_day), 2024);
        assert_eq!(by_datetime_month(leap_day), 2);
        assert_eq!(by_datetime_day(leap_day), 29);
        assert_eq!(by_datetime_hour(leap_day), 12);
        assert_eq!(by_datetime_from_ymdhms(2023, 2, 29, 0, 0, 0), -1);
        assert_eq!(by_datetime_from_ymdhms(2024, 2, 1, 257, 0, 0), -1);
        assert_eq!(
            by_datetime_add_days(leap_day, 1),
            by_datetime_from_ymdhms(2024, 3, 1, 12, 30, 45)
        );
        assert_eq!(by_datetime_diff(leap_day, leap_day - 1), 1);
        assert_eq!(by_datetime_diff(i64::MAX, i64::MIN), i64::MAX);

        let zoned = std::ffi::CString::new("2024-02-29T12:30:45+02:00").unwrap();
        let parsed = by_datetime_parse(zoned.as_ptr().cast());
        assert_eq!(parsed, by_datetime_from_ymdhms(2024, 2, 29, 10, 30, 45));
        let naive = std::ffi::CString::new("2024-02-29 12:30:45").unwrap();
        assert_eq!(by_datetime_parse(naive.as_ptr().cast()), leap_day);
        let invalid = std::ffi::CString::new("not a datetime").unwrap();
        assert_eq!(by_datetime_parse(invalid.as_ptr().cast()), -1);
        let reserved_sentinel = std::ffi::CString::new("1969-12-31T23:59:59.999Z").unwrap();
        assert_eq!(by_datetime_parse(reserved_sentinel.as_ptr().cast()), -1);
        assert_eq!(by_datetime_year(-1), -1);
        assert_eq!(by_datetime_add_days(-1, 1), -1);
        assert_eq!(by_datetime_diff(-1, 0), -1);
        assert_eq!(by_datetime_diff(0, -1), -1);

        let fmt = std::ffi::CString::new("%Y-%m-%d %H:%M:%S").unwrap();
        let formatted = by_datetime_format(leap_day, fmt.as_ptr().cast());
        assert!(!formatted.is_null());
        assert_eq!(
            unsafe { CStr::from_ptr(formatted.cast()) }
                .to_str()
                .unwrap(),
            "2024-02-29 12:30:45"
        );
        unsafe { crate::by_free(formatted.cast()) };
    }

    #[test]
    fn timestamp_millisecond_conversion_checks_the_i64_boundary() {
        assert_eq!(
            timestamp_millis_from_nanos(i128::from(i64::MAX) * 1_000_000),
            i64::MAX
        );
        assert_eq!(
            timestamp_millis_from_nanos((i128::from(i64::MAX) + 1) * 1_000_000),
            -1
        );
        assert_eq!(
            timestamp_millis_from_nanos(i128::from(i64::MIN) * 1_000_000),
            i64::MIN
        );
    }
}

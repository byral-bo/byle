use time::{Date, Month, Time, format_description};

fn packed_date(date: Date) -> i32 {
    date.year() * 10000 + date.month() as i32 * 100 + date.day() as i32
}

fn date_from_packed(packed: i32) -> Option<Date> {
    let year = packed / 10000;
    let month = Month::try_from(((packed / 100) % 100) as u8).ok()?;
    Date::from_calendar_date(year, month, (packed % 100) as u8).ok()
}

/// Get current local date as (year, month, day) packed: year*10000 + month*100 + day.
#[unsafe(no_mangle)]
pub extern "C" fn by_date_today() -> i32 {
    time::OffsetDateTime::now_local()
        .map(|now| packed_date(now.date()))
        .unwrap_or(-1)
}

/// Create a date from year, month, day. Returns packed date or -1 on error.
#[unsafe(no_mangle)]
pub extern "C" fn by_date_from_ymd(year: i32, month: i32, day: i32) -> i32 {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return -1;
    }
    let Ok(month) = Month::try_from(month as u8) else {
        return -1;
    };
    Date::from_calendar_date(year, month, day as u8)
        .map(packed_date)
        .unwrap_or(-1)
}

/// Parse a date string (ISO: YYYY-MM-DD). Returns packed date or -1.
#[unsafe(no_mangle)]
pub extern "C" fn by_date_parse(s: *const u8) -> i32 {
    if s.is_null() {
        return -1;
    }
    let s = unsafe { std::ffi::CStr::from_ptr(s.cast()) };
    let Ok(s) = s.to_str() else {
        return -1;
    };
    let Ok(format) = format_description::parse_strftime_borrowed("%Y-%m-%d") else {
        return -1;
    };
    Date::parse(s.trim(), &format)
        .map(packed_date)
        .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_date_year(packed: i32) -> i32 {
    packed / 10000
}

#[unsafe(no_mangle)]
pub extern "C" fn by_date_month(packed: i32) -> i32 {
    (packed / 100) % 100
}

#[unsafe(no_mangle)]
pub extern "C" fn by_date_day(packed: i32) -> i32 {
    packed % 100
}

/// Day of week: 0=Mon, 1=Tue, ..., 6=Sun.
#[unsafe(no_mangle)]
pub extern "C" fn by_date_weekday(packed: i32) -> i32 {
    date_from_packed(packed)
        .map(|date| date.weekday().number_days_from_monday() as i32)
        .unwrap_or(-1)
}

/// Add days to packed date. Returns new packed date.
#[unsafe(no_mangle)]
pub extern "C" fn by_date_add_days(packed: i32, days: i32) -> i32 {
    let Some(date) = date_from_packed(packed) else {
        return -1;
    };
    date.checked_add(time::Duration::days(days as i64))
        .map(packed_date)
        .unwrap_or(-1)
}

/// Format packed date with a strftime format. Returns a heap string.
#[unsafe(no_mangle)]
pub extern "C" fn by_date_format(packed: i32, fmt: *const u8) -> *mut u8 {
    if fmt.is_null() {
        return std::ptr::null_mut();
    }
    let fmt = unsafe { std::ffi::CStr::from_ptr(fmt.cast()) };
    let Ok(fmt) = fmt.to_str() else {
        return std::ptr::null_mut();
    };
    let (Some(date), Ok(format)) = (
        date_from_packed(packed),
        format_description::parse_strftime_borrowed(fmt),
    ) else {
        return std::ptr::null_mut();
    };
    let Ok(formatted) = date.format(&format) else {
        return std::ptr::null_mut();
    };
    let bytes = formatted.as_bytes();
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

/// Create a time from hour, minute, second. Returns packed time: hh*10000 + mm*100 + ss.
#[unsafe(no_mangle)]
pub extern "C" fn by_time_from_hms(hour: i32, min: i32, sec: i32) -> i32 {
    if !(0..=23).contains(&hour) || !(0..=59).contains(&min) || !(0..=59).contains(&sec) {
        return -1;
    }
    hour * 10000 + min * 100 + sec
}

/// Get current local time as packed time.
#[unsafe(no_mangle)]
pub extern "C" fn by_time_now() -> i32 {
    time::OffsetDateTime::now_local()
        .map(|now| {
            let time = now.time();
            time.hour() as i32 * 10000 + time.minute() as i32 * 100 + time.second() as i32
        })
        .unwrap_or(-1)
}

/// Parse time string (HH:MM:SS). Returns packed time or -1.
#[unsafe(no_mangle)]
pub extern "C" fn by_time_parse(s: *const u8) -> i32 {
    if s.is_null() {
        return -1;
    }
    let s = unsafe { std::ffi::CStr::from_ptr(s.cast()) };
    let Ok(s) = s.to_str() else {
        return -1;
    };
    let Ok(format) = format_description::parse_strftime_borrowed("%H:%M:%S") else {
        return -1;
    };
    Time::parse(s.trim(), &format)
        .map(|time| time.hour() as i32 * 10000 + time.minute() as i32 * 100 + time.second() as i32)
        .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn by_time_hour(packed: i32) -> i32 {
    packed / 10000
}

#[unsafe(no_mangle)]
pub extern "C" fn by_time_minute(packed: i32) -> i32 {
    (packed / 100) % 100
}

#[unsafe(no_mangle)]
pub extern "C" fn by_time_second(packed: i32) -> i32 {
    packed % 100
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    #[test]
    fn date_operations_validate_calendar_boundaries_and_format_strftime() {
        assert_eq!(by_date_from_ymd(2024, 2, 29), 20240229);
        assert_eq!(by_date_from_ymd(2023, 2, 29), -1);
        assert_eq!(by_date_from_ymd(2024, 257, 1), -1);
        assert_eq!(by_date_weekday(20240229), 3);
        assert_eq!(by_date_add_days(20240229, 1), 20240301);
        assert_eq!(by_date_add_days(20230229, 1), -1);

        let fmt = std::ffi::CString::new("%Y-%m-%d").unwrap();
        let formatted = by_date_format(20240229, fmt.as_ptr().cast());
        assert!(!formatted.is_null());
        assert_eq!(
            unsafe { CStr::from_ptr(formatted.cast()) }
                .to_str()
                .unwrap(),
            "2024-02-29"
        );
        unsafe { crate::by_free(formatted.cast()) };
    }

    #[test]
    fn time_operations_validate_ranges_and_parse_format() {
        assert_eq!(by_time_from_hms(23, 59, 59), 235959);
        assert_eq!(by_time_from_hms(257, 0, 0), -1);
        let input = std::ffi::CString::new("08:09:10").unwrap();
        assert_eq!(by_time_parse(input.as_ptr().cast()), 80910);
        let invalid = std::ffi::CString::new("24:00:00").unwrap();
        assert_eq!(by_time_parse(invalid.as_ptr().cast()), -1);
        assert!((0..=235959).contains(&by_time_now()));
    }
}

# `std.time`

The current wrapper exposes static operations on packed integer date/time
values and UTC datetimes represented as milliseconds since the Unix epoch. It
does not expose the instance-style `date`/`datetime`/`duration` API described
in older drafts.

```by
use std.time.{Date, Time, Datetime}

fn main() i32:
    leap_day := Date.from_ymd(2024, 2, 29)
    next_day := Date.add_days(leap_day, 1)
    if Date.format(next_day, "%Y-%m-%d") != "2024-03-01":
        return 1

    clock := Time.from_hms(8, 9, 10)
    if Time.hour(clock) != 8 or Time.minute(clock) != 9:
        return 2

    epoch := Datetime.parse("1970-01-01T00:00:00Z")
    next_hour := Datetime.add_hours(epoch, 1)
    if Datetime.diff(next_hour, epoch) != 3600000:
        return 3
    return 0
```

## Current API

`Date` stores `YYYYMMDD` in an `i32`; invalid construction/parsing returns
`-1`. `Date.weekday` uses Monday `0` through Sunday `6`. `Date.today()` uses
the host's local timezone and returns `-1` if the local offset cannot be read.

`Time` stores `HHMMSS` in an `i32`; invalid construction/parsing returns `-1`.
`Time.now()` also uses local wall-clock time and returns `-1` if unavailable.

`Datetime` stores milliseconds since Unix epoch in an `i64`; `now()` returns
UTC time and `-1` if conversion is outside the representable range. Conversion
from nanoseconds checks the `i64` millisecond boundary before narrowing.
`parse()` accepts RFC 3339 timestamps with offsets and timezone-free
`YYYY-MM-DDTHH:MM:SS` or `YYYY-MM-DD HH:MM:SS` values, which are interpreted
as UTC. Invalid input returns `-1`. `Datetime.format` and `Date.format` accept
the `time` crate's strftime-compatible format subset; invalid format strings
return an empty string through the wrapper. The value `-1` is reserved as the
invalid timestamp sentinel and is rejected by component access, arithmetic and
formatting. Consequently, the exact instant `1969-12-31T23:59:59.999Z` cannot be
represented; a future API should use `i64?` to avoid reserving a valid timestamp.

`Duration` exposes `from_secs`, `from_millis`, `from_hours`, `from_days`,
`to_str` and `free`. Its current wrapper has no total-seconds/milliseconds/days
accessors. Negative inputs create a zero duration; `from_hours` and `from_days`
saturate at the largest representable `std::time::Duration` instead of
overflowing. The returned duration handle must be freed after use, including
when `to_str` returns a string that the Byle scope later releases.

See [`std/time.by`](../../std/time.by) for exact signatures and
[`tests/std_time.by`](../../tests/std_time.by) for behavioral checks covering
leap dates, invalid values, weekday, local `Date`/`Time` now calls, UTC datetime
construction and parsing with offsets, formatting, arithmetic, and every
duration constructor with explicit handle release, including saturating large
inputs. Runtime tests cover overflow behavior and cleanup for duration handles.

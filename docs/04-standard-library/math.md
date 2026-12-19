# `std.math`

`Math` is a final class with static wrappers for integer powers, integer
percentage arithmetic and fixed-point decimal helpers. This module is smaller
than a general-purpose floating-point math library; functions such as `sqrt`,
trigonometry, `lerp`, `min`, `max` and constants are not exposed by the current
wrapper.

```by
use std.math.{Math}

fn main() i32:
    if Math.pow(2, 10) != 1024:
        return 1
    if Math.add_pct(200, 10) != 220:
        return 2
    if Math.sub_pct(200, 10) != 180:
        return 3
    if Math.mul_pct(200, 10) != 20:
        return 4
    return 0
```

## Current API

| Method | Signature | Behavior |
|---|---|---|
| `Math.pow` | `(base: i64, exp: i64) -> i64` | Integer exponentiation; negative exponents return `0`; overflow wraps. |
| `Math.add_pct` | `(value: i64, percent: i64) -> i64` | `value + value * percent / 100`. |
| `Math.sub_pct` | `(value: i64, percent: i64) -> i64` | `value - value * percent / 100`. |
| `Math.mul_pct` | `(value: i64, percent: i64) -> i64` | `value * percent / 100`. |
| `Math.decimal_from_str` | `(value: &str) -> i64` | Parse fixed-point decimal with scale 100. |
| `Math.decimal_to_str` | `(value: i64) -> str` | Format a scale-100 integer as decimal text. |
| `Math.decimal_round` | `(value: i64, places: i32) -> i64` | Round the represented decimal to the requested places. |
| `Math.decimal_truncate` | `(value: i64) -> i64` | Truncate the represented decimal to an integer. |

The decimal representation is `integer / 100`; for example, `12.34` is stored
as `1234`. Parsing errors currently collapse to zero, and the implementation
does not report overflow or malformed input through a `Result`.

Behavioral coverage: [`tests/std_math.by`](../../tests/std_math.by). The suite
covers representative calculations and decimal conversion, not overflow or
malformed decimal inputs.

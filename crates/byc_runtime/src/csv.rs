// CSV parsing runtime.
//
// Exposes by_csv_* functions for the `std.csv` module. Parsing and
// serialization happen in Rust; Byle code works with an opaque handle.
// Row 0 is the header row; data rows are 1..N. `by_csv_get_col` resolves
// column names against the header for the documented `row.get(name)` use case.

use std::ffi::CStr;

pub struct CsvData {
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub delimiter: char,
}

impl Default for CsvData {
    fn default() -> Self {
        Self {
            header: Vec::new(),
            rows: Vec::new(),
            delimiter: ',',
        }
    }
}

fn parse_records(input: &str, delimiter: char) -> Result<Vec<Vec<String>>, ()> {
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut field = String::new();
    let mut chars = input.chars().peekable();
    let mut in_quotes = false;
    let mut quote_closed = false;
    let mut record_started = false;

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                    quote_closed = true;
                }
            } else {
                field.push(ch);
            }
            continue;
        }

        if quote_closed {
            if ch == delimiter {
                record.push(std::mem::take(&mut field));
                record_started = true;
                quote_closed = false;
            } else if ch == '\n' || ch == '\r' {
                if ch == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
                record_started = false;
                quote_closed = false;
            } else {
                return Err(());
            }
            continue;
        }

        if ch == delimiter {
            record.push(std::mem::take(&mut field));
            record_started = true;
        } else if ch == '\n' || ch == '\r' {
            if ch == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            if record_started || !record.is_empty() || !field.is_empty() {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            record_started = false;
        } else if ch == '"' {
            if field.is_empty() {
                in_quotes = true;
                record_started = true;
            } else {
                return Err(());
            }
        } else {
            field.push(ch);
            record_started = true;
        }
    }

    if in_quotes {
        return Err(());
    }
    if quote_closed || record_started || !record.is_empty() || !field.is_empty() {
        record.push(field);
        records.push(record);
    }
    if let Some(width) = records.first().map(Vec::len)
        && records.iter().any(|record| record.len() != width)
    {
        return Err(());
    }
    Ok(records)
}

fn write_field(field: &str, delimiter: char, output: &mut String) {
    let quoted = field
        .chars()
        .any(|ch| ch == delimiter || ch == '"' || ch == '\n' || ch == '\r');
    if !quoted {
        output.push_str(field);
        return;
    }

    output.push('"');
    for ch in field.chars() {
        if ch == '"' {
            output.push_str("\"\"");
        } else {
            output.push(ch);
        }
    }
    output.push('"');
}

fn serialize_records(header: &[String], rows: &[Vec<String>], delimiter: char) -> String {
    let mut output = String::new();
    let mut write_row = |fields: &[String]| {
        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                output.push(delimiter);
            }
            write_field(field, delimiter, &mut output);
        }
        output.push('\n');
    };
    write_row(header);
    for row in rows {
        write_row(row);
    }
    output
}

fn cstr(s: *const u8) -> String {
    if s.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(s.cast()) }
        .to_str()
        .unwrap_or("")
        .to_string()
}

fn alloc_str(s: &str) -> *mut u8 {
    if s.is_empty() {
        return std::ptr::null_mut();
    }
    let out = crate::by_alloc(s.len() as i64 + 1);
    if out.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(s.as_ptr(), out, s.len());
        *out.add(s.len()) = 0;
    }
    out
}

/// Parse CSV data into a handle. delim defaults to ",". Returns null on empty input.
#[unsafe(no_mangle)]
pub extern "C" fn by_csv_parse(data: *const u8, delim: *const u8) -> *mut std::ffi::c_void {
    let s = cstr(data);
    let d = if delim.is_null() {
        String::from(",")
    } else {
        cstr(delim)
    };
    let mut delimiter_chars = d.chars();
    let Some(delimiter) = delimiter_chars.next() else {
        return std::ptr::null_mut();
    };
    if delimiter_chars.next().is_some() {
        return std::ptr::null_mut();
    }
    let Ok(mut records) = parse_records(&s, delimiter) else {
        return std::ptr::null_mut();
    };
    if records.is_empty() {
        return std::ptr::null_mut();
    }
    let header = records.remove(0);
    let csv = CsvData {
        header,
        rows: records,
        delimiter,
    };
    Box::into_raw(Box::new(csv)) as *mut std::ffi::c_void
}

/// Release a CSV handle.
#[unsafe(no_mangle)]
pub extern "C" fn by_csv_free(h: *mut std::ffi::c_void) {
    if h.is_null() {
        return;
    }
    unsafe { drop(Box::from_raw(h.cast::<CsvData>())) };
}

/// Number of data rows (excluding the header).
#[unsafe(no_mangle)]
pub extern "C" fn by_csv_row_count(h: *mut std::ffi::c_void) -> i32 {
    if h.is_null() {
        return 0;
    }
    let csv = unsafe { &*(h.cast::<CsvData>()) };
    csv.rows.len() as i32
}

/// Number of columns (header length).
#[unsafe(no_mangle)]
pub extern "C" fn by_csv_col_count(h: *mut std::ffi::c_void) -> i32 {
    if h.is_null() {
        return 0;
    }
    let csv = unsafe { &*(h.cast::<CsvData>()) };
    csv.header.len() as i32
}

/// Cell value at (row, col). Row 0 is the header. Returns null-terminated heap
/// string, or null when out of bounds.
#[unsafe(no_mangle)]
pub extern "C" fn by_csv_get(h: *mut std::ffi::c_void, r: i32, c: i32) -> *mut u8 {
    if h.is_null() || r < 0 || c < 0 {
        return std::ptr::null_mut();
    }
    let csv = unsafe { &*(h.cast::<CsvData>()) };
    let val = if r == 0 {
        csv.header.get(c as usize)
    } else {
        csv.rows
            .get(r as usize - 1)
            .and_then(|row| row.get(c as usize))
    };
    val.map(|v| alloc_str(v)).unwrap_or(std::ptr::null_mut())
}

/// Value at column `col` for data row `r` (0-based). Resolves the column index
/// against the header. Returns null when the column or row doesn't exist.
#[unsafe(no_mangle)]
pub extern "C" fn by_csv_get_col(h: *mut std::ffi::c_void, col: *const u8, r: i32) -> *mut u8 {
    if h.is_null() || r < 0 || col.is_null() {
        return std::ptr::null_mut();
    }
    let col = cstr(col);
    let csv = unsafe { &*(h.cast::<CsvData>()) };
    let Some(idx) = csv.header.iter().position(|h| *h == col) else {
        return std::ptr::null_mut();
    };
    let val = csv.rows.get(r as usize).and_then(|row| row.get(idx));
    val.map(|v| alloc_str(v)).unwrap_or(std::ptr::null_mut())
}

/// Serialize a CSV handle back to CSV text.
#[unsafe(no_mangle)]
pub extern "C" fn by_csv_to_str(h: *mut std::ffi::c_void) -> *mut u8 {
    if h.is_null() {
        return std::ptr::null_mut();
    }
    let csv = unsafe { &*(h.cast::<CsvData>()) };
    alloc_str(&serialize_records(&csv.header, &csv.rows, csv.delimiter))
}

#[cfg(test)]
mod tests {
    use super::{parse_records, serialize_records};

    #[test]
    fn parser_handles_quoted_delimiters_escaped_quotes_and_embedded_newlines() {
        let input = "name,note\r\nByle,\"one, two\"\r\nAna,\"say \"\"hi\"\"\nand bye\"\r\n";
        let parsed = parse_records(input, ',').unwrap();
        assert_eq!(parsed[1][1], "one, two");
        assert_eq!(parsed[2][1], "say \"hi\"\nand bye");

        let serialized = serialize_records(&parsed[0], &parsed[1..], ',');
        assert_eq!(parse_records(&serialized, ',').unwrap(), parsed);
    }

    #[test]
    fn parser_preserves_custom_delimiters_and_quotes_fields_when_serializing() {
        let parsed = parse_records("name;note\nByle;\"a;b\"", ';').unwrap();
        let serialized = serialize_records(&parsed[0], &parsed[1..], ';');
        assert_eq!(serialized, "name;note\nByle;\"a;b\"\n");
        assert_eq!(parse_records(&serialized, ';').unwrap(), parsed);
    }

    #[test]
    fn parser_rejects_unclosed_quotes_and_characters_after_closing_quote() {
        assert!(parse_records("name,note\nByle,\"unfinished", ',').is_err());
        assert!(parse_records("name,note\nByle,\"quoted\"tail", ',').is_err());
        assert!(parse_records("name,no\"te", ',').is_err());
    }

    #[test]
    fn parser_rejects_records_with_different_column_counts() {
        assert!(parse_records("name,age\nByle\n", ',').is_err());
        assert!(parse_records("name,age\nByle,30,extra", ',').is_err());
        assert_eq!(
            parse_records("name,age\nByle,\n", ',').unwrap()[1],
            vec!["Byle", ""]
        );
    }
}

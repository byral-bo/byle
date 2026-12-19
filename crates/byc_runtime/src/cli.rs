// CLI argument parsing runtime.
//
// Exposes by_cli_* functions for the `std.cli` module. Parses the process
// command-line (argv via std::env::args) into positional args + flags,
// tracks flag definitions for typed access (get_int/get_bool) and help text.
//
// State is stored globally; `by_cli_parse` must be called before the other
// accessors (mirrors the documented `cli.parse()` first-call requirement).

use std::collections::HashMap;
use std::ffi::CStr;
use std::sync::Mutex;

#[derive(Clone, Default)]
struct CliFlagDef {
    name: String,
    short: String,
    desc: String,
    default: String,
}

#[derive(Default)]
struct CliState {
    positional: Vec<String>,
    flags: HashMap<String, String>,
    defined: Vec<CliFlagDef>,
}

static STATE: Mutex<Option<CliState>> = Mutex::new(None);

fn state_lock() -> std::sync::MutexGuard<'static, Option<CliState>> {
    STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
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

fn parse_bool(v: &str) -> bool {
    matches!(
        v.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn has_boolean_default(default: &str) -> bool {
    matches!(
        default.trim().to_ascii_lowercase().as_str(),
        "true" | "false"
    )
}

fn is_option_argument(value: &str) -> bool {
    value.starts_with("--") || (value.starts_with('-') && value.parse::<f64>().is_err())
}

fn take_flag_value(args: &[String], index: &mut usize, default: &str) -> String {
    if has_boolean_default(default) {
        return "true".to_string();
    }
    if let Some(value) = args.get(*index + 1)
        && !is_option_argument(value)
    {
        *index += 1;
        return value.clone();
    }
    default.to_string()
}

fn parse_arguments(args: &[String], definitions: Vec<CliFlagDef>) -> CliState {
    let shorts: HashMap<String, (String, String)> = definitions
        .iter()
        .filter(|definition| !definition.short.is_empty())
        .map(|definition| {
            (
                definition.short.clone(),
                (definition.name.clone(), definition.default.clone()),
            )
        })
        .collect();
    let mut state = CliState {
        defined: definitions,
        ..CliState::default()
    };

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            state.positional.extend(args[i + 1..].iter().cloned());
            break;
        } else if let Some(rest) = arg.strip_prefix("--") {
            if let Some((key, value)) = rest.split_once('=') {
                state.flags.insert(key.to_string(), value.to_string());
            } else {
                let default = state
                    .defined
                    .iter()
                    .find(|definition| definition.name == rest)
                    .map(|definition| definition.default.as_str())
                    .unwrap_or("true");
                let value = take_flag_value(args, &mut i, default);
                state.flags.insert(rest.to_string(), value);
            }
        } else if let Some(rest) = arg.strip_prefix('-') {
            if let Some((key, value)) = rest.split_once('=') {
                state.flags.insert(key.to_string(), value.to_string());
            } else if let Some((name, default)) = shorts.get(rest) {
                let name = name.clone();
                let value = take_flag_value(args, &mut i, default);
                state.flags.insert(name, value);
            } else {
                state.flags.insert(rest.to_string(), "true".to_string());
            }
        } else {
            state.positional.push(arg.clone());
        }
        i += 1;
    }

    state
}

fn flag_value<'a>(state: &'a CliState, name: &str) -> Option<&'a str> {
    let long_name = state
        .defined
        .iter()
        .find(|definition| definition.short == name)
        .map(|definition| definition.name.as_str())
        .unwrap_or(name);
    state.flags.get(long_name).map(String::as_str).or_else(|| {
        state
            .defined
            .iter()
            .find(|definition| definition.name == long_name)
            .map(|definition| definition.default.as_str())
    })
}

/// Parse argv into positional args + flags in the runtime's CLI state.
/// Must be called before arg/has/get/get_int/get_bool.
#[unsafe(no_mangle)]
pub extern "C" fn by_cli_parse() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // `define` runs before `parse`; carry those definitions into the parsed
    // state so defaults, short names and generated help remain available.
    let definitions = state_lock()
        .as_ref()
        .map(|s| s.defined.clone())
        .unwrap_or_default();

    let state = parse_arguments(&args, definitions);

    *state_lock() = Some(state);
}

/// Number of positional arguments.
#[unsafe(no_mangle)]
pub extern "C" fn by_cli_argc() -> i32 {
    state_lock()
        .as_ref()
        .map(|s| s.positional.len() as i32)
        .unwrap_or(0)
}

/// Positional argument at index (null-terminated heap string), or null.
#[unsafe(no_mangle)]
pub extern "C" fn by_cli_arg(n: i32) -> *mut u8 {
    if n < 0 {
        return std::ptr::null_mut();
    }
    state_lock()
        .as_ref()
        .and_then(|s| s.positional.get(n as usize))
        .map(|v| alloc_str(v))
        .unwrap_or(std::ptr::null_mut())
}

/// 1 if a flag with this name (or short) was provided.
#[unsafe(no_mangle)]
pub extern "C" fn by_cli_has(name: *const u8) -> i32 {
    let name = cstr(name);
    if name.is_empty() {
        return 0;
    }
    let s = state_lock();
    let Some(s) = s.as_ref() else { return 0 };
    let long = s
        .defined
        .iter()
        .find(|d| d.short == name)
        .map(|d| d.name.clone())
        .unwrap_or(name.clone());
    i32::from(s.flags.contains_key(&long))
}

/// Value of a flag (null-terminated heap string), or null if not provided.
#[unsafe(no_mangle)]
pub extern "C" fn by_cli_get(name: *const u8) -> *mut u8 {
    let name = cstr(name);
    if name.is_empty() {
        return std::ptr::null_mut();
    }
    let s = state_lock();
    let Some(s) = s.as_ref() else {
        return std::ptr::null_mut();
    };
    let long = s
        .defined
        .iter()
        .find(|d| d.short == name)
        .map(|d| d.name.clone())
        .unwrap_or(name.clone());
    s.flags
        .get(&long)
        .map(|v| alloc_str(v))
        .unwrap_or(std::ptr::null_mut())
}

/// Flag value as integer (uses the defined default when not provided).
#[unsafe(no_mangle)]
pub extern "C" fn by_cli_get_int(name: *const u8) -> i64 {
    let name = cstr(name);
    if name.is_empty() {
        return 0;
    }
    let s = state_lock();
    let Some(s) = s.as_ref() else { return 0 };
    flag_value(s, &name)
        .unwrap_or_default()
        .trim()
        .parse::<i64>()
        .unwrap_or(0)
}

/// Flag value as boolean (uses the defined default when not provided).
#[unsafe(no_mangle)]
pub extern "C" fn by_cli_get_bool(name: *const u8) -> i32 {
    let name = cstr(name);
    if name.is_empty() {
        return 0;
    }
    let s = state_lock();
    let Some(s) = s.as_ref() else { return 0 };
    i32::from(parse_bool(flag_value(s, &name).unwrap_or_default()))
}

/// Register a flag definition (name, short, description, default).
#[unsafe(no_mangle)]
pub extern "C" fn by_cli_define(
    name: *const u8,
    short: *const u8,
    desc: *const u8,
    default: *const u8,
) -> i32 {
    let def = CliFlagDef {
        name: cstr(name),
        short: cstr(short),
        desc: cstr(desc),
        default: cstr(default),
    };
    if def.name.is_empty() {
        return -1;
    }
    let mut s = state_lock();
    let state = s.get_or_insert_with(CliState::default);
    if !state.defined.iter().any(|d| d.name == def.name) {
        state.defined.push(def);
    }
    0
}

/// Build a --help usage string (null-terminated heap string).
#[unsafe(no_mangle)]
pub extern "C" fn by_cli_help() -> *mut u8 {
    let s = state_lock();
    let Some(s) = s.as_ref() else {
        return std::ptr::null_mut();
    };
    if s.defined.is_empty() {
        return alloc_str("Usage: <program> [options]\n  (no flags defined)");
    }
    let mut out = String::from("Usage: <program> [options]\n");
    for d in &s.defined {
        let mut line = format!("  --{}", d.name);
        if !d.short.is_empty() {
            line.push_str(&format!(", -{}", d.short));
        }
        if !d.desc.is_empty() {
            line.push_str(&format!("   {}", d.desc));
        }
        if !d.default.is_empty() {
            line.push_str(&format!("  (default: {})", d.default));
        }
        out.push_str(&line);
        out.push('\n');
    }
    alloc_str(&out)
}

#[cfg(test)]
mod tests {
    use super::{CliFlagDef, flag_value, parse_arguments, parse_bool};

    fn definition(name: &str, short: &str, default: &str) -> CliFlagDef {
        CliFlagDef {
            name: name.to_string(),
            short: short.to_string(),
            desc: String::new(),
            default: default.to_string(),
        }
    }

    #[test]
    fn argument_parsing_preserves_definitions_and_uses_defaults() {
        let args = vec!["--verbose".to_string(), "input.txt".to_string()];
        let state = parse_arguments(
            &args,
            vec![
                definition("retries", "r", "3"),
                definition("verbose", "v", "false"),
            ],
        );

        assert_eq!(flag_value(&state, "retries"), Some("3"));
        assert_eq!(flag_value(&state, "verbose"), Some("true"));
        assert_eq!(state.positional, vec!["input.txt".to_string()]);
    }

    #[test]
    fn short_flags_map_to_their_declared_names_and_values() {
        let args = vec!["-r".to_string(), "5".to_string()];
        let state = parse_arguments(&args, vec![definition("retries", "r", "3")]);

        assert_eq!(flag_value(&state, "retries"), Some("5"));
        assert_eq!(flag_value(&state, "r"), Some("5"));
    }

    #[test]
    fn long_value_flags_accept_a_separate_value_and_negative_numbers() {
        let args = vec![
            "--port".to_string(),
            "9000".to_string(),
            "--offset".to_string(),
            "-4".to_string(),
            "input.txt".to_string(),
        ];
        let state = parse_arguments(
            &args,
            vec![
                definition("port", "p", "8080"),
                definition("offset", "o", "0"),
            ],
        );

        assert_eq!(flag_value(&state, "port"), Some("9000"));
        assert_eq!(flag_value(&state, "offset"), Some("-4"));
        assert_eq!(state.positional, vec!["input.txt"]);
    }

    #[test]
    fn boolean_short_flag_does_not_consume_a_positional_argument() {
        let args = vec!["-v".to_string(), "input.txt".to_string()];
        let state = parse_arguments(&args, vec![definition("verbose", "v", "false")]);

        assert_eq!(flag_value(&state, "verbose"), Some("true"));
        assert_eq!(state.positional, vec!["input.txt"]);
    }

    #[test]
    fn long_equals_form_and_missing_value_use_declared_default() {
        let explicit = parse_arguments(
            &["--port=9001".to_string()],
            vec![definition("port", "p", "8080")],
        );
        assert_eq!(flag_value(&explicit, "port"), Some("9001"));

        let missing = parse_arguments(
            &["--port".to_string(), "--verbose".to_string()],
            vec![
                definition("port", "p", "8080"),
                definition("verbose", "v", "false"),
            ],
        );
        assert_eq!(flag_value(&missing, "port"), Some("8080"));
        assert_eq!(flag_value(&missing, "verbose"), Some("true"));
    }

    #[test]
    fn end_of_options_marker_preserves_dash_prefixed_positionals() {
        let args = vec![
            "--".to_string(),
            "--input".to_string(),
            "-literal".to_string(),
        ];
        let state = parse_arguments(&args, vec![definition("verbose", "v", "false")]);

        assert!(state.flags.is_empty());
        assert_eq!(state.positional, vec!["--input", "-literal"]);
    }

    #[test]
    fn boolean_conversion_accepts_common_true_and_false_spellings() {
        for value in ["1", "true", "YES", " on "] {
            assert!(parse_bool(value), "expected {value:?} to be true");
        }
        for value in ["0", "false", "NO", "off", "invalid"] {
            assert!(!parse_bool(value), "expected {value:?} to be false");
        }
    }
}

use byc_core::ast::Program;
use byc_core::source_map::SourceMap;
use byc_frontend::lexer::Lexer;
use byc_frontend::parser::Parser;
use byc_hir::desugar;
use byc_mir::borrow_analysis::BorrowAnalysis;
use byc_mir::lower::Lowerer;
use byc_mir::mir::MirModule;
use byc_mir::optimize::Optimizer;
use byc_semantic::analyzer::SemanticAnalyzer;
use byc_semantic::module_resolver::ModuleResolver;
use std::path::{Path, PathBuf};

use byc_backend::codegen::Codegen;
use byc_backend::linker::Linker;
use byc_tools::package::{LockFile, cache::package_src_dir, find_project_root};
use inkwell::OptimizationLevel;
use inkwell::context::Context;
use inkwell::passes::PassBuilderOptions;
use inkwell::targets::{FileType, InitializationConfig, Target, TargetTriple};
use std::io::Write;

/// Byle prelude — auto-injected into every compilation.
/// Makes native types (json, bytes, decimal, regex, uuid, url,
/// datetime, date, time, socket) available globally.
const BYLE_PRELUDE: &str = r#"
@link "c"

# ═══════════════════════════════════════
# uuid
# ═══════════════════════════════════════

extern fn by_ptr_read_ptr(arg0: ptr) ptr
extern fn by_clone_str(arg0: ptr) ptr
extern fn by_uuid_v4() ptr
extern fn by_uuid_parse(arg0: ptr) ptr

fn uuid_v4() ptr:
    by_uuid_v4()

fn uuid_parse(s: &str) ptr:
    by_uuid_parse(s as ptr)

fn uuid_to_str(data: &ptr) str:
    raw = data as ptr
    if raw == 0 as ptr: return ""
    raw as str

# ═══════════════════════════════════════
# decimal
# ═══════════════════════════════════════

extern fn by_decimal_from_str(arg0: ptr) i64
extern fn by_decimal_to_str(val: i64) ptr
extern fn by_decimal_round(val: i64, decimals: i32) i64
extern fn by_decimal_truncate(val: i64) i64

fn decimal_from_str(s: &str) i64:
    by_decimal_from_str(s as ptr)

fn decimal_to_str(val: i64) str:
    raw = by_decimal_to_str(val) as i64
    if raw == 0: return ""
    (raw as ptr) as str

fn decimal_round(val: i64, n: i32) i64:
    by_decimal_round(val, n)

fn decimal_truncate(val: i64) i64:
    by_decimal_truncate(val)

# ═══════════════════════════════════════
# datetime
# ═══════════════════════════════════════

extern fn by_datetime_now() i64
extern fn by_datetime_parse(arg0: ptr) i64
extern fn by_datetime_year(ms: i64) i32
extern fn by_datetime_month(ms: i64) i32
extern fn by_datetime_day(ms: i64) i32
extern fn by_datetime_hour(ms: i64) i32
extern fn by_datetime_minute(ms: i64) i32
extern fn by_datetime_second(ms: i64) i32
extern fn by_datetime_add_days(ms: i64, days: i32) i64
extern fn by_datetime_add_hours(ms: i64, hours: i32) i64
extern fn by_datetime_diff(ms1: i64, ms2: i64) i64
extern fn by_datetime_from_ymdhms(year: i32, month: i32, day: i32, hour: i32, min: i32, sec: i32) i64
extern fn by_datetime_format(arg0: i64, arg1: ptr) ptr

fn datetime_now() i64:
    by_datetime_now()

fn datetime_from_ymdhms(y: i32, m: i32, d: i32, h: i32, min: i32, s: i32) i64:
    by_datetime_from_ymdhms(y, m, d, h, min, s)

fn datetime_parse(s: &str) i64:
    by_datetime_parse(s as ptr)

fn datetime_year(ms: i64) i32:
    by_datetime_year(ms)

fn datetime_month(ms: i64) i32:
    by_datetime_month(ms)

fn datetime_day(ms: i64) i32:
    by_datetime_day(ms)

fn datetime_hour(ms: i64) i32:
    by_datetime_hour(ms)

fn datetime_minute(ms: i64) i32:
    by_datetime_minute(ms)

fn datetime_second(ms: i64) i32:
    by_datetime_second(ms)

fn datetime_add_days(ms: i64, n: i32) i64:
    by_datetime_add_days(ms, n)

fn datetime_add_hours(ms: i64, n: i32) i64:
    by_datetime_add_hours(ms, n)

fn datetime_diff(ms1: i64, ms2: i64) i64:
    by_datetime_diff(ms1, ms2)

# ═══════════════════════════════════════
# date
# ═══════════════════════════════════════

extern fn by_date_today() i32
extern fn by_date_from_ymd(year: i32, month: i32, day: i32) i32
extern fn by_date_parse(arg0: ptr) i32
extern fn by_date_year(packed: i32) i32
extern fn by_date_month(packed: i32) i32
extern fn by_date_day(packed: i32) i32
extern fn by_date_weekday(packed: i32) i32
extern fn by_date_add_days(packed: i32, days: i32) i32
extern fn by_date_format(arg0: i32, arg1: ptr) ptr

fn date_today() i32:
    by_date_today()

fn date_from_ymd(y: i32, m: i32, d: i32) i32:
    by_date_from_ymd(y, m, d)

fn date_parse(s: &str) i32:
    by_date_parse(s as ptr)

fn date_year(packed: i32) i32:
    by_date_year(packed)

fn date_month(packed: i32) i32:
    by_date_month(packed)

fn date_day(packed: i32) i32:
    by_date_day(packed)

fn date_weekday(packed: i32) i32:
    by_date_weekday(packed)

fn date_add_days(packed: i32, n: i32) i32:
    by_date_add_days(packed, n)

# ═══════════════════════════════════════
# time
# ═══════════════════════════════════════

extern fn by_time_now() i32
extern fn by_time_from_hms(hour: i32, min: i32, sec: i32) i32
extern fn by_time_parse(arg0: ptr) i32
extern fn by_time_hour(packed: i32) i32
extern fn by_time_minute(packed: i32) i32
extern fn by_time_second(packed: i32) i32

fn time_now() i32:
    by_time_now()

fn time_from_hms(h: i32, m: i32, s: i32) i32:
    by_time_from_hms(h, m, s)

fn time_parse(s: &str) i32:
    by_time_parse(s as ptr)

fn time_hour(packed: i32) i32:
    by_time_hour(packed)

fn time_minute(packed: i32) i32:
    by_time_minute(packed)

fn time_second(packed: i32) i32:
    by_time_second(packed)

# ═══════════════════════════════════════
# bytes
# ═══════════════════════════════════════

extern fn by_bytes_new(size: i32) ptr
extern fn by_bytes_get(arg0: ptr, index: i32) i32
extern fn by_bytes_set(arg0: ptr, index: i32, val: i32)
extern fn by_bytes_to_hex(arg0: ptr, size: i32) ptr

fn bytes_new(n: i32) ptr:
    by_bytes_new(n)

fn bytes_get(b: &ptr, i: i32) i32:
    by_bytes_get(b as ptr, i)

fn bytes_set(b: &ptr, i: i32, v: i32):
    by_bytes_set(b as ptr, i, v)

fn bytes_to_hex(b: ptr, size: i32) str:
    raw = by_bytes_to_hex(b as ptr, size) as i64
    if raw == 0: return ""
    (raw as ptr) as str

# ═══════════════════════════════════════
# regex
# ═══════════════════════════════════════

extern fn by_regex_new(arg0: ptr) ptr
extern fn by_regex_is_match(arg0: ptr, arg1: ptr) i32
extern fn by_regex_find(arg0: ptr, arg1: ptr) ptr
extern fn by_regex_replace(arg0: ptr, arg1: ptr, arg2: ptr) ptr

fn regex_compile(pattern: &str) ptr:
    by_regex_new(pattern as ptr)

fn regex_is_match(re: &ptr, s: &str) i32:
    by_regex_is_match(re as ptr, s as ptr)

fn regex_find(re: &ptr, s: &str) str:
    raw = by_regex_find(re as ptr, s as ptr) as i64
    if raw == 0: return ""
    (raw as ptr) as str

fn regex_replace(re: &ptr, s: &str, with: &str) str:
    raw = by_regex_replace(re as ptr, s as ptr, with as ptr) as i64
    if raw == 0: return ""
    (raw as ptr) as str

# ═══════════════════════════════════════
# url
# ═══════════════════════════════════════

extern fn by_url_scheme(arg0: ptr) ptr
extern fn by_url_host(arg0: ptr) ptr
extern fn by_url_port(arg0: ptr) i32
extern fn by_url_path(arg0: ptr) ptr
extern fn by_url_query(arg0: ptr) ptr

fn url_scheme(raw: &str) str:
    raw_out = by_url_scheme(raw as ptr) as i64
    if raw_out == 0: return ""
    (raw_out as ptr) as str

fn url_host(raw: &str) str:
    raw_out = by_url_host(raw as ptr) as i64
    if raw_out == 0: return ""
    (raw_out as ptr) as str

fn url_port(raw: &str) i32:
    by_url_port(raw as ptr)

fn url_path(raw: &str) str:
    raw_out = by_url_path(raw as ptr) as i64
    if raw_out == 0: return ""
    (raw_out as ptr) as str

fn url_query(raw: &str) str:
    raw_out = by_url_query(raw as ptr) as i64
    if raw_out == 0: return ""
    (raw_out as ptr) as str

fn url_parse(raw: &str) str:
    by_clone_str(raw as ptr) as str

# ═══════════════════════════════════════
# crypto
# ═══════════════════════════════════════

extern fn by_sha256(arg0: ptr, arg1: i32, arg2: ptr) ptr
extern fn by_random_bytes(arg0: ptr, arg1: i64) i32
extern fn by_bytes_to_hex(arg0: ptr, arg1: i32) ptr

fn sha256(data: str) str:
    md := by_alloc(32)
    if md == null: return ""
    by_sha256(data as ptr, len(data), md)
    hex := by_bytes_to_hex(md, 32)
    by_free(md)
    if hex == null: return ""
    hex as str

fn random_bytes(count: i32) ptr:
    if count <= 0: return null
    buf := by_alloc(count as i64)
    if buf == null: return null
    if by_random_bytes(buf, count as i64) != 0:
        by_free(buf)
        return null
    buf

extern fn by_alloc(arg0: i64) ptr
extern fn by_free(arg0: ptr)

# ═══════════════════════════════════════
# bytes (extras)
# ═══════════════════════════════════════

extern fn by_bytes_from_hex(arg0: ptr, arg1: ptr) ptr
extern fn by_bytes_to_base64(arg0: ptr, arg1: i32) ptr

fn bytes_from_hex(s: &str) ptr:
    out_size: ^i32 = 0
    by_bytes_from_hex(s as ptr, &out_size as ptr)

fn bytes_to_base64(b: ptr, size: i32) str:
    raw = by_bytes_to_base64(b as ptr, size) as i64
    if raw == 0: return ""
    (raw as ptr) as str

# ═══════════════════════════════════════
# channel
# ═══════════════════════════════════════

extern fn by_channel_new(arg0: i64) i64
extern fn by_channel_send(arg0: i64, arg1: i64) i64
extern fn by_channel_recv(arg0: i64) i64
extern fn by_channel_close(arg0: i64)
extern fn by_channel_len(arg0: i64) i64
extern fn by_channel_free(arg0: i64)

fn channel_new(capacity: i32) i64:
    by_channel_new(capacity as i64)

fn channel_send(ch: i64, val: i64) i32:
    by_channel_send(ch, val) as i32

fn channel_recv(ch: i64) i64:
    by_channel_recv(ch)

fn channel(capacity: i32 = 1) i64:
    by_channel_new(capacity as i64)

fn channel_close(ch: i64):
    by_channel_close(ch)

fn channel_len(ch: i64) i32:
    by_channel_len(ch) as i32

fn channel_free(ch: i64):
    by_channel_free(ch)

# ═══════════════════════════════════════
# json
# ═══════════════════════════════════════

extern fn by_json_parse(arg0: ptr) ptr
extern fn by_json_stringify(arg0: ptr) ptr
extern fn by_json_stringify_str(arg0: ptr) ptr

fn json_parse(s: &str) ptr:
    by_json_parse(s as ptr)

fn json_stringify(obj: &ptr) str:
    raw = by_json_stringify(obj as ptr) as i64
    if raw == 0: return ""
    (raw as ptr) as str

fn json_pretty(obj: &ptr) str:
    raw = by_json_stringify_str(obj as ptr) as i64
    if raw == 0: return ""
    (raw as ptr) as str

# ═══════════════════════════════════════
# iterator
# ═══════════════════════════════════════

extern fn by_iter_new(arg0: i64) i64
extern fn by_iter_next(arg0: i64) i64
extern fn by_iter_map(arg0: i64, arg1: i64) i64
extern fn by_iter_filter(arg0: i64, arg1: i64) i64
extern fn by_iter_collect(arg0: i64) ptr

fn iter_new(list: i64) i64:
    by_iter_new(list)

fn iter_next(it: i64) i64:
    by_iter_next(it)

fn iter_map(it: i64, fn_ptr: i64) i64:
    by_iter_map(it, fn_ptr)

fn iter_filter(it: i64, fn_ptr: i64) i64:
    by_iter_filter(it, fn_ptr)

fn iter_collect(it: i64) ptr:
    by_iter_collect(it)

# ═══════════════════════════════════════
# async / task
# ═══════════════════════════════════════

extern fn by_spawn_task(arg0: ptr, arg1: i64) i64
extern fn by_await_task(arg0: i64) i64
extern fn by_task_release(arg0: i64) i64
extern fn by_yield()

fn spawn_task(fn_ptr: ptr, arg: i64) i64:
    by_spawn_task(fn_ptr, arg)

fn await_task(handle: i64) i64:
    by_await_task(handle)

fn release_task(handle: i64) i64:
    by_task_release(handle)

fn yield_task():
    by_yield()

# ═══════════════════════════════════════
# tcp / socket
# ═══════════════════════════════════════

extern fn by_tcp_listen(arg0: i32) i32
extern fn by_tcp_accept(arg0: i32) i32
extern fn by_tcp_read(arg0: i32, arg1: i32) ptr
extern fn by_tcp_write(arg0: i32, arg1: ptr, arg2: i32) i32
extern fn by_tcp_close(arg0: i32) i32

fn tcp_listen(port: i32) i32:
    by_tcp_listen(port)

fn tcp_accept(fd: i32) i32:
    by_tcp_accept(fd)

fn tcp_read(fd: i32, count: i32) ptr:
    by_tcp_read(fd, count)

fn tcp_write(fd: i32, buf: &ptr, len: i32) i32:
    by_tcp_write(fd, buf as ptr, len)

fn tcp_close(fd: i32) i32:
    by_tcp_close(fd)

# ═══════════════════════════════════════
# fs / file system
# ═══════════════════════════════════════

extern fn by_fs_exists(arg0: ptr) i32
extern fn by_fs_is_dir(arg0: ptr) i32
extern fn by_fs_is_file(arg0: ptr) i32
extern fn by_fs_size(arg0: ptr) i64
extern fn by_fs_copy(arg0: ptr, arg1: ptr) i32
extern fn by_fs_remove(arg0: ptr) i32
extern fn by_fs_create_dir(arg0: ptr) i32
extern fn by_fs_remove_dir(arg0: ptr) i32
extern fn by_fs_rename(arg0: ptr, arg1: ptr) i32
extern fn by_fs_read_to_string(arg0: ptr) ptr
extern fn by_fs_write_string(arg0: ptr, arg1: ptr) i32
extern fn by_fs_list_dir(arg0: ptr) i64

fn fs_exists(path: &str) i32:
    by_fs_exists(path as ptr)

fn fs_is_dir(path: &str) i32:
    by_fs_is_dir(path as ptr)

fn fs_is_file(path: &str) i32:
    by_fs_is_file(path as ptr)

fn fs_size(path: &str) i64:
    by_fs_size(path as ptr)

fn fs_copy(src: &str, dst: &str) i32:
    by_fs_copy(src as ptr, dst as ptr)

fn fs_remove(path: &str) i32:
    by_fs_remove(path as ptr)

fn fs_create_dir(path: &str) i32:
    by_fs_create_dir(path as ptr)

fn fs_remove_dir(path: &str) i32:
    by_fs_remove_dir(path as ptr)

fn fs_rename(src: &str, dst: &str) i32:
    by_fs_rename(src as ptr, dst as ptr)

fn fs_read_to_string(path: &str) str:
    raw := by_fs_read_to_string(path as ptr)
    if raw == null: return ""
    raw as str

fn fs_write_string(path: &str, data: &str) i32:
    by_fs_write_string(path as ptr, data as ptr)

fn fs_list_dir(path: &str) ptr:
    by_fs_list_dir(path as ptr) as ptr

# ═══════════════════════════════════════
# duration
# ═══════════════════════════════════════

extern fn by_duration_from_secs(arg0: i64) i64
extern fn by_duration_from_millis(arg0: i64) i64
extern fn by_duration_from_hours(arg0: i64) i64
extern fn by_duration_from_days(arg0: i64) i64
extern fn by_duration_to_str(arg0: i64) ptr
extern fn by_duration_free(arg0: i64)

fn duration_from_secs(secs: i64) i64:
    by_duration_from_secs(secs)

fn duration_from_millis(ms: i64) i64:
    by_duration_from_millis(ms)

fn duration_from_hours(hours: i64) i64:
    by_duration_from_hours(hours)

fn duration_from_days(days: i64) i64:
    by_duration_from_days(days)

fn duration_to_str(d: i64) str:
    raw = by_duration_to_str(d) as i64
    if raw == 0: return ""
    (raw as ptr) as str

fn duration_free(d: i64):
    by_duration_free(d)

# ═══════════════════════════════════════
# path
# ═══════════════════════════════════════

extern fn by_path_new(arg0: ptr) i64
extern fn by_path_dirname(arg0: i64) ptr
extern fn by_path_basename(arg0: i64) ptr
extern fn by_path_extension(arg0: i64) ptr
extern fn by_path_join(arg0: i64, arg1: ptr) i64
extern fn by_path_to_str(arg0: i64) ptr
extern fn by_path_free(arg0: i64)

fn path_new(path: &str) i64:
    by_path_new(path as ptr)

fn path_dirname(p: i64) str:
    raw = by_path_dirname(p) as i64
    if raw == 0: return ""
    (raw as ptr) as str

fn path_basename(p: i64) str:
    raw = by_path_basename(p) as i64
    if raw == 0: return ""
    (raw as ptr) as str

fn path_extension(p: i64) str:
    raw = by_path_extension(p) as i64
    if raw == 0: return ""
    (raw as ptr) as str

fn path_join(p: i64, other: &str) i64:
    by_path_join(p, other as ptr)

fn path_to_str(p: i64) str:
    raw = by_path_to_str(p) as i64
    if raw == 0: return ""
    (raw as ptr) as str

fn path_free(p: i64):
    by_path_free(p)

# ═══════════════════════════════════════
# big_int
# ═══════════════════════════════════════

extern fn by_big_int_from_str(arg0: ptr) i64
extern fn by_big_int_from_i64(arg0: i64) i64
extern fn by_big_int_add(arg0: i64, arg1: i64) i64
extern fn by_big_int_sub(arg0: i64, arg1: i64) i64
extern fn by_big_int_mul(arg0: i64, arg1: i64) i64
extern fn by_big_int_to_str(arg0: i64) ptr
extern fn by_big_int_free(arg0: i64)

fn big_int_from_str(s: &str) i64:
    by_big_int_from_str(s as ptr)

fn big_int_from_i64(val: i64) i64:
    by_big_int_from_i64(val)

fn big_int_add(a: i64, b: i64) i64:
    by_big_int_add(a, b)

fn big_int_sub(a: i64, b: i64) i64:
    by_big_int_sub(a, b)

fn big_int_mul(a: i64, b: i64) i64:
    by_big_int_mul(a, b)

fn big_int_to_str(n: i64) str:
    raw = by_big_int_to_str(n) as i64
    if raw == 0: return ""
    (raw as ptr) as str

fn big_int_free(n: i64):
    by_big_int_free(n)

# ═══════════════════════════════════════
# rc / arc — reference counting
# Uses the runtime's built-in retain/release
# ═══════════════════════════════════════

extern fn by_retain(arg0: ptr) i32
extern fn by_release(arg0: ptr) i32

fn rc_new(val: ptr) ptr:
    by_retain(val)
    val

fn rc_clone(val: ptr) ptr:
    by_retain(val)
    val

fn rc_free(val: ptr):
    by_release(val)

# ═══════════════════════════════════════
# mutex
# ═══════════════════════════════════════

extern fn by_mutex_new(arg0: i64) i64
extern fn by_mutex_lock(arg0: i64) i64
extern fn by_mutex_store(arg0: i64, arg1: i64)
extern fn by_mutex_free(arg0: i64)

fn mutex_new(val: i64) i64:
    by_mutex_new(val)

fn mutex_lock(m: i64) i64:
    by_mutex_lock(m)

fn mutex_store(m: i64, val: i64):
    by_mutex_store(m, val)

fn mutex_free(m: i64):
    by_mutex_free(m)

# ═══════════════════════════════════════
# atomic_i64 / atomic_bool
# ═══════════════════════════════════════

extern fn by_atomic_i64_new(arg0: i64) i64
extern fn by_atomic_i64_load(arg0: i64) i64
extern fn by_atomic_i64_store(arg0: i64, arg1: i64)
extern fn by_atomic_i64_add(arg0: i64, arg1: i64) i64
extern fn by_atomic_i64_free(arg0: i64)

extern fn by_atomic_bool_new(arg0: i32) i64
extern fn by_atomic_bool_load(arg0: i64) i32
extern fn by_atomic_bool_store(arg0: i64, arg1: i32)
extern fn by_atomic_bool_free(arg0: i64)

fn atomic_i64_new(val: i64) i64:
    by_atomic_i64_new(val)

fn atomic_i64_load(a: i64) i64:
    by_atomic_i64_load(a)

fn atomic_i64_store(a: i64, val: i64):
    by_atomic_i64_store(a, val)

fn atomic_i64_add(a: i64, val: i64) i64:
    by_atomic_i64_add(a, val)

fn atomic_i64_free(a: i64):
    by_atomic_i64_free(a)

fn atomic_bool_new(val: i32) i64:
    by_atomic_bool_new(val)

fn atomic_bool_load(a: i64) i32:
    by_atomic_bool_load(a)

fn atomic_bool_store(a: i64, val: i32):
    by_atomic_bool_store(a, val)

fn atomic_bool_free(a: i64):
    by_atomic_bool_free(a)
"#;

fn rebase_tokens_after_prefix(tokens: &mut [byc_frontend::token::Token], prefix: &str) {
    let prefix_chars = prefix.chars().count() + 1;
    let prefix_lines = prefix.chars().filter(|ch| *ch == '\n').count() + 1;
    for token in tokens {
        for position in [&mut token.span.start, &mut token.span.end] {
            if position.offset >= prefix_chars {
                position.offset -= prefix_chars;
                position.line -= prefix_lines;
            }
        }
    }
}

#[derive(Default)]
pub struct Pipeline;

impl Pipeline {
    pub fn parse_source(source: &str) -> Result<ParsedOutput, String> {
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize();
        let mut parser = Parser::new(tokens);
        let program = parser.parse()?;
        Ok(ParsedOutput { program })
    }

    fn resolve_imports(program: &mut Program, file_name: &str) -> Result<(), String> {
        let base_dir = PathBuf::from(file_name)
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));

        let mut resolver = ModuleResolver::new();
        resolver.set_source_dir(base_dir.clone());
        resolver.add_search_path(base_dir.clone());

        if let Some(project_root) = find_project_root(&base_dir) {
            let src_dir = project_root.join("src");
            if src_dir.exists() && src_dir != base_dir {
                resolver.add_search_path(src_dir);
            }
        }

        if let Ok(cwd) = std::env::current_dir() {
            let std_path = cwd.join("std");
            if std_path.exists() {
                resolver.add_search_path(std_path);
            }
            let root_std = cwd.join("std");
            if root_std.exists() {
                resolver.add_search_path(cwd.clone());
                resolver.add_search_path(root_std);
            }
            // Add packages/ for local package development
            let pkg_path = cwd.join("packages");
            if pkg_path.exists() {
                resolver.add_search_path(pkg_path);
            }
        }
        let local_std = base_dir.join("std");
        if local_std.exists() {
            resolver.add_search_path(local_std);
        }
        let local_pkg = base_dir.join("packages");
        if local_pkg.exists() {
            resolver.add_search_path(local_pkg);
        }

        // Fallback: add compiler's built-in packages directory if reachable
        // (for development: packages/ is relative to the by binary)
        if let Ok(exe) = std::env::current_exe()
            && let Some(exe_dir) = exe.parent()
        {
            // Bundles place std/ beside by; installers place it one level
            // above bin/ (for example ~/.by/std next to ~/.by/bin/by).
            if exe_dir.join("std").is_dir() {
                resolver.add_search_path(exe_dir.to_path_buf());
            }
            if let Some(install_root) = exe_dir.parent()
                && install_root.join("std").is_dir()
            {
                resolver.add_search_path(install_root.to_path_buf());
            }
            // Try exe_dir/../packages/ (dev layout)
            let dev_pkg = exe_dir.join("../packages");
            if dev_pkg.exists() {
                resolver.add_search_path(dev_pkg);
            }
        }

        // Add package cache search paths from lock file and cache
        if let Some(project_root) = find_project_root(&base_dir) {
            let lock_path = project_root.join("by.lock");
            if let Ok(lock) = LockFile::read(&lock_path) {
                for entry in &lock.packages {
                    let src_dir = package_src_dir(&entry.name, &entry.version);
                    if src_dir.exists() {
                        resolver.add_search_path(src_dir);
                    }
                }
            }
            // Also scan the cache for any matching package dirs
            if let Ok(entries) = std::fs::read_dir(byc_tools::package::cache::cache_root()) {
                for entry in entries.flatten() {
                    let src_dir = entry.path().join("src");
                    if src_dir.exists() {
                        resolver.add_search_path(src_dir);
                    }
                }
            }
        }

        let mut import_decls: Vec<(usize, Vec<byc_core::ast::Decl>)> = Vec::new();
        let mut seen_modules: std::collections::HashSet<String> = std::collections::HashSet::new();

        for (i, decl) in program.declarations.iter().enumerate() {
            match decl {
                byc_core::ast::Decl::Use(use_decl) => {
                    let mod_path = use_decl.path.join(".");
                    if seen_modules.insert(mod_path.clone()) {
                        let module = resolver.resolve_import(&mod_path, use_decl.relative)?;
                        for link in &module.program.links {
                            if !program.links.contains(link) {
                                program.links.push(link.clone());
                            }
                        }
                        let mut module_decls = module.program.declarations.clone();
                        // Imported module declarations are expanded into the
                        // caller's compilation unit, so only public API may
                        // cross this boundary.
                        module_decls.retain(is_public_declaration);
                        // Selective import: filter by names if provided
                        if let Some(ref names) = use_decl.names {
                            if names.len() == 1 && names[0] == "*" {
                                // Wildcard: import all public names (exclude _protected and __private)
                                module_decls.retain(is_public_declaration);
                            } else {
                                module_decls.retain(|d| {
                                    let name = declaration_name(d);
                                    name.is_some_and(|n| names.iter().any(|x| x == n))
                                });
                            }
                        }
                        // Apply alias renaming if specified
                        if let Some(ref alias) = use_decl.alias
                            && module_decls.len() == 1
                        {
                            for decl in &mut module_decls {
                                rename_decl(decl, alias);
                            }
                        }
                        // Always carry the module's extern fn declarations so codegen
                        // knows the true signatures (selective imports otherwise drop them).
                        for d in &module.program.declarations {
                            if let byc_core::ast::Decl::Function(f) = d
                                && f.is_extern && f.visibility == byc_core::ast::Visibility::Public && !module_decls.iter().any(|m| {
                                    matches!(m, byc_core::ast::Decl::Function(mf) if mf.name == f.name && mf.is_extern)
                                }) {
                                    module_decls.push(d.clone());
                                }
                        }
                        set_declaration_spans(&mut module_decls, use_decl.span);
                        import_decls.push((i, module_decls));
                    } else {
                        import_decls.push((i, Vec::new()));
                    }
                }
                byc_core::ast::Decl::Import(imp) => {
                    if seen_modules.insert(imp.module_name.clone()) {
                        let module = resolver.resolve_import(&imp.module_name, imp.relative)?;
                        // Merge @link directives from imported module
                        for link in &module.program.links {
                            if !program.links.contains(link) {
                                program.links.push(link.clone());
                            }
                        }
                        let mut declarations: Vec<_> = module
                            .program
                            .declarations
                            .iter()
                            .filter(|decl| is_public_declaration(decl))
                            .cloned()
                            .collect();
                        set_declaration_spans(&mut declarations, imp.span);
                        import_decls.push((i, declarations));
                    } else {
                        import_decls.push((i, Vec::new()));
                    }
                }
                byc_core::ast::Decl::FromImport(fi) => {
                    if seen_modules.insert(fi.module_name.clone()) {
                        let module = resolver.resolve_import(&fi.module_name, fi.relative)?;
                        // Merge @link directives from imported module
                        for link in &module.program.links {
                            if !program.links.contains(link) {
                                program.links.push(link.clone());
                            }
                        }
                        // Clone module data to avoid borrow conflicts with resolver
                        let module_decls = module.program.declarations.clone();
                        // Apply alias renaming to the requested declarations
                        let requested = &fi.imported_names;
                        let mut selected: Vec<byc_core::ast::Decl> = module_decls
                            .into_iter()
                            .filter(|decl| {
                                is_public_declaration(decl)
                                    && declaration_name(decl)
                                        .is_some_and(|name| requested.iter().any(|n| n == name))
                            })
                            .collect();
                        for requested_name in requested {
                            if !selected
                                .iter()
                                .any(|decl| declaration_name(decl) == Some(requested_name.as_str()))
                            {
                                return Err(format!(
                                    "'{}' is not a public declaration in module '{}'",
                                    requested_name, fi.module_name
                                ));
                            }
                        }
                        if let Some(ref alias) = fi.alias
                            && fi.imported_names.len() == 1
                        {
                            for decl in &mut selected {
                                let name = match decl {
                                    byc_core::ast::Decl::Function(f) => Some(f.name.clone()),
                                    byc_core::ast::Decl::Variable(v) => Some(v.name.clone()),
                                    byc_core::ast::Decl::Constant(c) => Some(c.name.clone()),
                                    byc_core::ast::Decl::Class(c) => Some(c.name.clone()),
                                    byc_core::ast::Decl::Struct(s) => Some(s.name.clone()),
                                    byc_core::ast::Decl::Enum(e) => Some(e.name.clone()),
                                    byc_core::ast::Decl::TypeAlias(t) => Some(t.name.clone()),
                                    _ => None,
                                };
                                if name.as_deref() == Some(&fi.imported_names[0]) {
                                    rename_decl(decl, alias);
                                    break;
                                }
                            }
                        }
                        set_declaration_spans(&mut selected, fi.span);
                        import_decls.push((i, selected));
                    } else {
                        import_decls.push((i, Vec::new()));
                    }
                }
                _ => {}
            }
        }

        for (idx, decls) in import_decls.into_iter().rev() {
            if !decls.is_empty() {
                let mut rest = program.declarations.split_off(idx + 1);
                program.declarations.extend(decls);
                program.declarations.append(&mut rest);
            }
        }

        // Transitive import resolution: resolve imports within each cached
        // module so that parent class declarations become available.
        // For example, `from ~entities.employee import Employee` parses
        // entities/employee.by which itself has `from ~base import BaseEntity`.
        // We need to resolve that inner import so BaseEntity's declaration
        // is available when lowering Employee's class fields.
        let cached_keys: Vec<String> = resolver.cache.keys().cloned().collect();
        for cache_key in &cached_keys {
            // Save resolver's source_dir and temporarily set it to the
            // cached module's directory for correct relative resolution.
            let old_source_dir = resolver.source_dir.clone();
            let module_dir = {
                if let Some(module) = resolver.cache.get(cache_key) {
                    module.path.parent().map(|p| p.to_path_buf())
                } else {
                    None
                }
            };
            if let Some(ref dir) = module_dir {
                resolver.source_dir = Some(dir.clone());
            }

            // Collect FromImport info from this cached module
            let import_info: Vec<(usize, String, Vec<String>, bool)> = {
                if let Some(module) = resolver.cache.get(cache_key) {
                    module
                        .program
                        .declarations
                        .iter()
                        .enumerate()
                        .filter_map(|(i, d)| {
                            if let byc_core::ast::Decl::FromImport(fi) = d {
                                Some((
                                    i,
                                    fi.module_name.clone(),
                                    fi.imported_names.clone(),
                                    fi.relative,
                                ))
                            } else {
                                None
                            }
                        })
                        .collect()
                } else {
                    Vec::new()
                }
            };

            // Resolve each import
            let mut import_decls: Vec<(usize, Vec<byc_core::ast::Decl>)> = Vec::new();
            for (i, mod_name, imported_names, rel) in import_info {
                let mut decls = Vec::new();
                for name in &imported_names {
                    if let Ok(decl) = resolver.get_imported_declaration(&mod_name, name, rel) {
                        decls.push(decl);
                    }
                }
                if !decls.is_empty() {
                    import_decls.push((i, decls));
                }
            }

            // Splice resolved declarations into the cached module
            for (idx, decls) in import_decls.into_iter().rev() {
                if let Some(module) = resolver.cache.get_mut(cache_key) {
                    let mut rest = module.program.declarations.split_off(idx + 1);
                    module.program.declarations.extend(decls);
                    module.program.declarations.append(&mut rest);
                }
            }

            resolver.source_dir = old_source_dir;
        }

        // Now pull any class and contract declarations from cached modules
        // that serve as parent classes or contracts for classes already in
        // program.declarations but whose declarations aren't yet in the program.
        loop {
            let class_names: std::collections::HashSet<String> = program
                .declarations
                .iter()
                .filter_map(|d| {
                    if let byc_core::ast::Decl::Class(c) = d {
                        Some(c.name.clone())
                    } else {
                        None
                    }
                })
                .collect();
            let contract_names: std::collections::HashSet<String> = program
                .declarations
                .iter()
                .filter_map(|d| {
                    if let byc_core::ast::Decl::Contract(c) = d {
                        Some(c.name.clone())
                    } else {
                        None
                    }
                })
                .collect();
            let needed_parents: Vec<String> = program
                .declarations
                .iter()
                .filter_map(|d| {
                    if let byc_core::ast::Decl::Class(c) = d {
                        c.parent.as_ref().and_then(|p| {
                            let (name, _) = p.nominal_base()?;
                            if class_names.contains(name) {
                                None
                            } else {
                                Some(name.to_string())
                            }
                        })
                    } else {
                        None
                    }
                })
                .collect();
            let needed_contracts: Vec<String> = program
                .declarations
                .iter()
                .filter_map(|d| {
                    if let byc_core::ast::Decl::Class(c) = d {
                        let missing: Vec<String> = c
                            .contracts
                            .iter()
                            .filter_map(|base| {
                                let (name, _) = base.nominal_base()?;
                                (!contract_names.contains(name)).then(|| name.to_string())
                            })
                            .collect();
                        if missing.is_empty() {
                            None
                        } else {
                            Some(missing)
                        }
                    } else {
                        None
                    }
                })
                .flatten()
                .collect();

            if needed_parents.is_empty() && needed_contracts.is_empty() {
                break;
            }

            let mut any_added = false;
            for cached in resolver.cache.values() {
                for cd in &cached.program.declarations {
                    if let byc_core::ast::Decl::Class(pc) = cd
                        && needed_parents.contains(&pc.name)
                        && !class_names.contains(&pc.name)
                    {
                        program.declarations.push(cd.clone());
                        any_added = true;
                    }
                    if let byc_core::ast::Decl::Contract(ct) = cd
                        && needed_contracts.contains(&ct.name)
                        && !contract_names.contains(&ct.name)
                    {
                        program.declarations.push(cd.clone());
                        any_added = true;
                    }
                }
            }
            if !any_added {
                break;
            }
        }

        Ok(())
    }

    pub fn check_source(source: &str, file_name: &str) -> Result<CheckedOutput, String> {
        let inject_prelude = !cfg!(test) && !source.contains("#by_prelude_already");
        let full_source = if !inject_prelude {
            source.to_string()
        } else {
            format!("{}\n{}", BYLE_PRELUDE, source)
        };
        let mut lexer = Lexer::new(&full_source);
        let mut tokens = lexer.tokenize();
        if inject_prelude {
            // The semantic source map contains the user's file, not the
            // injected prelude. Rebase user tokens so diagnostics point into
            // that file rather than at line ~660 of the compiler prelude.
            rebase_tokens_after_prefix(&mut tokens, BYLE_PRELUDE);
        }
        let mut parser = Parser::new(tokens);
        let mut program = parser.parse()?;

        Self::resolve_imports(&mut program, file_name)?;

        let mut source_map = SourceMap::new();
        let file_id = source_map.add(file_name.to_string(), source.to_string());

        let hir = desugar(&program);

        let mut analyzer = SemanticAnalyzer::new().with_source(source_map, file_name.to_string());
        analyzer.analyze(&hir);

        Ok(CheckedOutput {
            program: hir,
            analyzer,
            file_id,
        })
    }

    pub fn mir_source(source: &str, file_name: &str) -> Result<MirOutput, String> {
        let checked = Self::check_source(source, file_name)?;

        let lowerer = Lowerer::new();
        let mut module = lowerer.lower_program(&checked.program);

        let optimizer = Optimizer::new();
        optimizer.optimize(&mut module);

        let mut borrow_analysis = BorrowAnalysis::new();
        borrow_analysis.run(&mut module);

        let move_errors: Vec<String> = borrow_analysis.errors().to_vec();

        Ok(MirOutput {
            module,
            analyzer: checked.analyzer,
            move_errors,
        })
    }

    /// Build source: output binary goes to `output_path`, intermediary files
    /// (.o, .ll) go to `artifact_dir` (defaults to output_path's directory).
    pub fn build_source(source: &str, file_name: &str, output_path: &Path) -> Result<(), String> {
        let default_dir = output_path.parent().unwrap_or_else(|| Path::new("."));
        Self::_build_source(
            source,
            file_name,
            output_path,
            default_dir,
            OptimizationLevel::Default,
            None,
        )
    }

    /// Build source with release optimization.
    pub fn build_source_release(
        source: &str,
        file_name: &str,
        output_path: &Path,
    ) -> Result<(), String> {
        let default_dir = output_path.parent().unwrap_or_else(|| Path::new("."));
        Self::_build_source(
            source,
            file_name,
            output_path,
            default_dir,
            OptimizationLevel::Aggressive,
            None,
        )
    }

    /// Build source with explicit artifact directory for .o / .ll files (debug).
    pub fn build_source_with_artifacts(
        source: &str,
        file_name: &str,
        output_path: &Path,
        artifact_dir: &Path,
    ) -> Result<(), String> {
        Self::_build_source(
            source,
            file_name,
            output_path,
            artifact_dir,
            OptimizationLevel::Default,
            None,
        )
    }

    /// Build source with explicit artifact directory for .o / .ll files (release).
    pub fn build_source_with_artifacts_release(
        source: &str,
        file_name: &str,
        output_path: &Path,
        artifact_dir: &Path,
    ) -> Result<(), String> {
        Self::_build_source(
            source,
            file_name,
            output_path,
            artifact_dir,
            OptimizationLevel::Aggressive,
            None,
        )
    }

    /// Build source with explicit target triple (debug).
    pub fn build_source_with_artifacts_target(
        source: &str,
        file_name: &str,
        output_path: &Path,
        artifact_dir: &Path,
        target: Option<&str>,
    ) -> Result<(), String> {
        Self::_build_source(
            source,
            file_name,
            output_path,
            artifact_dir,
            OptimizationLevel::Default,
            target,
        )
    }

    /// Build source with explicit target triple (release).
    pub fn build_source_with_artifacts_release_target(
        source: &str,
        file_name: &str,
        output_path: &Path,
        artifact_dir: &Path,
        target: Option<&str>,
    ) -> Result<(), String> {
        Self::_build_source(
            source,
            file_name,
            output_path,
            artifact_dir,
            OptimizationLevel::Aggressive,
            target,
        )
    }

    /// Build a .byx UI source file: parse .byx, resolve dependencies, and generate JS via UI-IR backend.
    /// `source_path` is the path to the .byx source file (used for relative resolution of dependencies).
    /// If None, uses the current directory.
    pub fn build_byx_source(
        source: &str,
        source_path: Option<&Path>,
        output_path: &Path,
    ) -> Result<(), String> {
        let src_path = source_path.unwrap_or_else(|| Path::new("main.byx"));
        let program = byc_ui::resolver::build_multifile_program(source, src_path)?;

        // Use web backend (default for now)
        let backend = byc_ui::backend::get_backend("web").ok_or("Web backend not available")?;
        let output = backend.generate(&program);

        // Write generated files
        let output_dir = output_path.parent().unwrap_or(Path::new("."));
        for gen_file in &output.files {
            let dst = output_dir.join(&gen_file.path);
            std::fs::write(&dst, &gen_file.content)
                .map_err(|e| format!("Failed to write {}: {}", gen_file.path, e))?;
        }

        // Write HTML shell if available
        if let Some(html) = &output.html_shell {
            let html_path = output_dir.join("index.html");
            std::fs::write(&html_path, html)
                .map_err(|e| format!("Failed to write index.html: {}", e))?;
        }

        // Write runtime JS files from embedded content (works in installed binaries)
        byc_ui::embedded_runtime::write_runtime_files(output_dir)
            .map_err(|e| format!("Failed to write runtime files: {}", e))?;

        println!("Build complete: {} (web target)", output_path.display());
        Ok(())
    }

    /// Check a .byx UI source file: parse and validate with multi-file resolution.
    pub fn check_byx_source(source: &str) -> Result<(), String> {
        let file = byc_ui::parser::parse(source).map_err(|e| format!("byx parse error: {}", e))?;
        let program = byc_ui::parser::to_ui_program(file);
        println!(
            "byx file: {} nodes, {} routes, {} styles, {} animations",
            program.body.len(),
            program.routes.len(),
            program.styles.len(),
            program.animations.len()
        );
        // Show routes
        for r in &program.routes {
            println!(
                "  route {} -> {} (layout: {:?})",
                r.path, r.component, r.layout
            );
        }
        Ok(())
    }

    fn _build_source(
        source: &str,
        file_name: &str,
        output_path: &Path,
        artifact_dir: &Path,
        optimization: OptimizationLevel,
        target: Option<&str>,
    ) -> Result<(), String> {
        let mir = Self::mir_source(source, file_name)?;

        if !mir.move_errors.is_empty() {
            for err in &mir.move_errors {
                eprintln!("Move error: {}", err);
            }
            return Err("Move analysis errors".to_string());
        }

        if mir.analyzer.has_errors() {
            mir.analyzer.emit_diagnostics();
            return Err("Type-check errors".to_string());
        }

        let context = Context::create();
        let is_freestanding = target == Some("freestanding");
        let codegen = if let Some(triple) = target {
            if triple == "freestanding" {
                // Freestanding: use host triple but skip runtime
                let mut cg = Codegen::new(&context, "by_module");
                cg.is_freestanding = true;
                cg
            } else {
                Codegen::new_with_target(&context, "by_module", triple)
            }
        } else {
            Codegen::new(&context, "by_module")
        };
        let mut codegen = codegen;
        // SSA codegen — faster optimization pipeline
        codegen.compile_with_ssa(&mir.module)?;

        // Ensure artifact directory exists
        std::fs::create_dir_all(artifact_dir)
            .map_err(|e| format!("Failed to create artifact dir: {}", e))?;

        let stem = output_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("by_out");

        // LLVM IR dump
        let ir_path = artifact_dir.join(format!("{}.ll", stem));
        let ir_str = codegen.module().print_to_string().to_string();
        if let Ok(mut f) = std::fs::File::create(&ir_path) {
            let _ = write!(f, "{}", ir_str);
        }

        // LLVM optimization passes
        optimize_module(codegen.module(), optimization);

        // Object file
        let obj_path = artifact_dir.join(format!("{}.o", stem));
        emit_object(codegen.module(), &obj_path, optimization)?;

        // Link (ThinLTO in release mode)
        let is_release = optimization == OptimizationLevel::Aggressive;
        let linker = if is_freestanding {
            Linker::new_with_target("freestanding")
        } else if let Some(triple) = target {
            Linker::new_with_target(triple)
        } else {
            Linker::new()
        };
        let runtime_lib = Linker::find_runtime_lib_for_target(target);
        linker
            .link(
                &[&obj_path],
                output_path,
                runtime_lib.as_deref(),
                is_release,
                &mir.module.links,
            )
            .map_err(|e| format!("Link error: {}", e))?;

        Ok(())
    }
}

/// Create a TargetMachine for the host system.
fn create_target_machine(
    optimization: OptimizationLevel,
    triple: &TargetTriple,
) -> Result<inkwell::targets::TargetMachine, String> {
    Target::initialize_all(&InitializationConfig::default());
    let target = Target::from_triple(triple).map_err(|e| format!("Failed to get target: {}", e))?;
    target
        .create_target_machine(
            triple,
            "generic",
            "",
            optimization,
            inkwell::targets::RelocMode::PIC,
            inkwell::targets::CodeModel::Default,
        )
        .ok_or_else(|| "Failed to create target machine".to_string())
}

/// Emit a native object file from an LLVM module using TargetMachine.
/// Run LLVM optimization passes on the module using the new pass manager.
fn optimize_module<'ctx>(module: &inkwell::module::Module<'ctx>, optimization: OptimizationLevel) {
    let triple = module.get_triple();
    let tm = match create_target_machine(optimization, &triple) {
        Ok(tm) => tm,
        Err(_) => return,
    };
    module.set_data_layout(&tm.get_target_data().get_data_layout());
    let opts = PassBuilderOptions::create();
    opts.set_verify_each(false);
    opts.set_debug_logging(false);
    let pipeline = match optimization {
        OptimizationLevel::Aggressive => "default<O3>",
        OptimizationLevel::Default => "default<O2>",
        _ => "default<O1>",
    };
    let _ = module.run_passes(pipeline, &tm, opts);
}

fn emit_object(
    module: &inkwell::module::Module,
    path: &Path,
    optimization: OptimizationLevel,
) -> Result<(), String> {
    let triple = module.get_triple();
    let target_machine = create_target_machine(optimization, &triple)?;
    module.set_data_layout(&target_machine.get_target_data().get_data_layout());
    target_machine
        .write_to_file(module, FileType::Object, path)
        .map_err(|e| format!("Failed to emit object file: {}", e))?;
    Ok(())
}

pub struct ParsedOutput {
    pub program: Program,
}

pub struct CheckedOutput {
    pub program: Program,
    pub analyzer: SemanticAnalyzer,
    pub file_id: usize,
}

pub struct MirOutput {
    pub module: MirModule,
    pub analyzer: SemanticAnalyzer,
    pub move_errors: Vec<String>,
}

/// Rename a declaration's name field to the given alias.
fn rename_decl(decl: &mut byc_core::ast::Decl, new_name: &str) {
    use byc_core::ast::Decl;
    match decl {
        Decl::Function(f) => f.name = new_name.to_string(),
        Decl::Variable(v) => v.name = new_name.to_string(),
        Decl::Constant(c) => c.name = new_name.to_string(),
        Decl::Class(c) => c.name = new_name.to_string(),
        Decl::AbstractClass(a) => a.name = new_name.to_string(),
        Decl::Struct(s) => s.name = new_name.to_string(),
        Decl::Enum(e) => e.name = new_name.to_string(),
        Decl::Contract(c) => c.name = new_name.to_string(),
        Decl::TypeAlias(t) => t.name = new_name.to_string(),
        Decl::Use(_) | Decl::Import(_) | Decl::FromImport(_) => {}
        Decl::Link(_, _) => {}
        Decl::Expression(_) => {}
    }
}

/// Imported declarations are analyzed in the caller's source map. Their
/// parser spans refer to a different file and cannot be rendered accurately
/// here, so point declaration-level diagnostics at the import site rather
/// than displaying a misleading line from the consuming source.
fn set_declaration_spans(declarations: &mut [byc_core::ast::Decl], span: byc_core::span::Span) {
    use byc_core::ast::Decl;
    for declaration in declarations {
        match declaration {
            Decl::Function(function) => function.span = span,
            Decl::Variable(variable) => variable.span = span,
            Decl::Constant(constant) => constant.span = span,
            Decl::Class(class) => class.span = span,
            Decl::AbstractClass(class) => class.span = span,
            Decl::Struct(structure) => structure.span = span,
            Decl::Enum(enumeration) => enumeration.span = span,
            Decl::Contract(contract) => contract.span = span,
            Decl::TypeAlias(alias) => alias.span = span,
            Decl::Use(_)
            | Decl::Import(_)
            | Decl::FromImport(_)
            | Decl::Link(_, _)
            | Decl::Expression(_) => {}
        }
    }
}

fn declaration_name(decl: &byc_core::ast::Decl) -> Option<&str> {
    use byc_core::ast::Decl;
    match decl {
        Decl::Function(f) => Some(&f.name),
        Decl::Variable(v) => Some(&v.name),
        Decl::Constant(c) => Some(&c.name),
        Decl::Class(c) => Some(&c.name),
        Decl::AbstractClass(c) => Some(&c.name),
        Decl::Struct(s) => Some(&s.name),
        Decl::Enum(e) => Some(&e.name),
        Decl::Contract(c) => Some(&c.name),
        Decl::TypeAlias(t) => Some(&t.name),
        Decl::Link(_, _)
        | Decl::Use(_)
        | Decl::Import(_)
        | Decl::FromImport(_)
        | Decl::Expression(_) => None,
    }
}

fn is_public_declaration(decl: &byc_core::ast::Decl) -> bool {
    use byc_core::ast::{Decl, Visibility};
    match decl {
        Decl::Function(f) => f.visibility == Visibility::Public,
        _ => declaration_name(decl).is_some_and(|name| !name.starts_with('_')),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn injected_prelude_does_not_shift_user_token_spans() {
        let prefix = "prelude line one\nprelude line two";
        let source = "fn main() i32:\n    return missing_name\n";
        let full_source = format!("{prefix}\n{source}");
        let mut lexer = Lexer::new(&full_source);
        let mut tokens = lexer.tokenize();
        rebase_tokens_after_prefix(&mut tokens, prefix);
        let token = tokens
            .iter()
            .find(|token| {
                token.kind == byc_frontend::token::TokenKind::Identifier("missing_name".into())
            })
            .expect("identifier token");
        assert_eq!(token.span.start.line, 2);
        assert_eq!(
            token.span.start.offset,
            source.find("missing_name").unwrap()
        );
    }

    fn resolve_fixture_import(source: &str) -> Result<Program, String> {
        let root = std::env::temp_dir().join(format!(
            "byle-import-visibility-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        std::fs::write(
            root.join("fixture.by"),
            "fn visible():\n    pass\n\nfn _protected():\n    pass\n\nfn __secret():\n    pass\n\nclass PublicClass:\n    pass\n\nclass _HiddenClass:\n    pass\n\nenum PublicEnum:\n    Ready\n\nenum _HiddenEnum:\n    Hidden\n\ntype PublicAlias = i32\ntype _HiddenAlias = i64\n",
        )
        .map_err(|e| e.to_string())?;
        let mut lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer.tokenize());
        let mut program = parser.parse()?;
        let main_path = root.join("main.by");
        let result = Pipeline::resolve_imports(&mut program, main_path.to_str().unwrap());
        let _ = std::fs::remove_dir_all(&root);
        result.map(|()| program)
    }

    #[test]
    fn module_import_expansion_exposes_only_public_declarations() {
        let program = resolve_fixture_import("use fixture\n").unwrap();
        let names: Vec<&str> = program
            .declarations
            .iter()
            .filter_map(declaration_name)
            .collect();
        assert!(names.contains(&"visible"), "{names:?}");
        assert!(names.contains(&"PublicClass"), "{names:?}");
        assert!(names.contains(&"PublicEnum"), "{names:?}");
        assert!(names.contains(&"PublicAlias"), "{names:?}");
        assert!(!names.contains(&"protected"), "{names:?}");
        assert!(!names.contains(&"secret"), "{names:?}");
        assert!(!names.contains(&"_HiddenClass"), "{names:?}");
        assert!(!names.contains(&"_HiddenEnum"), "{names:?}");
        assert!(!names.contains(&"_HiddenAlias"), "{names:?}");
    }

    #[test]
    fn explicit_import_rejects_non_public_declarations() {
        let result = resolve_fixture_import("from fixture import secret\n");
        assert!(result.unwrap_err().contains("not a public declaration"));
    }

    #[test]
    fn explicit_import_rejects_non_public_types_and_aliases() {
        for name in ["_HiddenClass", "_HiddenEnum", "_HiddenAlias"] {
            let source = format!("from fixture import {name}\n");
            let result = resolve_fixture_import(&source);
            assert!(
                result.unwrap_err().contains("not a public declaration"),
                "non-public symbol {name} was importable"
            );
        }
    }

    fn compile(source: &str) -> Result<MirOutput, String> {
        Pipeline::mir_source(source, "test.by")
    }

    fn compiles_clean(source: &str) -> bool {
        let source = source.to_owned();
        std::thread::Builder::new()
            .name("pipeline-compile-test".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(move || match compile(&source) {
                Ok(output) => output.move_errors.is_empty(),
                Err(_) => false,
            })
            .expect("spawn compiler test thread")
            .join()
            .expect("compiler test thread must not panic")
    }

    #[test]
    fn generic_parent_layout_and_methods_are_specialized_in_mir() {
        let source = r#"
class Parent<T: Copy>:
    value: T
    new(value: T):
        this.value = value
    fn get() T:
        return this.value

class Child :: Parent<i32>:
    new(value: i32):
        super(value)
    fn read() i32:
        return this.get()
"#;
        let output = compile(source).expect("generic base syntax should reach MIR");

        assert!(
            !output.analyzer.has_errors(),
            "concrete generic parent should pass semantic checking: {:?}",
            output.analyzer.type_checker.reporter.diagnostics()
        );
        let parent_method = output
            .module
            .functions
            .iter()
            .find(|function| function.name == "Parent__i32::get")
            .expect("concrete generic parent method should be lowered");
        assert_eq!(parent_method.return_type, byc_mir::mir::MirType::I32);
        let parent_this_type = parent_method
            .params
            .first()
            .expect("generic parent method has implicit this");
        assert!(
            matches!(parent_this_type, byc_mir::mir::MirType::Struct(name, fields)
                if name == "Parent__i32"
                    && fields.iter().any(|(field, ty)|
                        field == "value" && *ty == byc_mir::mir::MirType::I32)),
            "specialized parent layout should contain value: i32; got {parent_this_type:?}"
        );
        let parent_initializer = output
            .module
            .functions
            .iter()
            .find(|function| function.name == "Parent__i32::__byle_init")
            .expect("generic parent initializer should be specialized");
        assert_eq!(parent_initializer.params[1], byc_mir::mir::MirType::I32);
        let child_initializer = output
            .module
            .functions
            .iter()
            .find(|function| function.name == "Child::__byle_init")
            .expect("derived class initializer should be lowered");
        assert!(
            child_initializer.basic_blocks.iter().any(|block| {
                block.insts.iter().any(|instruction| {
                    matches!(instruction, byc_mir::mir::MirInst::Call { name, .. }
                        if name == "Parent__i32::__byle_init")
                })
            }),
            "super(value) should call the specialized generic parent initializer"
        );
        let child_reader = output
            .module
            .functions
            .iter()
            .find(|function| function.name == "Child::read")
            .expect("derived method should be lowered");
        assert!(
            child_reader.basic_blocks.iter().any(|block| {
                block.insts.iter().any(|instruction| {
                    matches!(instruction, byc_mir::mir::MirInst::Call { name, .. }
                        if name == "Parent__i32::get")
                })
            }),
            "inherited method dispatch should use the specialized parent method"
        );

        let context = inkwell::context::Context::create();
        let mut codegen = byc_backend::codegen::Codegen::new(&context, "generic_parent_test");
        codegen
            .compile_with_ssa(&output.module)
            .expect("generic parent MIR should lower to valid LLVM IR");
    }

    #[test]
    fn generic_child_forwards_parent_type_and_inherited_dispatch_in_mir() {
        std::thread::Builder::new()
            .name("generic-child-forwarding-mir-test".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                let source = r#"
class Parent<T: Copy>:
    value: T
    Parent(value: T):
        this.value = value
    fn get() T:
        return this.value

class Child<T: Copy> :: Parent<T>:
    Child(value: T):
        super(value)
    fn read() T:
        return this.get()

fn main() i32:
    child = Child(73)
    return child.read()
"#;
                let output = compile(source).expect("forwarded generic parent should reach MIR");
                assert!(
                    !output.analyzer.has_errors(),
                    "forwarded generic parent should pass semantic checking: {:?}",
                    output.analyzer.type_checker.reporter.diagnostics()
                );
                let child_reader = output
                    .module
                    .functions
                    .iter()
                    .find(|function| function.name == "Child__i32::read")
                    .expect("generic child method should be specialized");
                assert_eq!(child_reader.return_type, byc_mir::mir::MirType::I32);
                assert!(
                    child_reader.basic_blocks.iter().any(|block| {
                        block.insts.iter().any(|instruction| {
                            matches!(instruction, byc_mir::mir::MirInst::Call { name, .. }
                        if name == "Parent__i32::get")
                        })
                    }),
                    "forwarded inherited method should dispatch through Parent__i32"
                );
                let child_constructor = output
                    .module
                    .functions
                    .iter()
                    .find(|function| function.name == "Child__i32::__byle_ctor")
                    .expect("generic child constructor should be specialized");
                assert!(
                    !child_constructor.basic_blocks.iter().any(|block| {
                        block.insts.iter().any(|instruction| {
                            matches!(instruction, byc_mir::mir::MirInst::Call { name, .. }
                        if name == "__byle_super__")
                        })
                    }),
                    "super(...) should be lowered as parent initialization, not an unresolved call"
                );
            })
            .expect("spawn generic child forwarding test thread")
            .join()
            .expect("generic child forwarding test thread must not panic");
    }

    #[test]
    fn concrete_child_specializes_generic_parent_chain_before_constructor_lowering() {
        let source = r#"
class Parent<T>:
    value: T

class Child<T> :: Parent<T>:
    pass

class TextChild :: Child<str>:
    TextChild(value: str):
        this.value = value.clone()

fn main() i32:
    child = TextChild("owned")
    return 0
"#;
        let output = compile(source).expect("concrete generic parent chain should reach MIR");
        assert!(
            !output.analyzer.has_errors(),
            "concrete generic parent chain should pass semantic checking: {:?}",
            output.analyzer.type_checker.reporter.diagnostics()
        );
        let child_initializer = output
            .module
            .functions
            .iter()
            .find(|function| function.name == "Child__str::__byle_init")
            .expect("generic child initializer should be specialized");
        assert!(
            child_initializer
                .params
                .iter()
                .any(|parameter| { *parameter == byc_mir::mir::MirType::Str }),
            "generic child initializer should use the concrete parent field type"
        );
        assert!(
            output
                .module
                .functions
                .iter()
                .any(|function| function.name == "Parent__str::__byle_init"),
            "concrete generic parent initializer should be emitted"
        );
        assert!(
            !output
                .module
                .functions
                .iter()
                .any(|function| function.name == "Parent__T::__byle_init"),
            "generic parent template must not be emitted as a runtime initializer"
        );
    }

    #[test]
    fn partially_built_struct_drops_owned_fields_before_result_propagation() {
        std::thread::Builder::new()
            .name("partial-aggregate-cleanup-mir-test".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                let source = r#"
struct Message:
    body: str
    code: i32

fn lookup_code(fail: bool) i32!:
    if fail:
        return error("lookup failed")
    return ok(204)

fn build_message(fail: bool, source: &str) Message!:
    message = Message {
        body: source.clone(),
        code: lookup_code(fail)!
    }
    return ok(message)
"#;
                let output = compile(source)
                    .expect("source should pass parsing and semantic checks");
                assert!(output.move_errors.is_empty(), "{:?}", output.move_errors);
                let function = output
                    .module
                    .functions
                    .iter()
                    .find(|function| function.name == "build_message")
                    .expect("lowered build_message function");
                let early_error_return_frees_owned_field =
                    function.basic_blocks.iter().any(|block| {
                        matches!(
                            block.terminator,
                            byc_mir::mir::MirTerminator::Return(
                                byc_mir::mir::MirValue::Local(_)
                            )
                        ) && block.insts.iter().any(|instruction| {
                            matches!(instruction, byc_mir::mir::MirInst::Call { name, .. } if name == "by_free")
                        })
                    });
                assert!(
                    early_error_return_frees_owned_field,
                    "the Result! error return must free the earlier cloned struct field"
                );
            })
            .expect("spawn MIR inspection thread")
            .join()
            .expect("MIR inspection thread should pass");
    }

    #[test]
    fn class_default_error_drops_previously_evaluated_owned_field() {
        std::thread::Builder::new()
            .name("class-default-cleanup-mir-test".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                let source = r#"
fn fail_default_code() i32!:
    return error("class default failed")

class Message:
    body: str
    code: i32 = fail_default_code()!

fn build_message(source: &str) Message!:
    message = Message { body: source.clone() }
    return ok(message)
"#;
                let output = compile(source)
                    .expect("source should pass parsing and semantic checks");
                assert!(output.move_errors.is_empty(), "{:?}", output.move_errors);
                let function = output
                    .module
                    .functions
                    .iter()
                    .find(|function| function.name == "build_message")
                    .expect("lowered build_message function");
                let error_return_frees_owned_field = function.basic_blocks.iter().any(|block| {
                    matches!(
                        block.terminator,
                        byc_mir::mir::MirTerminator::Return(
                            byc_mir::mir::MirValue::Local(_)
                        )
                    ) && block.insts.iter().any(|instruction| {
                        matches!(instruction, byc_mir::mir::MirInst::Call { name, .. } if name == "by_free")
                    })
                });
                assert!(
                    error_return_frees_owned_field,
                    "the class-default error return must free the earlier cloned field"
                );
            })
            .expect("spawn MIR inspection thread")
            .join()
            .expect("class-default MIR inspection thread should pass");
    }

    #[test]
    fn owned_field_replacement_emits_cleanup() {
        let source = "class Holder:\n    value: ^str\n    items: ^[i32]\n    new(^value: str, ^items: [i32]):\n        this.value = value\n        this.items = items\n    fn replace(^next: str, ^next_items: [i32]) i32:\n        this.value = next\n        this.items = next_items\n        return 0\n";
        let output = compile(source).expect("parse and lower");
        let function = output
            .module
            .functions
            .iter()
            .find(|f| f.name == "Holder::replace")
            .unwrap();
        assert!(
            output.move_errors.is_empty(),
            "{:?}\n{function:#?}",
            output.move_errors
        );
        assert!(
            function.basic_blocks.iter().any(|block| {
                block.insts.iter().any(|inst|
            matches!(inst, byc_mir::mir::MirInst::Call { name, .. } if name == "by_free")
        )
            }),
            "replacement should drop the old owned value: {function:#?}"
        );
        assert!(
            function.basic_blocks.iter().any(|block| {
                block.insts.iter().any(|inst|
                    matches!(inst, byc_mir::mir::MirInst::Call { name, .. } if name == "by_list_free")
                )
            }),
            "replacement should release the previous list handle: {function:#?}"
        );
        let constructor = output
            .module
            .functions
            .iter()
            .find(|f| f.name == "Holder::__byle_ctor")
            .expect("lowered constructor");
        assert!(
            constructor.basic_blocks.iter().all(|block| {
                block.insts.iter().all(|inst|
                !matches!(inst, byc_mir::mir::MirInst::Call { name, .. } if name == "by_free" || name == "by_list_free")
            )
            }),
            "initializing the field in new must not free uninitialized storage: {constructor:#?}"
        );
    }

    // === Should succeed: no move errors ===

    #[test]
    fn test_copy_types_no_move_error() {
        assert!(compiles_clean(
            "fn f():\n    x := 5\n    y := x\n    print(str(x))\n"
        ));
    }

    #[test]
    fn test_clone_allows_reuse() {
        assert!(compiles_clean(
            "\
fn f():\n    s = \"hello\"\n    s2 = s.clone()\n    print(s)\n    print(s2)\n"
        ));
    }

    #[test]
    fn test_print_borrows() {
        assert!(compiles_clean(
            "\
fn f():\n    s = \"hello\"\n    print(s)\n    print(s)\n"
        ));
    }

    #[test]
    fn test_param_not_freed() {
        assert!(compiles_clean(
            "\
fn f(s: str) str:\n    s.clone()\n"
        ));
    }

    #[test]
    fn test_if_else_clone() {
        assert!(compiles_clean(
            "\
fn f(x: str) str:\n    if true:\n        x.clone()\n    else:\n        x.clone()\n"
        ));
    }

    #[test]
    fn test_strlen_borrows() {
        assert!(compiles_clean(
            "\
fn f(s: str):\n    print(str(len(s)))\n    print(s)\n"
        ));
    }

    // === Borrow-by-default: same value can be passed to multiple fns ===

    #[test]
    fn test_borrow_by_default_string() {
        assert!(compiles_clean(
            "\
fn read(s: str):\n    print(s)\n
fn f():\n    msg = \"hello\"\n    read(msg)\n    read(msg)\n"
        ));
    }

    #[test]
    fn test_borrow_by_default_list() {
        assert!(compiles_clean(
            "\
fn process(v: list<i32>):\n    print(str(len(v)))\n
fn f():\n    vals = [1, 2, 3]\n    process(vals)\n    process(vals)\n"
        ));
    }

    #[test]
    fn test_param_non_consuming() {
        // Parameters are borrowed by default — calling a fn doesn't consume
        assert!(compiles_clean(
            "\
fn take(s: str):\n    _ = s\n
fn f():\n    s = \"hello\"\n    take(s)\n    take(s)\n"
        ));
    }
}

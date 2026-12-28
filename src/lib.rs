// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-uuidparse engine — a faithful port of util-linux 2.41.3
//! `misc-utils/uuidparse.c`.
//!
//! UUID decoding uses libuuid (`uuid_parse`, `uuid_variant`,
//! `uuid_type`, `uuid_time`, `uuid_is_null`) and table rendering uses
//! libsmartcols — both via `dlopen`/`dlsym`, so probe results and
//! column geometry match the C tool by construction.
//!
//! `unsafe` is used for the dlopen/dlsym FFI — no safe-std equivalent
//! exists.

use std::ffi::{CStr, CString};
use std::sync::OnceLock;

// ------------------------------------------------------------------
// column model (uuidparse.c `struct colinfo`/`infos`)
// ------------------------------------------------------------------

pub const COL_UUID: usize = 0;
pub const COL_VARIANT: usize = 1;
pub const COL_TYPE: usize = 2;
pub const COL_TIME: usize = 3;
pub const MAX_COLUMNS: usize = 8; // ARRAY_SIZE(infos) * 2

/// (name, width hint, help) — whint is f64 in scols.
pub const COLS: &[(&str, f64, &str)] = &[
    ("UUID", 37.0, "unique identifier"),
    ("VARIANT", 9.0, "variant name"),
    ("TYPE", 10.0, "type name"),
    ("TIME", 31.0, "timestamp"),
];

/// `column_name_to_id` — case-insensitive exact match; on failure the
/// C code warns with the token start (prints to end of list, handled
/// by the caller which has the full list).
pub fn column_name_to_id(name: &[u8]) -> Option<usize> {
    for (i, (cn, _, _)) in COLS.iter().enumerate() {
        if name.eq_ignore_ascii_case(cn.as_bytes()) {
            return Some(i);
        }
    }
    None
}

/// Error from the idarray parsers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdErr {
    /// C return code (-1 generic / -2 capacity)
    Code(i32),
    /// unknown column — `begin` offset into the (post-'+'-strip) list;
    /// C warnx prints from there to end of string.
    Unknown { begin: usize },
}

/// `string_to_idarray` — comma-separated ids appended at `ary[pos..]`.
fn string_to_idarray(
    list: &[u8],
    ary: &mut [usize; MAX_COLUMNS],
    pos: usize,
) -> Result<usize, IdErr> {
    if list.is_empty() || pos > MAX_COLUMNS {
        return Err(IdErr::Code(-1));
    }
    let mut n = pos;
    let mut begin: Option<usize> = None;
    let mut p = 0usize;
    while p < list.len() {
        if n >= MAX_COLUMNS {
            return Err(IdErr::Code(-2));
        }
        if begin.is_none() {
            begin = Some(p);
        }
        let mut end: Option<usize> = None;
        if list[p] == b',' {
            end = Some(p);
        }
        if p + 1 >= list.len() {
            end = Some(p + 1);
        }
        let (b, e) = match (begin, end) {
            (Some(b), Some(e)) => (b, e),
            _ => {
                p += 1;
                continue;
            }
        };
        if e <= b {
            return Err(IdErr::Code(-1));
        }
        match column_name_to_id(&list[b..e]) {
            Some(id) => {
                ary[n] = id;
                n += 1;
            }
            None => {
                // C warnx("unknown column: %s", begin) — `begin` is not
                // NUL-terminated at the token end, so the message runs
                // to the end of the whole list. Caller formats it.
                return Err(IdErr::Unknown { begin: b });
            }
        }
        begin = None;
        if e >= list.len() {
            break;
        }
        p += 1;
    }
    Ok(n - pos)
}

/// `string_add_to_idarray` — '+' prefix appends, else replaces.
/// On `IdErr::Unknown`, `list` still refers to the original outarg so
/// the caller can print from the token start (post-'+'-strip offset is
/// `begin + (stripped ? 1 : 0)`).
pub fn string_add_to_idarray(
    list: &[u8],
    columns: &mut [usize; MAX_COLUMNS],
    ncolumns: &mut usize,
) -> Result<(), IdErr> {
    if list.is_empty() || *ncolumns > MAX_COLUMNS {
        return Err(IdErr::Code(-1));
    }
    let (list_add, replace, strip) = if list[0] == b'+' {
        (&list[1..], false, 1usize)
    } else {
        (list, true, 0usize)
    };
    if replace {
        *ncolumns = 0;
    }
    let pos = *ncolumns;
    match string_to_idarray(list_add, columns, pos) {
        Ok(added) => {
            *ncolumns = pos + added;
            Ok(())
        }
        Err(IdErr::Unknown { begin }) => Err(IdErr::Unknown {
            begin: begin + strip,
        }),
        Err(e) => Err(e),
    }
}

// ------------------------------------------------------------------
// libuuid FFI
// ------------------------------------------------------------------

pub const UUID_VARIANT_NCS: i32 = 0;
pub const UUID_VARIANT_DCE: i32 = 1;
pub const UUID_VARIANT_MICROSOFT: i32 = 2;
// UUID_VARIANT_OTHER = 3 (default arm)

pub const UUID_TYPE_DCE_NIL: i32 = 0;
pub const UUID_TYPE_DCE_TIME: i32 = 1;
pub const UUID_TYPE_DCE_SECURITY: i32 = 2;
pub const UUID_TYPE_DCE_MD5: i32 = 3;
pub const UUID_TYPE_DCE_RANDOM: i32 = 4;
pub const UUID_TYPE_DCE_SHA1: i32 = 5;
pub const UUID_TYPE_DCE_TIME_V6: i32 = 6;
pub const UUID_TYPE_DCE_TIME_V7: i32 = 7;
pub const UUID_TYPE_DCE_VENDOR: i32 = 8;

pub const UUID_STR_LEN: usize = 37;

struct UuidFn {
    _lib: usize,
    parse: unsafe extern "C" fn(*const libc::c_char, *mut libc::c_uchar) -> libc::c_int,
    variant: unsafe extern "C" fn(*const libc::c_uchar) -> libc::c_int,
    type_: unsafe extern "C" fn(*const libc::c_uchar) -> libc::c_int,
    time: unsafe extern "C" fn(*const libc::c_uchar, *mut Timeval) -> libc::time_t,
    is_null: unsafe extern "C" fn(*const libc::c_uchar) -> libc::c_int,
}

#[repr(C)]
pub struct Timeval {
    pub tv_sec: i64,
    pub tv_usec: i64,
}

#[allow(clippy::missing_transmute_annotations)]
fn uuid_fn() -> Option<&'static UuidFn> {
    static FNS: OnceLock<Option<UuidFn>> = OnceLock::new();
    FNS.get_or_init(|| unsafe {
        let lib = CString::new("libuuid.so.1").unwrap();
        let h = libc::dlopen(lib.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL);
        if h.is_null() {
            return None;
        }
        macro_rules! sym {
            ($n:literal, $t:ty) => {{
                let p = libc::dlsym(h, concat!($n, "\0").as_ptr() as *const libc::c_char);
                if p.is_null() {
                    return None;
                }
                std::mem::transmute::<*mut libc::c_void, $t>(p)
            }};
        }
        Some(UuidFn {
            _lib: h as usize,
            parse: sym!("uuid_parse", _),
            variant: sym!("uuid_variant", _),
            type_: sym!("uuid_type", _),
            time: sym!("uuid_time64", _),
            is_null: sym!("uuid_is_null", _),
        })
    })
    .as_ref()
}

/// `uuid_parse()` — returns the 16 raw bytes or None on parse failure.
pub fn uuid_parse(s: &[u8]) -> Option<[u8; 16]> {
    let f = uuid_fn()?;
    let cs = CString::new(s).ok()?;
    let mut out = [0u8; 16];
    let rc = unsafe { (f.parse)(cs.as_ptr(), out.as_mut_ptr()) };
    if rc == 0 {
        Some(out)
    } else {
        None
    }
}

pub fn uuid_variant(u: &[u8; 16]) -> i32 {
    let f = uuid_fn().unwrap();
    unsafe { (f.variant)(u.as_ptr()) }
}

pub fn uuid_type(u: &[u8; 16]) -> i32 {
    let f = uuid_fn().unwrap();
    unsafe { (f.type_)(u.as_ptr()) }
}

pub fn uuid_time(u: &[u8; 16]) -> Timeval {
    let f = uuid_fn().unwrap();
    let mut tv = Timeval {
        tv_sec: 0,
        tv_usec: 0,
    };
    unsafe {
        (f.time)(u.as_ptr(), &mut tv);
    }
    tv
}

pub fn uuid_is_null(u: &[u8; 16]) -> bool {
    let f = uuid_fn().unwrap();
    let r = unsafe { (f.is_null)(u.as_ptr()) };
    r != 0
}

// ------------------------------------------------------------------
// strtimeval_iso(ISO_TIMESTAMP_COMMA) port (lib/timeutils.c)
// ------------------------------------------------------------------

/// `strtimeval_iso(tv, ISO_TIMESTAMP_COMMA, buf, bufsz)` — returns the
/// formatted string or None on range error (warnx printed by caller is
/// unreachable for uuid_time outputs in practice).
pub fn strtimeval_iso_comma(tv: &Timeval) -> Option<String> {
    // strtimespec_iso: localtime_r(&tv_sec)
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::localtime_r(&tv.tv_sec, &mut tm) };
    if rc.is_null() {
        return None;
    }
    // format_iso_time: "%4ld-%02d-%02d %02d:%02d:%02d,%06u%+03d:%02d"
    let usec = (tv.tv_usec * 1000) / 1_000_000; // nsec = usec*1000; usec_out = nsec/1000
    let _ = usec;
    let nsec = tv.tv_usec * 1000;
    let usec2 = nsec / 1000;
    let tmin = tm_gmtoff(&tm) / 60;
    let zhour = tmin / 60; // C trunc toward zero
    let zmin = (tmin % 60).abs();
    Some(format!(
        "{:4}-{:02}-{:02} {:02}:{:02}:{:02},{:06}{:+03}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec,
        usec2 as u32,
        zhour,
        zmin
    ))
}

fn tm_gmtoff(tm: &libc::tm) -> i64 {
    // glibc struct tm carries tm_gmtoff; the libc crate exposes it on
    // linux-gnu targets.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        tm.tm_gmtoff
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    {
        // Fallback: compute offset via mktime/gmtime difference.
        let _ = tm;
        0
    }
}

// ------------------------------------------------------------------
// libsmartcols FFI
// ------------------------------------------------------------------

type ScTable = libc::c_void;
type ScColumn = libc::c_void;
type ScLine = libc::c_void;

struct ScFn {
    _lib: usize,
    new_table: unsafe extern "C" fn() -> *mut ScTable,
    unref_table: unsafe extern "C" fn(*mut ScTable),
    enable_json: unsafe extern "C" fn(*mut ScTable, libc::c_int) -> libc::c_int,
    enable_noheadings: unsafe extern "C" fn(*mut ScTable, libc::c_int) -> libc::c_int,
    enable_raw: unsafe extern "C" fn(*mut ScTable, libc::c_int) -> libc::c_int,
    set_name: unsafe extern "C" fn(*mut ScTable, *const libc::c_char) -> libc::c_int,
    new_column:
        unsafe extern "C" fn(*mut ScTable, *const libc::c_char, f64, libc::c_int) -> *mut ScColumn,
    new_line: unsafe extern "C" fn(*mut ScTable, *mut ScLine) -> *mut ScLine,
    refer_data: unsafe extern "C" fn(*mut ScLine, usize, *mut libc::c_char) -> libc::c_int,
    print_table: unsafe extern "C" fn(*mut ScTable) -> libc::c_int,
    init_debug: unsafe extern "C" fn(libc::c_int),
}

#[allow(clippy::missing_transmute_annotations)]
fn scols() -> Option<&'static ScFn> {
    static FNS: OnceLock<Option<ScFn>> = OnceLock::new();
    FNS.get_or_init(|| unsafe {
        let lib = CString::new("libsmartcols.so.1").unwrap();
        let h = libc::dlopen(lib.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL);
        if h.is_null() {
            return None;
        }
        macro_rules! sym {
            ($n:literal, $t:ty) => {{
                let p = libc::dlsym(h, concat!($n, "\0").as_ptr() as *const libc::c_char);
                if p.is_null() {
                    return None;
                }
                std::mem::transmute::<*mut libc::c_void, $t>(p)
            }};
        }
        Some(ScFn {
            _lib: h as usize,
            new_table: sym!("scols_new_table", _),
            unref_table: sym!("scols_unref_table", _),
            enable_json: sym!("scols_table_enable_json", _),
            enable_noheadings: sym!("scols_table_enable_noheadings", _),
            enable_raw: sym!("scols_table_enable_raw", _),
            set_name: sym!("scols_table_set_name", _),
            new_column: sym!("scols_table_new_column", _),
            new_line: sym!("scols_table_new_line", _),
            refer_data: sym!("scols_line_refer_data", _),
            print_table: sym!("scols_print_table", _),
            init_debug: sym!("scols_init_debug", _),
        })
    })
    .as_ref()
}

// ------------------------------------------------------------------
// table fill (fill_table_row / print_output)
// ------------------------------------------------------------------

/// `fill_table_row` — appends one row; `cells[i]` is Some(text) or
/// None for an empty cell (C leaves str NULL → no refer_data call).
pub fn row_cells(
    uuid_str: &[u8],
    ncolumns: usize,
    columns: &[usize; MAX_COLUMNS],
) -> Vec<Option<String>> {
    let parsed = uuid_parse(uuid_str);
    let (invalid, variant, type_) = match &parsed {
        None => (true, -1, -1),
        Some(u) => (false, uuid_variant(u), uuid_type(u)),
    };
    let mut cells = Vec::with_capacity(ncolumns);
    for &col in &columns[..ncolumns] {
        let s = match col {
            COL_UUID => Some(String::from_utf8_lossy(uuid_str).into_owned()),
            COL_VARIANT => {
                if invalid {
                    Some("invalid".to_string())
                } else {
                    match variant {
                        UUID_VARIANT_NCS => Some("NCS".to_string()),
                        UUID_VARIANT_DCE => Some("DCE".to_string()),
                        UUID_VARIANT_MICROSOFT => Some("Microsoft".to_string()),
                        _ => Some("other".to_string()),
                    }
                }
            }
            COL_TYPE => {
                if invalid {
                    Some("invalid".to_string())
                } else if variant != UUID_VARIANT_DCE {
                    None
                } else {
                    let u = parsed.as_ref().unwrap();
                    match type_ {
                        UUID_TYPE_DCE_NIL => {
                            if uuid_is_null(u) {
                                Some("nil".to_string())
                            } else {
                                Some("unknown".to_string())
                            }
                        }
                        UUID_TYPE_DCE_TIME => Some("time-based".to_string()),
                        UUID_TYPE_DCE_TIME_V6 => Some("time-v6".to_string()),
                        UUID_TYPE_DCE_TIME_V7 => Some("time-v7".to_string()),
                        UUID_TYPE_DCE_SECURITY => Some("DCE".to_string()),
                        UUID_TYPE_DCE_MD5 => Some("name-based".to_string()),
                        UUID_TYPE_DCE_RANDOM => Some("random".to_string()),
                        UUID_TYPE_DCE_SHA1 => Some("sha1-based".to_string()),
                        UUID_TYPE_DCE_VENDOR => Some("vendor".to_string()),
                        _ => Some("unknown".to_string()),
                    }
                }
            }
            COL_TIME => {
                if invalid {
                    Some("invalid".to_string())
                } else if variant != UUID_VARIANT_DCE {
                    None
                } else if type_ == UUID_TYPE_DCE_TIME
                    || type_ == UUID_TYPE_DCE_TIME_V6
                    || type_ == UUID_TYPE_DCE_TIME_V7
                {
                    let u = parsed.as_ref().unwrap();
                    strtimeval_iso_comma(&uuid_time(u))
                } else {
                    None
                }
            }
            _ => unreachable!(),
        };
        cells.push(s);
    }
    cells
}

/// `print_output` — build and print the scols table.
/// Returns 0 on success; the C tool errx()s on allocation failure.
pub fn print_output(
    json: bool,
    no_headings: bool,
    raw: bool,
    ncolumns: usize,
    columns: &[usize; MAX_COLUMNS],
    rows: &[Vec<u8>],
) -> i32 {
    let Some(f) = scols() else {
        return 1;
    };
    unsafe {
        (f.init_debug)(0);
        let tb = (f.new_table)();
        if tb.is_null() {
            return 1;
        }
        if json {
            (f.enable_json)(tb, 1);
            let name = CString::new("uuids").unwrap();
            (f.set_name)(tb, name.as_ptr());
        }
        (f.enable_noheadings)(tb, no_headings as libc::c_int);
        (f.enable_raw)(tb, raw as libc::c_int);
        for i in 0..ncolumns {
            let (name, whint, _) = COLS[columns[i]];
            let cname = CString::new(name).unwrap();
            let col = (f.new_column)(tb, cname.as_ptr(), whint, 0);
            if col.is_null() {
                (f.unref_table)(tb);
                return 1;
            }
        }
        for r in rows {
            let ln = (f.new_line)(tb, std::ptr::null_mut());
            if ln.is_null() {
                (f.unref_table)(tb);
                return 1;
            }
            let cells = row_cells(r, ncolumns, columns);
            for (i, cell) in cells.iter().enumerate() {
                if let Some(s) = cell {
                    let cs = CString::new(s.as_bytes()).unwrap_or_default();
                    let mut buf = cs.into_bytes_with_nul();
                    let ptr = buf.as_mut_ptr() as *mut libc::c_char;
                    if (f.refer_data)(ln, i, ptr) != 0 {
                        (f.unref_table)(tb);
                        return 1;
                    }
                    std::mem::forget(buf); // scols copies the data
                }
            }
        }
        (f.print_table)(tb);
        (f.unref_table)(tb);
    }
    0
}

// ------------------------------------------------------------------
// stdin scanner — faithful `scanf(" %36[^ \t\n]%*c", uuid)` loop
// ------------------------------------------------------------------

/// Simulate the C loop:
/// `while (scanf(" %36[^ \t\n]%*c", uuid) && !feof(stdin))`
/// Returns the list of tokens (each ≤36 bytes).
pub fn scan_stdin_tokens(input: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    let len = input.len();
    loop {
        // ' ' directive: skip isspace() chars
        while pos < len && matches!(input[pos], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
            pos += 1;
        }
        if pos >= len {
            break; // scanf returns EOF
        }
        // %36[^ \t\n]: up to 36 chars not in {' ','\t','\n'}
        let start = pos;
        while pos < len && pos - start < 36 && !matches!(input[pos], b' ' | b'\t' | b'\n') {
            pos += 1;
        }
        // %*c: consume exactly one char; EOF here sets feof — and the
        // C `while (scanf(...) && !feof(stdin))` then skips the body,
        // so a token ending exactly at EOF is discarded.
        let mut eof = false;
        if pos < len {
            pos += 1;
        } else {
            eof = true;
        }
        if eof {
            break; // !feof(stdin) fails — row NOT emitted
        }
        out.push(input[start..pos - 1].to_vec());
    }
    out
}

// ------------------------------------------------------------------
// misc
// ------------------------------------------------------------------

extern "C" {
    static stdout: *mut libc::FILE;
    static stderr: *mut libc::FILE;
}

/// setlocale(LC_ALL, "").
pub fn init() {
    unsafe {
        libc::setlocale(libc::LC_ALL, c"".as_ptr());
    }
}

/// stdout write through the real FILE.
pub fn stdout_write_pub(s: &[u8]) {
    unsafe {
        libc::fwrite(s.as_ptr() as *const libc::c_void, 1, s.len(), stdout);
    }
}

/// stderr line (never panics).
pub fn stderr_write(s: &[u8]) {
    unsafe {
        libc::fwrite(s.as_ptr() as *const libc::c_void, 1, s.len(), stderr);
    }
}

/// Flush stdout like `close_stdout` — Err(errno) on pending error.
pub fn flush_stdout() -> Result<(), i32> {
    unsafe {
        libc::fflush(stdout);
        if libc::ferror(stdout) != 0 {
            return Err(*libc::__errno_location());
        }
    }
    Ok(())
}

pub fn errno_str(e: i32) -> String {
    unsafe {
        let p = libc::strerror(e);
        if p.is_null() {
            return format!("Unknown error {}", e);
        }
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

#[cfg(test)]
mod extra_tests {
    use super::*;

    #[test]
    fn uuid_time64_v1() {
        let u = uuid_parse(b"6ba7b810-9dad-11d1-80b4-00c04fd430c8").unwrap();
        let tv = uuid_time(&u);
        assert!(tv.tv_sec > 0 && tv.tv_sec < 4_000_000_000);
    }

    #[test]
    fn variant_type_values() {
        let u = uuid_parse(b"550e8400-e29b-41d4-a716-446655440000").unwrap();
        assert_eq!(uuid_variant(&u), UUID_VARIANT_DCE);
        assert_eq!(uuid_type(&u), UUID_TYPE_DCE_RANDOM);
    }

    #[test]
    fn iso_format_shape() {
        let u = uuid_parse(b"6ba7b810-9dad-11d1-80b4-00c04fd430c8").unwrap();
        let s = strtimeval_iso_comma(&uuid_time(&u)).unwrap();
        // "YYYY-MM-DD HH:MM:SS,ffffff+HH:MM"
        assert!(s.contains('-') && s.contains(',') && s.contains('+'));
        assert_eq!(s.len(), 32);
    }

    #[test]
    fn scan_stdin_eof_discards_last() {
        // token ending exactly at EOF is dropped (feof set by %*c)
        let toks = scan_stdin_tokens(b"abc");
        assert!(toks.is_empty());
        let toks = scan_stdin_tokens(b"abc ");
        assert_eq!(toks, vec![b"abc".to_vec()]);
        let toks = scan_stdin_tokens(b"abc\ndef");
        assert_eq!(toks, vec![b"abc".to_vec()]);
    }

    #[test]
    fn scan_stdin_long_token_splits() {
        let toks = scan_stdin_tokens(b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n");
        assert_eq!(toks.len(), 2);
        assert_eq!(toks[0].len(), 36);
        assert_eq!(toks[1].len(), 3);
    }
}

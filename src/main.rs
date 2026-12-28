// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-uuidparse — faithful port of util-linux 2.41.3
//! `misc-utils/uuidparse.c`.

use sigmaos_uuidparse as up;
use std::env;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::process::exit;
use std::sync::OnceLock;

static ARGV0: OnceLock<String> = OnceLock::new();

fn argv0_raw() -> &'static str {
    ARGV0.get().map(|s| s.as_str()).unwrap_or("uuidparse")
}

/// `program_invocation_short_name`.
fn prog() -> String {
    std::path::Path::new(argv0_raw())
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| argv0_raw().to_string())
}

fn stderr_line(s: &str) {
    up::stderr_write(format!("{}\n", s).as_bytes());
}

fn warnx(msg: &str) {
    stderr_line(&format!("{}: {}", prog(), msg));
}

fn usage() -> ! {
    let mut out = String::new();
    out.push('\n');
    out.push_str("Usage:\n");
    out.push_str(&format!(" {} [options] <uuid ...>\n", prog()));
    out.push_str("\nOptions:\n");
    out.push_str(" -J, --json             use JSON output format\n");
    out.push_str(" -n, --noheadings       don't print headings\n");
    out.push_str(" -o, --output <list>    COLUMNS to display (see below)\n");
    out.push_str(" -r, --raw              use the raw output format\n");
    out.push_str(" -h, --help             display this help\n");
    out.push_str(" -V, --version          display version\n\n");
    out.push_str("Available output columns:\n");
    for (name, _, help) in up::COLS {
        out.push_str(&format!(" {:>8}  {}\n", name, help));
    }
    out.push_str("\nFor more details see uuidparse(1).\n");
    up::stdout_write_pub(out.as_bytes());
    finish(0);
}

fn version() -> ! {
    up::stdout_write_pub(b"uuidparse from util-linux 2.41.3\n");
    finish(0);
}

/// close_stdout_atexit equivalent.
fn finish(rc: i32) -> ! {
    if let Err(e) = up::flush_stdout() {
        stderr_line(&format!("{}: write error: {}", prog(), up::errno_str(e)));
        exit(1);
    }
    exit(rc);
}

struct Opts {
    json: bool,
    no_headings: bool,
    raw: bool,
    outarg: Option<Vec<u8>>,
    /// operands after permutation (original order)
    operands: Vec<Vec<u8>>,
}

/// getopt_long replica: "Jno:rVh", longopts [json,noheadings,output,
/// raw,version,help]; exclusivity {J,r}.
fn getopt(args: &[Vec<u8>]) -> Opts {
    const LONGOPTS: &[(&str, bool, u8)] = &[
        ("json", false, b'J'),
        ("noheadings", false, b'n'),
        ("output", true, b'o'),
        ("raw", false, b'r'),
        ("version", false, b'V'),
        ("help", false, b'h'),
    ];
    let mut o = Opts {
        json: false,
        no_headings: false,
        raw: false,
        outarg: None,
        operands: Vec::new(),
    };
    // err_exclusive_options state for {J,r}
    let mut seen_j = false;
    let mut seen_r = false;
    let mut i = 0usize;
    let mut end_of_opts = false;
    while i < args.len() {
        let a = &args[i];
        if end_of_opts {
            o.operands.push(a.clone());
            i += 1;
            continue;
        }
        if a.len() >= 2 && a[0] == b'-' && a[1] == b'-' {
            let body = &a[2..];
            if body.is_empty() {
                end_of_opts = true;
                i += 1;
                continue;
            }
            let (name, attached) = match body.iter().position(|&c| c == b'=') {
                Some(p) => (&body[..p], Some(body[p + 1..].to_vec())),
                None => (body, None),
            };
            if name.is_empty() {
                let mut poss = String::new();
                for (n, _, _) in LONGOPTS {
                    poss.push_str(&format!(" '--{}'", n));
                }
                stderr_line(&format!(
                    "{}: option '--{}' is ambiguous; possibilities:{}",
                    argv0_raw(),
                    String::from_utf8_lossy(body),
                    poss
                ));
                stderr_line(&format!("Try '{} --help' for more information.", prog()));
                exit(1);
            }
            let mut matches: Vec<&(&str, bool, u8)> = LONGOPTS
                .iter()
                .filter(|(n, _, _)| n.as_bytes().starts_with(name))
                .collect();
            if matches.iter().any(|(n, _, _)| n.as_bytes() == name) {
                let exact = *matches
                    .iter()
                    .find(|(n, _, _)| n.as_bytes() == name)
                    .unwrap();
                matches.clear();
                matches.push(exact);
            }
            if matches.is_empty() {
                stderr_line(&format!(
                    "{}: unrecognized option '--{}'",
                    argv0_raw(),
                    String::from_utf8_lossy(name)
                ));
                stderr_line(&format!("Try '{} --help' for more information.", prog()));
                exit(1);
            }
            if matches.len() > 1 {
                let mut poss = String::new();
                for (n, _, _) in &matches {
                    poss.push_str(&format!(" '--{}'", n));
                }
                stderr_line(&format!(
                    "{}: option '--{}' is ambiguous; possibilities:{}",
                    argv0_raw(),
                    String::from_utf8_lossy(body),
                    poss
                ));
                stderr_line(&format!("Try '{} --help' for more information.", prog()));
                exit(1);
            }
            let (lname, has_arg, val) = matches[0];
            let arg: Option<Vec<u8>> = if *has_arg {
                match attached {
                    Some(v) => Some(v),
                    None => {
                        i += 1;
                        if i >= args.len() {
                            stderr_line(&format!(
                                "{}: option '--{}' requires an argument",
                                argv0_raw(),
                                lname
                            ));
                            stderr_line(&format!("Try '{} --help' for more information.", prog()));
                            exit(1);
                        }
                        Some(args[i].clone())
                    }
                }
            } else {
                if attached.is_some() {
                    stderr_line(&format!(
                        "{}: option '--{}' doesn't allow an argument",
                        argv0_raw(),
                        lname
                    ));
                    stderr_line(&format!("Try '{} --help' for more information.", prog()));
                    exit(1);
                }
                None
            };
            match val {
                b'h' => usage(),
                b'V' => version(),
                _ => apply(&mut o, *val, arg.clone(), &mut seen_j, &mut seen_r),
            }
            i += 1;
            continue;
        }
        if a.len() > 1 && a[0] == b'-' {
            let mut j = 1usize;
            while j < a.len() {
                let c = a[j];
                match c {
                    b'h' => usage(),
                    b'V' => version(),
                    b'J' | b'n' | b'r' => {
                        apply(&mut o, c, None, &mut seen_j, &mut seen_r);
                        j += 1;
                    }
                    b'o' => {
                        let val: Vec<u8> = if j + 1 < a.len() {
                            a[j + 1..].to_vec()
                        } else {
                            i += 1;
                            if i >= args.len() {
                                stderr_line(&format!(
                                    "{}: option requires an argument -- '{}'",
                                    argv0_raw(),
                                    c as char
                                ));
                                stderr_line(&format!(
                                    "Try '{} --help' for more information.",
                                    prog()
                                ));
                                exit(1);
                            }
                            args[i].clone()
                        };
                        o.outarg = Some(val);
                        j = a.len();
                    }
                    _ => {
                        let mut s = format!("{}: invalid option -- '", argv0_raw());
                        s.push(c as char);
                        s.push('\'');
                        stderr_line(&s);
                        stderr_line(&format!("Try '{} --help' for more information.", prog()));
                        exit(1);
                    }
                }
            }
            i += 1;
            continue;
        }
        o.operands.push(a.clone());
        i += 1;
    }
    o
}

/// err_exclusive_options + switch for J/n/r (long and short share it).
fn apply(o: &mut Opts, val: u8, arg: Option<Vec<u8>>, seen_j: &mut bool, seen_r: &mut bool) {
    // exclusivity: J and r cannot both appear; second occurrence errors.
    if val == b'J' || val == b'r' {
        let (cur, other_name) = if val == b'J' {
            (*seen_j, "raw")
        } else {
            (*seen_r, "json")
        };
        let _ = other_name;
        if val == b'J' && *seen_r || val == b'r' && *seen_j {
            // err_exclusive_options prints the pair in excl-table order:
            // excl = {{'J','r'}} -> "--json --raw"
            stderr_line(&format!(
                "{}: mutually exclusive arguments: --json --raw",
                argv0_raw()
            ));
            exit(1);
        }
        if val == b'J' {
            *seen_j = true;
        } else {
            *seen_r = true;
        }
        let _ = cur;
    }
    match val {
        b'J' => o.json = true,
        b'n' => o.no_headings = true,
        b'r' => o.raw = true,
        b'o' => o.outarg = arg,
        _ => {}
    }
}

fn main() {
    let raw0 = env::args_os()
        .next()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "uuidparse".to_string());
    let _ = ARGV0.set(raw0);
    up::init();

    let args: Vec<Vec<u8>> = env::args_os()
        .skip(1)
        .map(|a| a.as_bytes().to_vec())
        .collect();
    let opts = getopt(&args);

    // default columns then optional -o processing
    let mut columns = [0usize; up::MAX_COLUMNS];
    columns[0] = up::COL_UUID;
    columns[1] = up::COL_VARIANT;
    columns[2] = up::COL_TYPE;
    columns[3] = up::COL_TIME;
    let mut ncolumns = 4usize;

    if let Some(outarg) = &opts.outarg {
        match up::string_add_to_idarray(outarg, &mut columns, &mut ncolumns) {
            Ok(()) => {}
            Err(up::IdErr::Unknown { begin }) => {
                // warnx("unknown column: %s", begin) — prints to end of
                // the (post-'+'-strip) list.
                let stripped = if outarg.first() == Some(&b'+') { 1 } else { 0 };
                let _ = stripped;
                warnx(&format!(
                    "unknown column: {}",
                    String::from_utf8_lossy(&outarg[begin..])
                ));
                exit(1);
            }
            Err(_) => exit(1),
        }
    }

    // rows: operands, or stdin tokens when none
    let rows: Vec<Vec<u8>> = if opts.operands.is_empty() {
        let mut input = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut input);
        up::scan_stdin_tokens(&input)
    } else {
        opts.operands.clone()
    };

    let rc = up::print_output(
        opts.json,
        opts.no_headings,
        opts.raw,
        ncolumns,
        &columns,
        &rows,
    );
    finish(if rc != 0 { 1 } else { 0 });
}

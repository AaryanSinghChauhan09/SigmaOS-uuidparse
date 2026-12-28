// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for sigmaos-uuidparse.

use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_sigmaos-uuidparse"))
}

const U1: &str = "550e8400-e29b-41d4-a716-446655440000";
const U2: &str = "6ba7b810-9dad-11d1-80b4-00c04fd430c8";

#[test]
fn table_output_columns() {
    let o = bin().arg(U1).output().unwrap();
    assert!(o.status.success());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("UUID"));
    assert!(out.contains("VARIANT"));
    assert!(out.contains("DCE"));
    assert!(out.contains("random"));
}

#[test]
fn invalid_uuid_row() {
    let o = bin().arg("foo").output().unwrap();
    assert!(o.status.success());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("invalid"));
}

#[test]
fn time_based_uuid() {
    let o = bin().args(["-o", "TYPE,TIME", U2]).output().unwrap();
    assert!(o.status.success());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("time-based"));
    assert!(out.contains("1998-"));
}

#[test]
fn json_raw_noheadings() {
    let o = bin().args(["-J", U1]).output().unwrap();
    assert!(String::from_utf8_lossy(&o.stdout).contains("\"uuids\""));
    let o = bin().args(["-r", U1]).output().unwrap();
    assert!(!String::from_utf8_lossy(&o.stdout).contains("UUID  "));
    let o = bin().args(["-n", U1]).output().unwrap();
    assert!(!String::from_utf8_lossy(&o.stdout)
        .lines()
        .next()
        .unwrap()
        .contains("VARIANT"));
}

#[test]
fn mutually_exclusive() {
    let o = bin().args(["-J", "-r", U1]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("mutually exclusive arguments: --json --raw")
    );
}

#[test]
fn unknown_column() {
    let o = bin().args(["-o", "bogus", U1]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("unknown column"));
}

#[test]
fn stdin_tokens() {
    use std::io::Write;
    let mut c = bin();
    c.stdin(std::process::Stdio::piped());
    c.stdout(std::process::Stdio::piped());
    let mut ch = c.spawn().unwrap();
    ch.stdin
        .take()
        .unwrap()
        .write_all(format!("{}\n", U1).as_bytes())
        .unwrap();
    let o = ch.wait_with_output().unwrap();
    assert!(String::from_utf8_lossy(&o.stdout).contains(U1));
}

#[test]
fn getopt_errors() {
    for args in [["-x"], ["--bogus"], ["--help=x"]] {
        let o = bin().args(args).output().unwrap();
        assert_eq!(o.status.code(), Some(1), "{:?}", args);
        assert!(String::from_utf8_lossy(&o.stderr).contains("Try '"));
    }
}

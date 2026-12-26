//! Verbs for files and folders.

use super::{split_once_ws, write_fs_err};
use crate::System;
use crate::console::Console;
use crate::files::{Files, FsError, Lines, MAX_PATH, NodeKind};

/// Runs one of these verbs. Returns false if it is none of them.
pub(super) fn run<F: Files>(
    sys: &mut System<F>,
    verb: &str,
    rest: &str,
    out: &mut dyn Console,
) -> bool {
    match verb {
        "peek" => {
            let target = rest.trim();
            let mut any = false;
            let result = sys.fs.list(target, &mut |name, kind| {
                any = true;
                out.write_str(name);
                out.write_line(if kind == NodeKind::Dir { "/" } else { "" });
            });
            match result {
                Ok(()) if !any => out.write_line("(empty)"),
                Ok(()) => {}
                Err(e) => write_fs_err(out, e),
            }
        }
        "hop" => {
            let target = if rest.trim().is_empty() {
                "/home"
            } else {
                rest.trim()
            };
            if let Err(e) = sys.fs.hop(target) {
                write_fs_err(out, e);
            }
        }
        "here" => {
            let mut pbuf = [0u8; MAX_PATH];
            out.write_line(sys.fs.here(&mut pbuf));
        }
        "mkfold" => {
            let path = rest.trim();
            if path.is_empty() {
                out.write_line("usage: mkfold <path>");
            } else if let Err(e) = sys.fs.mkfold(path) {
                write_fs_err(out, e);
            }
        }
        "mkfile" => {
            let path = rest.trim();
            if path.is_empty() {
                out.write_line("usage: mkfile <path>");
            } else if let Err(e) = sys.fs.mkfile(path) {
                write_fs_err(out, e);
            }
        }
        "read" => {
            let path = rest.trim();
            if path.is_empty() {
                out.write_line("usage: read <path>");
            } else if let Err(e) = write_lines(&sys.fs, path, "", out) {
                write_fs_err(out, e);
            }
        }
        "write" => {
            let (path, text) = split_once_ws(rest);
            if path.is_empty() {
                out.write_line("usage: write <path> <text>");
            } else if let Err(e) = sys.fs.write(path, text) {
                write_fs_err(out, e);
            }
        }
        "add" => {
            let (path, text) = split_once_ws(rest);
            if path.is_empty() {
                out.write_line("usage: add <path> <text>");
            } else if let Err(e) = sys.fs.add(path, text) {
                write_fs_err(out, e);
            }
        }
        "dupe" => {
            let (src, dst) = split_once_ws(rest);
            if src.is_empty() || dst.is_empty() {
                out.write_line("usage: dupe <src> <dst>");
            } else if let Err(e) = sys.fs.dupe(src, dst) {
                write_fs_err(out, e);
            }
        }
        "shift" => {
            let (src, dst) = split_once_ws(rest);
            if src.is_empty() || dst.is_empty() {
                out.write_line("usage: shift <src> <dst>");
            } else if let Err(e) = sys.fs.shift(src, dst) {
                write_fs_err(out, e);
            }
        }
        "toss" => {
            let path = rest.trim();
            if path.is_empty() {
                out.write_line("usage: toss <path>");
            } else if let Err(e) = sys.fs.toss(path) {
                write_fs_err(out, e);
            }
        }
        "match" => {
            let (needle, path) = split_once_ws(rest);
            if needle.is_empty() || path.is_empty() {
                out.write_line("usage: match <text> <path>");
            } else {
                match write_lines(&sys.fs, path, needle, out) {
                    Ok(true) => {}
                    Ok(false) => out.write_line("(no match)"),
                    Err(e) => write_fs_err(out, e),
                }
            }
        }
        "tally" => {
            let mut counts = [0u64; 3];
            match count_file(&sys.fs, rest.trim(), &mut counts) {
                Ok(()) => {
                    for (name, count) in ["lines: ", " words: ", " bytes: "].into_iter().zip(counts)
                    {
                        out.write_str(name);
                        out.write_u64(count);
                    }
                    out.write_line("");
                }
                Err(e) => write_fs_err(out, e),
            }
        }
        "top" => {
            let (path, n_s) = split_once_ws(rest);
            let n = n_s.parse::<u64>().unwrap_or(5);
            if let Err(e) = write_words(&sys.fs, path, 0, n, out) {
                write_fs_err(out, e);
            }
        }
        "end" => {
            let (path, n_s) = split_once_ws(rest);
            let n = n_s.parse::<u64>().unwrap_or(5);
            let mut counts = [0u64; 3];
            let result = count_file(&sys.fs, path, &mut counts)
                .and_then(|()| write_words(&sys.fs, path, counts[1].saturating_sub(n), n, out));
            if let Err(e) = result {
                write_fs_err(out, e);
            }
        }
        "compare" => {
            let (a, b) = split_once_ws(rest);
            if a.is_empty() || b.is_empty() {
                out.write_line("usage: compare <a> <b>");
            } else if let Err(e) = compare_files(&sys.fs, a, b, out) {
                write_fs_err(out, e);
            }
        }
        _ => return false,
    }
    true
}

/// Counts the lines, words and bytes of a file.
fn count_file<F: Files>(files: &F, path: &str, counts: &mut [u64; 3]) -> Result<(), FsError> {
    let mut buf = [0; 512];
    let mut offset = 0;
    let mut last = b'\n';
    loop {
        let count = files.read_at(path, offset, &mut buf)?;
        if count == 0 {
            break;
        }
        for &byte in &buf[..count] {
            counts[0] += u64::from(byte == b'\n');
            counts[1] += u64::from(last.is_ascii_whitespace() && !byte.is_ascii_whitespace());
            last = byte;
        }
        offset += count as u64;
    }
    // The last line does not need an end.
    counts[0] += u64::from(offset > 0 && last != b'\n');
    counts[2] = offset;
    Ok(())
}

/// Shows some words of a file, one per line.
fn write_words<F: Files>(
    files: &F,
    path: &str,
    first: u64,
    count: u64,
    out: &mut dyn Console,
) -> Result<(), FsError> {
    let mut lines = Lines::new(files, path);
    let mut place = 0;
    while let Some(line) = lines.next_line()? {
        for word in line.split_ascii_whitespace() {
            if place >= first && place - first < count {
                out.write_line(word);
            }
            place += 1;
        }
    }
    Ok(())
}

/// Shows the lines of a file that have a text in them, or all of them.
fn write_lines<F: Files>(
    files: &F,
    path: &str,
    needle: &str,
    out: &mut dyn Console,
) -> Result<bool, FsError> {
    let mut lines = Lines::new(files, path);
    let mut any = false;
    while let Some(line) = lines.next_line()? {
        if line.contains(needle) {
            any = true;
            out.write_line(line);
        }
    }
    Ok(any)
}

/// Shows the first difference between two files.
fn compare_files<F: Files>(
    files: &F,
    a: &str,
    b: &str,
    out: &mut dyn Console,
) -> Result<(), FsError> {
    let mut a = Lines::new(files, a);
    let mut b = Lines::new(files, b);
    let mut number = 1;
    loop {
        let (a, b) = (a.next_line()?, b.next_line()?);
        if a != b {
            out.write_str("different from line ");
            out.write_u64(number);
            out.write_line(" on:");
            for (mark, line) in [("- ", a), ("+ ", b)] {
                out.write_str(mark);
                out.write_line(line.unwrap_or("(end of file)"));
            }
            return Ok(());
        }
        if a.is_none() {
            out.write_line("identical");
            return Ok(());
        }
        number += 1;
    }
}

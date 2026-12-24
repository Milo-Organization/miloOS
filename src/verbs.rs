//! miloOS Verb Engine.
//!
//! Original plain-English verb commands built from scratch in `#![no_std]` Rust.

use crate::System;
use crate::console::{Console, LoopAction};
use crate::fs::{Files, FsError, Lines, NodeKind};
use crate::store::StoreError;

pub fn execute<F: Files>(sys: &mut System<F>, raw: &str, out: &mut dyn Console) -> LoopAction {
    let line = raw.trim();
    if line.is_empty() {
        return LoopAction::Continue;
    }

    let (verb, rest) = split_once_ws(line);

    match verb {
        "help" => {
            out.write_line("files & directories (Linux-style, miloOS names):");
            out.write_line("  peek [path]         list files and folders (ls)");
            out.write_line("  hop <path>          change directory (cd)");
            out.write_line("  here                print current directory (pwd)");
            out.write_line("  mkfold <path>       create directory (mkdir)");
            out.write_line("  mkfile <path>       create empty file (touch)");
            out.write_line("  read <path>         print file contents (cat)");
            out.write_line("  write <path> <text> write text to file (>)");
            out.write_line("  add <path> <text>   append text to file (>>)");
            out.write_line("  dupe <src> <dst>    copy file (cp)");
            out.write_line("  shift <src> <dst>   move/rename file or folder (mv)");
            out.write_line("  toss <path>         delete file or empty folder (rm)");
            out.write_line("  match <text> <path> search text in file (grep)");
            out.write_line("  tally <path>        count lines, words, bytes (wc)");
            out.write_line("  top <path> [n]      first n words/lines (head)");
            out.write_line("  end <path> [n]      last n words/lines (tail)");
            out.write_line("  compare <a> <b>     compare two files (diff)");
            out.write_line("  wipe                clear screen (clear)");
            out.write_line("  info                system info (uname -a)");
            out.write_line("verbs (text & math):");
            out.write_line("  say | upper | lower | reverse | sort | unique | number");
            out.write_line("  calc | base | seq | sum | set | unset | vars | run");
            out.write_line("verbs (unoKernel runtime):");
            out.write_line("  edit <name> | sysinfo | uptime | time | sleep <ms>");
            out.write_line("  save | load | spawn <prog> | bg <prog> | jobs | wait <id> | kill <id>");
            out.write_line("  space | beep [hz] | volume [0-100] | network | lookup <name> | ping <address> | mouse");
        }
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
            let target = if rest.trim().is_empty() { "/home" } else { rest.trim() };
            if let Err(e) = sys.fs.hop(target) {
                write_fs_err(out, e);
            }
        }
        "here" => {
            let mut pbuf = [0u8; crate::fs::MAX_PATH];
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
                    for (name, count) in ["lines: ", " words: ", " bytes: "].into_iter().zip(counts) {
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
        "wipe" => out.clear(),
        "info" => {
            out.write_str(crate::OS_NAME);
            out.write_str(" ");
            out.write_line(crate::OS_VERSION);
            out.write_line(crate::STACK_LINE);
        }
        "about" => {
            out.write_str(crate::OS_NAME);
            out.write_str(" ");
            out.write_line(crate::OS_VERSION);
            out.write_line(crate::STACK_LINE);
            out.write_line("non-Unix, zero-dependency, written from scratch in Rust");
        }
        "status" => {
            out.write_str("records: ");
            out.write_u64(sys.store.count() as u64);
            out.write_str(" / ");
            out.write_u64(sys.store.capacity() as u64);
            out.write_line("");

            out.write_str("kernel caps ready: ");
            out.write_u64(sys.caps.available_count() as u64);
            out.write_str(", waiting: ");
            out.write_u64(sys.caps.waiting_count() as u64);
            out.write_line("");

            write_cap(out, "framebuffer", sys.caps.framebuffer);
            write_cap(out, "serial", sys.caps.serial);
            write_cap(out, "frame_alloc", sys.caps.frame_alloc);
            write_cap(out, "paging", sys.caps.paging);
            write_cap(out, "exceptions", sys.caps.exceptions);
            write_cap(out, "keyboard_input", sys.caps.keyboard_input);
            write_cap(out, "timer_irqs", sys.caps.timer_irqs);
            write_cap(out, "block_storage", sys.caps.block_storage);
            write_cap(out, "user_mode", sys.caps.user_mode);
            write_cap(out, "multitasking", sys.caps.multitasking);
            write_cap(out, "filesystem", sys.caps.filesystem);
            write_cap(out, "mouse", sys.caps.mouse);
            write_cap(out, "sound", sys.caps.sound);
            write_cap(out, "network", sys.caps.network);
        }
        "list" => {
            let mut any = false;
            for rec in sys.store.iter() {
                any = true;
                out.write_str("- ");
                out.write_str(rec.name());
                if rec.tag_count() > 0 {
                    out.write_str(" [");
                    for i in 0..rec.tag_count() {
                        if i > 0 {
                            out.write_str(", ");
                        }
                        if let Some(t) = rec.tag_at(i) {
                            out.write_str(t);
                        }
                    }
                    out.write_str("]");
                }
                out.write_line("");
            }
            if !any {
                out.write_line("(no records)");
            }
        }
        "keep" => {
            let (name, body) = split_once_ws(rest);
            if name.is_empty() {
                out.write_line("usage: keep <name> <text>");
            } else {
                match sys.store.keep(name, body) {
                    Ok(()) => {
                        out.write_str("kept ");
                        out.write_line(name);
                    }
                    Err(e) => write_store_err(out, e),
                }
            }
        }
        "touch" => {
            let name = rest.trim();
            if name.is_empty() {
                out.write_line("usage: touch <name>");
            } else if sys.store.show(name).is_some() {
                out.write_str("exists ");
                out.write_line(name);
            } else {
                match sys.store.keep(name, "") {
                    Ok(()) => {
                        out.write_str("created ");
                        out.write_line(name);
                    }
                    Err(e) => write_store_err(out, e),
                }
            }
        }
        "show" => {
            let name = rest.trim();
            if name.is_empty() {
                out.write_line("usage: show <name>");
            } else if let Some(rec) = sys.store.show(name) {
                out.write_line(rec.body());
                if rec.tag_count() > 0 {
                    out.write_str("tags: ");
                    for i in 0..rec.tag_count() {
                        if i > 0 {
                            out.write_str(", ");
                        }
                        if let Some(t) = rec.tag_at(i) {
                            out.write_str(t);
                        }
                    }
                    out.write_line("");
                }
            } else {
                out.write_line("not found");
            }
        }
        "copy" => {
            let (from, to) = split_once_ws(rest);
            if from.is_empty() || to.is_empty() {
                out.write_line("usage: copy <from> <to>");
            } else {
                match sys.store.copy(from, to) {
                    Ok(()) => {
                        out.write_str("copied ");
                        out.write_str(from);
                        out.write_str(" -> ");
                        out.write_line(to);
                    }
                    Err(e) => write_store_err(out, e),
                }
            }
        }
        "rename" => {
            let (old, new) = split_once_ws(rest);
            if old.is_empty() || new.is_empty() {
                out.write_line("usage: rename <old> <new>");
            } else {
                match sys.store.rename(old, new) {
                    Ok(()) => {
                        out.write_str("renamed ");
                        out.write_str(old);
                        out.write_str(" -> ");
                        out.write_line(new);
                    }
                    Err(e) => write_store_err(out, e),
                }
            }
        }
        "append" => {
            let (name, extra) = split_once_ws(rest);
            if name.is_empty() {
                out.write_line("usage: append <name> <text>");
            } else {
                match sys.store.append(name, extra) {
                    Ok(()) => {
                        out.write_str("appended to ");
                        out.write_line(name);
                    }
                    Err(e) => write_store_err(out, e),
                }
            }
        }
        "drop" => {
            let name = rest.trim();
            if name.is_empty() {
                out.write_line("usage: drop <name>");
            } else {
                match sys.store.drop_record(name) {
                    Ok(()) => {
                        out.write_str("dropped ");
                        out.write_line(name);
                    }
                    Err(e) => write_store_err(out, e),
                }
            }
        }
        "tag" => {
            let (name, tag) = split_once_ws(rest);
            if name.is_empty() || tag.is_empty() {
                out.write_line("usage: tag <name> <tag>");
            } else {
                match sys.store.tag(name, tag) {
                    Ok(()) => {
                        out.write_str("tagged ");
                        out.write_str(name);
                        out.write_str(" with ");
                        out.write_line(tag);
                    }
                    Err(e) => write_store_err(out, e),
                }
            }
        }
        "untag" => {
            let (name, tag) = split_once_ws(rest);
            if name.is_empty() || tag.is_empty() {
                out.write_line("usage: untag <name> <tag>");
            } else {
                match sys.store.untag(name, tag) {
                    Ok(()) => {
                        out.write_str("untagged ");
                        out.write_str(tag);
                        out.write_str(" from ");
                        out.write_line(name);
                    }
                    Err(e) => write_store_err(out, e),
                }
            }
        }
        "find" => {
            let tag = rest.trim();
            if tag.is_empty() {
                out.write_line("usage: find <tag>");
            } else {
                let mut found = false;
                for rec in sys.store.iter() {
                    if rec.has_tag(tag) {
                        found = true;
                        out.write_str("- ");
                        out.write_line(rec.name());
                    }
                }
                if !found {
                    out.write_line("(no matching records)");
                }
            }
        }
        "stat" => {
            let name = rest.trim();
            if let Some(rec) = sys.store.show(name) {
                out.write_str("name: ");
                out.write_line(rec.name());
                out.write_str("bytes: ");
                out.write_u64(rec.body().len() as u64);
                out.write_line("");
                out.write_str("tags: ");
                out.write_u64(rec.tag_count() as u64);
                out.write_line("");
            } else {
                out.write_line("not found");
            }
        }
        "say" => {
            out.write_line(rest);
        }
        "search" => {
            let needle = rest.trim();
            if needle.is_empty() {
                out.write_line("usage: search <text>");
            } else {
                let mut found = false;
                for rec in sys.store.iter() {
                    if rec.body().contains(needle) {
                        found = true;
                        out.write_str(rec.name());
                        out.write_str(": ");
                        out.write_line(rec.body());
                    }
                }
                if !found {
                    out.write_line("(no matches)");
                }
            }
        }
        "count" => {
            let name = rest.trim();
            if let Some(rec) = sys.store.show(name) {
                let body = rec.body();
                let bytes = body.len() as u64;
                let words = body.split_ascii_whitespace().count() as u64;
                let lines = if body.is_empty() { 0 } else { body.lines().count() as u64 };
                out.write_str("lines: ");
                out.write_u64(lines);
                out.write_str(" words: ");
                out.write_u64(words);
                out.write_str(" bytes: ");
                out.write_u64(bytes);
                out.write_line("");
            } else {
                out.write_line("not found");
            }
        }
        "head" => {
            let (name, n_s) = split_once_ws(rest);
            let n = n_s.parse::<usize>().unwrap_or(3);
            if let Some(rec) = sys.store.show(name) {
                for word in rec.body().split_ascii_whitespace().take(n) {
                    out.write_line(word);
                }
            } else {
                out.write_line("not found");
            }
        }
        "tail" => {
            let (name, n_s) = split_once_ws(rest);
            let n = n_s.parse::<usize>().unwrap_or(3);
            if let Some(rec) = sys.store.show(name) {
                let total = rec.body().split_ascii_whitespace().count();
                let skip = total.saturating_sub(n);
                for word in rec.body().split_ascii_whitespace().skip(skip) {
                    out.write_line(word);
                }
            } else {
                out.write_line("not found");
            }
        }
        "diff" => {
            let (a_name, b_name) = split_once_ws(rest);
            let (Some(a), Some(b)) = (sys.store.show(a_name), sys.store.show(b_name)) else {
                out.write_line("usage: diff <a> <b> (both records must exist)");
                return LoopAction::Continue;
            };
            if a.body() == b.body() {
                out.write_line("identical");
            } else {
                out.write_str("- ");
                out.write_line(a.body());
                out.write_str("+ ");
                out.write_line(b.body());
            }
        }
        "upper" => {
            for b in rest.bytes() {
                let ch = b.to_ascii_uppercase();
                let arr = [ch];
                if let Ok(s) = core::str::from_utf8(&arr) {
                    out.write_str(s);
                }
            }
            out.write_line("");
        }
        "lower" => {
            for b in rest.bytes() {
                let ch = b.to_ascii_lowercase();
                let arr = [ch];
                if let Ok(s) = core::str::from_utf8(&arr) {
                    out.write_str(s);
                }
            }
            out.write_line("");
        }
        "reverse" => {
            let mut buf = [0u8; 160];
            let mut i = 0;
            for ch in rest.chars().rev() {
                let mut tmp = [0u8; 4];
                let s = ch.encode_utf8(&mut tmp);
                if i + s.len() > buf.len() {
                    break;
                }
                buf[i..i + s.len()].copy_from_slice(s.as_bytes());
                i += s.len();
            }
            if let Ok(s) = core::str::from_utf8(&buf[..i]) {
                out.write_line(s);
            }
        }
        "sort" => {
            let name = rest.trim();
            if let Some(rec) = sys.store.show(name) {
                let mut words = [""; 32];
                let mut n = 0;
                for w in rec.body().split_ascii_whitespace() {
                    if n >= words.len() {
                        break;
                    }
                    words[n] = w;
                    n += 1;
                }
                // Simple insertion sort (no_std, zero alloc)
                for i in 1..n {
                    let key = words[i];
                    let mut j = i;
                    while j > 0 && words[j - 1] > key {
                        words[j] = words[j - 1];
                        j -= 1;
                    }
                    words[j] = key;
                }
                for (i, w) in words[..n].iter().enumerate() {
                    if i > 0 {
                        out.write_str(" ");
                    }
                    out.write_str(w);
                }
                out.write_line("");
            } else {
                out.write_line("not found");
            }
        }
        "unique" => {
            let name = rest.trim();
            if let Some(rec) = sys.store.show(name) {
                let mut seen = [""; 32];
                let mut n = 0;
                for w in rec.body().split_ascii_whitespace() {
                    if !seen[..n].contains(&w) && n < seen.len() {
                        if n > 0 {
                            out.write_str(" ");
                        }
                        out.write_str(w);
                        seen[n] = w;
                        n += 1;
                    }
                }
                out.write_line("");
            } else {
                out.write_line("not found");
            }
        }
        "number" => {
            let name = rest.trim();
            if let Some(rec) = sys.store.show(name) {
                for (idx, w) in rec.body().split_ascii_whitespace().enumerate() {
                    out.write_u64((idx + 1) as u64);
                    out.write_str(": ");
                    out.write_line(w);
                }
            } else {
                out.write_line("not found");
            }
        }
        "calc" => {
            let (a_s, rest) = split_once_ws(rest);
            let (op, b_s) = split_once_ws(rest);
            let (Ok(a), Ok(b)) = (parse_i64(a_s), parse_i64(b_s)) else {
                out.write_line("usage: calc <a> <+|-|*|/|%> <b>");
                return LoopAction::Continue;
            };
            let result = match op {
                "+" => a.checked_add(b),
                "-" => a.checked_sub(b),
                "*" => a.checked_mul(b),
                "/" => a.checked_div(b),
                "%" => a.checked_rem(b),
                _ => {
                    out.write_line("unknown operator (use + - * / %)");
                    return LoopAction::Continue;
                }
            };
            match result {
                Some(v) => {
                    out.write_i64(v);
                    out.write_line("");
                }
                None => out.write_line("arithmetic error"),
            }
        }
        "base" => {
            let Ok(v) = parse_u64(rest.trim()) else {
                out.write_line("usage: base <unsigned-number>");
                return LoopAction::Continue;
            };
            out.write_str("dec: ");
            out.write_u64(v);
            out.write_str("  hex: 0x");
            write_radix(out, v, 16);
            out.write_str("  bin: 0b");
            write_radix(out, v, 2);
            out.write_line("");
        }
        "seq" => {
            let (a_s, b_s) = split_once_ws(rest);
            let (Ok(a), Ok(b)) = (parse_i64(a_s), parse_i64(b_s)) else {
                out.write_line("usage: seq <start> <end>");
                return LoopAction::Continue;
            };
            let mut cur = a;
            let step = if a <= b { 1 } else { -1 };
            let mut count = 0;
            loop {
                if count > 0 {
                    out.write_str(" ");
                }
                out.write_i64(cur);
                count += 1;
                if cur == b || count >= 64 {
                    break;
                }
                cur += step;
            }
            out.write_line("");
        }
        "sum" => {
            let name = rest.trim();
            if let Some(rec) = sys.store.show(name) {
                let total: u64 = rec.body().bytes().map(|b| b as u64).sum();
                out.write_str("checksum: ");
                out.write_u64(total);
                out.write_line("");
            } else {
                out.write_line("not found");
            }
        }
        "set" => {
            let (name, val) = split_once_ws(rest);
            if name.is_empty() {
                out.write_line("usage: set <var> <val>");
            } else if sys.set_var(name, val) {
                out.write_str(name);
                out.write_str(" = ");
                out.write_line(val);
            } else {
                out.write_line("could not set variable (limit reached or too long)");
            }
        }
        "unset" => {
            let name = rest.trim();
            if sys.unset_var(name) {
                out.write_str("unset ");
                out.write_line(name);
            } else {
                out.write_line("variable not found");
            }
        }
        "vars" => {
            let mut any = false;
            for (k, v) in sys.vars() {
                any = true;
                out.write_str(k);
                out.write_str(" = ");
                out.write_line(v);
            }
            if !any {
                out.write_line("(no variables)");
            }
        }
        "run" => {
            let name = rest.trim();
            let mut buf = [0u8; crate::store::MAX_BODY];
            let Some(rec) = sys.store.show(name) else {
                out.write_line("script record not found");
                return LoopAction::Continue;
            };
            let len = rec.body().len();
            buf[..len].copy_from_slice(rec.body().as_bytes());
            if let Ok(script) = core::str::from_utf8(&buf[..len]) {
                for cmd in script.split(';') {
                    let c = cmd.trim();
                    if !c.is_empty() && !c.starts_with("run ") {
                        if execute(sys, c, out) == LoopAction::Halt {
                            return LoopAction::Halt;
                        }
                    }
                }
            }
        }
        "clear" => out.clear(),
        "halt" => {
            out.write_line("halting miloOS");
            return LoopAction::Halt;
        }
        _ => {
            out.write_str("unknown verb: ");
            out.write_line(verb);
            out.write_line("type 'help' to list verbs");
        }
    }

    LoopAction::Continue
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

fn split_once_ws(s: &str) -> (&str, &str) {
    let s = s.trim_start();
    if let Some(pos) = s.find(|c: char| c.is_ascii_whitespace()) {
        (&s[..pos], s[pos..].trim_start())
    } else {
        (s, "")
    }
}

fn parse_i64(s: &str) -> Result<i64, ()> {
    if s.is_empty() {
        return Err(());
    }
    s.parse::<i64>().map_err(|_| ())
}

fn parse_u64(s: &str) -> Result<u64, ()> {
    if s.is_empty() {
        return Err(());
    }
    s.parse::<u64>().map_err(|_| ())
}

fn write_radix(out: &mut dyn Console, mut value: u64, radix: u64) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    if value == 0 {
        out.write_str("0");
        return;
    }
    let mut buf = [0u8; 64];
    let mut i = buf.len();
    while value > 0 {
        i -= 1;
        buf[i] = DIGITS[(value % radix) as usize];
        value /= radix;
    }
    if let Ok(s) = core::str::from_utf8(&buf[i..]) {
        out.write_str(s);
    }
}

fn write_cap(out: &mut dyn Console, name: &str, ready: bool) {
    out.write_str(if ready { "  [ok] " } else { "  [..] " });
    out.write_line(name);
}

pub(crate) fn write_fs_err(out: &mut dyn Console, err: FsError) {
    let msg = match err {
        FsError::Full => "filesystem is full",
        FsError::NotFound => "not found",
        FsError::AlreadyExists => "already exists",
        FsError::NotADir => "not a directory",
        FsError::NotAFile => "not a file",
        FsError::DirNotEmpty => "directory is not empty",
        FsError::IsRoot => "cannot modify root directory",
        FsError::InvalidPath => "invalid path",
        FsError::NameTooLong => "name is too long",
        FsError::DataTooLong => "file data is too long",
        FsError::NoStorage => "there is no disk for files",
        FsError::Damaged => "the disk is damaged there",
        FsError::DeviceFailed => "the disk reports a problem",
        FsError::NotAllowed => "this is not allowed without root",
    };
    out.write_line(msg);
}

fn write_store_err(out: &mut dyn Console, err: StoreError) {
    let msg = match err {
        StoreError::Full => "store is full",
        StoreError::NotFound => "not found",
        StoreError::EmptyName => "name cannot be empty",
        StoreError::NameTooLong => "name is too long",
        StoreError::BodyTooLong => "body is too long",
        StoreError::TagTooLong => "tag is invalid or too long",
        StoreError::TooManyTags => "record already has maximum tags",
    };
    out.write_line(msg);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::caps::KernelCaps;
    use crate::console::TestConsole;

    #[test]
    fn calc_and_halt() {
        let mut sys = System::new(KernelCaps::UNOKERNEL_V0_2);
        let mut out = TestConsole::new();
        assert_eq!(execute(&mut sys, "calc 12 * 3", &mut out), LoopAction::Continue);
        assert!(out.contains("36"));
        assert_eq!(execute(&mut sys, "halt", &mut out), LoopAction::Halt);
    }

    #[test]
    fn status_lists_caps() {
        let mut sys = System::new(KernelCaps::UNOKERNEL_V0_2);
        let mut out = TestConsole::new();
        execute(&mut sys, "status", &mut out);
        assert!(out.contains("[ok] framebuffer"));
        assert!(out.contains("[..] keyboard_input"));
    }

    #[test]
    fn file_verbs_work() {
        let mut sys = System::new(KernelCaps::UNOKERNEL_V0_2);
        let mut out = TestConsole::new();
        for line in ["mkfold a", "write a/x one two", "add a/x three", "dupe a/x a/y", "peek a"] {
            execute(&mut sys, line, &mut out);
        }
        assert_eq!(out.text(), "x\ny\n");
        execute(&mut sys, "compare a/x a/y", &mut out);
        assert!(out.contains("identical"));
        execute(&mut sys, "write a/y one", &mut out);
        execute(&mut sys, "compare a/x a/y", &mut out);
        assert!(out.contains("different from line 1 on:\n- one twothree\n+ one\n"));
        execute(&mut sys, "tally a/x", &mut out);
        assert!(out.contains("lines: 1 words: 2 bytes: 12"));
        out.clear();
        execute(&mut sys, "end a/x 1", &mut out);
        assert_eq!(out.text(), "twothree\n");
        out.clear();
        execute(&mut sys, "match two a/x", &mut out);
        execute(&mut sys, "match four a/x", &mut out);
        execute(&mut sys, "read nothing", &mut out);
        assert_eq!(out.text(), "one twothree\n(no match)\nnot found\n");
    }

    #[test]
    fn new_utils_work() {
        let mut sys = System::new(KernelCaps::UNOKERNEL_V0_2);
        let mut out = TestConsole::new();
        execute(&mut sys, "keep a banana apple banana cherry", &mut out);
        execute(&mut sys, "copy a b", &mut out);
        execute(&mut sys, "diff a b", &mut out);
        assert!(out.contains("identical"));

        execute(&mut sys, "sort a", &mut out);
        assert!(out.contains("apple banana banana cherry"));

        execute(&mut sys, "unique a", &mut out);
        assert!(out.contains("banana apple cherry"));

        execute(&mut sys, "base 42", &mut out);
        assert!(out.contains("0x2a"));
        assert!(out.contains("0b101010"));

        execute(&mut sys, "seq 1 4", &mut out);
        assert!(out.contains("1 2 3 4"));
    }
}

//! miloOS Verb Engine.
//!
//! Original plain-English verb commands built from scratch in `#![no_std]` Rust.

mod files;
mod help;
mod records;
mod text;

use crate::System;
use crate::console::{Console, LoopAction};
use crate::files::{Files, FsError};

pub fn execute<F: Files>(sys: &mut System<F>, raw: &str, out: &mut dyn Console) -> LoopAction {
    let line = raw.trim();
    if line.is_empty() {
        return LoopAction::Continue;
    }

    let (verb, rest) = split_once_ws(line);

    match verb {
        "help" => help::show(out),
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
            if files::run(sys, verb, rest, out)
                || records::run(sys, verb, rest, out)
                || text::run(verb, rest, out)
            {
                return LoopAction::Continue;
            }
            out.write_str("unknown verb: ");
            out.write_line(verb);
            out.write_line("type 'help' to list verbs");
        }
    }

    LoopAction::Continue
}

fn split_once_ws(s: &str) -> (&str, &str) {
    let s = s.trim_start();
    if let Some(pos) = s.find(|c: char| c.is_ascii_whitespace()) {
        (&s[..pos], s[pos..].trim_start())
    } else {
        (s, "")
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::caps::KernelCaps;
    use crate::console::TestConsole;

    #[test]
    fn calc_and_halt() {
        let mut sys = System::new(KernelCaps::UNOKERNEL_V0_2);
        let mut out = TestConsole::new();
        assert_eq!(
            execute(&mut sys, "calc 12 * 3", &mut out),
            LoopAction::Continue
        );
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
        for line in [
            "mkfold a",
            "write a/x one two",
            "add a/x three",
            "dupe a/x a/y",
            "peek a",
        ] {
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

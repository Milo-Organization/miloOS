//! miloOS Verb Engine.
//!
//! Original plain-English verb commands instead of a GNU/Unix shell.

use crate::System;
use crate::console::{Console, LoopAction};
use crate::store::StoreError;

pub fn execute(sys: &mut System, raw: &str, out: &mut dyn Console) -> LoopAction {
    let line = raw.trim();
    if line.is_empty() {
        return LoopAction::Continue;
    }

    let (verb, rest) = split_once_ws(line);

    match verb {
        "help" => {
            out.write_line("verbs:");
            out.write_line("  help               list available verbs");
            out.write_line("  about              show miloOS info and stack");
            out.write_line("  status             show store and kernel capabilities");
            out.write_line("  list               list all stored records");
            out.write_line("  keep <name> <text> store or update a record");
            out.write_line("  show <name>        display a record and its tags");
            out.write_line("  drop <name>        remove a record");
            out.write_line("  tag <name> <tag>   attach a tag to a record");
            out.write_line("  find <tag>         find records with a tag");
            out.write_line("  calc <a> <op> <b>  integer math (+ - * / %)");
            out.write_line("  clear              clear the console");
            out.write_line("  halt               request system halt");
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

fn write_cap(out: &mut dyn Console, name: &str, ready: bool) {
    out.write_str(if ready { "  [ok] " } else { "  [..] " });
    out.write_line(name);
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
}

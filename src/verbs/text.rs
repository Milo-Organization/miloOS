//! Verbs for text and math.

use super::split_once_ws;
use crate::console::Console;

/// Runs one of these verbs. Returns false if it is none of them.
pub(super) fn run(verb: &str, rest: &str, out: &mut dyn Console) -> bool {
    match verb {
        "say" => {
            out.write_line(rest);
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
        "calc" => {
            let (a_s, rest) = split_once_ws(rest);
            let (op, b_s) = split_once_ws(rest);
            let (Ok(a), Ok(b)) = (parse_i64(a_s), parse_i64(b_s)) else {
                out.write_line("usage: calc <a> <+|-|*|/|%> <b>");
                return true;
            };
            let result = match op {
                "+" => a.checked_add(b),
                "-" => a.checked_sub(b),
                "*" => a.checked_mul(b),
                "/" => a.checked_div(b),
                "%" => a.checked_rem(b),
                _ => {
                    out.write_line("unknown operator (use + - * / %)");
                    return true;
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
                return true;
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
                return true;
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
        _ => return false,
    }
    true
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

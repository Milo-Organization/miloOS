//! Verbs for the records in the store.

use super::split_once_ws;
use crate::System;
use crate::console::Console;
use crate::store::StoreError;

/// Runs one of these verbs. Returns false if it is none of them.
pub(super) fn run<F>(sys: &mut System<F>, verb: &str, rest: &str, out: &mut dyn Console) -> bool {
    match verb {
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
                let lines = if body.is_empty() {
                    0
                } else {
                    body.lines().count() as u64
                };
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
                return true;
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
        _ => return false,
    }
    true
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

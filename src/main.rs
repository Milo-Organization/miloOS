//! miloOS interactive user-space program for unoKernel.
//!
//! Build with:
//!   cargo build --release --features uno-app --target x86_64-unknown-none

#![no_std]
#![no_main]

use milo_os::caps::KernelCaps;
use milo_os::console::{Console, LoopAction};
use milo_os::store::{MAX_BODY, MAX_NAME, MAX_RECORDS, MAX_TAG, MAX_TAGS};
use milo_os::System;

const STORE_MAGIC: &[u8; 4] = b"MLOS";
const STORE_BLOCK: u64 = 0;

struct UnoConsole;

impl Console for UnoConsole {
    fn write_str(&mut self, text: &str) {
        uno::print!("{text}");
    }

    fn clear(&mut self) {
        uno::clear_screen();
    }
}

uno::program!(main);

fn main(_argument: &str) {
    let mut out = UnoConsole;
    let caps = KernelCaps {
        framebuffer: true,
        serial: true,
        frame_alloc: true,
        paging: true,
        exceptions: true,
        keyboard_input: true,
        timer_irqs: true,
        block_storage: uno::storage::size().is_ok(),
        user_mode: true,
        multitasking: true,
    };

    let mut sys = System::new(caps);
    sys.boot(&mut out);

    // Attempt to load persisted Object Store from block 0 if present.
    if caps.block_storage {
        if load_store(&mut sys) {
            uno::println!("store: loaded from disk block 0");
        }
    }

    let mut buf = [0u8; 192];
    loop {
        uno::print!("milo> ");
        let line = uno::read_line(&mut buf);
        let trimmed = line.trim();

        // Kernel-backed verbs handled directly by the uno runtime.
        if trimmed == "uptime" {
            let ms = uno::uptime();
            uno::println!("{ms} ms");
            continue;
        }
        if trimmed == "time" {
            match uno::time() {
                Ok(secs) => uno::println!("{secs} s (since 1970-01-01)"),
                Err(e) => uno::println!("time error: {e:?}"),
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("sleep ") {
            if let Ok(ms) = rest.trim().parse::<u64>() {
                uno::sleep(ms);
            } else {
                uno::println!("usage: sleep <ms>");
            }
            continue;
        }
        if trimmed == "save" {
            if save_store(&sys) {
                uno::println!("store: saved to disk block 0");
            } else {
                uno::println!("store: save failed (no storage partition?)");
            }
            continue;
        }
        if trimmed == "load" {
            if load_store(&mut sys) {
                uno::println!("store: loaded from disk block 0");
            } else {
                uno::println!("store: no saved store found on disk block 0");
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("spawn ") {
            let (prog, arg) = match rest.find(' ') {
                Some(i) => (&rest[..i], rest[i + 1..].trim_start()),
                None => (rest.trim(), ""),
            };
            match uno::Program::start(prog, arg) {
                Ok(handle) => match handle.wait() {
                    Ok(ending) => uno::println!("program ended: {ending:?}"),
                    Err(e) => uno::println!("wait error: {e:?}"),
                },
                Err(e) => uno::println!("spawn error: {e:?}"),
            }
            continue;
        }

        if sys.run_line(trimmed, &mut out) == LoopAction::Halt {
            break;
        }
    }
}

fn save_store(sys: &System) -> bool {
    let mut block = [0u8; uno::BLOCK_SIZE];
    block[..4].copy_from_slice(STORE_MAGIC);
    let mut pos = 5usize;
    let mut count = 0u8;

    for rec in sys.store.iter() {
        let name = rec.name().as_bytes();
        let body = rec.body().as_bytes();
        let needed = 1 + name.len() + 1 + body.len() + 1;
        if pos + needed > block.len() || count >= MAX_RECORDS as u8 {
            break;
        }
        block[pos] = name.len().min(MAX_NAME) as u8;
        pos += 1;
        block[pos..pos + name.len()].copy_from_slice(name);
        pos += name.len();

        block[pos] = body.len().min(MAX_BODY) as u8;
        pos += 1;
        block[pos..pos + body.len()].copy_from_slice(body);
        pos += body.len();

        let tcount = rec.tag_count().min(MAX_TAGS);
        block[pos] = tcount as u8;
        pos += 1;
        for i in 0..tcount {
            let t = rec.tag_at(i).unwrap_or("").as_bytes();
            let tlen = t.len().min(MAX_TAG);
            if pos + 1 + tlen > block.len() {
                break;
            }
            block[pos] = tlen as u8;
            pos += 1;
            block[pos..pos + tlen].copy_from_slice(&t[..tlen]);
            pos += tlen;
        }
        count += 1;
    }
    block[4] = count;
    uno::storage::write(STORE_BLOCK, &block).is_ok()
}

fn load_store(sys: &mut System) -> bool {
    let mut block = [0u8; uno::BLOCK_SIZE];
    if uno::storage::read(STORE_BLOCK, &mut block).is_err() {
        return false;
    }
    if &block[..4] != STORE_MAGIC {
        return false;
    }
    let count = block[4] as usize;
    let mut pos = 5usize;
    for _ in 0..count {
        if pos >= block.len() {
            break;
        }
        let nlen = block[pos] as usize;
        pos += 1;
        if pos + nlen > block.len() {
            break;
        }
        let name = core::str::from_utf8(&block[pos..pos + nlen]).unwrap_or("");
        pos += nlen;

        if pos >= block.len() {
            break;
        }
        let blen = block[pos] as usize;
        pos += 1;
        if pos + blen > block.len() {
            break;
        }
        let body = core::str::from_utf8(&block[pos..pos + blen]).unwrap_or("");
        pos += blen;

        let _ = sys.store.keep(name, body);

        if pos >= block.len() {
            break;
        }
        let tcount = block[pos] as usize;
        pos += 1;
        for _ in 0..tcount {
            if pos >= block.len() {
                break;
            }
            let tlen = block[pos] as usize;
            pos += 1;
            if pos + tlen > block.len() {
                break;
            }
            let tag = core::str::from_utf8(&block[pos..pos + tlen]).unwrap_or("");
            pos += tlen;
            let _ = sys.store.tag(name, tag);
        }
    }
    true
}

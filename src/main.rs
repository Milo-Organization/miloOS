//! miloOS interactive user-space program for unoKernel 0.3.0+.
//!
//! Build with:
//!   cargo build --release --features uno-app --target x86_64-unknown-none

#![no_std]
#![no_main]

use milo_os::caps::KernelCaps;
use milo_os::console::{Console, LoopAction};
use milo_os::diskfs::{self, BLOCK_SIZE, Superblock};
use milo_os::System;

const MAX_JOBS: usize = 8;
const MAX_PAYLOAD: usize = BLOCK_SIZE * 2;

struct UnoConsole;

impl Console for UnoConsole {
    fn write_str(&mut self, text: &str) {
        uno::print!("{text}");
    }

    fn clear(&mut self) {
        uno::clear_screen();
    }
}

struct Job {
    id: usize,
    name: [u8; 24],
    name_len: usize,
    handle: uno::Program,
}

impl Job {
    fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..self.name_len]).unwrap_or("?")
    }
}

uno::program!(main);

fn main(_argument: &str) {
    let mut out = UnoConsole;
    let has_storage = uno::storage::size().is_ok();
    let caps = KernelCaps {
        framebuffer: true,
        serial: true,
        frame_alloc: true,
        paging: true,
        exceptions: true,
        keyboard_input: true,
        timer_irqs: true,
        block_storage: has_storage,
        user_mode: true,
        multitasking: true,
    };

    let mut sys = System::new(caps);
    sys.boot(&mut out);

    if has_storage && load_store(&mut sys) {
        uno::println!("store: loaded from disk (superblock v1 + checksum ok)");
    }

    // Run startup script record if defined.
    if sys.store.show("startup").is_some() {
        uno::println!("running startup script...");
        sys.run_line("run startup", &mut out);
    }

    let mut jobs: [Option<Job>; MAX_JOBS] = [const { None }; MAX_JOBS];
    let mut next_job_id = 1usize;
    let mut buf = [0u8; 192];

    loop {
        let prompt = sys.get_var("prompt").unwrap_or("milo> ");
        uno::print!("{prompt}");
        let line = uno::read_line(&mut buf);
        let trimmed = line.trim();

        if trimmed == "sysinfo" {
            uno::println!("miloOS {} on unoKernel", milo_os::OS_VERSION);
            uno::println!("uptime: {} ms", uno::uptime());
            match uno::time() {
                Ok(secs) => uno::println!("clock: {secs} s since 1970-01-01"),
                Err(e) => uno::println!("clock: unavailable ({e:?})"),
            }
            match uno::storage::size() {
                Ok(blocks) => uno::println!("storage: {blocks} blocks ({} KiB)", blocks * 4),
                Err(_) => uno::println!("storage: none"),
            }
            uno::println!("records: {} / {}", sys.store.count(), sys.store.capacity());
            continue;
        }
        if trimmed == "uptime" {
            uno::println!("{} ms", uno::uptime());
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
                uno::println!("store: saved (multi-block v1 + checksum)");
            } else {
                uno::println!("store: save failed (no storage partition?)");
            }
            continue;
        }
        if trimmed == "load" {
            if load_store(&mut sys) {
                uno::println!("store: loaded (checksum verified)");
            } else {
                uno::println!("store: no valid saved store found");
            }
            continue;
        }
        if let Some(name) = trimmed.strip_prefix("edit ") {
            run_editor(&mut sys, name.trim());
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("spawn ") {
            let (prog, arg) = split_prog_arg(rest);
            match uno::Program::start(prog, arg) {
                Ok(handle) => match handle.wait() {
                    Ok(ending) => uno::println!("program ended: {ending:?}"),
                    Err(e) => uno::println!("wait error: {e:?}"),
                },
                Err(e) => uno::println!("spawn error: {e:?}"),
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("bg ") {
            let (prog, arg) = split_prog_arg(rest);
            if let Some(slot) = jobs.iter_mut().find(|j| j.is_none()) {
                match uno::Program::start(prog, arg) {
                    Ok(handle) => {
                        let mut name = [0u8; 24];
                        let nlen = prog.len().min(24);
                        name[..nlen].copy_from_slice(&prog.as_bytes()[..nlen]);
                        let id = next_job_id;
                        next_job_id += 1;
                        *slot = Some(Job { id, name, name_len: nlen, handle });
                        uno::println!("started job {id}: {prog}");
                    }
                    Err(e) => uno::println!("bg error: {e:?}"),
                }
            } else {
                uno::println!("job table full (max {MAX_JOBS})");
            }
            continue;
        }
        if trimmed == "jobs" {
            let mut any = false;
            for job in jobs.iter().flatten() {
                any = true;
                uno::println!("  [{}] {}", job.id, job.name());
            }
            if !any {
                uno::println!("(no background jobs)");
            }
            continue;
        }
        if let Some(id_s) = trimmed.strip_prefix("wait ") {
            if let Ok(id) = id_s.trim().parse::<usize>() {
                if let Some(slot) = jobs.iter_mut().find(|j| j.as_ref().is_some_and(|x| x.id == id)) {
                    if let Some(job) = slot.take() {
                        match job.handle.wait() {
                            Ok(ending) => uno::println!("job {id} ended: {ending:?}"),
                            Err(e) => uno::println!("wait error: {e:?}"),
                        }
                    }
                } else {
                    uno::println!("job {id} not found");
                }
            }
            continue;
        }
        if let Some(id_s) = trimmed.strip_prefix("kill ") {
            if let Ok(id) = id_s.trim().parse::<usize>() {
                if let Some(slot) = jobs.iter_mut().find(|j| j.as_ref().is_some_and(|x| x.id == id)) {
                    if let Some(job) = slot.take() {
                        let _ = job.handle.stop();
                        let _ = job.handle.wait();
                        uno::println!("stopped job {id}");
                    }
                } else {
                    uno::println!("job {id} not found");
                }
            }
            continue;
        }

        if sys.run_line(trimmed, &mut out) == LoopAction::Halt {
            break;
        }
    }
}

fn split_prog_arg(rest: &str) -> (&str, &str) {
    match rest.find(' ') {
        Some(i) => (&rest[..i], rest[i + 1..].trim_start()),
        None => (rest.trim(), ""),
    }
}

fn run_editor(sys: &mut System, name: &str) {
    if name.is_empty() {
        uno::println!("usage: edit <name>");
        return;
    }
    let mut text = [0u8; milo_os::store::MAX_BODY];
    let mut len = 0usize;
    if let Some(rec) = sys.store.show(name) {
        let b = rec.body().as_bytes();
        len = b.len().min(text.len());
        text[..len].copy_from_slice(&b[..len]);
    }
    uno::println!("editing '{name}' (commands: :save, :quit, :show, :clear)");
    let mut line_buf = [0u8; 160];
    loop {
        uno::print!("edit> ");
        let line = uno::read_line(&mut line_buf);
        match line.trim() {
            ":quit" => {
                uno::println!("closed editor");
                break;
            }
            ":save" => {
                let s = core::str::from_utf8(&text[..len]).unwrap_or("");
                match sys.store.keep(name, s) {
                    Ok(()) => uno::println!("saved '{name}' ({len} bytes)"),
                    Err(e) => uno::println!("save error: {e:?}"),
                }
            }
            ":show" => {
                let s = core::str::from_utf8(&text[..len]).unwrap_or("");
                uno::println!("{s}");
            }
            ":clear" => {
                len = 0;
                uno::println!("buffer cleared");
            }
            _ => {
                let bytes = line.as_bytes();
                let sep = if len > 0 && len < text.len() { 1 } else { 0 };
                if len + sep + bytes.len() <= text.len() {
                    if sep == 1 {
                        text[len] = b' ';
                        len += 1;
                    }
                    text[len..len + bytes.len()].copy_from_slice(bytes);
                    len += bytes.len();
                } else {
                    uno::println!("buffer full (max {} bytes)", text.len());
                }
            }
        }
    }
}

fn save_store(sys: &System) -> bool {
    let mut payload = [0u8; MAX_PAYLOAD];
    let sb = diskfs::encode_store(&sys.store, &mut payload);
    let mut sb_block = [0u8; BLOCK_SIZE];
    sb.encode(&mut sb_block);
    if uno::storage::write(0, &sb_block).is_err() {
        return false;
    }
    for i in 0..sb.data_blocks as usize {
        let mut block = [0u8; BLOCK_SIZE];
        let start = i * BLOCK_SIZE;
        let end = (start + BLOCK_SIZE).min(sb.payload_len);
        if start < end {
            block[..end - start].copy_from_slice(&payload[start..end]);
        }
        if uno::storage::write((i + 1) as u64, &block).is_err() {
            return false;
        }
    }
    true
}

fn load_store(sys: &mut System) -> bool {
    let mut sb_block = [0u8; BLOCK_SIZE];
    if uno::storage::read(0, &mut sb_block).is_err() {
        return false;
    }
    let Some(sb) = Superblock::decode(&sb_block) else {
        return false;
    };
    let blocks = (sb.data_blocks as usize).min(MAX_PAYLOAD / BLOCK_SIZE);
    let mut payload = [0u8; MAX_PAYLOAD];
    for i in 0..blocks {
        let mut block = [0u8; BLOCK_SIZE];
        if uno::storage::read((i + 1) as u64, &mut block).is_err() {
            return false;
        }
        payload[i * BLOCK_SIZE..(i + 1) * BLOCK_SIZE].copy_from_slice(&block);
    }
    diskfs::decode_store(&sb, &payload, &mut sys.store)
}

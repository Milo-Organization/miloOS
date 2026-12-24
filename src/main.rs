//! miloOS interactive user-space program for unoKernel 0.4.0+.
//!
//! Build with:
//!   cargo build --release --features uno-app --target x86_64-unknown-none

#![no_std]
#![no_main]

use milo_os::caps::KernelCaps;
use milo_os::console::{Console, LoopAction};
use milo_os::diskfs::{self, BLOCK_SIZE, Superblock};
use milo_os::System;
use milo_os::unofs::{AnyFiles, real};
use uno::mouse::Mouse;
use uno::{Error, files, mouse, network, sound};

const MAX_JOBS: usize = 8;
const MAX_PAYLOAD: usize = BLOCK_SIZE * 2;
/// Has the records, in the format that `diskfs` describes.
const STORE: &str = "/etc/records";

type UnoSystem = System<AnyFiles>;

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
    let (disk, problem) = AnyFiles::open();
    let on_disk = disk.is_on_disk();
    let caps = KernelCaps {
        block_storage: on_disk,
        filesystem: on_disk,
        mouse: mouse::read_within(Mouse::default(), 0).is_ok(),
        sound: sound::volume().is_ok(),
        // The network may still be about to give out an address.
        network: network::own_address() != Err(Error::NoDevice),
        ..KernelCaps::UNOKERNEL_V0_4
    };

    let mut sys = System::with_files(caps, disk);
    sys.boot(&mut out);
    if let Err(error) = problem {
        uno::println!("files are only in memory: {error}");
    }

    if on_disk && load_store(&mut sys) {
        uno::println!("store: loaded from {STORE} (checksum ok)");
    }
    let mut saved = store_checksum(&sys);

    // Run startup script record if defined.
    if sys.store.show("startup").is_some() {
        uno::println!("running startup script...");
        sys.run_line("run startup", &mut out);
    }

    let mut jobs: [Option<Job>; MAX_JOBS] = [const { None }; MAX_JOBS];
    let mut next_job_id = 1usize;
    let mut buf = [0u8; 192];

    loop {
        // Nobody has to remember to save.
        if on_disk && store_checksum(&sys) != saved {
            match save_store(&sys) {
                Ok(()) => saved = store_checksum(&sys),
                Err(error) => uno::println!("store: not saved, {error}"),
            }
        }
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
            show_space();
            show_address();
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
            match save_store(&sys) {
                Ok(()) => uno::println!("store: saved to {STORE}"),
                Err(error) => uno::println!("store: not saved, {error}"),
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
        let (verb, rest) = split_prog_arg(trimmed);
        match verb {
            "space" => {
                show_space();
                continue;
            }
            "beep" => {
                beep(rest);
                continue;
            }
            "volume" => {
                change_volume(rest);
                continue;
            }
            "network" => {
                show_address();
                continue;
            }
            "lookup" => {
                look_up(rest);
                continue;
            }
            "ping" => {
                ping(rest);
                continue;
            }
            "mouse" => {
                show_mouse();
                continue;
            }
            _ => {}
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

fn run_editor(sys: &mut UnoSystem, name: &str) {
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

fn show_space() {
    match files::space() {
        Ok((total, free)) => {
            uno::println!("files: {} KiB used of {} KiB", (total - free) / 1024, total / 1024);
        }
        Err(error) => uno::println!("files: none, {error}"),
    }
}

fn show_address() {
    match network::own_address() {
        Ok(address) => uno::println!("network: {address}"),
        Err(error) => uno::println!("network: none, {error}"),
    }
}

/// Shows the address of a name.
fn look_up(name: &str) {
    if name.is_empty() {
        uno::println!("usage: lookup <name>");
        return;
    }
    match network::look_up(name) {
        Ok(address) => uno::println!("{name} has the address {address}"),
        Err(error) => uno::println!("lookup: {error}"),
    }
}

fn ping(name: &str) {
    if name.is_empty() {
        uno::println!("usage: ping <address>");
        return;
    }
    let result = network::look_up(name).and_then(|address| {
        let time = network::ping(address, 2000)?;
        uno::println!("{address} answered after {}.{:03} ms", time / 1000, time % 1000);
        Ok(())
    });
    if let Err(error) = result {
        uno::println!("ping: {error}");
    }
}

/// Plays a short tone.
fn beep(frequency: &str) {
    const COUNT: u32 = sound::RATE / 4;

    let frequency = match frequency {
        "" => 880,
        text => match text.parse::<u32>() {
            Ok(frequency @ 20..=20_000) => frequency,
            _ => {
                uno::println!("usage: beep [20-20000]");
                return;
            }
        },
    };
    let mut samples = [sound::Sample::default(); 480];
    for start in (0..COUNT).step_by(samples.len()) {
        for (place, sample) in (start..COUNT).zip(&mut samples) {
            let is_up = (place * frequency * 2 / sound::RATE).is_multiple_of(2);
            // Gets quieter, so that it does not end with a click.
            let loudness = ((COUNT - place) * 4000 / COUNT) as i16;
            *sample = [if is_up { loudness } else { -loudness }; 2];
        }
        let count = samples.len().min((COUNT - start) as usize);
        if let Err(error) = sound::play(&samples[..count]) {
            uno::println!("beep: {error}");
            return;
        }
    }
}

fn change_volume(volume: &str) {
    if !volume.is_empty() {
        match volume.parse::<u8>() {
            Ok(volume @ 0..=100) => {
                if let Err(error) = sound::set_volume(volume) {
                    uno::println!("volume: {error}");
                    return;
                }
            }
            _ => {
                uno::println!("usage: volume [0-100]");
                return;
            }
        }
    }
    match sound::volume() {
        Ok(volume) => uno::println!("volume: {volume}"),
        Err(error) => uno::println!("volume: {error}"),
    }
}

/// Shows where someone clicks, until a key is pressed.
fn show_mouse() {
    let Ok(mut known) = mouse::read_within(Mouse::default(), 0) else {
        uno::println!("mouse: none");
        return;
    };
    uno::println!("click somewhere, or press a key to stop");
    while uno::read_key_within(0).is_none() {
        let Ok(now) = mouse::read_within(known, 100) else {
            continue;
        };
        if now.presses != known.presses {
            uno::println!("clicked at {}, {}", now.x, now.y);
        }
        known = now;
    }
}

/// Changes whenever the records do.
fn store_checksum(sys: &UnoSystem) -> u32 {
    let mut payload = [0u8; MAX_PAYLOAD];
    diskfs::encode_store(&sys.store, &mut payload).checksum
}

/// Writes all records at once. If the power fails in the middle, the old ones
/// are still there.
fn save_store(sys: &UnoSystem) -> Result<(), Error> {
    let mut data = [0u8; BLOCK_SIZE + MAX_PAYLOAD];
    let (head, payload) = data.split_first_chunk_mut().expect("it is bigger");
    let sb = diskfs::encode_store(&sys.store, payload);
    sb.encode(head);
    let path = real(STORE).map_err(|_| Error::BadName)?;
    files::write(path.as_str(), &data[..BLOCK_SIZE + sb.payload_len])
}

fn load_store(sys: &mut UnoSystem) -> bool {
    let mut data = [0u8; BLOCK_SIZE + MAX_PAYLOAD];
    let is_read = real(STORE).is_ok_and(|path| files::read(path.as_str(), 0, &mut data).is_ok());
    if !is_read {
        return false;
    }
    let (head, payload) = data.split_first_chunk().expect("it is bigger");
    Superblock::decode(head).is_some_and(|sb| diskfs::decode_store(&sb, payload, &mut sys.store))
}

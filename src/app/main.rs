//! miloOS interactive user-space program for unoKernel 0.4.0+.
//!
//! Build with:
//!   cargo build --release --features uno-app --target x86_64-unknown-none

#![no_std]
#![no_main]

mod device;
mod editor;
mod jobs;
mod records;

use jobs::Jobs;
use milo_os::System;
use milo_os::caps::KernelCaps;
use milo_os::console::{Console, LoopAction};
use milo_os::files::unofs::AnyFiles;
use uno::mouse::Mouse;
use uno::{Error, mouse, network, sound};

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

    if on_disk && records::load(&mut sys) {
        uno::println!("store: loaded from {} (checksum ok)", records::PLACE);
    }
    let mut saved = records::checksum(&sys);

    // Run startup script record if defined.
    if sys.store.show("startup").is_some() {
        uno::println!("running startup script...");
        sys.run_line("run startup", &mut out);
    }

    let mut jobs = Jobs::new();
    let mut buf = [0u8; 192];

    loop {
        // Nobody has to remember to save.
        if on_disk && records::checksum(&sys) != saved {
            match records::save(&sys) {
                Ok(()) => saved = records::checksum(&sys),
                Err(error) => uno::println!("store: not saved, {error}"),
            }
        }
        let prompt = sys.get_var("prompt").unwrap_or("milo> ");
        uno::print!("{prompt}");
        let line = uno::read_line(&mut buf);
        let trimmed = line.trim();

        let (verb, rest) = split_prog_arg(trimmed);
        match verb {
            "save" if rest.is_empty() => match records::save(&sys) {
                Ok(()) => uno::println!("store: saved to {}", records::PLACE),
                Err(error) => uno::println!("store: not saved, {error}"),
            },
            "load" if rest.is_empty() => {
                if records::load(&mut sys) {
                    uno::println!("store: loaded (checksum verified)");
                } else {
                    uno::println!("store: no valid saved store found");
                }
            }
            "sysinfo" if rest.is_empty() => {
                device::show_system();
                uno::println!("records: {} / {}", sys.store.count(), sys.store.capacity());
            }
            "edit" if !rest.is_empty() => editor::run(&mut sys, rest),
            "spawn" if !rest.is_empty() => jobs::run_and_wait(rest),
            "bg" if !rest.is_empty() => jobs.start(rest),
            "jobs" if rest.is_empty() => jobs.list(),
            "wait" if !rest.is_empty() => jobs.wait(rest),
            "kill" if !rest.is_empty() => jobs.stop(rest),
            _ => {
                if !device::run(verb, rest) && sys.run_line(trimmed, &mut out) == LoopAction::Halt {
                    break;
                }
            }
        }
    }
}

fn split_prog_arg(rest: &str) -> (&str, &str) {
    match rest.find(' ') {
        Some(i) => (&rest[..i], rest[i + 1..].trim_start()),
        None => (rest.trim(), ""),
    }
}

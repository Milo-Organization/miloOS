//! Commands about the device: time, sound, the network and the mouse.

use uno::mouse::Mouse;
use uno::{files, mouse, network, sound};

/// Runs one of these commands. Returns false if it is none of them.
pub fn run(verb: &str, rest: &str) -> bool {
    match verb {
        "uptime" if rest.is_empty() => uno::println!("{} ms", uno::uptime()),
        "time" if rest.is_empty() => match uno::time() {
            Ok(secs) => uno::println!("{secs} s (since 1970-01-01)"),
            Err(e) => uno::println!("time error: {e:?}"),
        },
        "sleep" if !rest.is_empty() => match rest.parse::<u64>() {
            Ok(ms) => uno::sleep(ms),
            Err(_) => uno::println!("usage: sleep <ms>"),
        },
        "space" => show_space(),
        "beep" => beep(rest),
        "volume" => change_volume(rest),
        "network" => show_address(),
        "lookup" => look_up(rest),
        "ping" => ping(rest),
        "mouse" => show_mouse(),
        _ => return false,
    }
    true
}

pub fn show_system() {
    uno::println!("miloOS {} on unoKernel", milo_os::OS_VERSION);
    uno::println!("uptime: {} ms", uno::uptime());
    match uno::time() {
        Ok(secs) => uno::println!("clock: {secs} s since 1970-01-01"),
        Err(e) => uno::println!("clock: unavailable ({e:?})"),
    }
    show_space();
    show_address();
}

fn show_space() {
    match files::space() {
        Ok((total, free)) => {
            uno::println!(
                "files: {} KiB used of {} KiB",
                (total - free) / 1024,
                total / 1024
            );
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
        uno::println!(
            "{address} answered after {}.{:03} ms",
            time / 1000,
            time % 1000
        );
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

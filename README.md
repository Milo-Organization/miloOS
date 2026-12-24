# miloOS

The operating system layer made for [unoKernel](https://github.com/Milo-Organization/unoKernel), by [Milo Organization](https://github.com/Milo-Organization).

miloOS is **not** GNU or Unix-like. It is a `#![no_std]`, zero-dependency Rust core built from scratch around original concepts:

- **Files and folders** (`src/fs.rs`, `src/unofs.rs`): They live in unoFS, the file system of unoKernel, so they are still there after a restart. The top folder `/` of miloOS is the folder of the user who has signed in. On a device without a disk for unoKernel, they stay in memory.
- **Flat, tag-indexed Object Store** (`src/store.rs`): For short notes. No paths: items are named `Record` objects with optional tags. miloOS saves them to `/etc/records` whenever they change.
- **Plain-English Verb Engine** (`src/verbs.rs`): No Unix shell. Type `help` for the whole list.
- **Console abstraction** (`src/console.rs`): Trait-based output, so the core does not depend on hardware.
- **Kernel capability tracking** (`src/caps.rs`): Tracks what the kernel and the device provide. `status` shows it.

It has no heap allocator, and needs unoKernel 1.5.0 or newer. Versions of miloOS are named after the year and the month, so 26.12 is from December 2026. The [changelog](CHANGELOG.md) says what is new.

## Verbs

| For | Verbs |
| --- | --- |
| Folders | `peek`, `hop`, `here`, `mkfold` |
| Files | `mkfile`, `read`, `write`, `add`, `dupe`, `shift`, `toss`, `match`, `tally`, `top`, `end`, `compare`, `space` |
| Records | `keep`, `show`, `list`, `tag`, `find`, `drop`, `edit`, `run`, `save`, `load` |
| Programs | `spawn`, `bg`, `jobs`, `wait`, `kill` |
| Sound | `beep`, `volume` |
| Network | `network`, `lookup`, `ping`. To get or share files, use the programs of unoKernel, as in `spawn fetch example.com` |
| Device | `sysinfo`, `status`, `uptime`, `time`, `sleep`, `mouse` |

`halt` goes back to the prompt of unoKernel. A record with the name `startup` runs when miloOS starts.

No desktop environment (`miloExperienceDE`) is included here.

## Running

Build miloOS, and start it in the virtual machine of unoKernel. This is for a folder that has both repositories in it:

```powershell
cd miloOS
cargo build --release --features uno-app --target x86_64-unknown-none
powershell -ExecutionPolicy Bypass -File ..\unoKernel\tools\run.ps1 -Release -Program target\x86_64-unknown-none\release\miloOS -Autostart 'run miloOS' -Logo logo.png
```

unoKernel then starts miloOS by itself, and shows its logo in the meantime. On any other disk with unoKernel, put the file `miloOS` into the folder `programs`, and [`autostart.txt`](autostart.txt) and [`logo.png`](logo.png) next to that folder.

## Testing

```sh
cargo test
```

## License

miloOS is licensed under the [Apache License 2.0](LICENSE). You can use, change and share it, including commercially. If you distribute it or something based on it, include the license, keep the existing copyright notices, state which files you changed, and carry over the credit in [NOTICE](NOTICE).

## Contributors
WeWaffles - Main developer

rigatoni534 - Secondary developer

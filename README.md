# miloOS

The operating system layer made for [unoKernel](https://github.com/Milo-Organization/unoKernel), by [Milo Organization](https://github.com/Milo-Organization).

miloOS is **not** GNU or Unix-like. It is a `#![no_std]`, zero-dependency Rust core built from scratch around original concepts:

- **Flat, tag-indexed Object Store** (`src/store.rs`): No `/` paths, inodes, symlinks, or POSIX permission bits. Items are named `Record` objects with optional tags, stored in fixed-size memory so no heap allocator is needed.
- **Plain-English Verb Engine** (`src/verbs.rs`): No Unix shell. Built-in verbs include `help`, `about`, `status`, `list`, `keep`, `show`, `drop`, `tag`, `find`, `calc`, `clear`, and `halt`.
- **Console abstraction** (`src/console.rs`): Trait-based output so `unoKernel` can wire it directly to its framebuffer and COM1 serial drivers.
- **Kernel capability tracking** (`src/caps.rs`): Explicitly tracks what `unoKernel 0.2.0` provides today vs. what is still waiting on future kernel updates.

## Waiting on unoKernel

Because `unoKernel 0.2.0` currently provides framebuffer, serial, physical frame allocation, paging, and CPU exception handling (and ends in `cpu::halt()`), the following are intentionally waiting for the kernel to advance:

- Keyboard / interactive input driver (to drive the verb engine live on screen or serial)
- Timer interrupts / clock (for uptime, scheduling, and timeouts)
- Block storage driver (to persist the Object Store beyond RAM)
- User mode (Ring 3) and multitasking / syscall ABI (to run separate miloOS programs)

No desktop environment (`miloExperienceDE`) is included here.

## Testing

```sh
cargo test
```

## Contributors
WeWaffles - Main developer

rigatoni534 - Secondary developer

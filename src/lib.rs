//! miloOS: an original, non-Unix operating system layer for unoKernel.
//!
//! Zero third-party dependencies, `#![no_std]` core library.
//! No POSIX/GNU/Unix conventions: notes live in a flat tag-indexed Object Store,
//! files live in unoFS, and the command engine uses plain verb-based commands
//! instead of a Unix shell.

#![no_std]

pub mod caps;
pub mod console;
pub mod files;
pub mod store;
pub mod verbs;

use caps::KernelCaps;
use console::{Console, LoopAction};
use files::Files;
use files::memory::Fs;
use store::ObjectStore;

pub const OS_NAME: &str = "miloOS";
/// The year and the month, like "26.12".
pub const OS_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION_MAJOR"),
    ".",
    env!("CARGO_PKG_VERSION_MINOR")
);
pub const STACK_LINE: &str = "unoKernel > miloOS > miloExperienceDE";

pub const MAX_VARS: usize = 16;
pub const MAX_VAR_NAME: usize = 16;
pub const MAX_VAR_VAL: usize = 48;

#[derive(Clone, Copy)]
struct Var {
    used: bool,
    name: [u8; MAX_VAR_NAME],
    name_len: usize,
    val: [u8; MAX_VAR_VAL],
    val_len: usize,
}

impl Var {
    const fn empty() -> Self {
        Self {
            used: false,
            name: [0; MAX_VAR_NAME],
            name_len: 0,
            val: [0; MAX_VAR_VAL],
            val_len: 0,
        }
    }

    fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..self.name_len]).unwrap_or("")
    }

    fn val(&self) -> &str {
        core::str::from_utf8(&self.val[..self.val_len]).unwrap_or("")
    }
}

/// Core runtime state for miloOS.
///
/// Designed to live on the stack or in a static `BootCell`/`SpinLock` inside
/// unoKernel without requiring a global heap allocator.
pub struct System<F = Fs> {
    pub caps: KernelCaps,
    pub store: ObjectStore,
    pub fs: F,
    vars: [Var; MAX_VARS],
}

impl System {
    pub const fn new(caps: KernelCaps) -> Self {
        Self::with_files(caps, Fs::new())
    }
}

impl<F> System<F> {
    pub const fn with_files(caps: KernelCaps, fs: F) -> Self {
        Self {
            caps,
            store: ObjectStore::new(),
            fs,
            vars: [Var::empty(); MAX_VARS],
        }
    }

    pub fn set_var(&mut self, name: &str, val: &str) -> bool {
        if name.is_empty() || name.len() > MAX_VAR_NAME || val.len() > MAX_VAR_VAL {
            return false;
        }
        let slot = if let Some(i) = self.vars.iter().position(|v| v.used && v.name() == name) {
            i
        } else if let Some(i) = self.vars.iter().position(|v| !v.used) {
            i
        } else {
            return false;
        };
        let v = &mut self.vars[slot];
        v.used = true;
        v.name_len = name.len();
        v.name[..name.len()].copy_from_slice(name.as_bytes());
        v.val_len = val.len();
        v.val[..val.len()].copy_from_slice(val.as_bytes());
        true
    }

    pub fn get_var(&self, name: &str) -> Option<&str> {
        self.vars
            .iter()
            .find(|v| v.used && v.name() == name)
            .map(|v| v.val())
    }

    pub fn unset_var(&mut self, name: &str) -> bool {
        if let Some(i) = self.vars.iter().position(|v| v.used && v.name() == name) {
            self.vars[i] = Var::empty();
            true
        } else {
            false
        }
    }

    pub fn vars(&self) -> impl Iterator<Item = (&str, &str)> {
        self.vars
            .iter()
            .filter(|v| v.used)
            .map(|v| (v.name(), v.val()))
    }
}

impl<F: Files> System<F> {
    /// Prints the miloOS boot banner and seeds default system notes.
    pub fn boot(&mut self, out: &mut dyn Console) {
        out.write_line(OS_NAME);
        out.write_line(STACK_LINE);
        out.write_str("version: ");
        out.write_line(OS_VERSION);
        if let Err(error) = self.fs.seed_defaults() {
            out.write_str("files: ");
            verbs::write_fs_err(out, error);
        }
        let _ = self
            .store
            .keep("welcome", "Welcome to miloOS. Type 'help' for verbs.");
        let _ = self.store.tag("welcome", "system");
        let _ = self.store.keep("stack", STACK_LINE);
        let _ = self.store.tag("stack", "system");
        out.write_line("ready. type 'help' to list commands.");
    }

    /// Executes a single verb command line against this system.
    pub fn run_line(&mut self, line: &str, out: &mut dyn Console) -> LoopAction {
        verbs::execute(self, line, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use console::TestConsole;

    #[test]
    fn boot_seeds_store_and_prints_banner() {
        let mut sys = System::new(KernelCaps::UNOKERNEL_V0_2);
        let mut out = TestConsole::new();
        sys.boot(&mut out);
        assert!(out.contains("miloOS"));
        assert!(out.contains("unoKernel > miloOS > miloExperienceDE"));
        assert_eq!(sys.store.count(), 2);
        assert_eq!(
            sys.store.show("welcome").map(|r| r.body()),
            Some("Welcome to miloOS. Type 'help' for verbs.")
        );
    }

    #[test]
    fn verbs_roundtrip_via_system() {
        let mut sys = System::new(KernelCaps::UNOKERNEL_V0_2);
        let mut out = TestConsole::new();
        sys.run_line("keep note hello milo world", &mut out);
        sys.run_line("tag note greeting", &mut out);
        sys.run_line("show note", &mut out);
        assert!(out.contains("hello milo world"));
        assert!(out.contains("greeting"));
        sys.run_line("find greeting", &mut out);
        assert!(out.contains("note"));
        sys.run_line("drop note", &mut out);
        assert_eq!(sys.store.show("note"), None);
    }
}

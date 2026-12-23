//! miloOS: an original, non-Unix operating system layer for unoKernel.
//!
//! Zero third-party dependencies, `#![no_std]` core library.
//! No POSIX/GNU/Unix conventions: storage is a flat tag-indexed Object Store
//! and the command engine uses plain verb-based commands instead of a Unix shell.

#![no_std]

pub mod caps;
pub mod console;
pub mod store;
pub mod verbs;

use caps::KernelCaps;
use console::{Console, LoopAction};
use store::ObjectStore;

pub const OS_NAME: &str = "miloOS";
pub const OS_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const STACK_LINE: &str = "unoKernel > miloOS > miloExperienceDE";

/// Core runtime state for miloOS.
///
/// Designed to live on the stack or in a static `BootCell`/`SpinLock` inside
/// unoKernel without requiring a global heap allocator.
pub struct System {
    pub caps: KernelCaps,
    pub store: ObjectStore,
}

impl System {
    pub const fn new(caps: KernelCaps) -> Self {
        Self {
            caps,
            store: ObjectStore::new(),
        }
    }

    /// Prints the miloOS boot banner and seeds default system notes.
    pub fn boot(&mut self, out: &mut dyn Console) {
        out.write_line(OS_NAME);
        out.write_line(STACK_LINE);
        out.write_str("version: ");
        out.write_line(OS_VERSION);
        let _ = self.store.keep("welcome", "Welcome to miloOS. Type 'help' for verbs.");
        let _ = self.store.tag("welcome", "system");
        let _ = self.store.keep("stack", STACK_LINE);
        let _ = self.store.tag("stack", "system");
        out.write_line("ready. type 'help' to list verbs.");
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

//! Kernel capability flags.
//!
//! Tracks what the underlying `unoKernel` currently provides versus what
//! miloOS is waiting on for future milestones.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KernelCaps {
    pub framebuffer: bool,
    pub serial: bool,
    pub frame_alloc: bool,
    pub paging: bool,
    pub exceptions: bool,
    // Not yet provided by unoKernel 0.2.0:
    pub keyboard_input: bool,
    pub timer_irqs: bool,
    pub block_storage: bool,
    pub user_mode: bool,
    pub multitasking: bool,
}

impl KernelCaps {
    /// Exact capability profile of `unoKernel` 0.2.0.
    pub const UNOKERNEL_V0_2: Self = Self {
        framebuffer: true,
        serial: true,
        frame_alloc: true,
        paging: true,
        exceptions: true,
        keyboard_input: false,
        timer_irqs: false,
        block_storage: false,
        user_mode: false,
        multitasking: false,
    };

    pub const fn available_count(&self) -> usize {
        self.framebuffer as usize
            + self.serial as usize
            + self.frame_alloc as usize
            + self.paging as usize
            + self.exceptions as usize
            + self.keyboard_input as usize
            + self.timer_irqs as usize
            + self.block_storage as usize
            + self.user_mode as usize
            + self.multitasking as usize
    }

    pub const fn waiting_count(&self) -> usize {
        10 - self.available_count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unokernel_v0_2_counts() {
        let c = KernelCaps::UNOKERNEL_V0_2;
        assert_eq!(c.available_count(), 5);
        assert_eq!(c.waiting_count(), 5);
    }
}

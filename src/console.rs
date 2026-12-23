//! Minimal console abstraction for miloOS.
//!
//! `unoKernel` can implement `Console` over its framebuffer `Console` and
//! COM1 `Serial` without miloOS depending on hardware or `std`.

pub trait Console {
    fn write_str(&mut self, text: &str);

    fn write_line(&mut self, text: &str) {
        self.write_str(text);
        self.write_str("\n");
    }

    fn write_u64(&mut self, mut value: u64) {
        if value == 0 {
            self.write_str("0");
            return;
        }
        let mut buf = [0u8; 20];
        let mut i = buf.len();
        while value > 0 {
            i -= 1;
            buf[i] = b'0' + (value % 10) as u8;
            value /= 10;
        }
        if let Ok(s) = core::str::from_utf8(&buf[i..]) {
            self.write_str(s);
        }
    }

    fn write_i64(&mut self, value: i64) {
        if value < 0 {
            self.write_str("-");
            self.write_u64(value.unsigned_abs());
        } else {
            self.write_u64(value as u64);
        }
    }

    fn clear(&mut self) {}
}

/// Control flow signal returned after executing a verb command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopAction {
    Continue,
    Halt,
}

#[cfg(test)]
pub struct TestConsole {
    buf: [u8; 4096],
    len: usize,
    pub clears: usize,
}

#[cfg(test)]
impl TestConsole {
    pub const fn new() -> Self {
        Self {
            buf: [0; 4096],
            len: 0,
            clears: 0,
        }
    }

    pub fn text(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    pub fn contains(&self, needle: &str) -> bool {
        self.text().contains(needle)
    }
}

#[cfg(test)]
impl Console for TestConsole {
    fn write_str(&mut self, text: &str) {
        let bytes = text.as_bytes();
        let avail = self.buf.len() - self.len;
        let copy = bytes.len().min(avail);
        self.buf[self.len..self.len + copy].copy_from_slice(&bytes[..copy]);
        self.len += copy;
    }

    fn clear(&mut self) {
        self.len = 0;
        self.clears += 1;
    }
}

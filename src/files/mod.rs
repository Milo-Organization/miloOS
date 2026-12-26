//! Hierarchical filesystem for miloOS.
//!
//! `Files` is what the verbs need: real directories, files, relative/absolute
//! paths, `.`, and `..`. On unoKernel 0.4.0 and newer, `unofs::UnoFiles` keeps
//! them on the disk. `Fs` keeps them in fixed-size memory, for tests and for
//! devices without a disk for unoKernel.

pub mod memory;
#[cfg(feature = "uno-app")]
pub mod unofs;

pub const MAX_NAME: usize = 24;
pub const MAX_PATH: usize = 256;

pub const WELCOME: &str = "Welcome to miloOS! Try 'help' or 'peek /'.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    File,
    Dir,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FsError {
    Full,
    NotFound,
    AlreadyExists,
    NotADir,
    NotAFile,
    DirNotEmpty,
    IsRoot,
    InvalidPath,
    NameTooLong,
    DataTooLong,
    /// There is no disk that files can be on.
    NoStorage,
    Damaged,
    DeviceFailed,
    /// It belongs to someone else.
    NotAllowed,
}

pub trait Files {
    /// Makes the directories that everyone expects.
    fn seed_defaults(&mut self) -> Result<(), FsError>;
    /// Writes the current working directory path into `buf`.
    fn here<'a>(&self, buf: &'a mut [u8; MAX_PATH]) -> &'a str;
    fn hop(&mut self, path: &str) -> Result<(), FsError>;
    fn mkfold(&mut self, path: &str) -> Result<(), FsError>;
    /// Makes an empty file, unless there is one already.
    fn mkfile(&mut self, path: &str) -> Result<(), FsError>;
    fn write(&mut self, path: &str, text: &str) -> Result<(), FsError>;
    fn add(&mut self, path: &str, extra: &str) -> Result<(), FsError>;
    /// Copies a file. The destination must not exist yet.
    fn dupe(&mut self, src: &str, dst: &str) -> Result<(), FsError>;
    fn shift(&mut self, src: &str, dst: &str) -> Result<(), FsError>;
    fn toss(&mut self, path: &str) -> Result<(), FsError>;
    /// Fills `buf` from an offset on, and returns how much there was. That is
    /// zero at the end of the file.
    fn read_at(&self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, FsError>;
    fn list(&self, path: &str, each: &mut dyn FnMut(&str, NodeKind)) -> Result<(), FsError>;
}

/// The longest line that `Lines` returns in one piece.
pub const MAX_LINE: usize = 512;

/// Reads a file line by line, however long it is.
pub struct Lines<'a, F: ?Sized> {
    files: &'a F,
    path: &'a str,
    offset: u64,
    buf: [u8; MAX_LINE],
}

impl<'a, F: Files + ?Sized> Lines<'a, F> {
    pub fn new(files: &'a F, path: &'a str) -> Self {
        Self {
            files,
            path,
            offset: 0,
            buf: [0; MAX_LINE],
        }
    }

    /// The next line, without its end. Bytes that are not text end it early.
    pub fn next_line(&mut self) -> Result<Option<&str>, FsError> {
        let count = self.files.read_at(self.path, self.offset, &mut self.buf)?;
        if count == 0 {
            return Ok(None);
        }
        let mut data = &self.buf[..count];
        let mut skip = 0;
        if let Some(end) = data.iter().position(|&b| b == b'\n') {
            data = &data[..end];
            skip = 1;
        }
        let text = match core::str::from_utf8(data) {
            Ok(text) => text,
            Err(error) => {
                let valid = error.valid_up_to();
                skip = if valid == 0 { 1 } else { 0 };
                core::str::from_utf8(&data[..valid]).unwrap_or("")
            }
        };
        self.offset += (text.len() + skip) as u64;
        Ok(Some(text.strip_suffix('\r').unwrap_or(text)))
    }
}

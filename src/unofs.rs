//! Files and folders in unoFS, the file system of unoKernel 0.4.0. They are still
//! there after the device was off.

use crate::fs::{Files, Fs, FsError, MAX_PATH, NodeKind};
use uno::{Error, files};

impl From<Error> for FsError {
    fn from(error: Error) -> Self {
        match error {
            Error::NotFound => Self::NotFound,
            Error::AlreadyExists => Self::AlreadyExists,
            Error::NotAFolder => Self::NotADir,
            Error::IsAFolder => Self::NotAFile,
            Error::NotEmpty => Self::DirNotEmpty,
            Error::Full => Self::Full,
            Error::Damaged => Self::Damaged,
            Error::NoStorage | Error::NotFormatted => Self::NoStorage,
            Error::BadName => Self::InvalidPath,
            _ => Self::DeviceFailed,
        }
    }
}

/// The kernel keeps track of the current folder, so there is nothing to keep
/// here.
pub struct UnoFiles;

impl Files for UnoFiles {
    /// Makes the usual folders, but not again if someone has deleted them.
    fn seed_defaults(&mut self) -> Result<(), FsError> {
        let is_first_time = files::describe("/etc/version") == Err(Error::NotFound);
        if is_first_time {
            for folder in ["/home", "/etc", "/docs", "/tmp"] {
                match files::make_folder(folder) {
                    Ok(()) | Err(Error::AlreadyExists) => {}
                    Err(error) => return Err(error.into()),
                }
            }
            files::write("/home/welcome", crate::fs::WELCOME.as_bytes())?;
        }
        let mut version = [0; 32];
        let length = files::read("/etc/version", 0, &mut version).unwrap_or(0);
        if version[..length] != *crate::OS_VERSION.as_bytes() {
            files::write("/etc/version", crate::OS_VERSION.as_bytes())?;
        }
        Ok(())
    }

    fn here<'a>(&self, buf: &'a mut [u8; MAX_PATH]) -> &'a str {
        files::folder(buf)
    }

    fn hop(&mut self, path: &str) -> Result<(), FsError> {
        Ok(files::set_folder(path)?)
    }

    fn mkfold(&mut self, path: &str) -> Result<(), FsError> {
        Ok(files::make_folder(path)?)
    }

    fn mkfile(&mut self, path: &str) -> Result<(), FsError> {
        // Writing nothing leaves a file that is there already as it is.
        Ok(files::append(path, b"")?)
    }

    fn write(&mut self, path: &str, text: &str) -> Result<(), FsError> {
        Ok(files::write(path, text.as_bytes())?)
    }

    fn add(&mut self, path: &str, extra: &str) -> Result<(), FsError> {
        Ok(files::append(path, extra.as_bytes())?)
    }

    fn dupe(&mut self, src: &str, dst: &str) -> Result<(), FsError> {
        if files::describe(src)?.is_folder() {
            return Err(FsError::NotAFile);
        }
        match files::describe(dst) {
            Ok(_) => return Err(FsError::AlreadyExists),
            Err(Error::NotFound) => {}
            Err(error) => return Err(error.into()),
        }
        files::write(dst, b"")?;
        let mut buf = [0; uno::BLOCK_SIZE];
        let mut offset = 0;
        loop {
            let copied = files::read(src, offset, &mut buf)
                .and_then(|count| files::append(dst, &buf[..count]).map(|()| count));
            match copied {
                Ok(0) => return Ok(()),
                Ok(count) => offset += count as u64,
                Err(error) => {
                    // Half a copy would look like a whole one.
                    let _ = files::remove(dst);
                    return Err(error.into());
                }
            }
        }
    }

    fn shift(&mut self, src: &str, dst: &str) -> Result<(), FsError> {
        Ok(files::move_to(src, dst)?)
    }

    fn toss(&mut self, path: &str) -> Result<(), FsError> {
        Ok(files::remove(path)?)
    }

    fn read_at(&self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, FsError> {
        Ok(files::read(path, offset, buf)?)
    }

    fn list(&self, path: &str, each: &mut dyn FnMut(&str, NodeKind)) -> Result<(), FsError> {
        for info in files::list(path) {
            let info = info?;
            let kind = if info.is_folder() { NodeKind::Dir } else { NodeKind::File };
            each(info.name(), kind);
        }
        Ok(())
    }
}

/// unoFS if the kernel has it, and memory otherwise.
pub enum AnyFiles {
    Disk(UnoFiles),
    Memory(Fs),
}

impl AnyFiles {
    /// Also says why it is not on the disk.
    pub fn open() -> (Self, Result<(), Error>) {
        match files::space() {
            Ok(_) => (Self::Disk(UnoFiles), Ok(())),
            Err(error) => (Self::Memory(Fs::new()), Err(error)),
        }
    }

    pub fn is_on_disk(&self) -> bool {
        matches!(self, Self::Disk(_))
    }

    fn get(&self) -> &dyn Files {
        match self {
            Self::Disk(files) => files,
            Self::Memory(files) => files,
        }
    }

    fn get_mut(&mut self) -> &mut dyn Files {
        match self {
            Self::Disk(files) => files,
            Self::Memory(files) => files,
        }
    }
}

impl Files for AnyFiles {
    fn seed_defaults(&mut self) -> Result<(), FsError> {
        self.get_mut().seed_defaults()
    }

    fn here<'a>(&self, buf: &'a mut [u8; MAX_PATH]) -> &'a str {
        self.get().here(buf)
    }

    fn hop(&mut self, path: &str) -> Result<(), FsError> {
        self.get_mut().hop(path)
    }

    fn mkfold(&mut self, path: &str) -> Result<(), FsError> {
        self.get_mut().mkfold(path)
    }

    fn mkfile(&mut self, path: &str) -> Result<(), FsError> {
        self.get_mut().mkfile(path)
    }

    fn write(&mut self, path: &str, text: &str) -> Result<(), FsError> {
        self.get_mut().write(path, text)
    }

    fn add(&mut self, path: &str, extra: &str) -> Result<(), FsError> {
        self.get_mut().add(path, extra)
    }

    fn dupe(&mut self, src: &str, dst: &str) -> Result<(), FsError> {
        self.get_mut().dupe(src, dst)
    }

    fn shift(&mut self, src: &str, dst: &str) -> Result<(), FsError> {
        self.get_mut().shift(src, dst)
    }

    fn toss(&mut self, path: &str) -> Result<(), FsError> {
        self.get_mut().toss(path)
    }

    fn read_at(&self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, FsError> {
        self.get().read_at(path, offset, buf)
    }

    fn list(&self, path: &str, each: &mut dyn FnMut(&str, NodeKind)) -> Result<(), FsError> {
        self.get().list(path, each)
    }
}

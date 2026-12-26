//! Files and folders in unoFS, the file system of unoKernel 0.4.0. They are still
//! there after the device was off.
//!
//! Every user has a folder, and may not change anything outside of it. So that is the
//! top for miloOS: `/docs` is the folder `docs` of the user.

use crate::files::memory::Fs;
use crate::files::{Files, FsError, MAX_PATH, NodeKind};
use core::fmt::Write;
use uno::users::{self, Folder};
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
            Error::NotAllowed => Self::NotAllowed,
            _ => Self::DeviceFailed,
        }
    }
}

/// Has a folder for every USB stick and SD card. These are the same for everyone.
const DRIVES: &str = "/drives";

/// Where a path of miloOS really is.
pub fn real(path: &str) -> Result<Folder, FsError> {
    let is_on_drive = path
        .strip_prefix(DRIVES)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    let mut full = if path.starts_with('/') && !is_on_drive {
        users::home()
    } else {
        Folder::default()
    };
    let path = if path == "/" { "" } else { path };
    full.write_str(path).map_err(|_| FsError::InvalidPath)?;
    Ok(full)
}

/// The kernel keeps track of the current folder, so there is nothing to keep
/// here.
pub struct UnoFiles;

impl Files for UnoFiles {
    /// Makes the usual folders, but not again if someone has deleted them.
    fn seed_defaults(&mut self) -> Result<(), FsError> {
        let is_first_time = files::describe(real("/etc/version")?.as_str()) == Err(Error::NotFound);
        if is_first_time {
            for folder in ["/home", "/etc", "/docs", "/tmp"] {
                match files::make_folder(real(folder)?.as_str()) {
                    Ok(()) | Err(Error::AlreadyExists) => {}
                    Err(error) => return Err(error.into()),
                }
            }
            files::write(
                real("/home/welcome")?.as_str(),
                crate::files::WELCOME.as_bytes(),
            )?;
        }
        let mut version = [0; 32];
        let length = files::read(real("/etc/version")?.as_str(), 0, &mut version).unwrap_or(0);
        if version[..length] != *crate::OS_VERSION.as_bytes() {
            files::write(real("/etc/version")?.as_str(), crate::OS_VERSION.as_bytes())?;
        }
        Ok(())
    }

    fn here<'a>(&self, buf: &'a mut [u8; MAX_PATH]) -> &'a str {
        let home = users::home();
        let length = files::folder(buf).len();
        // The top of miloOS has no name.
        let start = match files::folder(buf).strip_prefix(home.as_str()) {
            Some("") => return "/",
            Some(rest) if rest.starts_with('/') => length - rest.len(),
            _ => 0,
        };
        core::str::from_utf8(&buf[start..length]).unwrap_or("/")
    }

    fn hop(&mut self, path: &str) -> Result<(), FsError> {
        files::set_folder(real(path)?.as_str())?;
        // Nothing is above the top.
        let mut buffer = [0; MAX_PATH];
        let is_outside = !self.here(&mut buffer).starts_with(DRIVES) && {
            let home = users::home();
            !files::folder(&mut buffer).starts_with(home.as_str())
        };
        if is_outside {
            files::set_folder(users::home().as_str())?;
        }
        Ok(())
    }

    fn mkfold(&mut self, path: &str) -> Result<(), FsError> {
        Ok(files::make_folder(real(path)?.as_str())?)
    }

    fn mkfile(&mut self, path: &str) -> Result<(), FsError> {
        // Writing nothing leaves a file that is there already as it is.
        Ok(files::append(real(path)?.as_str(), b"")?)
    }

    fn write(&mut self, path: &str, text: &str) -> Result<(), FsError> {
        Ok(files::write(real(path)?.as_str(), text.as_bytes())?)
    }

    fn add(&mut self, path: &str, extra: &str) -> Result<(), FsError> {
        Ok(files::append(real(path)?.as_str(), extra.as_bytes())?)
    }

    fn dupe(&mut self, src: &str, dst: &str) -> Result<(), FsError> {
        let (src, dst) = (real(src)?, real(dst)?);
        let (src, dst) = (src.as_str(), dst.as_str());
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
        Ok(files::move_to(real(src)?.as_str(), real(dst)?.as_str())?)
    }

    fn toss(&mut self, path: &str) -> Result<(), FsError> {
        Ok(files::remove(real(path)?.as_str())?)
    }

    fn read_at(&self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, FsError> {
        Ok(files::read(real(path)?.as_str(), offset, buf)?)
    }

    fn list(&self, path: &str, each: &mut dyn FnMut(&str, NodeKind)) -> Result<(), FsError> {
        for info in files::list(real(path)?.as_str()) {
            let info = info?;
            let kind = if info.is_folder() {
                NodeKind::Dir
            } else {
                NodeKind::File
            };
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

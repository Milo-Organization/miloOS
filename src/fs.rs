//! Hierarchical filesystem for miloOS.
//!
//! `Files` is what the verbs need: real directories, files, relative/absolute
//! paths, `.`, and `..`. On unoKernel 0.4.0 and newer, `unofs::UnoFiles` keeps
//! them on the disk. `Fs` keeps them in fixed-size memory, for tests and for
//! devices without a disk for unoKernel.

pub const MAX_NODES: usize = 48;
pub const MAX_NAME: usize = 24;
pub const MAX_DATA: usize = 160;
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
        Self { files, path, offset: 0, buf: [0; MAX_LINE] }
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

#[derive(Clone, Copy)]
pub struct Node {
    used: bool,
    kind: NodeKind,
    parent: usize,
    name: [u8; MAX_NAME],
    name_len: usize,
    data: [u8; MAX_DATA],
    data_len: usize,
}

impl Node {
    const fn empty() -> Self {
        Self {
            used: false,
            kind: NodeKind::File,
            parent: 0,
            name: [0; MAX_NAME],
            name_len: 0,
            data: [0; MAX_DATA],
            data_len: 0,
        }
    }

    pub fn kind(&self) -> NodeKind {
        self.kind
    }

    pub fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..self.name_len]).unwrap_or("")
    }

    pub fn data(&self) -> &str {
        core::str::from_utf8(&self.data[..self.data_len]).unwrap_or("")
    }
}

pub struct Fs {
    nodes: [Node; MAX_NODES],
    cwd: usize,
}

impl Fs {
    pub const fn new() -> Self {
        let mut nodes = [Node::empty(); MAX_NODES];
        nodes[0].used = true;
        nodes[0].kind = NodeKind::Dir;
        nodes[0].parent = 0;
        Self { nodes, cwd: 0 }
    }

    /// Seeds a Linux-like default directory layout.
    pub fn seed_defaults(&mut self) {
        let _ = self.mkfold("/home");
        let _ = self.mkfold("/etc");
        let _ = self.mkfold("/docs");
        let _ = self.mkfold("/tmp");
        let _ = self.write("/etc/version", crate::OS_VERSION);
        let _ = self.write("/home/welcome", WELCOME);
    }

    pub fn cwd_id(&self) -> usize {
        self.cwd
    }

    /// Writes the current working directory path into `buf`.
    pub fn here<'a>(&self, buf: &'a mut [u8; MAX_PATH]) -> &'a str {
        if self.cwd == 0 {
            buf[0] = b'/';
            return core::str::from_utf8(&buf[..1]).unwrap_or("/");
        }
        let mut parts = [0usize; 16];
        let mut depth = 0usize;
        let mut cur = self.cwd;
        while cur != 0 && depth < parts.len() {
            parts[depth] = cur;
            depth += 1;
            cur = self.nodes[cur].parent;
        }
        let mut pos = 0usize;
        for i in (0..depth).rev() {
            if pos + 1 >= buf.len() {
                break;
            }
            buf[pos] = b'/';
            pos += 1;
            let name = self.nodes[parts[i]].name().as_bytes();
            let copy = name.len().min(buf.len() - pos);
            buf[pos..pos + copy].copy_from_slice(&name[..copy]);
            pos += copy;
        }
        core::str::from_utf8(&buf[..pos]).unwrap_or("/")
    }

    pub fn resolve(&self, path: &str) -> Result<usize, FsError> {
        let p = path.trim();
        if p.is_empty() {
            return Ok(self.cwd);
        }
        let mut cur = if p.starts_with('/') { 0 } else { self.cwd };
        for seg in p.split('/') {
            if seg.is_empty() || seg == "." {
                continue;
            }
            if seg == ".." {
                cur = self.nodes[cur].parent;
                continue;
            }
            if self.nodes[cur].kind != NodeKind::Dir {
                return Err(FsError::NotADir);
            }
            cur = self.find_child(cur, seg).ok_or(FsError::NotFound)?;
        }
        Ok(cur)
    }

    pub fn hop(&mut self, path: &str) -> Result<(), FsError> {
        let id = self.resolve(path)?;
        if self.nodes[id].kind != NodeKind::Dir {
            return Err(FsError::NotADir);
        }
        self.cwd = id;
        Ok(())
    }

    pub fn mkfold(&mut self, path: &str) -> Result<usize, FsError> {
        let (parent, name) = self.split_parent(path)?;
        if self.find_child(parent, name).is_some() {
            return Err(FsError::AlreadyExists);
        }
        self.alloc_node(parent, name, NodeKind::Dir)
    }

    pub fn mkfile(&mut self, path: &str) -> Result<usize, FsError> {
        let (parent, name) = self.split_parent(path)?;
        if let Some(id) = self.find_child(parent, name) {
            if self.nodes[id].kind == NodeKind::Dir {
                return Err(FsError::NotAFile);
            }
            return Ok(id);
        }
        self.alloc_node(parent, name, NodeKind::File)
    }

    pub fn write(&mut self, path: &str, text: &str) -> Result<(), FsError> {
        if text.len() > MAX_DATA {
            return Err(FsError::DataTooLong);
        }
        let id = self.mkfile(path)?;
        let node = &mut self.nodes[id];
        if node.kind != NodeKind::File {
            return Err(FsError::NotAFile);
        }
        node.data_len = text.len();
        node.data[..text.len()].copy_from_slice(text.as_bytes());
        Ok(())
    }

    pub fn add(&mut self, path: &str, extra: &str) -> Result<(), FsError> {
        let id = self.mkfile(path)?;
        let node = &mut self.nodes[id];
        if node.kind != NodeKind::File {
            return Err(FsError::NotAFile);
        }
        if node.data_len + extra.len() > MAX_DATA {
            return Err(FsError::DataTooLong);
        }
        node.data[node.data_len..node.data_len + extra.len()].copy_from_slice(extra.as_bytes());
        node.data_len += extra.len();
        Ok(())
    }

    pub fn read(&self, path: &str) -> Result<&str, FsError> {
        let id = self.resolve(path)?;
        let node = &self.nodes[id];
        if node.kind != NodeKind::File {
            return Err(FsError::NotAFile);
        }
        Ok(node.data())
    }

    pub fn dupe(&mut self, src: &str, dst: &str) -> Result<(), FsError> {
        let src_id = self.resolve(src)?;
        if self.nodes[src_id].kind != NodeKind::File {
            return Err(FsError::NotAFile);
        }
        if self.resolve(dst).is_ok() {
            return Err(FsError::AlreadyExists);
        }
        let mut buf = [0u8; MAX_DATA];
        let len = self.nodes[src_id].data_len;
        buf[..len].copy_from_slice(&self.nodes[src_id].data[..len]);
        let s = core::str::from_utf8(&buf[..len]).unwrap_or("");
        self.write(dst, s)
    }

    pub fn shift(&mut self, src: &str, dst: &str) -> Result<(), FsError> {
        let src_id = self.resolve(src)?;
        if src_id == 0 {
            return Err(FsError::IsRoot);
        }
        let (new_parent, new_name) = self.split_parent(dst)?;
        if new_name.is_empty() || new_name.len() > MAX_NAME {
            return Err(FsError::NameTooLong);
        }
        // Nothing could reach a folder that is inside of itself.
        let mut above = new_parent;
        while above != 0 {
            if above == src_id {
                return Err(FsError::InvalidPath);
            }
            above = self.nodes[above].parent;
        }
        if let Some(existing) = self.find_child(new_parent, new_name) {
            if existing != src_id {
                return Err(FsError::AlreadyExists);
            }
        }
        let node = &mut self.nodes[src_id];
        node.parent = new_parent;
        node.name_len = new_name.len();
        node.name[..new_name.len()].copy_from_slice(new_name.as_bytes());
        Ok(())
    }

    pub fn toss(&mut self, path: &str) -> Result<(), FsError> {
        let id = self.resolve(path)?;
        if id == 0 {
            return Err(FsError::IsRoot);
        }
        if self.nodes[id].kind == NodeKind::Dir && self.nodes.iter().enumerate().any(|(i, n)| i != 0 && n.used && n.parent == id) {
            return Err(FsError::DirNotEmpty);
        }
        if self.cwd == id {
            self.cwd = self.nodes[id].parent;
        }
        self.nodes[id] = Node::empty();
        Ok(())
    }

    pub fn children(&self, dir_id: usize) -> impl Iterator<Item = &Node> {
        self.nodes
            .iter()
            .enumerate()
            .filter(move |(i, n)| *i != 0 && n.used && n.parent == dir_id)
            .map(|(_, n)| n)
    }

    pub fn all_files(&self) -> impl Iterator<Item = &Node> {
        self.nodes.iter().filter(|n| n.used && n.kind == NodeKind::File)
    }

    fn find_child(&self, parent: usize, name: &str) -> Option<usize> {
        self.nodes
            .iter()
            .enumerate()
            .position(|(i, n)| i != 0 && n.used && n.parent == parent && n.name() == name)
    }

    fn split_parent<'a>(&self, path: &'a str) -> Result<(usize, &'a str), FsError> {
        let p = path.trim().trim_end_matches('/');
        if p.is_empty() {
            return Err(FsError::InvalidPath);
        }
        match p.rfind('/') {
            Some(0) => Ok((0, &p[1..])),
            Some(i) => {
                let parent = self.resolve(&p[..i])?;
                if self.nodes[parent].kind != NodeKind::Dir {
                    return Err(FsError::NotADir);
                }
                Ok((parent, &p[i + 1..]))
            }
            None => Ok((self.cwd, p)),
        }
    }

    fn alloc_node(&mut self, parent: usize, name: &str, kind: NodeKind) -> Result<usize, FsError> {
        if name.is_empty() || name.len() > MAX_NAME {
            return Err(FsError::NameTooLong);
        }
        let slot = self.nodes.iter().position(|n| !n.used).ok_or(FsError::Full)?;
        let n = &mut self.nodes[slot];
        n.used = true;
        n.kind = kind;
        n.parent = parent;
        n.name_len = name.len();
        n.name[..name.len()].copy_from_slice(name.as_bytes());
        n.data_len = 0;
        Ok(slot)
    }
}

impl Files for Fs {
    fn seed_defaults(&mut self) -> Result<(), FsError> {
        Fs::seed_defaults(self);
        Ok(())
    }

    fn here<'a>(&self, buf: &'a mut [u8; MAX_PATH]) -> &'a str {
        Fs::here(self, buf)
    }

    fn hop(&mut self, path: &str) -> Result<(), FsError> {
        Fs::hop(self, path)
    }

    fn mkfold(&mut self, path: &str) -> Result<(), FsError> {
        Fs::mkfold(self, path).map(|_| ())
    }

    fn mkfile(&mut self, path: &str) -> Result<(), FsError> {
        Fs::mkfile(self, path).map(|_| ())
    }

    fn write(&mut self, path: &str, text: &str) -> Result<(), FsError> {
        Fs::write(self, path, text)
    }

    fn add(&mut self, path: &str, extra: &str) -> Result<(), FsError> {
        Fs::add(self, path, extra)
    }

    fn dupe(&mut self, src: &str, dst: &str) -> Result<(), FsError> {
        Fs::dupe(self, src, dst)
    }

    fn shift(&mut self, src: &str, dst: &str) -> Result<(), FsError> {
        Fs::shift(self, src, dst)
    }

    fn toss(&mut self, path: &str) -> Result<(), FsError> {
        Fs::toss(self, path)
    }

    fn read_at(&self, path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, FsError> {
        let data = self.read(path)?.as_bytes();
        let rest = data.get(offset as usize..).unwrap_or(&[]);
        let count = rest.len().min(buf.len());
        buf[..count].copy_from_slice(&rest[..count]);
        Ok(count)
    }

    fn list(&self, path: &str, each: &mut dyn FnMut(&str, NodeKind)) -> Result<(), FsError> {
        let id = self.resolve(path)?;
        if self.nodes[id].kind != NodeKind::Dir {
            return Err(FsError::NotADir);
        }
        for node in self.children(id) {
            each(node.name(), node.kind());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_read_one_by_one() {
        let mut fs = Fs::new();
        fs.write("text", "one\r\n\ntwo \u{e4}\nend").unwrap();
        let mut lines = Lines::new(&fs, "text");
        for expected in ["one", "", "two \u{e4}", "end"] {
            assert_eq!(lines.next_line(), Ok(Some(expected)));
        }
        assert_eq!(lines.next_line(), Ok(None));
        assert_eq!(Lines::new(&fs, "missing").next_line(), Err(FsError::NotFound));
    }

    #[test]
    fn a_folder_cannot_move_into_itself() {
        let mut fs = Fs::new();
        fs.mkfold("a").unwrap();
        fs.mkfold("a/b").unwrap();
        assert_eq!(fs.shift("a", "a/b/c"), Err(FsError::InvalidPath));
        assert_eq!(fs.shift("a/b", "c"), Ok(()));
        fs.write("x", "1").unwrap();
        assert_eq!(fs.dupe("x", "x"), Err(FsError::AlreadyExists));
    }

    #[test]
    fn directories_and_files_work() {
        let mut fs = Fs::new();
        fs.seed_defaults();
        let mut buf = [0u8; MAX_PATH];
        assert_eq!(fs.here(&mut buf), "/");
        assert!(fs.hop("/home").is_ok());
        assert_eq!(fs.here(&mut buf), "/home");
        assert_eq!(fs.read("welcome"), Ok("Welcome to miloOS! Try 'help' or 'peek /'."));

        fs.mkfold("notes").unwrap();
        fs.write("notes/hi", "hello").unwrap();
        fs.add("notes/hi", " world").unwrap();
        assert_eq!(fs.read("/home/notes/hi"), Ok("hello world"));

        fs.dupe("notes/hi", "notes/hi2").unwrap();
        assert_eq!(fs.read("notes/hi2"), Ok("hello world"));

        fs.shift("notes/hi2", "/tmp/moved").unwrap();
        assert_eq!(fs.read("/tmp/moved"), Ok("hello world"));

        fs.toss("/tmp/moved").unwrap();
        assert_eq!(fs.read("/tmp/moved"), Err(FsError::NotFound));
    }
}

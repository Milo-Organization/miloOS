//! miloOS Object Store.
//!
//! Intentionally NOT a Unix/POSIX filesystem: there are no `/` paths,
//! inodes, symlinks, or rwx permission bits. Every item is a flat, named
//! `Record` with optional tags, stored in fixed-size `#![no_std]` memory.

pub mod saved;

pub const MAX_RECORDS: usize = 32;
pub const MAX_NAME: usize = 24;
pub const MAX_BODY: usize = 160;
pub const MAX_TAG: usize = 16;
pub const MAX_TAGS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreError {
    Full,
    NotFound,
    EmptyName,
    NameTooLong,
    BodyTooLong,
    TagTooLong,
    TooManyTags,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Record {
    used: bool,
    name: [u8; MAX_NAME],
    name_len: usize,
    body: [u8; MAX_BODY],
    body_len: usize,
    tags: [[u8; MAX_TAG]; MAX_TAGS],
    tag_lens: [usize; MAX_TAGS],
    tag_count: usize,
}

impl Record {
    const fn empty() -> Self {
        Self {
            used: false,
            name: [0; MAX_NAME],
            name_len: 0,
            body: [0; MAX_BODY],
            body_len: 0,
            tags: [[0; MAX_TAG]; MAX_TAGS],
            tag_lens: [0; MAX_TAGS],
            tag_count: 0,
        }
    }

    pub fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..self.name_len]).unwrap_or("")
    }

    pub fn body(&self) -> &str {
        core::str::from_utf8(&self.body[..self.body_len]).unwrap_or("")
    }

    pub fn tag_count(&self) -> usize {
        self.tag_count
    }

    pub fn tag_at(&self, index: usize) -> Option<&str> {
        if index < self.tag_count {
            core::str::from_utf8(&self.tags[index][..self.tag_lens[index]]).ok()
        } else {
            None
        }
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        (0..self.tag_count).any(|i| self.tag_at(i) == Some(tag))
    }
}

pub struct ObjectStore {
    records: [Record; MAX_RECORDS],
}

impl ObjectStore {
    pub const fn new() -> Self {
        Self {
            records: [Record::empty(); MAX_RECORDS],
        }
    }

    pub fn count(&self) -> usize {
        self.records.iter().filter(|r| r.used).count()
    }

    pub const fn capacity(&self) -> usize {
        MAX_RECORDS
    }

    /// Creates or replaces a named record with text content.
    pub fn keep(&mut self, name: &str, body: &str) -> Result<(), StoreError> {
        if name.is_empty() {
            return Err(StoreError::EmptyName);
        }
        if name.len() > MAX_NAME {
            return Err(StoreError::NameTooLong);
        }
        if body.len() > MAX_BODY {
            return Err(StoreError::BodyTooLong);
        }

        let slot = if let Some(idx) = self.find_index(name) {
            idx
        } else if let Some(idx) = self.records.iter().position(|r| !r.used) {
            idx
        } else {
            return Err(StoreError::Full);
        };

        let rec = &mut self.records[slot];
        let keep_tags = rec.used;
        rec.used = true;
        rec.name_len = name.len();
        rec.name[..name.len()].copy_from_slice(name.as_bytes());
        rec.body_len = body.len();
        rec.body[..body.len()].copy_from_slice(body.as_bytes());
        if !keep_tags {
            rec.tag_count = 0;
        }
        Ok(())
    }

    /// Looks up a record by exact name.
    pub fn show(&self, name: &str) -> Option<&Record> {
        self.find_index(name).map(|i| &self.records[i])
    }

    /// Removes a record by name.
    pub fn drop_record(&mut self, name: &str) -> Result<(), StoreError> {
        let idx = self.find_index(name).ok_or(StoreError::NotFound)?;
        self.records[idx] = Record::empty();
        Ok(())
    }

    /// Removes a tag from a record if present.
    pub fn untag(&mut self, name: &str, tag: &str) -> Result<(), StoreError> {
        let idx = self.find_index(name).ok_or(StoreError::NotFound)?;
        let rec = &mut self.records[idx];
        if let Some(pos) = (0..rec.tag_count).find(|&i| rec.tag_at(i) == Some(tag)) {
            for i in pos..rec.tag_count - 1 {
                rec.tags[i] = rec.tags[i + 1];
                rec.tag_lens[i] = rec.tag_lens[i + 1];
            }
            rec.tag_count -= 1;
        }
        Ok(())
    }

    /// Duplicates a record (including its tags) under a new name.
    pub fn copy(&mut self, from: &str, to: &str) -> Result<(), StoreError> {
        if to.is_empty() {
            return Err(StoreError::EmptyName);
        }
        if to.len() > MAX_NAME {
            return Err(StoreError::NameTooLong);
        }
        let src_idx = self.find_index(from).ok_or(StoreError::NotFound)?;
        let mut cloned = self.records[src_idx];
        cloned.name_len = to.len();
        cloned.name[..to.len()].copy_from_slice(to.as_bytes());
        let dst_idx = if let Some(idx) = self.find_index(to) {
            idx
        } else if let Some(idx) = self.records.iter().position(|r| !r.used) {
            idx
        } else {
            return Err(StoreError::Full);
        };
        self.records[dst_idx] = cloned;
        Ok(())
    }

    /// Renames a record while keeping its body and tags.
    pub fn rename(&mut self, old: &str, new: &str) -> Result<(), StoreError> {
        if new.is_empty() {
            return Err(StoreError::EmptyName);
        }
        if new.len() > MAX_NAME {
            return Err(StoreError::NameTooLong);
        }
        let idx = self.find_index(old).ok_or(StoreError::NotFound)?;
        if let Some(existing) = self.find_index(new) {
            if existing != idx {
                self.records[existing] = Record::empty();
            }
        }
        let rec = &mut self.records[idx];
        rec.name_len = new.len();
        rec.name[..new.len()].copy_from_slice(new.as_bytes());
        Ok(())
    }

    /// Appends text to an existing record's body.
    pub fn append(&mut self, name: &str, extra: &str) -> Result<(), StoreError> {
        let idx = self.find_index(name).ok_or(StoreError::NotFound)?;
        let rec = &mut self.records[idx];
        if rec.body_len + extra.len() > MAX_BODY {
            return Err(StoreError::BodyTooLong);
        }
        rec.body[rec.body_len..rec.body_len + extra.len()].copy_from_slice(extra.as_bytes());
        rec.body_len += extra.len();
        Ok(())
    }

    /// Attaches a tag to an existing record. Duplicate tags are ignored.
    pub fn tag(&mut self, name: &str, tag: &str) -> Result<(), StoreError> {
        if tag.is_empty() || tag.len() > MAX_TAG {
            return Err(StoreError::TagTooLong);
        }
        let idx = self.find_index(name).ok_or(StoreError::NotFound)?;
        let rec = &mut self.records[idx];
        if rec.has_tag(tag) {
            return Ok(());
        }
        if rec.tag_count >= MAX_TAGS {
            return Err(StoreError::TooManyTags);
        }
        let slot = rec.tag_count;
        rec.tags[slot][..tag.len()].copy_from_slice(tag.as_bytes());
        rec.tag_lens[slot] = tag.len();
        rec.tag_count += 1;
        Ok(())
    }

    /// Iterates over all live records.
    pub fn iter(&self) -> impl Iterator<Item = &Record> {
        self.records.iter().filter(|r| r.used)
    }

    fn find_index(&self, name: &str) -> Option<usize> {
        self.records.iter().position(|r| r.used && r.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_show_tag_drop() {
        let mut store = ObjectStore::new();
        assert_eq!(store.keep("plan", "build miloOS"), Ok(()));
        assert_eq!(store.count(), 1);
        assert_eq!(store.show("plan").unwrap().body(), "build miloOS");

        assert_eq!(store.tag("plan", "os"), Ok(()));
        assert_eq!(store.tag("plan", "os"), Ok(())); // duplicate ignored
        assert_eq!(store.show("plan").unwrap().tag_count(), 1);
        assert!(store.show("plan").unwrap().has_tag("os"));

        // Updating preserves tags
        assert_eq!(store.keep("plan", "build miloOS v2"), Ok(()));
        assert_eq!(store.show("plan").unwrap().body(), "build miloOS v2");
        assert!(store.show("plan").unwrap().has_tag("os"));

        assert_eq!(store.drop_record("plan"), Ok(()));
        assert_eq!(store.count(), 0);
        assert_eq!(store.drop_record("plan"), Err(StoreError::NotFound));
    }

    #[test]
    fn enforces_limits() {
        let mut store = ObjectStore::new();
        assert_eq!(store.keep("", "x"), Err(StoreError::EmptyName));
        assert_eq!(store.keep("a", "x"), Ok(()));
        for t in ["t1", "t2", "t3", "t4"] {
            assert_eq!(store.tag("a", t), Ok(()));
        }
        assert_eq!(store.tag("a", "t5"), Err(StoreError::TooManyTags));
    }
}

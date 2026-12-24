//! Multi-block persistent Object Store format for miloOS.
//!
//! Layout of the file `/etc/records` in unoFS, in 4 KiB blocks:
//!   Block 0 (superblock):
//!     [0..4]   magic b"MLOS"
//!     [4]      format version (1)
//!     [5]      record count (u8)
//!     [6..8]   total payload bytes (u16 LE)
//!     [8..12]  number of data blocks used (u32 LE)
//!     [12..16] FNV-1a 32-bit checksum over payload bytes
//!   Blocks 1..=N (data blocks):
//!     Sequential length-prefixed records:
//!       name_len (u8), name bytes,
//!       body_len (u8), body bytes,
//!       tag_count (u8), (tag_len (u8), tag bytes)*

use crate::store::{MAX_BODY, MAX_NAME, MAX_RECORDS, MAX_TAG, MAX_TAGS, ObjectStore};

pub const MAGIC: &[u8; 4] = b"MLOS";
pub const VERSION: u8 = 1;
pub const BLOCK_SIZE: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Superblock {
    pub version: u8,
    pub record_count: u8,
    pub payload_len: usize,
    pub data_blocks: u32,
    pub checksum: u32,
}

impl Superblock {
    pub fn encode(&self, out: &mut [u8; BLOCK_SIZE]) {
        out.fill(0);
        out[0..4].copy_from_slice(MAGIC);
        out[4] = self.version;
        out[5] = self.record_count;
        out[6..8].copy_from_slice(&(self.payload_len as u16).to_le_bytes());
        out[8..12].copy_from_slice(&self.data_blocks.to_le_bytes());
        out[12..16].copy_from_slice(&self.checksum.to_le_bytes());
    }

    pub fn decode(block: &[u8; BLOCK_SIZE]) -> Option<Self> {
        if &block[0..4] != MAGIC || block[4] != VERSION {
            return None;
        }
        let record_count = block[5];
        let payload_len = u16::from_le_bytes([block[6], block[7]]) as usize;
        let data_blocks = u32::from_le_bytes([block[8], block[9], block[10], block[11]]);
        let checksum = u32::from_le_bytes([block[12], block[13], block[14], block[15]]);
        Some(Self {
            version: block[4],
            record_count,
            payload_len,
            data_blocks,
            checksum,
        })
    }
}

pub fn fnv1a_32(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for &b in bytes {
        hash ^= b as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// Encodes all records in `store` into `payload`, returning the `Superblock`.
pub fn encode_store(store: &ObjectStore, payload: &mut [u8]) -> Superblock {
    let mut pos = 0usize;
    let mut count = 0u8;

    for rec in store.iter() {
        let name = rec.name().as_bytes();
        let body = rec.body().as_bytes();
        let nlen = name.len().min(MAX_NAME);
        let blen = body.len().min(MAX_BODY);
        let tcount = rec.tag_count().min(MAX_TAGS);

        let mut needed = 1 + nlen + 1 + blen + 1;
        for i in 0..tcount {
            needed += 1 + rec.tag_at(i).unwrap_or("").len().min(MAX_TAG);
        }
        if pos + needed > payload.len() || count >= MAX_RECORDS as u8 {
            break;
        }

        payload[pos] = nlen as u8;
        pos += 1;
        payload[pos..pos + nlen].copy_from_slice(&name[..nlen]);
        pos += nlen;

        payload[pos] = blen as u8;
        pos += 1;
        payload[pos..pos + blen].copy_from_slice(&body[..blen]);
        pos += blen;

        payload[pos] = tcount as u8;
        pos += 1;
        for i in 0..tcount {
            let t = rec.tag_at(i).unwrap_or("").as_bytes();
            let tlen = t.len().min(MAX_TAG);
            payload[pos] = tlen as u8;
            pos += 1;
            payload[pos..pos + tlen].copy_from_slice(&t[..tlen]);
            pos += tlen;
        }
        count += 1;
    }

    let data_blocks = pos.div_ceil(BLOCK_SIZE) as u32;
    let checksum = fnv1a_32(&payload[..pos]);
    Superblock {
        version: VERSION,
        record_count: count,
        payload_len: pos,
        data_blocks,
        checksum,
    }
}

/// Verifies checksum and decodes `payload` into `store`.
pub fn decode_store(sb: &Superblock, payload: &[u8], store: &mut ObjectStore) -> bool {
    if sb.payload_len > payload.len() {
        return false;
    }
    let slice = &payload[..sb.payload_len];
    if fnv1a_32(slice) != sb.checksum {
        return false;
    }

    let mut pos = 0usize;
    for _ in 0..sb.record_count {
        if pos >= slice.len() {
            return false;
        }
        let nlen = slice[pos] as usize;
        pos += 1;
        if pos + nlen > slice.len() {
            return false;
        }
        let name = core::str::from_utf8(&slice[pos..pos + nlen]).unwrap_or("");
        pos += nlen;

        if pos >= slice.len() {
            return false;
        }
        let blen = slice[pos] as usize;
        pos += 1;
        if pos + blen > slice.len() {
            return false;
        }
        let body = core::str::from_utf8(&slice[pos..pos + blen]).unwrap_or("");
        pos += blen;

        let _ = store.keep(name, body);

        if pos >= slice.len() {
            return false;
        }
        let tcount = slice[pos] as usize;
        pos += 1;
        for _ in 0..tcount {
            if pos >= slice.len() {
                return false;
            }
            let tlen = slice[pos] as usize;
            pos += 1;
            if pos + tlen > slice.len() {
                return false;
            }
            let tag = core::str::from_utf8(&slice[pos..pos + tlen]).unwrap_or("");
            pos += tlen;
            let _ = store.tag(name, tag);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn superblock_and_payload_roundtrip() {
        let mut src = ObjectStore::new();
        src.keep("cfg", "prompt=milo>").unwrap();
        src.tag("cfg", "system").unwrap();
        src.keep("note", "hello persistent world").unwrap();

        let mut payload = [0u8; BLOCK_SIZE * 2];
        let sb = encode_store(&src, &mut payload);
        assert_eq!(sb.record_count, 2);
        assert_eq!(sb.data_blocks, 1);

        let mut sb_block = [0u8; BLOCK_SIZE];
        sb.encode(&mut sb_block);
        let decoded_sb = Superblock::decode(&sb_block).unwrap();
        assert_eq!(decoded_sb, sb);

        let mut dst = ObjectStore::new();
        assert!(decode_store(&decoded_sb, &payload, &mut dst));
        assert_eq!(dst.count(), 2);
        assert_eq!(dst.show("cfg").unwrap().body(), "prompt=milo>");
        assert!(dst.show("cfg").unwrap().has_tag("system"));
        assert_eq!(dst.show("note").unwrap().body(), "hello persistent world");

        // Corrupt a byte -> checksum fails
        payload[0] ^= 0xff;
        let mut bad = ObjectStore::new();
        assert!(!decode_store(&decoded_sb, &payload, &mut bad));
    }
}

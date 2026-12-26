//! Keeps the records in a file, so that they are still there after a restart.

use crate::UnoSystem;
use milo_os::files::unofs::real;
use milo_os::store::saved::{self, BLOCK_SIZE, Superblock};
use uno::{Error, files};

const MAX_PAYLOAD: usize = BLOCK_SIZE * 2;
/// Where they are, in the format that `store::saved` describes.
pub const PLACE: &str = "/etc/records";

/// Changes whenever the records do.
pub fn checksum(sys: &UnoSystem) -> u32 {
    let mut payload = [0u8; MAX_PAYLOAD];
    saved::encode_store(&sys.store, &mut payload).checksum
}

/// Writes all records at once. If the power fails in the middle, the old ones
/// are still there.
pub fn save(sys: &UnoSystem) -> Result<(), Error> {
    let mut data = [0u8; BLOCK_SIZE + MAX_PAYLOAD];
    let (head, payload) = data.split_first_chunk_mut().expect("it is bigger");
    let sb = saved::encode_store(&sys.store, payload);
    sb.encode(head);
    let path = real(PLACE).map_err(|_| Error::BadName)?;
    files::write(path.as_str(), &data[..BLOCK_SIZE + sb.payload_len])
}

pub fn load(sys: &mut UnoSystem) -> bool {
    let mut data = [0u8; BLOCK_SIZE + MAX_PAYLOAD];
    let is_read = real(PLACE).is_ok_and(|path| files::read(path.as_str(), 0, &mut data).is_ok());
    if !is_read {
        return false;
    }
    let (head, payload) = data.split_first_chunk().expect("it is bigger");
    Superblock::decode(head).is_some_and(|sb| saved::decode_store(&sb, payload, &mut sys.store))
}

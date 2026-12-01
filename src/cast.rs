//! Legacy picker identity, not a Cast transport.
use md5::{Digest, Md5};
pub fn device_id(name: &str) -> String {
    format!("{:x}", Md5::digest(name))
}

//! Legacy receiver-picker models. Discovery comes from the SDK device list.
use sha1::{Digest, Sha1};
const MAX_CAST_RECEIVERS: usize = 128;
#[derive(Clone, Default)]
pub struct ReceiverUpdates(std::sync::Arc<std::sync::Mutex<Option<Vec<Receiver>>>>);

impl ReceiverUpdates {
    /// Replaces pending rows; true means the caller must enqueue a notification.
    pub fn publish(&self, receivers: Vec<Receiver>) -> bool {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .replace(receivers)
            .is_none()
    }

    /// Consumes the newest rows and permits the next publication to notify.
    pub fn take(&self) -> Option<Vec<Receiver>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receiver {
    /// The name it advertises, e.g. "House Spotify".
    pub name: String,
    /// The receiver's stable Connect identity, after `getInfo` answers.
    pub device_id: Option<String>,
    pub address: std::net::IpAddr,
    pub port: u16,
    /// Path its HTTP interface answers on, from the `CPath` TXT record.
    pub path: String,
    /// A Google Cast device, started over Cast v2 instead of ZeroConf
    /// (`crate::cast`). Its device id is known from its name alone.
    pub cast: bool,
}
impl Receiver {
    /// Waiting Cast rows use an endpoint-scoped preference, not their name-derived
    /// transfer ID. This is a ranking hint, never proof of device authenticity.
    pub fn preference_key(&self) -> Option<String> {
        self.device_id.as_ref().map(|id| {
            if self.cast {
                let endpoint = format!("{id}:{}:{}", self.address, self.port);
                format!("cast-endpoint:{:x}", Sha1::digest(endpoint.as_bytes()))
            } else {
                id.clone()
            }
        })
    }
}

pub fn merge_discovered(current: &mut Vec<Receiver>, discovered: Vec<Receiver>) {
    for receiver in discovered {
        if receiver.cast
            && current.iter().any(|known| {
                !known.cast && known.address == receiver.address && known.name == receiver.name
            })
        {
            continue;
        }
        if let Some(known) = current.iter_mut().find(|known| {
            known.cast == receiver.cast
                && known.address == receiver.address
                && known.port == receiver.port
        }) {
            *known = receiver;
        } else if !receiver.cast
            || current.iter().filter(|known| known.cast).count() < MAX_CAST_RECEIVERS
        {
            current.push(receiver);
        }
    }
}

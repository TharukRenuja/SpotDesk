use crate::api::models::Device;
pub fn is_sonos(receiver: &crate::zeroconf::Receiver) -> bool {
    receiver.port == 1400 && receiver.path.trim_matches('/') == "spotifyzc"
}

pub fn device_row(receiver: &crate::zeroconf::Receiver, active: bool) -> Option<Device> {
    if !is_sonos(receiver) {
        return None;
    }
    Some(Device {
        id: Some(receiver.device_id.clone().filter(|id| !id.is_empty())?),
        name: receiver.name.clone(),
        is_active: active,
        is_restricted: false,
        volume_percent: None,
        supports_volume: Some(true),
        kind: "speaker".into(),
    })
}

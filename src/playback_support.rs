//! UI status helpers. SpotCore owns all native downloads and installation.
pub const DAY: u64 = 86_400;
pub fn supported() -> bool {
    spotcore::native::SoloistManager::release_url().is_ok()
}
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

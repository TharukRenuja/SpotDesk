//! Native setup is owned by SDK account login.
use crate::app::App;
pub fn onboarding(_app: &mut App, ui: &mut egui::Ui) {
    ui.label("Native playback is configured with the optional Soloist key on the sign-in screen.");
}
pub fn banner(_app: &mut App, _ui: &mut egui::Ui) {}

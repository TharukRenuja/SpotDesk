//! SpotDesk's internals, exposed so diagnostics and tests can reach them.

pub mod account_cache;
mod account_events;
pub mod account_ui;
pub mod api;
pub mod app;
#[cfg(target_os = "linux")]
pub mod appearance;
pub mod audio_ui;
pub mod auth;
pub mod autoscroll;
pub mod backend;
pub mod bidi;
pub mod cast;
pub mod chapter_markers;
pub mod credentials;
#[cfg(any(test, feature = "demo"))]
pub mod demo;
pub mod device_history;
pub mod emoji;
pub mod eq;
pub mod history;
mod home_feed;
pub mod http;
#[cfg(target_os = "linux")]
pub mod hyprland;
pub mod i18n;
pub mod images;
pub mod liked;
pub mod limiter;
pub mod link;
pub mod local_tags;
pub mod lyrics;
#[cfg(target_os = "macos")]
pub mod mac_links;
#[cfg(target_os = "macos")]
pub mod mac_menu;
#[cfg(target_os = "macos")]
pub mod mac_notch;
#[cfg(target_os = "macos")]
pub mod mac_touchbar_crash_guard;
pub mod made_for_you;
pub mod model;
pub mod motion;
mod native_queue_preview;
pub mod notch;
pub mod opener;
pub mod paths;
pub mod playback_status;
pub mod playback_support;
pub mod player;
pub mod playlist_cover;
pub mod power;
pub mod prerelease;
pub mod profiles;
pub mod resample;
mod sdk_runtime;
pub mod session_reads;
pub mod settings;
pub mod single_instance;
pub mod sink;
pub mod skin;
pub mod skin_previews;
mod sleeves;
pub mod sonos;
pub mod spotcore;
pub mod spotify_recents;
mod storage;
pub mod system_fonts;
pub mod theme;
pub mod thumbbar;
pub mod ui;
pub mod updates;
pub mod util;
pub mod vis;
pub mod winamp;
pub mod window;
pub mod zeroconf;

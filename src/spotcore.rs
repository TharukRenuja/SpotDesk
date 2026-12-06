//! UI model conversion and command mapping; Spotify behavior belongs to SpotCore.
pub(crate) mod cache;
mod mapping;
mod metadata;
mod playback;
mod requests;
pub use mapping::*;
pub(crate) use metadata::*;
pub use playback::dispatch_player_command;
pub(crate) use requests::remove_playlist_rows;
pub use requests::{dispatch_service_request, dispatch_spotcore_request};

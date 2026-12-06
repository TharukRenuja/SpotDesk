//! Playback view models and commands, translated by the SDK adapter.
use crate::api::models::ArtistRef;
use crate::vis::AudioTap;
use sha1::{Digest, Sha1};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

#[derive(Clone, Debug)]
pub struct EngineConfig {
    pub device_name: String,
    pub bitrate_kbps: u16,
    pub normalisation: bool,
    pub autoplay: bool,
    pub gapless: bool,
    /// The saved output, an id or an older build's name (`crate::sink::Saved`).
    pub audio_device: Option<String>,
    pub initial_volume: u16,
    pub volume_dir: PathBuf,
    pub audio_cache_dir: Option<PathBuf>,
    pub audio_cache_limit: Option<u64>,
    /// Output buffer length in milliseconds.
    pub buffer_ms: u32,
    pub tap: Arc<AudioTap>,
    /// The equalizer's settings, shared with the window that sets them.
    pub eq: crate::eq::SharedEq,
    /// Proxy used by the Web API client. Librespot only uses the HTTP form.
    pub proxy: crate::settings::ProxyConfig,
    /// The folder a playlist's `spotify:local:` songs play from.
    pub local_files: Option<PathBuf>,
}

impl EngineConfig {
    pub fn device_id(&self) -> String {
        Sha1::digest(self.device_name.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Playback {
    #[default]
    Stopped,
    Loading,
    Playing,
    Paused,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepeatMode {
    #[default]
    Off,
    Context,
    Track,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocalTrack {
    pub is_ad: bool,
    pub uri: String,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub album: String,
    pub art_url: Option<String>,
    pub art_small_url: Option<String>,
    pub duration_ms: u32,
    pub is_episode: bool,
}

pub fn effective_speed(percent: u16) -> u16 {
    if (50..=350).contains(&percent) {
        percent
    } else {
        100
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocalState {
    pub speed_percent: u16,
    pub can_set_speed: bool,
    pub can_seek: bool,
    pub playback: Playback,
    pub track: Option<LocalTrack>,
    pub position_ms: u32,
    /// When `position_ms` was observed; `None` while not advancing.
    pub position_at: Option<Instant>,
    pub volume: u16,
    /// Sparse SDK pushes must not reset the level or acknowledge a volume write.
    pub volume_unknown: bool,
    pub shuffle: bool,
    pub smart_shuffle: bool,
    pub can_smart_shuffle: bool,
    pub repeat: RepeatMode,
    /// The librespot engine's Spotify session is alive. Connect device
    /// activity is separate: Spotify may make this device inactive while the
    /// session remains ready to be activated by the next load.
    pub connected: bool,
    pub username: String,
    pub active_client: String,
    pub error: Option<String>,
    pub seek_sequence: u64,
    /// The engine is fetching a track right now, even when the previous
    /// track's `playback` still reads `Playing` so its controls stay visible
    /// through the swap.
    pub loading: bool,
    /// A newly loaded track, including another play of the same URI.
    pub track_sequence: u64,
    /// Another play of the same track started, and its start position has
    /// not arrived yet. The track looks unchanged, so the `Playing` or
    /// `Paused` that brings the position counts as a seek for media
    /// controls, which would otherwise count on past the end (#587).
    pub replay_pending: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interrupted {
    pub uri: String,
    pub position_ms: u32,
    /// Playing or loading, as opposed to paused.
    pub playing: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadSpec {
    pub context_uri: Option<String>,
    pub uris: Vec<String>,
    pub offset_uri: Option<String>,
    pub offset_index: Option<u32>,
    pub position_ms: u32,
    pub play: bool,
    pub shuffle: Option<bool>,
    /// Explicit repeat preference for a new load. Otherwise retain the
    /// engine's current preference instead of librespot's default (off).
    pub repeat: Option<RepeatMode>,
    /// Play what Spotify would follow `context_uri` with, its autoplay
    /// station, rather than the context itself.
    pub autoplay: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayerCommand {
    Toggle,
    SetPlaying(bool),
    Next,
    PlayQueueItem {
        index: usize,
        uri: String,
        device: Option<String>,
    },
    Previous,
    /// Remove manually queued tracks and keep context tracks.
    ClearQueue,
    ReplaceQueue(Vec<String>),
    /// Queue a track, episode or local file after the ones already queued.
    AddToQueue(String),
    Seek(u32),
    /// The volume to keep: applied at once and told to Spotify Connect.
    Volume(u16),
    /// The slider mid-drag: applied at once, nothing sent. Every Connect
    /// update costs a round trip to Spotify, and librespot makes them one
    /// after another, so dragging through fifty values lagged by seconds.
    VolumePreview(u16),
    SetShuffle {
        request: u64,
        shuffle: bool,
        smart: bool,
    },
    SetRepeat {
        request: u64,
        mode: RepeatMode,
    },
    Shuffle(bool),
    SmartShuffle,
    Repeat(RepeatMode),
    Load(LoadSpec),
    /// Take over the active Connect session, including its queue and position.
    Transfer,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rootlist {
    /// The rows in Spotify's order, folder markers included.
    pub entries: Vec<RootlistEntry>,
    /// Playlists the account may add songs to, by URI, as Spotify's own
    /// permission service decorates the rootlist. The Web API's
    /// `collaborative` flag stays false for a playlist shared by
    /// invitation, so this is the only word on those.
    pub editable: std::collections::BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RootlistEntry {
    /// A playlist, by its URI.
    Playlist(String),
    /// A folder opens; everything until its end sits inside it.
    FolderStart {
        id: String,
        name: String,
    },
    FolderEnd,
}

/// The ancestors and current folder in the account's rootlist order.
pub fn library_folder_path<'a>(
    entries: &'a [RootlistEntry],
    folder: &str,
) -> Option<Vec<(&'a str, &'a str)>> {
    let mut path = Vec::new();
    for entry in entries {
        match entry {
            RootlistEntry::FolderStart { id, name } => {
                path.push((id.as_str(), name.as_str()));
                if id == folder {
                    return Some(path);
                }
            }
            RootlistEntry::FolderEnd => {
                path.pop();
            }
            RootlistEntry::Playlist(_) => {}
        }
    }
    None
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Context,
            Self::Context => Self::Track,
            Self::Track => Self::Off,
        }
    }

    pub fn api_name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Context => "context",
            Self::Track => "track",
        }
    }

    pub fn from_api(name: &str) -> Self {
        match name {
            "context" => Self::Context,
            "track" => Self::Track,
            _ => Self::Off,
        }
    }
}

impl LocalTrack {
    pub fn artist_names(&self) -> String {
        crate::api::models::join_names(self.artists.iter().map(|artist| artist.name.as_str()))
    }
}

impl LocalState {
    /// The track and position to come back to, if something was on.
    pub fn interrupted(&self) -> Option<Interrupted> {
        let track = self.track.as_ref()?;
        if self.playback == Playback::Stopped {
            return None;
        }
        Some(Interrupted {
            uri: track.uri.clone(),
            position_ms: self.position_now(),
            playing: matches!(self.playback, Playback::Playing | Playback::Loading),
        })
    }

    /// The position now, interpolated from the last report while playing.
    pub fn position_now(&self) -> u32 {
        match (self.playback, self.position_at) {
            (Playback::Playing, Some(at)) => {
                let elapsed = (at
                    .elapsed()
                    .as_millis()
                    .saturating_mul(u128::from(effective_speed(self.speed_percent)))
                    / 100)
                    .min(u128::from(u32::MAX)) as u32;
                let limit = self
                    .track
                    .as_ref()
                    .filter(|track| track.duration_ms > 0)
                    .map_or(u32::MAX, |track| track.duration_ms.max(self.position_ms));
                self.position_ms.saturating_add(elapsed).min(limit)
            }
            _ => self.position_ms,
        }
    }

    pub fn is_active(&self) -> bool {
        self.track.is_some() && self.playback != Playback::Stopped
    }
}

pub const AUDIO_KEY_REFUSED: &str = "Spotify refused playback for this item";

pub fn move_rootlist_playlist(
    rows: &mut Vec<RootlistEntry>,
    uri: &str,
    folder: Option<&str>,
) -> bool {
    let target = folder.and_then(|folder| {
        rows.iter()
            .position(|row| matches!(row, RootlistEntry::FolderStart { id, .. } if id == folder))
    });
    if folder.is_some() && target.is_none() {
        return false;
    }
    rows.retain(|row| !matches!(row, RootlistEntry::Playlist(found) if found == uri));
    let position = folder
        .and_then(|folder| {
            rows.iter().position(
                |row| matches!(row, RootlistEntry::FolderStart { id, .. } if id == folder),
            )
        })
        .map_or(0, |start| start + 1);
    rows.insert(position, RootlistEntry::Playlist(uri.to_owned()));
    true
}

pub fn parse_rootlist(uris: &[String]) -> Vec<RootlistEntry> {
    let mut entries = Vec::new();
    let mut depth = 0usize;
    for uri in uris {
        if let Some(rest) = uri.strip_prefix("spotify:start-group:") {
            let (id, name) = match rest.split_once(':') {
                Some((id, name)) => (id.to_string(), decode_folder_name(name)),
                None => (rest.to_string(), String::new()),
            };
            entries.push(RootlistEntry::FolderStart { id, name });
            depth += 1;
        } else if uri.starts_with("spotify:end-group:") {
            if depth > 0 {
                entries.push(RootlistEntry::FolderEnd);
                depth -= 1;
            }
        } else if uri.starts_with("spotify:playlist:") {
            entries.push(RootlistEntry::Playlist(uri.clone()));
        }
    }
    // A folder Spotify never closed still closes here.
    entries.extend(std::iter::repeat_n(RootlistEntry::FolderEnd, depth));
    entries
}

fn decode_folder_name(encoded: &str) -> String {
    let bytes = encoded.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            // The digits are read from the bytes this loop is already
            // walking. Taking them by slicing the text instead put the end
            // of the slice two bytes past a `%`, which is inside a character
            // whenever the next one is not ASCII: a panic rather than the
            // parse error the arm below is written for, on exactly the names
            // that arm exists for.
            b'%' if i + 2 < bytes.len() => {
                let digit = |byte: u8| (byte as char).to_digit(16);
                match (digit(bytes[i + 1]), digit(bytes[i + 2])) {
                    (Some(high), Some(low)) => {
                        out.push((high << 4 | low) as u8);
                        i += 3;
                    }
                    _ => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod clock_tests {
    #[test]
    fn moving_a_playlist_preserves_nested_folders_and_rejects_missing_targets() {
        use super::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut rows = vec![
            FolderStart {
                id: "outer".into(),
                name: "Outer".into(),
            },
            FolderStart {
                id: "inner".into(),
                name: "Inner".into(),
            },
            FolderEnd,
            FolderEnd,
            Playlist("spotify:playlist:a".into()),
        ];
        assert!(super::move_rootlist_playlist(
            &mut rows,
            "spotify:playlist:a",
            Some("inner")
        ));
        assert!(matches!(&rows[2], Playlist(uri) if uri == "spotify:playlist:a"));
        let before = rows.clone();
        assert!(!super::move_rootlist_playlist(
            &mut rows,
            "spotify:playlist:a",
            Some("missing")
        ));
        assert_eq!(rows, before);
        assert!(super::move_rootlist_playlist(
            &mut rows,
            "spotify:playlist:a",
            None
        ));
        assert!(matches!(&rows[0], Playlist(uri) if uri == "spotify:playlist:a"));
        assert_eq!(
            rows.iter().filter(|row| matches!(row, Playlist(_))).count(),
            1
        );
    }

    #[test]
    fn spoken_audio_clock_advances_at_the_reported_speed() {
        let state = super::LocalState {
            speed_percent: 200,
            position_ms: 1000,
            playback: super::Playback::Playing,
            position_at: Some(std::time::Instant::now() - std::time::Duration::from_millis(500)),
            ..Default::default()
        };
        assert!((2000..2500).contains(&state.position_now()));
        assert_eq!(super::effective_speed(0), 100);
        assert_eq!(super::effective_speed(500), 100);
    }
    #[test]
    fn unknown_duration_does_not_freeze_the_playback_clock() {
        let state = super::LocalState {
            track: Some(super::LocalTrack {
                duration_ms: 0,
                ..Default::default()
            }),
            playback: super::Playback::Playing,
            position_ms: 1000,
            position_at: Some(std::time::Instant::now() - std::time::Duration::from_millis(500)),
            ..Default::default()
        };
        assert!(state.position_now() >= 1500);
    }
}

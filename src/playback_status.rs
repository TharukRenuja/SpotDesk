//! Compatibility view state for the existing native-player widgets.
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    Unsupported,
    NotSignedIn,
    InvalidKey,
    KeyStore,
    Download,
    NotReady,
    SlowStart,
    Stopped,
    Unstable,
    AudioLost,
    Expired,
    Other(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Off,
    Starting,
    NeedsKey,
    Downloading {
        received: u64,
        total: u64,
    },
    Pairing {
        name: String,
        version: String,
    },
    Ready {
        name: String,
        version: String,
        expires: u64,
    },
    Failed(Failure),
}

#[derive(Clone, Debug)]
pub enum Update {
    Status(Status),
    Audio(bool),
    OutputVolume,
    Changed { queue: bool },
    UpdateReady(String),
    UpdateFailed,
}

impl Failure {
    /// Whether starting again could work without the listener doing anything.
    pub fn retries(&self) -> bool {
        !matches!(
            self,
            Self::Unsupported | Self::InvalidKey | Self::KeyStore | Self::Expired
        )
    }
    pub fn message(&self, locale: crate::i18n::Locale) -> Cow<'static, str> {
        use crate::i18n::gettext;
        match self {
            Self::Unsupported => gettext(
                locale,
                "Spotify has not published Soloist for this platform. The built-in player remains available.",
            ),
            Self::NotSignedIn => gettext(
                locale,
                "Spotify hasn't confirmed your sign-in yet. Try again in a moment.",
            ),
            Self::InvalidKey => gettext(locale, "That doesn't look like a Soloist key."),
            Self::KeyStore => gettext(
                locale,
                "SpotDesk couldn't reach your saved key. Unlock the system credential store and try again.",
            ),
            Self::Download => gettext(
                locale,
                "SpotDesk couldn't download Soloist. Check your connection and try again.",
            ),
            Self::NotReady => gettext(
                locale,
                "Soloist stopped while starting. Check your key and this computer's audio service.",
            ),
            Self::SlowStart => gettext(locale, "Soloist took too long to start."),
            Self::Stopped => gettext(locale, "Soloist stopped unexpectedly."),
            Self::Unstable => gettext(locale, "Soloist keeps losing its connection."),
            Self::AudioLost => gettext(locale, "Soloist lost its audio output."),
            Self::Expired => gettext(
                locale,
                "This Soloist build has expired, and Spotify hasn't published a new one yet.",
            ),
            Self::Other(error) => error.clone().into(),
        }
    }
}

impl Status {
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Pairing { name, .. } | Self::Ready { name, .. } => Some(name),
            _ => None,
        }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Other(error) => f.write_str(error),
            other => write!(f, "{other:?}"),
        }
    }
}

impl std::error::Error for Failure {}

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, Ordering},
    },
    time::{Duration, Instant},
};
const LEAD_HOLD: Duration = Duration::from_millis(1500);
const NO_LEVEL: u8 = u8::MAX;
#[derive(Clone)]
pub struct OutputVolume(Arc<Levels>);
struct Levels {
    fader: AtomicU8,
    /// What Linux's route plays at: Soloist's volume, ahead of it when the
    /// user just moved a slider here. The realtime thread reads this.
    route: AtomicU8,
    /// The level set here that a report may not undo, and until when.
    lead: Mutex<Option<(u8, Instant)>>,
    /// The listening level to bring back when Soloist's player restarts.
    remembered: AtomicU8,
}
impl Default for OutputVolume {
    fn default() -> Self {
        Self(Arc::new(Levels {
            fader: AtomicU8::new(100),
            route: AtomicU8::new(NO_LEVEL),
            lead: Mutex::new(None),
            remembered: AtomicU8::new(NO_LEVEL),
        }))
    }
}
impl OutputVolume {
    pub fn percent(&self) -> u8 {
        self.0.fader.load(Ordering::Relaxed)
    }
    pub fn set(&self, percent: u8) {
        self.0.fader.store(percent.min(100), Ordering::Relaxed);
    }
    /// What Soloist's player should come back at, once it has played at all.
    pub fn remembered(&self) -> Option<u8> {
        let percent = self.0.remembered.load(Ordering::Relaxed);
        (percent != NO_LEVEL).then_some(percent)
    }
    /// Returns whether that changed, so the session can be saved.
    pub fn remember(&self, percent: u8) -> bool {
        let percent = percent.min(100);
        self.0.remembered.swap(percent, Ordering::Relaxed) != percent
    }
    /// The level the route plays at, once there is one.
    pub fn route_percent(&self) -> Option<u8> {
        let percent = self.0.route.load(Ordering::Relaxed);
        (percent != NO_LEVEL).then_some(percent)
    }
    /// Makes `percent` heard now, ahead of Soloist. It is still told, and a
    /// report from before it knew can't take the level back.
    pub fn lead(&self, percent: u8) {
        let percent = percent.min(100);
        self.0.route.store(percent, Ordering::Relaxed);
        let mut lead = self.0.lead.lock().unwrap_or_else(|p| p.into_inner());
        *lead = Some((percent, Instant::now() + LEAD_HOLD));
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Key {
    pub account: String,
    pub value: String,
}
impl Key {
    pub fn valid(&self) -> bool {
        !self.account.is_empty()
            && !self.value.is_empty()
            && self.value.len() <= 4096
            && self.value.bytes().all(|b| b.is_ascii_graphic())
    }
}

//! The device's power, session and network state, and what the app may
//! spend because of it.
//!
//! fastframe-power reads the system: energy saver, battery, display, lock,
//! the network's reach and cost, sleep and wake. The app reads its
//! [`Conditions`] and [`Event`]s in the logic pass, which runs with or
//! without a window, and turns the conditions into a [`Budget`] for its
//! drawing and polling here.

pub use fastframe_power::{Ack, Activity, Conditions, Event, KeepAwake, Power};

use crate::player::{LocalState, Playback};

/// How much the app may spend on drawing and polling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Budget {
    /// As designed.
    #[default]
    Normal,
    /// The user asked to save energy, or the window is not in focus:
    /// animations run at half rate.
    Saver,
    /// Nobody can see the window (none shown, the display off or the session
    /// locked): nothing is drawn and polling slows down.
    Background,
}

/// The budget for `conditions`, given whether a window is shown and focused.
pub fn budget(conditions: Conditions, window_shown: bool, focused: bool) -> Budget {
    if !window_shown || conditions.display_off || conditions.locked {
        Budget::Background
    } else if conditions.saver || !focused {
        Budget::Saver
    } else {
        Budget::Normal
    }
}

/// The frame rate of the main window's visualizers (the player bar's and
/// the mini player's) within `budget`, from the user's `fps` (0 is uncapped,
/// the display's own rate): as chosen in focus, half of it out of focus or
/// while saving energy, and at most 30 while saving energy. `None` while
/// nobody can see the window: no frames. Uncapped halves to 30, the half
/// rate these visualizers always had.
pub fn visualiser_fps(budget: Budget, conditions: Conditions, fps: u32) -> Option<u32> {
    match budget {
        Budget::Background => None,
        Budget::Normal => Some(fps),
        Budget::Saver => {
            let half = if fps == 0 { 30 } else { (fps / 2).max(1) };
            Some(if conditions.saver { half.min(30) } else { half })
        }
    }
}

/// Whether local playback is doing work the user is waiting for, which
/// macOS must not slow down with App Nap while another app is in front,
/// and during which the computer must not go to sleep on its own (#962):
/// playing or loading, including a song playing on through a dropped
/// session while the next one connects (#268). Pause, stop and an output
/// error let the app nap again; remote playback never holds it awake.
pub fn playback_needs_activity(local: &LocalState) -> bool {
    local.error.is_none()
        && (local.loading || matches!(local.playback, Playback::Playing | Playback::Loading))
}

pub fn fullscreen_needs_display(shown: bool, fullscreen: bool, locked: bool) -> bool {
    shown && fullscreen && !locked
}

/// Dropping the sender releases the native display-idle inhibition.
pub struct DisplayAwake {
    _release: std::sync::mpsc::Sender<()>,
}

impl DisplayAwake {
    pub fn begin() -> Self {
        let (release, released) = std::sync::mpsc::channel();
        if !cfg!(test)
            && let Err(error) = std::thread::Builder::new()
                .name("spotdesk-display-awake".into())
                .spawn(move || hold_display(&released))
        {
            log::warn!("Cannot keep the fullscreen display awake: {error}");
        }
        Self { _release: release }
    }
}

#[cfg(target_os = "linux")]
fn hold_display(released: &std::sync::mpsc::Receiver<()>) {
    use zbus::blocking::{Connection, Proxy};
    let hold = || -> zbus::Result<()> {
        let connection = Connection::session()?;
        let portal = Proxy::new(
            &connection,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Inhibit",
        )?;
        let options = std::collections::HashMap::from([(
            "reason",
            zbus::zvariant::Value::from("SpotDesk fullscreen"),
        )]);
        let request: zbus::Result<zbus::zvariant::OwnedObjectPath> =
            portal.call("Inhibit", &("", 8u32, options));
        match request {
            Ok(path) => {
                let _ = released.recv();
                Proxy::new(
                    &connection,
                    "org.freedesktop.portal.Desktop",
                    path.as_str(),
                    "org.freedesktop.portal.Request",
                )?
                .call::<_, _, ()>("Close", &())?;
            }
            Err(_) => {
                let saver = Proxy::new(
                    &connection,
                    "org.freedesktop.ScreenSaver",
                    "/org/freedesktop/ScreenSaver",
                    "org.freedesktop.ScreenSaver",
                )?;
                let cookie: u32 = saver.call("Inhibit", &("SpotDesk", "Fullscreen"))?;
                let _ = released.recv();
                saver.call::<_, _, ()>("UnInhibit", &(cookie,))?;
            }
        }
        Ok(())
    };
    if let Err(error) = hold() {
        log::warn!("Cannot keep the fullscreen display awake: {error}");
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn hold_display(released: &std::sync::mpsc::Receiver<()>) {
    use windows_sys::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
    };
    // The request belongs to this thread; clearing it and thread exit both release it.
    if unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED) }
        == 0
    {
        log::warn!(
            "Cannot keep the fullscreen display awake: {}",
            std::io::Error::last_os_error()
        );
        return;
    }
    let _ = released.recv();
    unsafe {
        SetThreadExecutionState(ES_CONTINUOUS);
    }
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn hold_display(released: &std::sync::mpsc::Receiver<()>) {
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};
    let info = NSProcessInfo::processInfo();
    let activity = info.beginActivityWithOptions_reason(
        NSActivityOptions::IdleDisplaySleepDisabled,
        &NSString::from_str("SpotDesk fullscreen"),
    );
    let _ = released.recv();
    // The opaque activity token is ended exactly once on its originating thread.
    unsafe {
        info.endActivity(&activity);
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
fn hold_display(_: &std::sync::mpsc::Receiver<()>) {}

#[cfg(test)]
mod tests {
    use super::*;

    /// The player bar and mini player visualizers keep the rate chosen in
    /// focus, halve it out of focus, draw at most 30 saving energy, and
    /// none while nobody can see them.
    #[test]
    fn the_visualizers_halve_their_rate_out_of_focus_and_stop_unseen() {
        let normal = Conditions::default();
        let saving = Conditions {
            saver: true,
            ..normal
        };
        assert_eq!(visualiser_fps(Budget::Normal, normal, 60), Some(60));
        assert_eq!(visualiser_fps(Budget::Normal, normal, 0), Some(0));
        assert_eq!(
            visualiser_fps(Budget::Saver, normal, 144),
            Some(72),
            "out of focus"
        );
        assert_eq!(visualiser_fps(Budget::Saver, normal, 0), Some(30));
        assert_eq!(
            visualiser_fps(Budget::Saver, saving, 144),
            Some(30),
            "saving energy"
        );
        assert_eq!(visualiser_fps(Budget::Saver, saving, 30), Some(15));
        assert_eq!(visualiser_fps(Budget::Background, normal, 60), None);
        assert_eq!(visualiser_fps(Budget::Background, normal, 0), None);
    }

    #[test]
    fn nothing_is_drawn_when_nobody_can_see_it() {
        let normal = Conditions::default();
        assert_eq!(budget(normal, true, true), Budget::Normal);
        assert_eq!(budget(normal, false, true), Budget::Background, "no window");
        for conditions in [
            Conditions {
                display_off: true,
                ..normal
            },
            Conditions {
                locked: true,
                ..normal
            },
        ] {
            assert_eq!(budget(conditions, true, true), Budget::Background);
        }
    }

    /// Demo runs and tests get a fixed `Power`, and the device's own state
    /// (Low Power Mode on a Mac) must not leak into what they see.
    #[test]
    fn a_fixed_monitor_keeps_its_conditions() {
        let given = Conditions {
            online: false,
            ..Conditions::default()
        };
        let power = Power::fixed(given);
        assert_eq!(power.conditions(), given);
    }

    #[test]
    fn saving_energy_or_losing_focus_halves_the_animations() {
        let normal = Conditions::default();
        let saving = Conditions {
            saver: true,
            ..normal
        };
        assert_eq!(budget(saving, true, true), Budget::Saver);
        assert_eq!(budget(normal, true, false), Budget::Saver);
        assert_eq!(
            budget(
                Conditions {
                    on_battery: true,
                    ..normal
                },
                true,
                true
            ),
            Budget::Normal,
            "battery alone is not a request to save"
        );
    }

    /// #789: local playback holds off App Nap while it plays or loads, and
    /// lets go on pause, stop, an output error or a disconnection.
    #[test]
    fn only_local_playback_at_work_needs_an_activity() {
        let mut local = LocalState {
            connected: true,
            playback: Playback::Playing,
            ..LocalState::default()
        };
        assert!(playback_needs_activity(&local));
        local.playback = Playback::Loading;
        assert!(playback_needs_activity(&local));
        local.playback = Playback::Paused;
        local.loading = true;
        assert!(playback_needs_activity(&local), "the next track is loading");
        local.loading = false;
        for playback in [Playback::Paused, Playback::Stopped] {
            local.playback = playback;
            assert!(!playback_needs_activity(&local));
        }
        local.playback = Playback::Playing;
        local.error = Some("output unavailable".into());
        assert!(!playback_needs_activity(&local));
        local.error = None;
        local.connected = false;
        assert!(
            playback_needs_activity(&local),
            "a song playing on through a dropped session"
        );
        assert!(!playback_needs_activity(&LocalState::default()));
    }
}

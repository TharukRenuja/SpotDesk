//! Keep background replies attached to the session that requested them.
use crate::backend::Event;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
    mpsc,
};

struct Reply {
    generation: Option<u64>,
    playback_generation: Option<u64>,
    event: Event,
}

#[derive(Clone)]
pub(crate) struct Sender {
    channel: mpsc::Sender<Reply>,
    current: Arc<AtomicU64>,
    generation: u64,
    playback_current: Arc<AtomicU64>,
    playback_generation: u64,
}

pub(crate) struct Receiver {
    channel: mpsc::Receiver<Reply>,
    current: Arc<AtomicU64>,
    playback_current: Arc<AtomicU64>,
}

pub(crate) fn channel() -> (Sender, Receiver) {
    let (sender, receiver) = mpsc::channel();
    let current = Arc::new(AtomicU64::new(0));
    let playback_current = Arc::new(AtomicU64::new(0));
    (
        Sender {
            channel: sender,
            current: current.clone(),
            generation: 0,
            playback_current: playback_current.clone(),
            playback_generation: 0,
        },
        Receiver {
            channel: receiver,
            current,
            playback_current,
        },
    )
}

impl Sender {
    /// Existing task clones retain their old generation, even after A → B → A.
    pub(crate) fn next_session(&mut self) {
        self.generation = self.current.fetch_add(1, Ordering::SeqCst) + 1;
        self.playback_generation = self.playback_current.load(Ordering::SeqCst);
    }

    pub(crate) fn next_playback(&mut self) {
        self.playback_generation = self.playback_current.fetch_add(1, Ordering::SeqCst) + 1;
    }

    pub(crate) fn send(&self, event: Event) {
        let global = matches!(
            &event,
            Event::SavedAccounts(_)
                | Event::ThemesInstalled
                | Event::Accent { .. }
                | Event::AudioCacheCleared(_)
                | Event::LocalFilesFolderChosen(_)
                | Event::LocalFiles { .. }
                | Event::ProxyRestored { .. }
                | Event::ProxyPasswordStored
                | Event::ProxyStorageFailed(_)
                | Event::ProxyApplied { .. }
                | Event::UpdateSupport(_)
                | Event::UpdateProgress { .. }
                | Event::UpdateDownloaded(_)
                | Event::UpdateInstalling(_)
                | Event::UpdateChecked { .. }
                | Event::OutputDevices(_)
                | Event::AudioDeviceFound { .. }
                | Event::Autostart { .. }
                | Event::NetworkStatus(_)
        );
        let playback = matches!(
            &event,
            Event::Playback(_)
                | Event::SdkEngineStatus { .. }
                | Event::SoloistDownloading(_)
                | Event::SoloistDownloadProgress { .. }
                | Event::NativeSetupStage(_)
                | Event::Local(_)
        );
        let _ = self.channel.send(Reply {
            generation: (!global).then_some(self.generation),
            playback_generation: playback.then_some(self.playback_generation),
            event,
        });
    }
}

impl Receiver {
    pub(crate) fn retire(&self) {
        self.current.fetch_add(1, Ordering::SeqCst);
    }

    pub(crate) fn retire_playback(&self) {
        self.playback_current.fetch_add(1, Ordering::SeqCst);
    }

    pub(crate) fn poll(&self) -> Vec<Event> {
        let playback_generation = self.playback_current.load(Ordering::SeqCst);
        let generation = self.current.load(Ordering::SeqCst);
        self.channel
            .try_iter()
            .filter(|reply| {
                reply.generation.is_none_or(|owner| owner == generation)
                    && reply
                        .playback_generation
                        .is_none_or(|owner| owner == playback_generation)
            })
            .map(|reply| reply.event)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_players_rejects_old_readiness_without_discarding_account_reads() {
        let (mut sender, receiver) = channel();
        let old = sender.clone();
        old.send(Event::Playback(crate::backend::LocalPlayback::Ready {
            device_id: "old".into(),
        }));
        receiver.retire_playback();
        old.send(Event::SdkEngineStatus {
            native: true,
            fallback: None,
        });
        old.send(Event::QueueChanged);
        assert!(matches!(receiver.poll().as_slice(), [Event::QueueChanged]));
        sender.next_playback();
        sender.send(Event::Playback(crate::backend::LocalPlayback::Connecting));
        old.send(Event::Playback(crate::backend::LocalPlayback::Failed(
            "late".into(),
        )));
        assert!(matches!(
            receiver.poll().as_slice(),
            [Event::Playback(crate::backend::LocalPlayback::Connecting)]
        ));
        // A mode request cancelled by account selection cannot poison future playback events.
        receiver.retire_playback();
        sender.next_session();
        sender.send(Event::Playback(crate::backend::LocalPlayback::Unavailable));
        assert!(matches!(
            receiver.poll().as_slice(),
            [Event::Playback(crate::backend::LocalPlayback::Unavailable)]
        ));
    }

    #[test]
    fn switching_discards_queued_and_late_replies_even_when_returning_to_same_account() {
        let (mut sender, receiver) = channel();
        let old = sender.clone();
        old.send(Event::QueueChanged);
        sender.next_session();
        sender.next_session();
        old.send(Event::QueueChanged);
        sender.send(Event::RemoteChanged);
        assert!(matches!(receiver.poll().as_slice(), [Event::RemoteChanged]));
    }

    #[test]
    fn retiring_from_ui_rejects_replies_before_runtime_processes_switch() {
        let (mut sender, receiver) = channel();
        receiver.retire();
        sender.send(Event::QueueChanged);
        assert!(receiver.poll().is_empty());
        sender.next_session();
        sender.send(Event::RemoteChanged);
        assert!(matches!(receiver.poll().as_slice(), [Event::RemoteChanged]));
    }

    #[test]
    fn global_operations_survive_account_switches() {
        let (mut sender, receiver) = channel();
        let old = sender.clone();
        sender.next_session();
        old.send(Event::ThemesInstalled);
        assert!(matches!(
            receiver.poll().as_slice(),
            [Event::ThemesInstalled]
        ));
    }
}

//! One SDK session owns Spotify authentication, services and playback.
use crate::account_events::Sender;
use crate::backend::{AuthStatus, Command, Event, LocalPlayback, Waker};
use crate::paths::AppDirs;
use crate::spotcore::{
    convert_account_to_user, convert_player_snapshot_to_local_state, dispatch_player_command,
    dispatch_spotcore_request,
};
use spotcore::{AccountManager, AccountProfile, Api, Paths, SoloistCredentials};

fn missing_restored_queue<'a>(
    saved: &[String],
    live: impl Iterator<Item = &'a str>,
) -> Vec<String> {
    let mut counts = std::collections::HashMap::<String, usize>::new();
    for uri in live {
        *counts.entry(uri.to_owned()).or_default() += 1;
    }
    saved
        .iter()
        .filter(|uri| {
            let count = counts.entry((*uri).clone()).or_default();
            if *count > 0 {
                *count -= 1;
                false
            } else {
                true
            }
        })
        .cloned()
        .collect()
}

fn emit(events: &Sender, waker: &Waker, event: Event) {
    events.send(event);
    waker.wake();
}

fn consumes_events(mode: spotcore::PlaybackMode, browser_backed: bool) -> bool {
    mode == spotcore::PlaybackMode::Native || browser_backed
}

fn concurrent_read(request: &crate::backend::ApiRequest) -> bool {
    use crate::backend::ApiRequest::*;
    matches!(
        request,
        UserProfile { .. }
            | HomeArtwork { .. }
            | HomeFeed { .. }
            | BrowseCategories { .. }
            | BrowseCategory { .. }
            | Me
            | Devices
            | PlaybackState { .. }
            | Queue { .. }
            | RecentlyPlayed { .. }
            | SpotifyRecents { .. }
            | TrackCredits { .. }
            | TopTracks { .. }
            | TopArtists { .. }
            | Recommendations { .. }
            | MadeForYou { .. }
            | NewReleases { .. }
            | NewReleaseTracks { .. }
            | HiddenSongs { .. }
            | MyPlaylists { .. }
            | Playlist { .. }
            | PlaylistItems { .. }
            | PlaylistSample { .. }
            | SavedTracks { .. }
            | SavedAlbums { .. }
            | FollowedArtists { .. }
            | SavedShows { .. }
            | SavedAudiobooks { .. }
            | SavedEpisodes { .. }
            | Contains { .. }
            | Search { .. }
            | SearchCatalogue { .. }
            | SearchPlaylists { .. }
            | Artist { .. }
            | ArtistTopTracks { .. }
            | ArtistAlbums { .. }
            | RelatedArtists { .. }
            | Album { .. }
            | AlbumTracks { .. }
            | Show { .. }
            | ShowEpisodes { .. }
            | HomeEpisodes { .. }
            | Track { .. }
            | Episode { .. }
            | QueueEpisode { .. }
    )
}

fn survives_account_change(command: &Command) -> bool {
    matches!(
        command,
        Command::SelectAccount { .. }
            | Command::RemoveAccount(_)
            | Command::SignOut(_)
            | Command::CancelSignIn
            | Command::Shutdown
            | Command::SdkLogin
            | Command::SdkSignIn { .. }
            | Command::SignIn { .. }
            | Command::CheckForUpdates { .. }
            | Command::InspectUpdate
            | Command::DownloadUpdate { .. }
            | Command::InstallUpdate { .. }
            | Command::Accent { .. }
            | Command::Autostart(_)
            | Command::OpenThemesFolder
            | Command::NetworkStatus(_)
            | Command::ApplyProxy { .. }
            | Command::ListOutputDevices
            | Command::ClearAudioCache
            | Command::ChooseLocalFilesFolder { .. }
            | Command::ScanLocalFiles(_)
    )
}

fn enqueue_playback_command(pending: &mut std::collections::VecDeque<Command>, command: Command) {
    use crate::player::PlayerCommand;
    if pending.iter().any(|queued| {
        matches!(
            queued,
            Command::SelectAccount { .. }
                | Command::SignOut(_)
                | Command::CancelSignIn
                | Command::Shutdown
                | Command::SdkLogin
                | Command::SdkSignIn { .. }
                | Command::SdkEngine { .. }
                | Command::RestartEngine(_)
        )
    }) {
        pending.push_back(command);
        return;
    }
    if matches!(
        &command,
        Command::Player(PlayerCommand::Load(_) | PlayerCommand::PlayQueueItem { .. })
    ) {
        pending.retain(|queued| {
            !matches!(
                queued,
                Command::Player(PlayerCommand::Load(_) | PlayerCommand::PlayQueueItem { .. })
            )
        });
    } else if matches!(&command, Command::Player(PlayerCommand::SetPlaying(_))) {
        pending.retain(|queued| !matches!(queued, Command::Player(PlayerCommand::SetPlaying(_))));
    }
    let same_mode = pending
        .back()
        .is_some_and(|queued| match (queued, &command) {
            (
                Command::Player(PlayerCommand::SetShuffle { .. }),
                Command::Player(PlayerCommand::SetShuffle { .. }),
            )
            | (
                Command::Player(PlayerCommand::SetRepeat { .. }),
                Command::Player(PlayerCommand::SetRepeat { .. }),
            ) => true,
            (
                Command::Api(crate::backend::ApiRequest::Remote {
                    action: old,
                    device_id: old_device,
                    ..
                }),
                Command::Api(crate::backend::ApiRequest::Remote {
                    action: new,
                    device_id: new_device,
                    ..
                }),
            ) => {
                use crate::backend::RemoteAction;
                old_device == new_device
                    && matches!(
                        (old, new),
                        (
                            RemoteAction::Shuffle { .. } | RemoteAction::SmartShuffle { .. },
                            RemoteAction::Shuffle { .. } | RemoteAction::SmartShuffle { .. }
                        ) | (RemoteAction::Repeat { .. }, RemoteAction::Repeat { .. })
                    )
            }
            _ => false,
        });
    if same_mode {
        pending.pop_back();
    }
    pending.push_back(command);
}

async fn observe_web_player(api: &Api, enabled: bool) -> Option<spotcore::PlayerSnapshot> {
    if !enabled {
        return std::future::pending().await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    tokio::time::timeout(
        std::time::Duration::from_secs(3),
        api.local_playback_state(),
    )
    .await
    .ok()?
    .ok()
    .flatten()
}

fn snapshot_precedes(timestamp: Option<u64>, floor: Option<u64>) -> bool {
    timestamp
        .zip(floor)
        .is_some_and(|(timestamp, floor)| timestamp < floor)
}

fn service_read(
    tasks: &mut tokio::task::JoinSet<()>,
    permits: std::sync::Arc<tokio::sync::Semaphore>,
    api: Api,
    request: crate::backend::ApiRequest,
    account: Option<String>,
    output: (Sender, Waker),
    activity: std::sync::Arc<crate::api::NetActivity>,
) {
    let discovery_timeout = match &request {
        crate::backend::ApiRequest::BrowseCategories { generation } => {
            Some(crate::backend::ApiResponse::BrowseCategories {
                generation: *generation,
                result: Err(crate::api::ApiError::Network(
                    "Spotify discovery took too long. Try again.".into(),
                )),
            })
        }
        crate::backend::ApiRequest::BrowseCategory {
            uri,
            offset,
            generation,
        } => Some(crate::backend::ApiResponse::BrowseCategory {
            uri: uri.clone(),
            offset: *offset,
            generation: *generation,
            result: Err(crate::api::ApiError::Network(
                "Spotify discovery took too long. Try again.".into(),
            )),
        }),
        _ => None,
    };
    tasks.spawn_local(async move {
        let started = std::time::Instant::now();
        let read = async {
            // Live state must not wait behind slow Home or catalogue requests.
            let _permit = if matches!(
                request,
                crate::backend::ApiRequest::Queue { .. }
                    | crate::backend::ApiRequest::PlaybackState { .. }
            ) {
                None
            } else {
                permits.acquire_owned().await.ok()
            };
            let _activity = activity.track();
            let mut response = crate::spotcore::dispatch_service_request(&api, request).await;
            if let Some(crate::backend::ApiResponse::SavedTracks { account_id, .. }) = &mut response
            {
                *account_id = account;
            }
            response
        };
        let response = if let Some(fallback) = discovery_timeout {
            log::info!(
                "Discovery request: {} services",
                if api.browser().is_ok() {
                    "browser-backed"
                } else {
                    "HTTP"
                }
            );
            match tokio::time::timeout(std::time::Duration::from_secs(30), read).await {
                Ok(response) => {
                    log::info!(
                        "Discovery request answered in {} ms",
                        started.elapsed().as_millis()
                    );
                    response
                }
                Err(_) => {
                    log::warn!(
                        "Discovery request exceeded 30 seconds (including service queue wait)"
                    );
                    Some(fallback)
                }
            }
        } else {
            read.await
        };
        if let Some(response) = response {
            emit(&output.0, &output.1, Event::Api(Box::new(response)));
        }
    });
}

async fn restore_http(paths: &Paths, id: &str) -> Option<Api> {
    let store = spotcore::AccountStore::new(paths.accounts());
    let username = id.to_owned();
    let profile = tokio::task::spawn_blocking(move || store.load_profile(&username))
        .await
        .ok()?
        .ok()??;
    let key: String = id
        .as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Api::from_credentials(
        profile.web?,
        &Paths::new(paths.root().join("sessions").join(key)),
    )
    .ok()
}

fn update_account_playback(
    profile: &mut AccountProfile,
    native: Option<bool>,
    key: Option<Option<String>>,
) -> Result<(), spotcore::Error> {
    if native == Some(true) && profile.tier != Some(spotcore::AccountTier::Premium) {
        return Err(spotcore::Error::InvalidInput(
            "Native playback requires Premium",
        ));
    }
    if let Some(native) = native {
        profile.prefer_native = Some(native);
    }
    if let Some(key) = key {
        profile.soloist = match key {
            Some(key) => {
                let key = key.trim();
                if key.is_empty() || key.len() > 4096 || key.chars().any(char::is_control) {
                    return Err(spotcore::Error::InvalidInput("Invalid Soloist key"));
                }
                Some(SoloistCredentials {
                    api_key: Some(key.to_owned()),
                })
            }
            None => {
                profile.prefer_native = Some(false);
                None
            }
        };
    }
    Ok(())
}

async fn saved_accounts(accounts: &AccountManager, dirs: &AppDirs, events: &Sender, waker: &Waker) {
    match accounts.list().await {
        Ok(accounts) => {
            let mut saved = Vec::new();
            for account in accounts {
                let state: Option<crate::account_ui::State> = crate::account_cache::read(
                    &dirs.account_ui_file(&account.canonical_username),
                    &account.canonical_username,
                )
                .await;
                let profile = saved_profile(
                    &Paths::new(dirs.state.join("spotcore")),
                    &account.canonical_username,
                )
                .await
                .ok();
                let key_suffix = profile
                    .as_ref()
                    .and_then(|profile| profile.soloist.as_ref())
                    .and_then(|soloist| soloist.api_key.as_ref())
                    .filter(|key| !key.is_empty())
                    .map(|key| {
                        if key.chars().count() > 4 {
                            key.chars()
                                .rev()
                                .take(4)
                                .collect::<String>()
                                .chars()
                                .rev()
                                .collect()
                        } else {
                            String::new()
                        }
                    });
                saved.push(crate::model::SavedAccount {
                    native: account.tier == Some(spotcore::AccountTier::Premium)
                        && profile
                            .as_ref()
                            .and_then(|profile| profile.prefer_native)
                            .unwrap_or(true),
                    key_suffix,
                    premium: account.tier == Some(spotcore::AccountTier::Premium),
                    name: account
                        .display_name
                        .unwrap_or_else(|| account.canonical_username.clone()),
                    id: account.canonical_username,
                    image: state.and_then(|state| state.avatar),
                });
            }
            emit(events, waker, Event::SavedAccounts(saved));
        }
        Err(error) => emit(events, waker, Event::Error(error.to_string())),
    }
}

fn account_paths(paths: &Paths, id: &str) -> Paths {
    let key: String = id.bytes().map(|byte| format!("{byte:02x}")).collect();
    Paths::new(paths.root().join("sessions").join(key))
}

async fn saved_profile(paths: &Paths, id: &str) -> Result<AccountProfile, spotcore::Error> {
    let store = spotcore::AccountStore::new(paths.accounts());
    let id = id.to_owned();
    tokio::task::spawn_blocking(move || {
        store
            .load_profile(&id)
            .map(|profile| profile.unwrap_or_else(|| AccountProfile::new(&id)))
    })
    .await
    .map_err(|error| spotcore::Error::Backend(error.to_string()))?
    .map_err(|error| spotcore::Error::Backend(error.to_string()))
}

const NATIVE_SETUP_RETRIES: [std::time::Duration; 3] = [
    std::time::Duration::from_secs(1),
    std::time::Duration::from_secs(3),
    std::time::Duration::from_secs(5),
];

fn retry_native_setup(error: &spotcore::Error, attempt: usize) -> bool {
    if attempt >= NATIVE_SETUP_RETRIES.len() {
        return false;
    }
    match error {
        spotcore::Error::Timeout | spotcore::Error::NativeStartupTimeout(_) => true,
        spotcore::Error::NativeStartupFailed { native, .. } => retry_native_setup(native, attempt),
        _ => false,
    }
}

async fn connect_with_retries(
    native: bool,
    mut connect: impl AsyncFnMut() -> Result<(), spotcore::Error>,
) -> Result<(), spotcore::Error> {
    for attempt in 0..=NATIVE_SETUP_RETRIES.len() {
        if attempt > 0 {
            tokio::time::sleep(NATIVE_SETUP_RETRIES[attempt - 1]).await;
        }
        let result = connect().await;
        if !native
            || !result
                .as_ref()
                .is_err_and(|error| retry_native_setup(error, attempt))
        {
            return result;
        }
    }
    unreachable!("the final attempt cannot retry")
}

#[derive(Default)]
struct WebAdHealth {
    last: Option<(String, Vec<f64>, tokio::time::Instant)>,
}

impl WebAdHealth {
    fn observe(
        &mut self,
        snapshot: &spotcore::PlayerSnapshot,
        media: &serde_json::Value,
        now: tokio::time::Instant,
    ) -> bool {
        let ad = snapshot
            .track
            .as_ref()
            .filter(|track| track.metadata().advertisement);
        let Some(ad) = ad.filter(|_| snapshot.state == spotcore::PlaybackState::Playing) else {
            self.last = None;
            return false;
        };
        let Some(elements) = media.as_array() else {
            self.last = None;
            return false;
        };
        let clocks: Vec<_> = elements
            .iter()
            .filter_map(|element| {
                element
                    .get("currentTime")
                    .and_then(serde_json::Value::as_f64)
                    .filter(|time| time.is_finite() && *time >= 0.0)
            })
            .collect();
        if clocks.is_empty() {
            self.last = None;
            return false;
        }
        let unchanged = self.last.as_ref().is_some_and(|(uri, previous, _)| {
            uri == &ad.uri
                && previous.len() == clocks.len()
                && previous
                    .iter()
                    .zip(&clocks)
                    .all(|(left, right)| (left - right).abs() < 0.05)
        });
        if !unchanged {
            self.last = Some((ad.uri.clone(), clocks, now));
            return false;
        }
        self.last.as_ref().is_some_and(|(_, _, progressed)| {
            now.duration_since(*progressed) >= std::time::Duration::from_secs(60)
        })
    }
}

#[derive(Default)]
struct PlaybackRecovery {
    active: bool,
    attempts: usize,
    next: Option<tokio::time::Instant>,
}
impl PlaybackRecovery {
    fn begin(&mut self) -> bool {
        if self.active || self.attempts >= 3 {
            return false;
        }
        self.active = true;
        self.next = Some(tokio::time::Instant::now());
        true
    }
    fn failed(&mut self) -> bool {
        self.attempts += 1;
        self.active = self.attempts < 3;
        self.next = self.active.then(|| {
            tokio::time::Instant::now()
                + std::time::Duration::from_secs(if self.attempts == 1 { 2 } else { 5 })
        });
        self.active
    }
    fn blocked(&self) -> bool {
        self.active || self.attempts >= 3
    }
}
async fn recovery_due(at: Option<tokio::time::Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending::<()>().await,
    }
}
fn lost_player_connection(error: &spotcore::Error) -> bool {
    matches!(
        error,
        spotcore::Error::Disconnected | spotcore::Error::Timeout | spotcore::Error::EventsLagged(_)
    ) || matches!(error, spotcore::Error::Backend(message) if message.contains("No such device") || message.contains("browser protocol"))
}

fn interrupts_login(command: &Command) -> bool {
    matches!(
        command,
        Command::CancelSignIn
            | Command::CancelPlaybackSetup
            | Command::SdkEngine { .. }
            | Command::Soloist { .. }
            | Command::Shutdown
            | Command::SignOut(_)
            | Command::SelectAccount { .. }
            | Command::SdkLogin
            | Command::SdkSignIn { .. }
            | Command::SignIn { .. }
    )
}

async fn await_login<T>(
    authentication: impl std::future::Future<Output = Result<T, spotcore::Error>>,
    commands: &mut tokio::sync::mpsc::UnboundedReceiver<Command>,
    pending: &mut std::collections::VecDeque<Command>,
) -> Option<Result<T, spotcore::Error>> {
    tokio::pin!(authentication);
    loop {
        tokio::select! {
            biased;
            command = commands.recv() => {
                let command = command?;
                if interrupts_login(&command) {
                    pending.push_front(command);
                    return None;
                }
                pending.push_back(command);
            }
            result = &mut authentication => return Some(result),
        }
    }
}

fn login_error(error: &spotcore::Error, cookie: bool, verified: bool) -> String {
    log::warn!("Spotify sign-in failed (cookie={cookie}, saved={verified}): {error}");
    if verified {
        return "Your account was saved, but SpotDesk couldn’t connect. Try it again from Saved accounts.".into();
    }
    match error {
        spotcore::Error::NotAuthenticated if cookie => {
            "Spotify didn’t accept this session cookie. Copy a fresh cookie and try again.".into()
        }
        spotcore::Error::NotAuthenticated => {
            "Sign-in wasn’t completed. Please try signing in again.".into()
        }
        _ => "We couldn’t finish signing you in. Check your connection and try again.".into(),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum ConnectionPurpose {
    Services,
    Playback,
    Setup,
    Recovery,
    RebuiltRecovery,
}

impl ConnectionPurpose {
    fn recovering(self) -> bool {
        matches!(self, Self::Recovery | Self::RebuiltRecovery)
    }
}

async fn connected(
    accounts: &mut AccountManager,
    dirs: &AppDirs,
    events: &Sender,
    waker: &Waker,
    purpose: ConnectionPurpose,
    announce: bool,
    activate: bool,
) -> Result<(), spotcore::Error> {
    let sdk = accounts
        .session_mut()
        .ok_or(spotcore::Error::NotAuthenticated)?;
    emit(
        events,
        waker,
        Event::SdkEngineStatus {
            native: sdk.playback_mode() == spotcore::PlaybackMode::Native,
            fallback: sdk.native_fallback_reason().map(ToString::to_string),
        },
    );
    log::info!(
        "Spotify services: {}; playback: {}",
        if sdk.api.browser().is_ok() {
            "browser-backed"
        } else {
            "HTTP"
        },
        if sdk.playback_mode() == spotcore::PlaybackMode::Native {
            "native"
        } else if sdk.api.browser().is_ok() {
            "Web"
        } else {
            "not started"
        }
    );
    if announce {
        let me = sdk.users().me().await?;
        let loaded = crate::account_ui::load(dirs, &me.username).await;
        emit(
            events,
            waker,
            Event::AccountUi {
                account: me.username.clone(),
                loaded: Box::new(loaded),
            },
        );
        emit(
            events,
            waker,
            Event::Auth(AuthStatus::Connected {
                username: me.username.clone(),
            }),
        );
        emit(
            events,
            waker,
            Event::Api(Box::new(crate::backend::ApiResponse::Me(Ok(
                convert_account_to_user(me),
            )))),
        );
    }
    if purpose == ConnectionPurpose::Services {
        return Ok(());
    }
    let readiness_timeout = if sdk.playback_mode() == spotcore::PlaybackMode::Native {
        150
    } else {
        60
    };
    let ready = tokio::time::timeout(std::time::Duration::from_secs(readiness_timeout), async {
        let (device_id, mut snapshot) = wait_for_local_player(sdk).await?;
        // Opening the app must not take playback away from another active device.
        if activate && let Ok(devices) = sdk.devices().list().await {
            let another_is_playing = snapshot.as_ref().is_some_and(|state| {
                state.state == spotcore::PlaybackState::Playing
                    && state.device_id.as_ref().is_some_and(|id| id != &device_id)
            });
            if !another_is_playing
                && !devices
                    .iter()
                    .any(|device| device.active && device.id != device_id)
            {
                sdk.activate_local().await?;
                snapshot = sdk.refresh_state().await?;
            }
        }
        Ok::<_, spotcore::Error>((device_id, snapshot))
    })
    .await
    .unwrap_or(Err(spotcore::Error::Timeout));
    let (device_id, snapshot) = match ready {
        Ok(ready) => ready,
        Err(error) if purpose == ConnectionPurpose::Setup || purpose.recovering() => {
            return Err(error);
        }
        Err(error) => {
            emit(
                events,
                waker,
                Event::Playback(LocalPlayback::Failed(error.to_string())),
            );
            return Ok(());
        }
    };
    if let Some(reason) = sdk.native_fallback_reason() {
        emit(
            events,
            waker,
            Event::Error(format!("Native playback unavailable: {reason}")),
        );
    }
    let updates = playback_ready_events(
        device_id,
        snapshot,
        if sdk.playback_mode() == spotcore::PlaybackMode::Web {
            purpose
        } else {
            ConnectionPurpose::Playback
        },
    )?;
    for update in updates {
        emit(events, waker, update);
    }
    Ok(())
}

fn playback_ready_events(
    device_id: String,
    snapshot: Option<spotcore::PlayerSnapshot>,
    purpose: ConnectionPurpose,
) -> Result<Vec<Event>, spotcore::Error> {
    if purpose == ConnectionPurpose::Recovery
        && snapshot
            .as_ref()
            .is_none_or(|state| state.device_id.is_none())
    {
        return Err(spotcore::Error::Disconnected);
    }

    let mut updates = Vec::new();
    if let Some(snapshot) = snapshot.filter(|state| state.device_id.as_deref() == Some(&device_id))
    {
        updates.push(Event::Local(Box::new(
            convert_player_snapshot_to_local_state(&snapshot),
        )));
    } else if purpose.recovering() {
        // A rebuilt receiver can register and answer a state read while idle.
        // Clear the old local state when the read has no owned playback.
        updates.push(Event::Local(Box::new(crate::player::LocalState {
            volume_unknown: true,
            ..Default::default()
        })));
        updates.push(Event::RemoteChanged);
    }
    updates.push(Event::Playback(LocalPlayback::Ready { device_id }));
    Ok(updates)
}

async fn owned_device(sdk: &spotcore::SpotCore) -> Result<Option<String>, spotcore::Error> {
    sdk.local_device()
        .await
        .map(|device| device.map(|device| device.id))
}

fn needs_local_activation(command: &crate::player::PlayerCommand) -> bool {
    matches!(
        command,
        crate::player::PlayerCommand::Load(_)
            | crate::player::PlayerCommand::Transfer
            | crate::player::PlayerCommand::Toggle
            | crate::player::PlayerCommand::SetPlaying(true)
            | crate::player::PlayerCommand::PlayQueueItem { device: None, .. }
    )
}

async fn wait_for_local_player(
    sdk: &mut spotcore::SpotCore,
) -> Result<(String, Option<spotcore::PlayerSnapshot>), spotcore::Error> {
    let timeout = if sdk.playback_mode() == spotcore::PlaybackMode::Native {
        120
    } else {
        60
    };
    let device = sdk
        .wait_ready(std::time::Duration::from_secs(timeout))
        .await?;
    Ok((device.id, sdk.refresh_state().await?))
}

fn queue_receiver_ready(actual: Option<&str>, expected: Option<&str>) -> bool {
    actual.is_some_and(|actual| {
        !actual.is_empty() && expected.is_none_or(|expected| actual == expected)
    })
}

#[derive(Default)]
struct JamTraffic {
    retry_at: Option<std::time::Instant>,
    failures: u32,
}

impl JamTraffic {
    fn remaining(&self, now: std::time::Instant) -> Option<std::time::Duration> {
        self.retry_at
            .and_then(|at| at.checked_duration_since(now))
            .filter(|delay| !delay.is_zero())
    }

    fn rate_limited(
        &mut self,
        retry_after: Option<u64>,
        now: std::time::Instant,
    ) -> std::time::Duration {
        self.failures = self.failures.saturating_add(1);
        let seconds = retry_after
            .unwrap_or_else(|| {
                15_u64
                    .saturating_mul(1_u64 << self.failures.min(6).saturating_sub(1))
                    .min(300)
            })
            .max(1);
        let jitter = rand::random_range(0..1000_u64);
        let delay = std::time::Duration::from_secs(seconds)
            .saturating_add(std::time::Duration::from_millis(jitter));
        let until = now
            .checked_add(delay)
            .unwrap_or(now + std::time::Duration::from_secs(86400));
        self.retry_at = Some(self.retry_at.map_or(until, |old| old.max(until)));
        self.remaining(now).unwrap()
    }

    fn observe<T>(&mut self, result: &Result<T, spotcore::Error>) -> Option<std::time::Duration> {
        if let Err(spotcore::Error::Http {
            status: 429,
            retry_after,
            ..
        }) = result
        {
            return Some(self.rate_limited(*retry_after, std::time::Instant::now()));
        }
        if result.is_ok()
            && self
                .retry_at
                .is_some_and(|at| at.elapsed() >= std::time::Duration::from_secs(300))
        {
            self.failures = 0;
            self.retry_at = None;
        }
        None
    }
}

async fn read_active_queue(
    api: &spotcore::web::Api,
    device: Option<&str>,
    guest_jam: Option<&str>,
    _traffic: &mut JamTraffic,
) -> Result<Option<spotcore::Queue>, spotcore::Error> {
    let snapshot = api.queues().snapshot().await?;
    let Some(scope) = snapshot.scope.as_ref() else {
        return Ok(None);
    };
    if let Some(expected) = guest_jam {
        if scope.jam.as_deref() != Some(expected) {
            return Ok(None);
        }
    } else if !queue_receiver_ready(Some(&scope.receiver), device) {
        return Ok(None);
    }
    Ok(Some(snapshot.queue))
}

async fn resolve_spotify_link(
    proxy: &crate::settings::ProxyConfig,
    url: &str,
) -> Result<String, String> {
    const BROWSER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
    if crate::link::short_link(url).is_none() {
        return Err("not a Spotify share link".into());
    }
    let client = crate::http::client_builder(proxy)?
        .timeout(std::time::Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let target = attempt.url();
            if attempt.previous().len() >= 10 {
                attempt.error("too many Spotify link redirects")
            } else if target.scheme() == "https"
                && matches!(
                    target.host_str(),
                    Some(
                        "spotify.link"
                            | "spotify.app.link"
                            | "blend.spotify.com"
                            | "open.spotify.com"
                            | "play.spotify.com"
                            | "www.spotify.com"
                    )
                )
                && target.username().is_empty()
                && target.password().is_none()
                && target.port().is_none()
            {
                attempt.follow()
            } else {
                attempt.error("Spotify link redirected outside Spotify")
            }
        }))
        .build()
        .map_err(|error| error.without_url().to_string())?;
    let response = client
        .get(url)
        .header(reqwest::header::USER_AGENT, BROWSER_AGENT)
        .send()
        .await
        .map_err(|error| error.without_url().to_string())?
        .error_for_status()
        .map_err(|error| error.without_url().to_string())?;
    crate::link::parse(response.url().as_str())
        .filter(|uri| uri.starts_with("spotify:"))
        .ok_or_else(|| "this share link has expired or has no supported Spotify destination".into())
}

pub(crate) async fn run(
    dirs: AppDirs,
    config: crate::player::EngineConfig,
    mut commands: tokio::sync::mpsc::UnboundedReceiver<Command>,
    output: (Sender, Waker),
    restore: bool,
    activity: std::sync::Arc<crate::api::NetActivity>,
    art: crate::images::ArtLoader,
) {
    let (mut events, waker) = output;
    let crate::player::EngineConfig {
        mut device_name,
        proxy,
        ..
    } = config;
    let theme_directory = dirs.config.join("themes");
    match tokio::task::spawn_blocking(move || {
        crate::theme::install_bundled_themes(&theme_directory)
    })
    .await
    {
        Ok(Ok(())) => emit(&events, &waker, Event::ThemesInstalled),
        result => log::warn!("Could not install bundled themes: {result:?}"),
    }
    let paths = Paths::new(dirs.state.join("spotcore"));
    let mut accounts = match AccountManager::new(paths.clone()) {
        Ok(accounts) => accounts
            .application_name("SpotDesk")
            .helper_names(
                spotcore::HelperNames::for_app("spotdesk").expect("valid static application ID"),
            )
            .device_name(device_name.clone()),
        Err(error) => {
            emit(
                &events,
                &waker,
                Event::Auth(AuthStatus::Failed(error.to_string())),
            );
            return;
        }
    };
    saved_accounts(&accounts, &dirs, &events, &waker).await;
    let mut reads = tokio::task::JoinSet::new();
    let read_permits = std::sync::Arc::new(tokio::sync::Semaphore::new(4));
    let mut pending = std::collections::VecDeque::new();
    let mut services_api: Option<Api> = None;
    let mut playback_account: Option<String> = None;
    // Continue service reads and allow cancellation while the player registers with Connect.
    macro_rules! finish_connection {
        ($playback:expr, $announce:expr) => { finish_connection!($playback, $announce, true) };
        ($playback:expr, $announce:expr, $activate:expr) => {{
            let announce = $announce;
            saved_accounts(&accounts, &dirs, &events, &waker).await;
            if services_api.is_none()
                && let Some(account) = accounts.active_account().map(str::to_owned) {
                services_api = restore_http(&paths, &account).await;
            }
            let api = services_api.clone().or_else(|| accounts.session().map(|sdk| sdk.api.clone()));
            let account = accounts.active_account().or(playback_account.as_deref()).map(str::to_owned);
            let result = {
            let purpose = if $playback { ConnectionPurpose::Playback } else { ConnectionPurpose::Services };
            let connection = connected(&mut accounts, &dirs, &events, &waker, purpose, announce, $activate);
            tokio::pin!(connection);
            loop {
                tokio::select! {
                    result = &mut connection => break result,
                    command = commands.recv() => {
                        match command {
                            Some(command @ (Command::SelectAccount { .. } | Command::SignOut(_) | Command::CancelSignIn | Command::Shutdown)) => {
                                pending.push_front(command);
                                break Ok(());
                            }
                            Some(Command::Api(request)) if concurrent_read(&request) && api.is_some() => {
                                service_read(&mut reads, read_permits.clone(), api.as_ref().unwrap().clone(), request, account.clone(), (events.clone(), waker.clone()), activity.clone());
                            }
                            Some(command) => pending.push_back(command),
                            None => { pending.push_front(Command::Shutdown); break Ok(()); }
                        }
                    }
                }
            }
            };
            if result.is_ok() && services_api.is_none()
                && let Some(account) = accounts.active_account().map(str::to_owned) {
                services_api = restore_http(&paths, &account).await;
            }
            result
        }};
    }
    if restore {
        emit(&events, &waker, Event::Auth(AuthStatus::Starting));
        let restored = async {
            let started = std::time::Instant::now();
            let saved = accounts.list().await?;
            log::info!(
                "Session restore: saved-account lookup {} ms",
                started.elapsed().as_millis()
            );
            let selected = crate::settings::SessionState::load(&dirs.session_file()).selected_account;
            if let Some(account) = selected.as_ref().and_then(|id| saved.iter().find(|account| &account.canonical_username == id)).or_else(|| saved.first()) {
                emit(&events, &waker, Event::Auth(AuthStatus::Connecting));
                let id = &account.canonical_username;
                let loaded = crate::account_ui::load(&dirs, id).await;
                emit(&events, &waker, Event::AccountUi { account: id.clone(), loaded: Box::new(loaded) });
                playback_account = Some(id.clone());
                let library_path = dirs.library_cache_file(id);
                let home_path = dirs.home_cache_file(id);
                let liked_path = dirs.liked_songs_cache_file(id);
                let (playlists, home, liked) = tokio::join!(
                    crate::account_cache::read(&library_path, id),
                    crate::account_cache::read(&home_path, id),
                    crate::liked::read(&liked_path, id),
                );
                emit(&events, &waker, Event::RestoringAccount {
                    user: crate::api::models::User {
                        id: id.clone(), display_name: account.display_name.clone(), ..Default::default()
                    }, playlists, home: Box::new(home), liked, playlist: None,
                });
                log::info!("Session restore: cached screen ready {} ms", started.elapsed().as_millis());
                let opened = std::time::Instant::now();
                let mut http_attempted = false;
                let shared_http = restore_http(&paths, id).await;
                let early_api = shared_http.clone();
                let mut http = std::pin::pin!(async move {
                    let api = early_api?;
                    let account = api.users().me().await.ok()?;
                    (account.username == *id).then_some((api, account))
                });
                let startup_result = {
                    let mut startup = std::pin::pin!(async {
                        match shared_http {
                            Some(api) => accounts.switch_to_with_services(id, api).await,
                            None => accounts.switch_to(id).await,
                        }
                    });
                    loop {
                        tokio::select! {
                            result = &mut startup => break result,
                            result = &mut http, if !http_attempted => {
                                http_attempted = true;
                                if let Some((api, account)) = result {
                                    services_api = Some(api);
                                    playback_account = Some(id.clone());
                                    emit(&events, &waker, Event::Auth(AuthStatus::Connected { username: id.clone() }));
                                    emit(&events, &waker, Event::Api(Box::new(crate::backend::ApiResponse::Me(Ok(convert_account_to_user(account))))));
                                    log::info!("Session restore: HTTP services ready {} ms", opened.elapsed().as_millis());
                                    let queued = std::mem::take(&mut pending);
                                    for command in queued {
                                        match command {
                                            Command::Api(request) if concurrent_read(&request) => service_read(&mut reads, read_permits.clone(), services_api.as_ref().unwrap().clone(), request, Some(id.clone()), (events.clone(), waker.clone()), activity.clone()),
                                            command => pending.push_back(command),
                                        }
                                    }
                                }
                            }
                            command = commands.recv() => {
                                match command {
                                    Some(Command::Api(request)) if services_api.is_some() && concurrent_read(&request) => service_read(&mut reads, read_permits.clone(), services_api.as_ref().unwrap().clone(), request, Some(id.clone()), (events.clone(), waker.clone()), activity.clone()),
                                    Some(command @ (Command::SelectAccount { .. } | Command::SignOut(_) | Command::Shutdown | Command::CancelSignIn)) => {
                                        reads.abort_all();
                                        services_api = None;
                                        pending.push_front(command);
                                        break Err(spotcore::Error::NotAuthenticated);
                                    }
                                    Some(command) => pending.push_back(command),
                                    None => { pending.push_front(Command::Shutdown); break Err(spotcore::Error::Disconnected); }
                                }
                            }
                        }
                    }
                };
                log::info!("Session restore: services/player startup {} ms", opened.elapsed().as_millis());
                if let Err(error) = startup_result {
                    if services_api.is_none() { return Err(error); }
                    emit(&events, &waker, Event::Playback(LocalPlayback::Failed(error.to_string())));
                } else {
                    finish_connection!(true, services_api.is_none())?;
                }
                log::info!(
                    "Session restore: total {} ms",
                    started.elapsed().as_millis()
                );
            } else {
                emit(&events, &waker, Event::Auth(AuthStatus::SignedOut));
            }
            Ok::<(), spotcore::Error>(())
        }
        .await;
        if let Err(error) = restored {
            let status = if matches!(error, spotcore::Error::NotAuthenticated) {
                AuthStatus::SignedOut
            } else {
                AuthStatus::Failed(error.to_string())
            };
            emit(&events, &waker, Event::Auth(status));
        }
    }
    if !restore {
        emit(&events, &waker, Event::Auth(AuthStatus::SignedOut));
    }
    let mut event_stream_failed = false;
    let mut recovery = PlaybackRecovery::default();
    let mut deferred_play = None;
    let mut health_at = tokio::time::Instant::now() + std::time::Duration::from_secs(15);
    let mut queue_context = None;
    let mut observed_state_floor = None;
    let mut ad_health = WebAdHealth::default();
    let mut rebuild_player = false;
    let mut queue_read: Option<tokio::task::JoinHandle<()>> = None;
    let mut jam_traffic = std::rc::Rc::new(tokio::sync::Mutex::new(JamTraffic::default()));
    let mut add_account_cancel: Option<tokio::sync::oneshot::Sender<()>> = None;
    macro_rules! begin_recovery {
        ($reason:expr) => {{
            log::warn!("Playback connection needs recovery: {}", $reason);
            event_stream_failed = true;
            if recovery.begin() {
                emit(&events, &waker, Event::Playback(LocalPlayback::Connecting));
            }
        }};
    }
    loop {
        while reads.try_join_next().is_some() {}
        while let Ok(command) = commands.try_recv() {
            enqueue_playback_command(&mut pending, command);
        }
        if !recovery.blocked() && tokio::time::Instant::now() >= health_at {
            health_at = tokio::time::Instant::now() + std::time::Duration::from_secs(15);
            if let Some(api) = accounts
                .session()
                .filter(|sdk| {
                    sdk.playback_mode() == spotcore::PlaybackMode::Web && sdk.api.browser().is_ok()
                })
                .map(|sdk| sdk.api.clone())
            {
                let observation = tokio::time::timeout(
                    std::time::Duration::from_secs(5),
                    api.local_playback_state(),
                )
                .await;
                match observation {
                    Ok(Ok(Some(snapshot)))
                        if !snapshot_precedes(snapshot.timestamp_ms, observed_state_floor)
                            && snapshot
                                .device_name
                                .as_deref()
                                .is_none_or(|name| name == device_name) =>
                    {
                        let is_ad = snapshot
                            .track
                            .as_ref()
                            .is_some_and(|track| track.metadata().advertisement)
                            && snapshot.state == spotcore::PlaybackState::Playing;
                        if is_ad {
                            if let Ok(Ok(media)) = tokio::time::timeout(
                                std::time::Duration::from_secs(5),
                                api.call("media.state", serde_json::json!({})),
                            )
                            .await
                            {
                                if ad_health.observe(&snapshot, &media, tokio::time::Instant::now())
                                {
                                    rebuild_player = true;
                                    begin_recovery!(
                                        "ad media clock stopped advancing for 60 seconds"
                                    );
                                    continue;
                                }
                            } else {
                                ad_health = WebAdHealth::default();
                            }
                        } else {
                            ad_health = WebAdHealth::default();
                        }
                        emit(
                            &events,
                            &waker,
                            Event::Local(Box::new(convert_player_snapshot_to_local_state(
                                &snapshot,
                            ))),
                        );
                    }
                    Ok(Ok(_)) => {
                        ad_health = WebAdHealth::default();
                    }
                    Ok(Err(error)) => {
                        begin_recovery!(error);
                    }
                    Err(_) => {
                        begin_recovery!("player health check timed out");
                    }
                }
            }
        }
        let retry_at = recovery.next;
        let message = if let Some(index) = pending.iter().position(interrupts_login) {
            pending.remove(index)
        } else if retry_at.is_some_and(|at| at <= tokio::time::Instant::now()) {
            recovery.next = None;
            Some(Command::Reconnect)
        } else if let Some(command) = pending.pop_front() {
            Some(command)
        } else if let Some(sdk) = accounts.session_mut().filter(|sdk| {
            !event_stream_failed && consumes_events(sdk.playback_mode(), sdk.api.browser().is_ok())
        }) {
            tokio::select! {
                command = commands.recv() => command,
                _ = recovery_due(retry_at) => { continue; },
                _ = tokio::time::sleep_until(health_at), if sdk.playback_mode() == spotcore::PlaybackMode::Web && sdk.api.browser().is_ok() => { continue; },
                event = sdk.next_event() => {
                    match event {
                        Ok(spotcore::PlaybackEvent::Snapshot(snapshot)) => {
                            if snapshot_precedes(snapshot.timestamp_ms, observed_state_floor) { continue; }
                            if snapshot.device_name.as_deref().is_some_and(|name| name != device_name) {
                                emit(&events, &waker, Event::RemoteChanged);
                                continue;
                            }
                            let context = (snapshot.context_uri.clone(), snapshot.shuffle, snapshot.repeat);
                            if queue_context.as_ref() != Some(&context) {
                                queue_context = Some(context);
                                emit(&events, &waker, Event::QueueChanged);
                                emit(&events, &waker, Event::RemoteChanged);
                            }
                            emit(&events, &waker, Event::Local(Box::new(convert_player_snapshot_to_local_state(&snapshot))));
                        }
                        Ok(spotcore::PlaybackEvent::QueueChanged(_) | spotcore::PlaybackEvent::QueueInvalidated) => emit(&events, &waker, Event::QueueChanged),
                        Ok(spotcore::PlaybackEvent::SessionChanged) => { begin_recovery!("browser session changed"); }
                        Ok(_) => emit(&events, &waker, Event::RemoteChanged),
                        Err(spotcore::Error::EventsLagged(_)) => {
                            match sdk.refresh_state().await {
                                Ok(Some(snapshot)) if snapshot.device_name.as_deref().is_none_or(|name| name == device_name) => {
                                    observed_state_floor = snapshot.timestamp_ms;
                                    emit(&events, &waker, Event::Local(Box::new(convert_player_snapshot_to_local_state(&snapshot))));
                                    emit(&events, &waker, Event::QueueChanged);
                                    emit(&events, &waker, Event::RemoteChanged);
                                },
                                Ok(_) => emit(&events, &waker, Event::RemoteChanged),
                                Err(error) => { begin_recovery!(error); }
                            }
                        }
                        Err(error) => { begin_recovery!(error); }
                    }
                    continue;
                }
            }
        } else {
            tokio::select! {
                command = commands.recv() => command,
                _ = recovery_due(retry_at) => { continue; },
            }
        };
        let Some(command) = message else { break };
        if matches!(
            &command,
            Command::SelectAccount { .. }
                | Command::SignOut(_)
                | Command::CancelSignIn
                | Command::Shutdown
                | Command::SdkLogin
                | Command::SdkSignIn { .. }
                | Command::SignIn { .. }
        ) {
            if let Some(cancel) = add_account_cancel.take() {
                let _ = cancel.send(());
            }
            events.next_session();
            recovery = PlaybackRecovery::default();
            ad_health = WebAdHealth::default();
            rebuild_player = false;
            deferred_play = None;
            event_stream_failed = false;
            health_at = tokio::time::Instant::now() + std::time::Duration::from_secs(15);
            pending.retain(survives_account_change);
            reads.abort_all();
            if let Some(read) = queue_read.take() {
                read.abort();
            }
            services_api = None;
            jam_traffic = std::rc::Rc::new(tokio::sync::Mutex::new(JamTraffic::default()));
        }
        if matches!(
            &command,
            Command::SdkEngine { .. } | Command::Soloist { .. } | Command::CancelPlaybackSetup
        ) {
            recovery = PlaybackRecovery::default();
            ad_health = WebAdHealth::default();
            rebuild_player = false;
            deferred_play = None;
            event_stream_failed = false;
            health_at = tokio::time::Instant::now() + std::time::Duration::from_secs(15);
            events.next_playback();
        }
        match command {
            Command::SelectAccount { account: selected, saved } => {
                if !saved.await.unwrap_or(false) {
                    emit(&events, &waker, Event::Auth(AuthStatus::Failed("Could not finish saving the current account. Retry switching.".into())));
                    continue;
                }
                event_stream_failed = false;
                queue_context = None;
                observed_state_floor = None;
                playback_account = selected.clone();
                accounts = accounts.browser_role(spotcore::BrowserRole::Playback);
                let result = async {
                    accounts.close().await?;
                    if let Some(id) = selected {
                        accounts.prefer_native(true);
                        accounts.native_pairing(false);
                        emit(&events, &waker, Event::Auth(AuthStatus::Connecting));
                        accounts.switch_to(&id).await?;
                        finish_connection!(true, true, false)?;
                    } else {
                        emit(&events, &waker, Event::Auth(AuthStatus::SignedOut));
                        emit(&events, &waker, Event::Playback(LocalPlayback::Unavailable));
                    }
                    Ok::<(), spotcore::Error>(())
                }.await;
                if let Err(error) = result {
                    emit(&events, &waker, Event::Auth(AuthStatus::Failed(error.to_string())));
                }
                saved_accounts(&accounts, &dirs, &events, &waker).await;
            }
            Command::RestoreNativeQueue { request, track, uris } => {
                let api = services_api.clone().or_else(|| accounts.session().map(|sdk| sdk.api.clone()));
                let result = tokio::time::timeout(std::time::Duration::from_secs(20), async {
                    let sdk = accounts.session().ok_or(spotcore::Error::NotAuthenticated)?;
                    if sdk.playback_mode() != spotcore::PlaybackMode::Native { return Err(spotcore::Error::Unsupported); }
                    let device = sdk.local_device().await?.ok_or(spotcore::Error::Disconnected)?;
                    let api = api.ok_or(spotcore::Error::NotAuthenticated)?;
                    let snapshot = api.queues().snapshot().await?;
                    if snapshot.scope.as_ref().is_none_or(|scope| scope.receiver != device.id || scope.jam.is_some())
                        || snapshot.queue.current.as_ref().map(|item| item.uri.as_str()) != Some(track.as_str()) {
                        return Err(spotcore::Error::Backend("Playback changed before restoring the queue; keeping Spotify's queue".into()));
                    }
                    let missing = missing_restored_queue(&uris, snapshot.queue.queued.iter().map(|item| item.uri.as_str()));
                    if !missing.is_empty() {
                        let after = match snapshot.queue.queued.last() {
                            Some(item) => Some(spotcore::QueueItem {
                                uri: item.uri.clone(),
                                uid: item.uid.as_ref().filter(|uid| !uid.is_empty()).cloned()
                                    .ok_or(spotcore::Error::InvalidInput("restored queue anchor has no occurrence identity"))?,
                            }),
                            None => None,
                        };
                        api.queues().insert(&snapshot, &missing, None, after, true).await?;
                    }
                    Ok(())
                }).await.unwrap_or(Err(spotcore::Error::Timeout));
                emit(&events, &waker, Event::Api(Box::new(crate::backend::ApiResponse::QueueBatchAdded {
                    request, added: 0, result: result.map_err(crate::spotcore::convert_spotcore_error),
                })));
            }
            Command::ClearUpcomingQueue { request, scope, track } => {
                let api = services_api.clone().or_else(|| accounts.session().map(|sdk| sdk.api.clone()));
                let result = tokio::time::timeout(std::time::Duration::from_secs(20), async {
                    let api = api.ok_or(spotcore::Error::NotAuthenticated)?;
                    let snapshot = api.queues().snapshot().await?;
                    if snapshot.scope.as_ref() != Some(&scope)
                        || snapshot.queue.current.as_ref().map(|item| item.uri.as_str()) != Some(track.as_str()) {
                        return Err(spotcore::Error::Backend("Playback changed; refresh the queue before clearing".into()));
                    }
                    api.queues().clear_upcoming(&snapshot).await?;
                    let confirmed = api.queues().snapshot().await?;
                    if confirmed.scope != snapshot.scope
                        || confirmed.queue.current.as_ref().map(|item| item.uri.as_str()) != Some(track.as_str()) {
                        return Err(spotcore::Error::Backend("Playback changed while clearing the queue; refresh before retrying".into()));
                    }
                    let original: std::collections::HashSet<_> = snapshot.queue.queued.iter().chain(&snapshot.queue.next_up)
                        .filter_map(|item| item.uid.as_ref().map(|uid| (item.uri.as_str(),uid.as_str()))).collect();
                    if confirmed.queue.queued.iter().chain(&confirmed.queue.next_up)
                        .any(|item| item.uid.as_ref().is_some_and(|uid| original.contains(&(item.uri.as_str(), uid.as_str())))) {
                        return Err(spotcore::Error::Backend("Spotify has not confirmed the queue clear; refresh before retrying".into()));
                    }
                    Ok(())
                }).await.unwrap_or(Err(spotcore::Error::Timeout));
                emit(&events, &waker, Event::QueueOccurrenceEdited { request, result: result.map_err(|error| error.to_string()) });
            }
            Command::InsertQueueItems { request, scope, uris, before, after, manual } => {
                let api = services_api.clone().or_else(|| accounts.session().map(|sdk| sdk.api.clone()));
                let result = tokio::time::timeout(std::time::Duration::from_secs(20), async {
                    let api = api.ok_or(spotcore::Error::NotAuthenticated)?;
                    let snapshot = api.queues().snapshot().await?;
                    if snapshot.scope.as_ref() != Some(&scope) { return Err(spotcore::Error::Backend("Queue owner changed; refresh before editing".into())); }
                    let row = |(uri, uid)| spotcore::QueueItem { uri, uid };
                    api.queues().insert(&snapshot,&uris,before.map(row),after.map(row),manual).await
                }).await.unwrap_or(Err(spotcore::Error::Timeout));
                emit(&events, &waker, Event::QueueOccurrenceEdited { request, result: result.map_err(|error| error.to_string()) });
            }
            Command::EditQueueOccurrence { request, scope, item, before, after, manual } => {
                let api = services_api.clone().or_else(|| accounts.session().map(|sdk| sdk.api.clone()));
                let result = tokio::time::timeout(std::time::Duration::from_secs(20), async {
                    let api = api.ok_or(spotcore::Error::NotAuthenticated)?;
                    let snapshot = api.queues().snapshot().await?;
                    if snapshot.scope.as_ref() != Some(&scope) { return Err(spotcore::Error::Backend("Queue owner changed; refresh before editing".into())); }
                    let row = |(uri, uid)| spotcore::QueueItem { uri, uid };
                    let selected = row(item);
                    if before.is_none() && after.is_none() && manual.is_none() {
                        api.queues().remove(&snapshot,&[selected]).await
                    } else {
                        api.queues().move_items(&snapshot,&[selected],before.map(row),after.map(row),manual).await
                    }
                }).await.unwrap_or(Err(spotcore::Error::Timeout));
                emit(&events, &waker, Event::QueueOccurrenceEdited { request, result: result.map_err(|error| error.to_string()) });
            }
            Command::SaveAccountPlayback { id, native, key } => {
                let active = accounts.active_account().or(playback_account.as_deref()) == Some(id.as_str());
                let result = async {
                    let mut profile = saved_profile(&paths, &id).await?;
                    update_account_playback(&mut profile, native, key)?;
                    accounts.add(profile).await?;
                    if active {
                        event_stream_failed = false;
                        observed_state_floor = None;
                        queue_context = None;
                        emit(&events, &waker, Event::Playback(LocalPlayback::Connecting));
                        emit(&events, &waker, Event::Local(Box::default()));
                        accounts.close().await?;
                        accounts.native_pairing(false);
                        accounts.switch_to(&id).await?;
                        finish_connection!(true, false, false)?;
                    }
                    Ok::<_, spotcore::Error>(())
                }.await;
                if let Err(error) = result {
                    if active { emit(&events, &waker, Event::Playback(LocalPlayback::Failed(error.to_string()))); }
                    emit(&events, &waker, Event::Error(error.to_string()));
                }
                saved_accounts(&accounts, &dirs, &events, &waker).await;
            }
            Command::RemoveAccount(id) => {
                if accounts.active_account() != Some(id.as_str())
                    && let Err(error) = accounts.forget(&id).await {
                        emit(&events, &waker, Event::Error(error.to_string()));
                    }
                saved_accounts(&accounts, &dirs, &events, &waker).await;
            }
            Command::InspectSetupEngines => {
                let events = events.clone();
                let waker = waker.clone();
                tokio::task::spawn_blocking(move || {
                    let requirements = crate::model::SetupRequirements {
                        qt: spotcore::web::host::find_host().is_some(),
                        chromium: spotcore::web::host::find_system_browser().is_some(),
                        widevine: spotcore::web::host::find_widevine().is_some(),
                        native_supported: spotcore::native::SoloistManager::release_url().is_ok(),
                    };
                    emit(&events, &waker, Event::SetupEngines(requirements));
                });
            }
            Command::AddAccountLogin { serial, cookie } => {
                if let Some(cancel) = add_account_cancel.take() { let _ = cancel.send(()); }
                let (cancel, cancelled) = tokio::sync::oneshot::channel();
                add_account_cancel = Some(cancel);
                let known = match accounts.list().await {
                    Ok(saved) => saved.into_iter().map(|account| account.canonical_username).collect::<Vec<_>>(),
                    Err(error) => {
                        emit(&events, &waker, Event::AccountAdded { serial, result: Err(error.to_string()) });
                        continue;
                    }
                };
                let cookie_login = cookie.is_some();
                let authentication = accounts.authenticate_account(cookie);
                let paths = paths.clone();
                let dirs = dirs.clone();
                let events = events.clone();
                let waker = waker.clone();
                tokio::task::spawn_local(async move {
                    let result = tokio::select! {
                        biased;
                        _ = cancelled => None,
                        result = authentication => Some(result.and_then(|account| {
                            if known.contains(&account.canonical_username) {
                                return Err(spotcore::Error::Backend("This account is already saved. Choose it from saved accounts.".into()));
                            }
                            let name = account.display_name.unwrap_or_else(|| account.canonical_username.clone());
                            Ok((account.canonical_username, name))
                        })),
                    };
                    if let Some(result) = result {
                        if let Ok(store) = AccountManager::new(paths) { saved_accounts(&store, &dirs, &events, &waker).await; }
                        emit(&events, &waker, Event::AccountAdded { serial, result: result.map_err(|error| login_error(&error, cookie_login, false)) });
                    }
                });
            }
            Command::CancelAddAccount => {
                if let Some(cancel) = add_account_cancel.take() { let _ = cancel.send(()); }
            }
            Command::SdkLogin | Command::SignIn { .. } => {
                event_stream_failed = false;
                playback_account = None;
                accounts = accounts.browser_role(spotcore::BrowserRole::Services);
                let _activity = activity.track();
                emit(&events, &waker, Event::Auth(AuthStatus::Connecting));
                let Some(authentication) = await_login(accounts.authenticate_account(None), &mut commands, &mut pending).await else { continue; };
                let verified = authentication.is_ok();
                let result = async {
                    let account = authentication?;
                    accounts.prefer_native(false);
                    accounts.switch_to(&account.canonical_username).await?;
                    finish_connection!(false, true)
                }.await;
                if let Err(error) = result {
                    let _ = accounts.close().await;
                    if verified { saved_accounts(&accounts, &dirs, &events, &waker).await; }
                    emit(&events, &waker, Event::Auth(AuthStatus::Failed(login_error(&error, false, verified))));
                }
            }
            Command::CheckForUpdates { manual, source } => {
                let events = events.clone();
                let waker = waker.clone();
                let proxy = proxy.clone();
                tokio::task::spawn_blocking(move || {
                    let result = crate::updates::updater(&proxy)
                        .and_then(|updater| updater.with_source(source).check())
                        .map_err(|error| error.to_string());
                    emit(&events, &waker, Event::UpdateChecked { manual, result });
                });
            }
            Command::InspectUpdate => {
                let events = events.clone();
                let waker = waker.clone();
                let proxy = proxy.clone();
                tokio::task::spawn_blocking(move || {
                    let result = crate::updates::updater(&proxy)
                        .map_err(|error| error.to_string())
                        .and_then(|updater| updater.installation().map_err(|error| error.to_string()));
                    emit(&events, &waker, Event::UpdateSupport(result));
                });
            }
            Command::DownloadUpdate { release, source } => {
                let events = events.clone();
                let waker = waker.clone();
                let proxy = proxy.clone();
                tokio::task::spawn_blocking(move || {
                    let result = crate::updates::updater(&proxy)
                        .and_then(|updater| updater.with_source(source).download(&release, |received, total| {
                            emit(&events, &waker, Event::UpdateProgress { received, total });
                        }))
                        .map(Box::new)
                        .map_err(|error| error.to_string());
                    emit(&events, &waker, Event::UpdateDownloaded(result));
                });
            }
            Command::InstallUpdate { prepared, arguments } => {
                let events = events.clone();
                let waker = waker.clone();
                let proxy = proxy.clone();
                tokio::task::spawn_blocking(move || {
                    let result = crate::updates::updater(&proxy)
                        .and_then(|updater| updater.handoff(*prepared, arguments))
                        .map_err(|error| error.to_string());
                    emit(&events, &waker, Event::UpdateInstalling(result));
                });
            }
            Command::SdkEngine { native, key } | Command::Soloist { enabled: native, key } => {
                event_stream_failed = false;
                accounts = accounts.browser_role(if native {
                    spotcore::BrowserRole::Services
                } else {
                    spotcore::BrowserRole::Playback
                });
                let username = accounts.active_account().or(playback_account.as_deref()).map(str::to_owned);
                let Some(username) = username else {
                    emit(&events, &waker, Event::Playback(LocalPlayback::Failed("Sign in before connecting playback.".into())));
                    continue;
                };
                playback_account = Some(username.clone());
                let stored = async {
                    let mut profile = saved_profile(&paths, &username).await?;
                    update_account_playback(&mut profile, Some(native), key.map(Some))?;
                    if native && profile.soloist.as_ref().and_then(|credentials| credentials.api_key.as_deref()).is_none_or(|key| key.trim().is_empty()) {
                        return Err(spotcore::Error::InvalidInput("No Soloist key is saved. Enter a key before retrying native playback."));
                    }
                    accounts.add(profile).await
                }.await;
                // Confirm key storage before starting a potentially long pairing attempt.
                saved_accounts(&accounts, &dirs, &events, &waker).await;
                let mut result = stored;
                let mut cancelled = false;
                if result.is_ok() {
                    emit(&events, &waker, Event::Playback(LocalPlayback::Connecting));
                    let startup = connect_with_retries(native, async || {
                        let result = async {
                            if native {
                                let manager = spotcore::native::SoloistManager::new(account_paths(&paths, &username).native())
                                    .helper_names(spotcore::HelperNames::for_app("spotdesk").expect("valid static application ID"));
                                if !manager.is_binary_fresh() {
                                    emit(&events, &waker, Event::SoloistDownloading(true));
                                    let downloaded = manager.ensure_binary_with_progress(|received, total| {
                                        emit(&events, &waker, Event::SoloistDownloadProgress { received, total });
                                    }).await;
                                    emit(&events, &waker, Event::SoloistDownloading(false));
                                    downloaded.map_err(|error| spotcore::Error::Backend(error.to_string()))?;
                                }
                            }
                            accounts.prefer_native(native);
                            accounts.native_pairing(native);
                            let (progress, mut stages) = tokio::sync::watch::channel(spotcore::NativeSetupStage::Starting);
                            accounts.native_setup_progress(native.then_some(progress));
                            {
                                let switched = accounts.switch_to(&username);
                                tokio::pin!(switched);
                                loop {
                                    tokio::select! {
                                        result = &mut switched => { result?; break; },
                                        changed = stages.changed(), if native => {
                                            if changed.is_ok() { emit(&events, &waker, Event::NativeSetupStage(*stages.borrow_and_update())); }
                                        }
                                    }
                                }
                            }
                            if native {
                                let sdk = accounts.session().ok_or(spotcore::Error::NotAuthenticated)?;
                                if sdk.api.browser().is_ok() {
                                    accounts.close().await?;
                                    return Err(spotcore::Error::Backend("Native playback could not obtain browser-free Spotify services. Sign in again or use an sp_dc cookie.".into()));
                                }
                                if sdk.playback_mode() != spotcore::PlaybackMode::Native {
                                    return Err(sdk.native_fallback_reason().cloned()
                                        .unwrap_or(spotcore::Error::NativeAuthenticationRequired));
                                }
                            }
                            connected(&mut accounts, &dirs, &events, &waker, ConnectionPurpose::Setup, false, true).await
                        }.await;
                        if result.is_err() {
                            let _ = accounts.close().await;
                        }
                        result
                    });
                    let completed = await_login(startup, &mut commands, &mut pending).await;
                    accounts.native_pairing(false);
                    accounts.native_setup_progress(None);
                    emit(&events, &waker, Event::SoloistDownloading(false));
                    match completed {
                        Some(completed) => result = completed,
                        None => {
                            let _ = accounts.close().await;
                            cancelled = true;
                        }
                    }
                }
                if cancelled { continue; }
                if let Err(error) = result {
                    emit(&events, &waker, Event::SdkEngineStatus {
                        native: accounts.session().is_some_and(|sdk| sdk.playback_mode() == spotcore::PlaybackMode::Native),
                        fallback: None,
                    });
                    emit(&events, &waker, Event::Playback(LocalPlayback::Failed(if native && retry_native_setup(&error, 0) {
                        "Native playback took too long to connect. Try again, or choose Web playback.".into()
                    } else { error.to_string() })));
                }
                saved_accounts(&accounts, &dirs, &events, &waker).await;
            }
            Command::SdkSignIn { cookie } => {
                event_stream_failed = false;
                playback_account = None;
                accounts = accounts.browser_role(spotcore::BrowserRole::Services);
                let _activity = activity.track();
                emit(&events, &waker, Event::Auth(AuthStatus::Connecting));
                let Some(authentication) = await_login(accounts.authenticate_account(Some(cookie)), &mut commands, &mut pending).await else { continue; };
                let verified = authentication.is_ok();
                let result = async {
                    let account = authentication?;
                    accounts.prefer_native(false);
                    accounts.switch_to(&account.canonical_username).await?;
                    finish_connection!(false, true)
                }
                .await;
                if let Err(error) = result {
                    let _ = accounts.close().await;
                    if verified { saved_accounts(&accounts, &dirs, &events, &waker).await; }
                    emit(
                        &events,
                        &waker,
                        Event::Auth(AuthStatus::Failed(login_error(&error, true, verified))),
                    );
                }
            }
            Command::SignOut(account) => {
                if let Some(read) = queue_read.take() { read.abort(); }
                let username = account.or_else(|| accounts.active_account().map(str::to_owned)).or(playback_account.take());
                if let Some(username) = username
                    && let Err(error) = accounts.forget(&username).await {
                        emit(&events, &waker, Event::Error(error.to_string()));
                        saved_accounts(&accounts, &dirs, &events, &waker).await;
                        continue;
                    }
                if let Err(error) = accounts.close().await {
                    emit(&events, &waker, Event::Error(error.to_string()));
                    continue;
                }
                emit(&events, &waker, Event::Auth(AuthStatus::SignedOut));
                emit(&events, &waker, Event::Playback(LocalPlayback::Unavailable));
                saved_accounts(&accounts, &dirs, &events, &waker).await;
            }
            Command::NativeQueuePreview(scope) => {
                if accounts.active_account() == Some(scope.account.as_str())
                    && accounts.session().is_some_and(|sdk| sdk.playback_mode() == spotcore::PlaybackMode::Native)
                {
                    let data = account_paths(&paths, &scope.account).native_data();
                    let events = events.clone();
                    let waker = waker.clone();
                    reads.spawn_local(async move {
                        let preview = crate::native_queue_preview::read(&data, &scope.track).await;
                        emit(&events, &waker, Event::NativeQueuePreview { scope, preview });
                    });
                }
            }
            Command::Api(request) => {
                let api = services_api.clone().or_else(|| accounts.session().map(|sdk| sdk.api.clone()));
                if concurrent_read(&request) && !matches!(request, crate::backend::ApiRequest::Queue { .. })
                    && let Some(api) = api.clone()
                {
                    let account = accounts.active_account().map(str::to_owned).or_else(|| playback_account.clone());
                    service_read(&mut reads, read_permits.clone(), api, request, account, (events.clone(), waker.clone()), activity.clone());
                    continue;
                }
                if let crate::backend::ApiRequest::Queue { seq, device, guest_jam } = request {
                    if let Some(previous) = queue_read.take() { previous.abort(); }
                    let events = events.clone(); let waker = waker.clone(); let activity = activity.clone();
                    let traffic = jam_traffic.clone();
                    queue_read = Some(tokio::task::spawn_local(async move {
                        let _activity = activity.track();
                        let mut traffic = traffic.lock().await;
                        let result = if traffic.remaining(std::time::Instant::now()).is_some() {
                            Ok(None)
                        } else {
                            let result = match api {
                                Some(api) => read_active_queue(&api, device.as_deref(), guest_jam.as_deref(), &mut traffic).await,
                                None => Err(spotcore::Error::NotAuthenticated),
                            };
                            if let Some(retry_after) = traffic.observe(&result) {
                                emit(&events, &waker, Event::JamRateLimited { retry_after });
                                Ok(None)
                            } else {
                                result.map(|queue| queue.map(crate::spotcore::convert_queue)).map_err(crate::spotcore::convert_spotcore_error)
                            }
                        };
                        let response = match result {
                            Ok(Some(queue)) => crate::backend::ApiResponse::Queue { seq, result: Ok(queue) },
                            Ok(None) => crate::backend::ApiResponse::QueueDeferred { seq },
                            Err(error) => crate::backend::ApiResponse::Queue { seq, result: Err(error) },
                        };
                        emit(&events, &waker, Event::Api(Box::new(response)));
                    }));
                    continue;
                }
                let _activity = activity.track();
                let active_account = accounts.active_account().map(str::to_owned);
                if let Some(sdk) = accounts.session_mut() {
                    match dispatch_spotcore_request(sdk, request).await {
                        Some(mut response) => {
                            if let crate::backend::ApiResponse::SavedTracks { account_id, .. } = &mut response {
                                *account_id = active_account;
                            }
                            emit(&events, &waker, Event::Api(Box::new(response)));
                        },
                        None => emit(
                            &events,
                            &waker,
                            Event::Error(
                                "This operation is not supported by the SpotCore adapter yet"
                                    .into(),
                            ),
                        ),
                    }
                } else if let crate::backend::ApiRequest::Remote { action, .. } = &request {
                    emit(&events, &waker, Event::Api(Box::new(crate::backend::ApiResponse::Remote {
                        action: *action, result: Err(crate::api::ApiError::NotSignedIn),
                    })));
                } else if let Some(api) = api {
                    if let Some(response) = crate::spotcore::dispatch_service_request(&api, request).await {
                        emit(&events, &waker, Event::Api(Box::new(response)));
                    } else {
                        emit(&events, &waker, Event::Playback(LocalPlayback::Failed("The playback device is not ready. Retry playback setup.".into())));
                    }
                } else if playback_account.is_some() {
                    emit(&events, &waker, Event::Error("Playback setup has no active session. Retry setup or sign out to log in again.".into()));
                } else {
                    emit(&events, &waker, Event::Auth(AuthStatus::SignedOut));
                }
            }
            Command::Player(command) => {
                if recovery.blocked() && matches!(&command, crate::player::PlayerCommand::Load(_) | crate::player::PlayerCommand::PlayQueueItem { .. } | crate::player::PlayerCommand::SetPlaying(_)) {
                    deferred_play = Some(command);
                    continue;
                }
                if let Some(sdk) = accounts.session_mut() {
                    let result = if recovery.blocked() { Err(spotcore::Error::Disconnected) } else {
                    let state_api = sdk.api.clone();
                    let observe_web = sdk.playback_mode() == spotcore::PlaybackMode::Web && state_api.browser().is_ok();
                    let operation = async {
                        if needs_local_activation(&command) {
                            sdk.activate_local().await?;
                        }
                        if matches!(command, crate::player::PlayerCommand::Transfer) {
                            match owned_device(sdk).await {
                                Ok(Some(id)) => sdk.devices().transfer(&id, true).await.map(|_| ()),
                                Ok(None) => Err(spotcore::Error::Disconnected),
                                Err(error) => Err(error),
                            }
                        } else {
                            dispatch_player_command(sdk, &command).await
                        }
                    };
                    tokio::pin!(operation);
                    let mut observation = Box::pin(observe_web_player(&state_api, observe_web));
                    let mut commands_closed = false;
                    let result = loop {
                        tokio::select! {
                            result = &mut operation => break result,
                            snapshot = &mut observation => {
                                if let Some(snapshot) = snapshot
                                    && !snapshot_precedes(snapshot.timestamp_ms, observed_state_floor) {
                                        observed_state_floor = snapshot.timestamp_ms;
                                        let context = (snapshot.context_uri.clone(), snapshot.shuffle, snapshot.repeat);
                                        if queue_context.as_ref() != Some(&context) {
                                            queue_context = Some(context);
                                            emit(&events, &waker, Event::QueueChanged);
                                        }
                                        emit(&events, &waker, Event::Local(Box::new(convert_player_snapshot_to_local_state(&snapshot))));
                                        emit(&events, &waker, Event::RemoteChanged);
                                    }
                                observation.set(observe_web_player(&state_api, observe_web));
                            }
                            next = commands.recv(), if !commands_closed => {
                                match next {
                                    Some(Command::Api(request)) if concurrent_read(&request) && !matches!(request, crate::backend::ApiRequest::Queue { .. }) => {
                                        let api = services_api.clone().unwrap_or_else(|| state_api.clone());
                                        service_read(&mut reads, read_permits.clone(), api, request, playback_account.clone(), (events.clone(), waker.clone()), activity.clone());
                                    }
                                    Some(command) => enqueue_playback_command(&mut pending, command),
                                    None => commands_closed = true,
                                }
                            }
                        }
                    };
                    // Drop buffered pre-command pushes behind a fresh local observation.
                    if observe_web
                        && let Ok(Ok(Some(snapshot))) = tokio::time::timeout(std::time::Duration::from_secs(1), state_api.local_playback_state()).await
                            && !snapshot_precedes(snapshot.timestamp_ms, observed_state_floor) {
                                observed_state_floor = snapshot.timestamp_ms;
                                emit(&events, &waker, Event::Local(Box::new(convert_player_snapshot_to_local_state(&snapshot))));
                                emit(&events, &waker, Event::RemoteChanged);
                            }
                    if observe_web && log::log_enabled!(log::Level::Debug) {
                        use crate::player::PlayerCommand;
                        let label = match &command {
                            PlayerCommand::Load(_) => Some("load"),
                            PlayerCommand::SetPlaying(true) => Some("resume"),
                            PlayerCommand::Next => Some("next"),
                            PlayerCommand::Previous => Some("previous"),
                            _ => None,
                        };
                        if let Some(label) = label {
                            let media_api = state_api.clone();
                            tokio::spawn(async move {
                                let state = tokio::time::timeout(
                                    std::time::Duration::from_secs(1),
                                    media_api.call("media.state", serde_json::json!({})),
                                ).await;
                                if let Ok(Ok(state)) = state {
                                    log::debug!("Web audio after {label}: {state}");
                                }
                            });
                        }
                    }
                    result
                    };
                    if matches!(result, Err(spotcore::Error::Unsupported)) {
                        log::warn!("Playback control was rejected; refreshing player state and restrictions");
                        match tokio::time::timeout(std::time::Duration::from_secs(5), sdk.refresh_state()).await {
                            Ok(Ok(snapshot)) => {
                                if let Some(snapshot) = snapshot
                                    && snapshot.device_name.as_deref().is_none_or(|name| name == device_name) {
                                    observed_state_floor = snapshot.timestamp_ms;
                                    emit(&events, &waker, Event::Local(Box::new(convert_player_snapshot_to_local_state(&snapshot))));
                                }
                                emit(&events, &waker, Event::RemoteChanged);
                            }
                            _ => { begin_recovery!("could not resynchronize after a rejected playback control"); }
                        }
                    }
                    let connection_lost = result.as_ref().err().is_some_and(lost_player_connection);
                    if connection_lost { begin_recovery!(result.as_ref().unwrap_err()); }
                    let result = if connection_lost {
                        Err(spotcore::Error::Backend("Playback is reconnecting. Try again when it’s ready.".into()))
                    } else { result };
                    let succeeded = result.is_ok();
                    let queue_write = match &command {
                        crate::player::PlayerCommand::ReplaceQueue(uris) => Some(uris.clone()),
                        crate::player::PlayerCommand::ClearQueue => Some(Vec::new()),
                        _ => None,
                    };
                    let mode_request = match &command {
                        crate::player::PlayerCommand::SetShuffle { request, .. }
                        | crate::player::PlayerCommand::SetRepeat { request, .. } => Some(*request),
                        _ => None,
                    };
                    if let Some(request) = mode_request {
                        emit(&events, &waker, Event::PlaybackModeWritten {
                            request, result: result.map_err(crate::spotcore::convert_spotcore_error),
                        });
                    } else if let Some(uris) = queue_write {
                        emit(&events, &waker, Event::ManualQueueWritten { uris, result: result.map_err(|error| error.to_string()) });
                    } else if let crate::player::PlayerCommand::AddToQueue(uri) = &command {
                        emit(&events, &waker, Event::QueueAppendWritten { uri: uri.clone(), result: result.map_err(|error| error.to_string()) });
                    } else if let Err(error) = result && !connection_lost {
                        let event = if matches!(error, spotcore::Error::Unsupported) {
                            Event::UnsupportedPlaybackControl(command.clone())
                        } else {
                            Event::Error(error.to_string())
                        };
                        emit(&events, &waker, event);
                    }
                    if (succeeded || matches!(command, crate::player::PlayerCommand::Load(_))) && matches!(command, crate::player::PlayerCommand::Load(_) | crate::player::PlayerCommand::PlayQueueItem { .. } | crate::player::PlayerCommand::Next | crate::player::PlayerCommand::Previous | crate::player::PlayerCommand::ReplaceQueue(_) | crate::player::PlayerCommand::ClearQueue | crate::player::PlayerCommand::AddToQueue(_) | crate::player::PlayerCommand::Shuffle(_) | crate::player::PlayerCommand::SmartShuffle | crate::player::PlayerCommand::SetShuffle { .. }) {
                        emit(&events, &waker, Event::QueueChanged);
                    }
                } else {
                    if let crate::player::PlayerCommand::SetShuffle { request, .. }
                        | crate::player::PlayerCommand::SetRepeat { request, .. } = &command
                    {
                        emit(&events, &waker, Event::PlaybackModeWritten { request: *request, result: Err(crate::api::ApiError::NotSignedIn) });
                    }
                    let uris = match command {
                        crate::player::PlayerCommand::ReplaceQueue(uris) => Some(uris),
                        crate::player::PlayerCommand::ClearQueue => Some(Vec::new()),
                        _ => None,
                    };
                    if let Some(uris) = uris {
                        emit(&events, &waker, Event::ManualQueueWritten { uris, result: Err("The playback session is not connected".into()) });
                    }
                }
            }
            Command::AuthorizePlayback => {
                if accounts.session().is_some() { let _ = finish_connection!(true, false); }
            }
            Command::Jam { action, serial, session_id, known_join_token: _, local_device_id } => {
                let api = services_api.clone().or_else(|| accounts.session().map(|sdk| sdk.api.clone()));
                let events = events.clone();
                let waker = waker.clone();
                let traffic = jam_traffic.clone();
                reads.spawn_local(async move {
                    let mut traffic = traffic.lock().await;
                    if traffic.remaining(std::time::Instant::now()).is_some() {
                        emit(&events, &waker, Event::Jam { action, serial, result: Err("Spotify is limiting Jam requests. Try again shortly.".into()) });
                        return;
                    }
                    let result = async {
                        let api = api.ok_or(spotcore::Error::NotAuthenticated)?;
                        let jam = api.jam();
                        let mut join_token = None;
                        match &action {
                            crate::model::JamAction::RemoveMember(member) => {
                                let current = jam.session().await?;
                                let current = current.get("session").unwrap_or(&current);
                                if !crate::model::jam_can_remove(current, member) {
                                    return Err(spotcore::Error::InvalidInput("only the host can remove another current Jam member"));
                                }
                                jam.remove_member(&format!("spotify:user:{member}")).await?;
                            }
                            crate::model::JamAction::Start | crate::model::JamAction::StartFrom(_) => {
                                if let crate::model::JamAction::StartFrom(uri) = &action {
                                    tokio::time::timeout(std::time::Duration::from_secs(8), async {
                                        loop {
                                            if let Some(state) = api.devices().playback_state().await?
                                                && (state.context_uri.as_deref() == Some(uri.as_str())
                                                    || state.track.as_ref().is_some_and(|track| &track.uri == uri))
                                                && state.state == spotcore::PlaybackState::Playing
                                            { break Ok::<_, spotcore::Error>(()); }
                                            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                                        }
                                    }).await.map_err(|_| spotcore::Error::Backend("Playback did not start. Jam was not created.".into()))??;
                                }
                                let started = jam.start_session().await?;
                                join_token = started.join_token().map(str::to_owned);
                            }
                            crate::model::JamAction::End | crate::model::JamAction::Leave => {
                                let id = session_id.as_deref().ok_or(spotcore::Error::InvalidInput("No Jam session is selected"))?;
                                if matches!(&action, crate::model::JamAction::End) {
                                    jam.end_session(id).await?;
                                } else {
                                    jam.leave_session(id).await?;
                                }
                                return Ok((serde_json::Value::Null, None));
                            }
                            crate::model::JamAction::Preview(token) => {
                                let info = jam.session_info(token).await?;
                                // Field names only: the body carries the invite token.
                                log::debug!(
                                    "Jam invite preview fields: {:?}",
                                    info.as_object().map(|body| body.keys().collect::<Vec<_>>())
                                );
                                return Ok((info, None));
                            }
                            crate::model::JamAction::Join { token, listen_on_device } => {
                                if *listen_on_device {
                                    let receiver = local_device_id.as_deref().ok_or(spotcore::Error::InvalidInput("SpotDesk receiver is not ready"))?;
                                    api.bind_local_receiver(receiver)?;
                                }
                                let target = if *listen_on_device { spotcore::ListenOn::ThisDevice } else { spotcore::ListenOn::Host };
                                let session = jam.join_on(token, target).await?
                                    .ok_or_else(|| spotcore::Error::Backend("Spotify has not confirmed Jam membership".into()))?;
                                return Ok((session.raw, None));
                            }
                            crate::model::JamAction::QueueOnly(value) => { jam.set_queue_only(*value).await?; }
                            crate::model::JamAction::VolumeControl(value) => { jam.set_participant_volume_control(*value).await?; }
                            _ => {}
                        }
                        let mut session = jam.session().await?;
                        // Keep the token this account's own invite carries, so
                        // its link is recognized after the session is refetched.
                        if let Some(token) = join_token
                            && session.is_object()
                            && !session.as_object().is_some_and(|body| {
                                body.contains_key("join_session_token")
                                    || body.contains_key("joinSessionToken")
                            })
                        {
                            session["join_session_token"] = serde_json::json!(token);
                        }
                        // Field names only: the body carries the invite token.
                        log::debug!(
                            "Jam session fields: {:?}",
                            session.as_object().map(|body| body.keys().collect::<Vec<_>>())
                        );
                        // Keep the switch the host just moved, whatever the
                        // refetched session still says.
                        if let crate::model::JamAction::QueueOnly(value) = action
                            && session.is_object() { session["queue_only_mode"] = serde_json::json!(value); }
                        if let crate::model::JamAction::VolumeControl(value) = action
                            && session.is_object() {
                            session["participantVolumeControl"] =
                                serde_json::json!(if value { "ENABLED" } else { "DISABLED" });
                        }
                        let invite = if action == crate::model::JamAction::Invite {
                            if let Some(id) = session["session_id"].as_str() {
                                Some(jam.invitation_url(id).await?)
                            } else { None }
                        } else { None };
                        Ok::<_, spotcore::Error>((session, invite))
                    };
                    let result = tokio::time::timeout(std::time::Duration::from_secs(30), result).await
                        .unwrap_or(Err(spotcore::Error::Timeout));
                    let limited = if let Some(retry_after) = traffic.observe(&result) {
                        emit(&events, &waker, Event::JamRateLimited { retry_after });
                        true
                    } else { false };
                    let result = result.map_err(|error| if limited {
                        "Spotify is limiting Jam requests. Try again shortly.".into()
                    } else { error.to_string() });
                    emit(&events, &waker, Event::Jam { action, serial, result });
                });
            }
            Command::PreviewBlend { id, account, serial } => {
                let api = services_api.clone().or_else(|| accounts.session().map(|sdk| sdk.api.clone()));
                let events = events.clone();
                let waker = waker.clone();
                reads.spawn_local(async move {
                    let result = tokio::time::timeout(std::time::Duration::from_secs(15), async {
                        let api = api.ok_or(spotcore::Error::NotAuthenticated)?;
                        api.blends().invitation(&id).await
                    }).await.map_err(|_| "timeout".to_owned())
                        .and_then(|result| result.map_err(|_| "unavailable".to_owned()))
                        .map(|value| crate::link::blend_preview(&value, &account));
                    emit(&events, &waker, Event::BlendPreview { serial, account, result });
                });
            }
            Command::JoinInvitation { invitation, serial } => {
                let api = services_api.clone().or_else(|| accounts.session().map(|sdk| sdk.api.clone()));
                let events = events.clone();
                let waker = waker.clone();
                reads.spawn_local(async move {
                    let result = async {
                        let api = api.ok_or(spotcore::Error::NotAuthenticated)?;
                        match invitation {
                            crate::link::Invitation::Blend { id } => {
                                let preview = api.blends().invitation(&id).await?;
                                let joined = api.blends().join(&id).await?;
                                Ok(crate::link::invitation_playlist(&joined)
                                    .or_else(|| crate::link::invitation_playlist(&preview)))
                            }
                            crate::link::Invitation::Collaboration { uri, token } => {
                                api.playlists().join(&uri, &token).await?;
                                Ok(Some(uri))
                            }
                        }
                    };
                    let result = tokio::time::timeout(std::time::Duration::from_secs(30), result).await
                        .map_err(|_| "timeout".to_owned())
                        .and_then(|result: Result<Option<String>, spotcore::Error>| result.map_err(|_| "rejected".to_owned()));
                    emit(&events, &waker, Event::InvitationJoined { serial, result });
                });
            }
            Command::ResolveSpotifyLink { url, serial } => {
                let events = events.clone();
                let waker = waker.clone();
                let proxy = proxy.clone();
                reads.spawn_local(async move {
                    let result = resolve_spotify_link(&proxy, &url).await;
                    emit(&events, &waker, Event::SpotifyLinkResolved { serial, result });
                });
            }
            Command::Rootlist { generation } => {
                let api = services_api.as_ref().or_else(|| accounts.session().map(|sdk| &sdk.api));
                let result = match api {
                    Some(api) => api
                        .library()
                        .folders()
                        .await
                        .map(crate::spotcore::rootlist)
                        .map_err(|error| error.to_string()),
                    None => Err("Sign in first".into()),
                };
                emit(&events, &waker, Event::Rootlist { generation, result });
            }
            Command::Radio { seed, generation } => {
                let api = services_api.clone().or_else(|| accounts.session().map(|sdk| sdk.api.clone()));
                let events = events.clone();
                let waker = waker.clone();
                let permits = read_permits.clone();
                let activity = activity.clone();
                reads.spawn_local(async move {
                    let _permit = permits.acquire_owned().await.ok();
                    let _activity = activity.track();
                let result = async {
                    let api = api.ok_or(spotcore::Error::NotAuthenticated)?;
                    let rows = api.extras().radio_tracks(&seed, 50).await?;
                    let mut by_uri: std::collections::HashMap<_, _> = rows.iter().map(|row| (row.uri.clone(), row.clone())).collect();
                    let station = crate::util::station_uri(&seed).unwrap_or_else(|| seed.clone());
                    let uris = crate::session_reads::seed_first(&station, rows.into_iter().map(|row| row.uri).collect());
                    if let Some(uri) = uris.first().filter(|uri| !by_uri.contains_key(*uri))
                        && let Ok(track) = api.catalog().track(uri).await {
                        by_uri.insert(uri.clone(), track);
                    }
                    Ok::<_, spotcore::Error>(uris.into_iter().filter_map(|uri| by_uri.remove(&uri)).map(crate::spotcore::convert_media_item_to_track).collect())
                }.await.map_err(|error| error.to_string());
                emit(&events, &waker, Event::Radio { seed, generation, result });
                });
            }
            Command::PlayCounts { uri, generation } => {
                let result = match accounts.session() {
                    Some(sdk) => crate::spotcore::page_metadata(sdk, &uri).await,
                    None => Err("Sign in first".into()),
                };
                emit(&events, &waker, Event::PlayCounts { uri, generation, result });
            }
            Command::AlbumTypes(uris) => {
                for uri in uris {
                    let result = match accounts.session() {
                        Some(sdk) => sdk.catalog().album_info(&uri).await.map_err(|e| e.to_string()).and_then(|info| info.album_type.map(|kind| kind.eq_ignore_ascii_case("EP")).ok_or_else(|| "Spotify did not report the album type".into())),
                        None => Err("Sign in first".into()),
                    };
                    emit(&events, &waker, Event::AlbumType { uri, result });
                }
            }
            Command::AudiobookShows(uris) => {
                let mut books = Vec::new();
                if let Some(sdk) = accounts.session() {
                    for uri in uris {
                        match sdk.podcasts().show_info(&uri).await {
                            Ok(info) if info.raw["__typename"] == "Audiobook" || info.raw["isAudiobook"] == true => books.push(uri),
                            Ok(_) => {},
                            Err(error) => log::debug!("Audiobook metadata unavailable: {error}"),
                        }
                    }
                }
                emit(&events, &waker, Event::AudiobookShows(books));
            }
            Command::Accent { url } => {
                let art = art.clone(); let events = events.clone(); let waker = waker.clone();
                tokio::task::spawn_local(async move {
                    let palette = match art.fetch(&url).await {
                        Ok(bytes) => tokio::task::spawn_blocking(move || crate::images::art_palette(&bytes)).await.unwrap_or_default(),
                        Err(error) => { log::debug!("Artwork palette unavailable: {error}"); Vec::new() }
                    };
                    emit(&events, &waker, Event::Accent { url, color: palette.first().copied().unwrap_or([128,128,128]), palette });
                });
            }
            Command::OpenThemesFolder => {
                let directory = dirs.config.join("themes"); let events = events.clone(); let waker = waker.clone();
                tokio::task::spawn_blocking(move || {
                    if let Err(error) = std::fs::create_dir_all(&directory).and_then(|()| crate::opener::open(&directory)) {
                        emit(&events, &waker, Event::Error(format!("Couldn't open the themes folder: {error}")));
                    }
                });
            }
            Command::RestartEngine(config) => {
                event_stream_failed = false;
                device_name = config.device_name;
                accounts = accounts.device_name(device_name.clone());
                emit(&events, &waker, Event::Playback(LocalPlayback::Connecting));
                let restoring = accounts.session().is_none();
                if restoring { emit(&events, &waker, Event::Auth(AuthStatus::Connecting)); }
                let result = async {
                    let username = match accounts.active_account().or(playback_account.as_deref()) {
                        Some(username) => username.to_owned(),
                        None => accounts.list().await?.first().ok_or(spotcore::Error::NotAuthenticated)?.canonical_username.clone(),
                    };
                    playback_account = Some(username.clone());
                    accounts.switch_to(&username).await?;
                    finish_connection!(true, true)
                }.await;
                if let Err(error) = result {
                    if restoring { emit(&events, &waker, Event::Auth(AuthStatus::Failed(error.to_string()))); }
                    else { emit(&events, &waker, Event::Playback(LocalPlayback::Failed(error.to_string()))); }
                }
            }
            Command::Reconnect => {
                if !recovery.active {
                    recovery = PlaybackRecovery::default();
                    recovery.begin();
                    emit(&events, &waker, Event::Playback(LocalPlayback::Connecting));
                }
                recovery.next = None;
                event_stream_failed = true;
                pending.retain(|command| !matches!(command, Command::Reconnect));
                let operation = async {
                    let username = accounts.active_account().or(playback_account.as_deref()).ok_or(spotcore::Error::NotAuthenticated)?.to_owned();
                    playback_account = Some(username.clone());
                    if !rebuild_player {
                        let existing = tokio::time::timeout(std::time::Duration::from_secs(12), async {
                            accounts.session_mut().ok_or(spotcore::Error::Disconnected)?.refresh_state().await?;
                            connected(&mut accounts, &dirs, &events, &waker, ConnectionPurpose::Recovery, false, false).await
                        }).await;
                        if matches!(existing, Ok(Ok(()))) { return Ok(()); }
                    }
                    rebuild_player = true;
                    log::warn!("Rebuilding the owned playback session");
                    accounts.native_pairing(false);
                    // Launch and receiver registration have separate deadlines so a slow
                    // launch does not use the time allotted for the readiness check.
                    tokio::time::timeout(
                        std::time::Duration::from_secs(60),
                        accounts.switch_to(&username),
                    )
                    .await
                    .map_err(|_| {
                        log::warn!("The owned playback session did not launch within 60 seconds");
                        spotcore::Error::Timeout
                    })??;
                    connected(&mut accounts, &dirs, &events, &waker, ConnectionPurpose::RebuiltRecovery, false, false).await
                };
                let Some(result) = await_login(operation, &mut commands, &mut pending).await else { continue; };
                match result {
                    Ok(()) => {
                        ad_health = WebAdHealth::default();
                        rebuild_player = false;

                        recovery = PlaybackRecovery::default();
                        pending.retain(|command| !matches!(command, Command::Reconnect));
                        event_stream_failed = false;
                        queue_context = None;
                        observed_state_floor = accounts.session().and_then(|sdk| sdk.state()).and_then(|snapshot| snapshot.timestamp_ms);
                        health_at = tokio::time::Instant::now() + std::time::Duration::from_secs(15);
                        if let Some(command) = deferred_play.take() { pending.push_front(Command::Player(command)); }
                    }
                    Err(error) => {
                        log::warn!("Playback recovery attempt failed: {error}");
                        if !recovery.failed() {
                            emit(&events, &waker, Event::Playback(LocalPlayback::Failed("Couldn’t reconnect playback. Check your connection and try again.".into())));
                        }
                    }
                }
            }
            Command::CheckPlaylistCover { id, request, cover, images } => {
                let art = art.clone(); let events = events.clone(); let waker = waker.clone();
                tokio::task::spawn_local(async move {
                    let result = async {
                        let url = crate::api::models::pick_image(&images, u32::MAX).ok_or("No playlist artwork yet.")?;
                        let bytes = art.fetch(url).await?;
                        tokio::task::spawn_blocking(move || cover.matches_remote(&bytes)).await.map_err(|error| error.to_string())?
                    }.await;
                    emit(&events, &waker, Event::PlaylistCoverChecked { id, request, images, result });
                });
            }
            Command::ActivateReceiver(receiver) => {
                let result = async {
                    let sdk = accounts.session().ok_or(spotcore::Error::NotAuthenticated)?;
                    let id = receiver.device_id.as_deref().ok_or(spotcore::Error::InvalidInput("Select this receiver in Spotify once before transferring to it"))?;
                    let devices = sdk.devices().list().await?;
                    if !devices.iter().any(|device| device.id == id) { return Err(spotcore::Error::InvalidInput("Receiver is not registered to this Spotify account; select it in Spotify first")); }
                    sdk.devices().transfer(id, false).await?;
                    Ok(())
                }.await.map_err(|error| error.to_string());
                emit(&events, &waker, Event::ReceiverActivated { name: receiver.name, result });
            }
            Command::ConfigurePersonalWebApp(_) => {
                emit(&events, &waker, Event::WebApp { client_id: None });
                emit(&events, &waker, Event::Error("SpotCore manages Spotify sign-in. Personal Web API app registration is no longer used.".into()));
            }
            Command::ClearAudioCache => emit(&events, &waker, Event::AudioCacheCleared(Err(crate::storage::ClearAudioError::Failed("Audio cache ownership belongs to SpotCore; the old in-process cache control is unavailable.".into())))),
            Command::ChooseLocalFilesFolder { selected } => {
                drop(selected);
                emit(&events, &waker, Event::LocalFilesFolderChosen(None));
                emit(&events, &waker, Event::Error("Local-file playback is not provided by SpotCore.".into()));
            }
            Command::ScanLocalFiles(folder) => {
                emit(&events, &waker, Event::LocalFiles { folder, uris: Default::default() });
            }
            Command::DiscoverReceivers => {
                let result = match accounts.session() {
                    Some(sdk) => sdk.devices().list().await.map(|devices| devices.into_iter().map(crate::spotcore::convert_device).collect()).map_err(crate::spotcore::convert_spotcore_error),
                    None => Err(crate::api::ApiError::Network("Sign in first".into())),
                };
                emit(&events, &waker, Event::Api(Box::new(crate::backend::ApiResponse::Devices(result))));
                emit(&events, &waker, Event::Receivers(Vec::new()));
            }
            Command::ListOutputDevices => emit(&events, &waker, Event::OutputDevices(Err("Audio output selection has been removed; use system sound settings".into()))),
            Command::UserNames(ids) => {
                for id in ids {
                    let profile = match accounts.session() {
                        Some(sdk) => sdk.users().profile(&format!("spotify:user:{id}")).await.ok(),
                        None => None,
                    };
                    let name = profile.as_ref().and_then(|value| value.get("name").or_else(|| value.get("display_name"))).and_then(|value| value.as_str()).map(str::to_owned);
                    let image = profile.as_ref().and_then(crate::profiles::image);
                    emit(&events, &waker, Event::UserName { id, name, image });
                }
            }
            Command::FriendActivity(generation) => {
                let result = match accounts.session() {
                    Some(sdk) => sdk.users().friend_activity().await.map_err(|error| error.to_string()).and_then(|body| crate::session_reads::friends_from_json(&body)),
                    None => Err("Sign in first".into()),
                };
                emit(&events, &waker, Event::FriendActivity { generation, result });
            }
            Command::PlaylistHeaders(ids) => {
                if let Some(sdk) = accounts.session() {
                    for id in ids {
                        if let Ok(info) = sdk.playlists().playlist_info(&format!("spotify:playlist:{id}")).await {
                            emit(&events, &waker, Event::PlaylistHeader(Box::new(crate::spotcore::convert_playlist_info_to_playlist(info, &id))));
                        }
                    }
                }
            }
            Command::RemovePlaylistRows { playlist_id, rows } => {
                let result = match accounts.session() {
                    Some(sdk) => crate::spotcore::remove_playlist_rows(&sdk.api, &playlist_id, &rows).await,
                    None => Err(spotcore::Error::NotAuthenticated),
                };
                emit(&events, &waker, Event::Api(Box::new(crate::backend::ApiResponse::PlaylistItemsChanged {
                    id: playlist_id, message: "Removed from playlist".into(),
                    result: result.map(|_| None).map_err(crate::spotcore::convert_spotcore_error),
                })));
            }
            Command::Prerelease { uri, generation } => {
                let result = match accounts.session() {
                    Some(sdk) => crate::spotcore::prerelease(sdk, &uri).await,
                    None => Err("Sign in first".into()),
                };
                emit(&events, &waker, Event::Prerelease { uri, generation, result });
            }
            Command::SetPrereleaseSaved { uri, saved, generation } => {
                let result = async {
                    if !uri.starts_with("spotify:album:") { return Err(spotcore::Error::InvalidInput("Pre-save requires the resolved album URI")); }
                    let sdk = accounts.session().ok_or(spotcore::Error::NotAuthenticated)?;
                    if saved { sdk.library().add(std::slice::from_ref(&uri)).await?; } else { sdk.library().remove(std::slice::from_ref(&uri)).await?; }
                    if sdk.library().contains(std::slice::from_ref(&uri)).await? != vec![saved] { return Err(spotcore::Error::Backend("Spotify has not confirmed the pre-save change. Refresh before retrying.".into())); }
                    Ok(())
                }.await.map_err(|e| e.to_string());
                emit(&events, &waker, Event::PrereleaseSaved { uri, saved, generation, result });
            }
            Command::Equalizer { change, serial } => {
                let result = tokio::time::timeout(std::time::Duration::from_secs(10), async {
                    let sdk = accounts.session().ok_or(spotcore::Error::NotAuthenticated)?;
                    if sdk.playback_mode() != spotcore::PlaybackMode::Native { return Err(spotcore::Error::Unsupported); }
                    let device = sdk.local_device().await?.ok_or(spotcore::Error::Disconnected)?;
                    let settings = match change {
                        crate::model::EqualizerChange::Enabled(enabled) => sdk.api.devices().set_equalizer_enabled(&device, enabled).await?,
                        crate::model::EqualizerChange::Read => sdk.api.devices().equalizer(&device).await?,
                        crate::model::EqualizerChange::Gains(gains) => sdk.api.devices().set_equalizer_gains(&device, gains).await?,
                        crate::model::EqualizerChange::Preset(preset) => sdk.api.devices().set_equalizer_preset(&device, preset).await?,
                    };
                    Ok(crate::model::EqualizerInfo { enabled: settings.enabled, gains: settings.gains })
                }).await.map_err(|_| "Equalizer request timed out".to_owned())
                    .and_then(|result| result.map_err(|error| error.to_string()));
                emit(&events, &waker, Event::Equalizer { serial, result });
            }
            Command::StreamingQuality { quality, serial } => {
                let result = tokio::time::timeout(std::time::Duration::from_secs(10), async {
                    let sdk = accounts.session_mut().ok_or(spotcore::Error::NotAuthenticated)?;
                    let available = if sdk.playback_mode() == spotcore::PlaybackMode::Native {
                        let device = sdk.local_device().await?.ok_or(spotcore::Error::Disconnected)?;
                        Some(sdk.api.devices().audio_quality_options(&device).await?)
                    } else { None };
                    if let Some(quality) = quality {
                        if available.as_ref().is_some_and(|options| !options.contains(&quality)) {
                            return Err(spotcore::Error::Unsupported);
                        }
                        sdk.set_quality(quality).await?;
                    }
                    let report = sdk.quality_report().await?;
                    if let Some(requested) = quality && report.quality != Some(requested) {
                        return Err(spotcore::Error::Backend("Spotify has not confirmed the quality change. Refresh before retrying.".into()));
                    }
                    let audio = if sdk.playback_mode() == spotcore::PlaybackMode::Web {
                        sdk.audio_info().await.ok()
                    } else { None };
                    let bitrate_bps = audio.as_ref().map(|info| info.bitrate).filter(|rate| *rate > 0);
                    let sample_rate_hz = audio.and_then(|info| info.sample_rate_hz).filter(|rate| *rate > 0);
                    Ok(crate::model::StreamingQualityInfo { available, reported: report.quality, lossless: report.lossless_available, bitrate_bps, sample_rate_hz })
                }).await.map_err(|_| "Quality request timed out".to_owned())
                    .and_then(|result| result.map_err(|error| error.to_string()));
                emit(&events, &waker, Event::StreamingQuality { serial, result });
            }
            Command::Autostart(request) => {
                let registration = crate::backend::autostart().hidden_argument("--start-hidden");
                let result = match request {
                    crate::backend::AutostartRequest::Read => Ok(registration.state()),
                    crate::backend::AutostartRequest::Set(start) => registration.set(start).map_err(|error| error.to_string()),
                };
                emit(&events, &waker, Event::Autostart { request, result });
            }
            Command::ApplyProxy { request, config } => emit(&events, &waker, Event::ProxyApplied { request, config, result: Err("Custom Spotify proxy settings need SDK proxy support; no change was applied".into()) }),
            Command::ChoosePlaylistCover { id, request, selected } => {
                let result = match selected.await {
                    Some(file) => {
                        let bytes = file.read().await;
                        if id.starts_with("profile:") {
                            crate::playlist_cover::prepare_profile(&bytes).map(Some)
                        } else {
                            crate::playlist_cover::prepare(&bytes).map(Some)
                        }
                    },
                    None => Ok(None),
                };
                emit(&events, &waker, Event::PlaylistCoverChosen { id, request, result });
            }
            Command::ChapterMarkers { uri, serial } => {
                let api = services_api
                    .clone()
                    .or_else(|| accounts.session().map(|sdk| sdk.api.clone()));
                let events = events.clone();
                let waker = waker.clone();
                let permits = read_permits.clone();
                let activity = activity.clone();
                reads.spawn_local(async move {
                    let _permit = permits.acquire_owned().await.ok();
                    let _activity = activity.track();
                    let result = async {
                        let api = api.ok_or(spotcore::Error::NotAuthenticated)?;
                        let chapters = api.extras().chapter_markers(&uri).await?;
                        Ok::<_, spotcore::Error>(chapters.markers)
                    };
                    let result = tokio::time::timeout(std::time::Duration::from_secs(20), result)
                        .await.map_err(|_| "Chapter markers timed out".to_owned())
                        .and_then(|result| result.map_err(|error| error.to_string()));
                    emit(&events, &waker, Event::ChapterMarkers { uri, serial, result });
                });
            }
            Command::Lyrics(request) => {
                let api = services_api.clone().or_else(|| accounts.session().map(|sdk| sdk.api.clone()));
                let events = events.clone();
                let waker = waker.clone();
                reads.spawn_local(async move {
                    let result = match api {
                        Some(api) => match tokio::time::timeout(std::time::Duration::from_secs(10), api.extras().lyrics(&request.uri)).await {
                            Ok(Ok(body)) => Ok(crate::lyrics::from_spotify(&body)),
                            Ok(Err(spotcore::Error::Http { status: 404, .. })) | Err(_) => Ok(None),
                            Ok(Err(error)) => Err(error.to_string()),
                        },
                        None => Err("Sign in first".into()),
                    };
                    emit(&events, &waker, Event::Lyrics { uri: request.uri, result });
                });
            }
            Command::LoadPlaylistCache { id, generation } => {
                let account_id = accounts.active_account().unwrap_or_default().to_owned();
                let cache = if account_id.is_empty() { None } else { crate::spotcore::cache::load(dirs.account_playlist_cache_dir(&account_id).join(format!("{id}.json"))).await };
                emit(&events, &waker, Event::PlaylistCache { account_id, id, generation, cache });
            }
            Command::StorePlaylistCache { id, generation, snapshot, rows, total, next_offset } => {
                let account_id = accounts.active_account().unwrap_or_default().to_owned();
                let result = if account_id.is_empty() { Err(std::io::Error::other("No verified account")) } else {
                    crate::spotcore::cache::store(dirs.account_playlist_cache_dir(&account_id).join(format!("{id}.json")), snapshot.clone(), rows, total, next_offset).await
                };
                if let Err(error) = &result { log::warn!("Playlist cache write failed: {error}"); }
                emit(&events, &waker, Event::PlaylistCacheStored { account_id, id, generation, snapshot, success:result.is_ok() });
            }
            Command::LoadLikedSongsCache { generation } => {
                let account_id = accounts.active_account().unwrap_or_default().to_owned();
                let cache = if account_id.is_empty() { None } else { crate::liked::read(&dirs.liked_songs_cache_file(&account_id), &account_id).await };
                emit(&events, &waker, Event::LikedSongsCache { account_id, generation, cache });
            }
            Command::StoreLikedSongsCache(cache) => {
                if accounts.active_account().is_some_and(|account| cache.valid_for(account))
                    && let Err(error) = crate::liked::write(&dirs.liked_songs_cache_file(&cache.account_id), &cache).await { log::warn!("Liked songs cache write failed: {error}"); }
            }
            Command::LoadAccountCaches { generation } => {
                let account_id = accounts.active_account().unwrap_or_default().to_owned();
                let (playlists, home) = if account_id.is_empty() { (None,None) } else {
                    let library_path = dirs.library_cache_file(&account_id);
                    let home_path = dirs.home_cache_file(&account_id);
                    tokio::join!(crate::account_cache::read(&library_path, &account_id), crate::account_cache::read(&home_path, &account_id))
                };
                emit(&events, &waker, Event::AccountCaches { account_id, generation, playlists, home });
            }
            Command::StoreLibraryCache(cache) => {
                if accounts.active_account() == Some(cache.account_id.as_str())
                    && let Err(error) = crate::account_cache::write(&dirs.library_cache_file(&cache.account_id), &cache).await { log::warn!("Library cache write failed: {error}"); }
            }
            Command::StoreHomeCache(cache) => {
                if accounts.active_account() == Some(cache.account_id.as_str())
                    && let Err(error) = crate::account_cache::write(&dirs.home_cache_file(&cache.account_id), &cache).await { log::warn!("Home cache write failed: {error}"); }
            }
            Command::NetworkStatus(reachable) => {
                emit(&events, &waker, Event::NetworkStatus(reachable))
            }
            Command::CancelPlaybackSetup => {
                let _ = accounts.close().await;
                emit(&events, &waker, Event::Playback(LocalPlayback::Unavailable));
            }
            Command::CancelSignIn => {
                let _ = accounts.close().await;
                emit(&events, &waker, Event::Auth(AuthStatus::SignedOut));
            }
            Command::Shutdown => {
                if let Some(cancel) = add_account_cancel.take() { let _ = cancel.send(()); }
                break;
            },
            Command::VerifyResume => {
                if let Some(sdk) = accounts.session_mut() {
                    match sdk.refresh_state().await {
                        Ok(Some(snapshot)) if sdk.playback_mode() == spotcore::PlaybackMode::Native => emit(&events, &waker, Event::Local(Box::new(convert_player_snapshot_to_local_state(&snapshot)))),
                        Ok(_) => emit(&events, &waker, Event::RemoteChanged),
                        Err(error) => emit(&events, &waker, Event::Error(error.to_string())),
                    }
                }
            }

        }
    }
    if let Err(error) = accounts.close().await {
        emit(&events, &waker, Event::Error(error.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recovery_snapshot(device: Option<&str>) -> spotcore::PlayerSnapshot {
        spotcore::PlayerSnapshot {
            state: spotcore::PlaybackState::Playing,
            track: None,
            context_uri: None,
            position_ms: 15_000,
            duration_ms: Some(180_000),
            timestamp_ms: Some(100),
            device_id: device.map(str::to_owned),
            device_name: None,
            volume: Some(0.5),
            buffering: false,
            shuffle: false,
            smart_shuffle: None,
            repeat: spotcore::RepeatMode::Off,
            capabilities: spotcore::Capabilities::default(),
            raw: serde_json::Value::Null,
        }
    }

    fn ad_health_snapshot() -> spotcore::PlayerSnapshot {
        let mut snapshot = recovery_snapshot(Some("owned"));
        snapshot.track = Some(spotcore::MediaItem {
            uri: "spotify:ad:one".into(),
            name: "Ad".into(),
            kind: spotcore::MediaKind::Ad,
            images: Vec::new(),
            duration_ms: Some(1000),
            uid: None,
            raw: serde_json::Value::Null,
        });
        snapshot.duration_ms = Some(1000);
        snapshot.position_ms = 1000;
        snapshot
    }

    #[test]
    fn frozen_ad_is_detected_despite_successful_fresh_timestamped_state_reads() {
        let mut health = WebAdHealth::default();
        let mut snapshot = ad_health_snapshot();
        let now = tokio::time::Instant::now();
        let media = serde_json::json!([{"currentTime":1.0,"paused":true,"ended":true}]);
        for seconds in [0, 15, 30, 45] {
            snapshot.timestamp_ms = Some(1000 + seconds * 1000);
            assert!(!health.observe(
                &snapshot,
                &media,
                now + std::time::Duration::from_secs(seconds)
            ));
        }
        assert!(health.observe(&snapshot, &media, now + std::time::Duration::from_secs(60)));
    }

    #[test]
    fn advancing_ad_media_ignores_the_placeholder_duration_and_clock_resets() {
        let mut health = WebAdHealth::default();
        let snapshot = ad_health_snapshot();
        let now = tokio::time::Instant::now();
        for seconds in (0..180).step_by(15) {
            let media =
                serde_json::json!([{"currentTime":seconds as f64,"paused":false,"ended":false}]);
            assert!(!health.observe(
                &snapshot,
                &media,
                now + std::time::Duration::from_secs(seconds)
            ));
        }
    }

    #[test]
    fn paused_missing_changed_and_non_ad_media_do_not_inherit_stall_time() {
        let now = tokio::time::Instant::now();
        let mut snapshot = ad_health_snapshot();
        let frozen = serde_json::json!([{"currentTime":1.0,"paused":false,"ended":false}]);
        for replacement in [serde_json::json!([]), serde_json::json!([{}])] {
            let mut health = WebAdHealth::default();
            assert!(!health.observe(&snapshot, &frozen, now));
            assert!(!health.observe(
                &snapshot,
                &replacement,
                now + std::time::Duration::from_secs(90)
            ));
            assert!(!health.observe(
                &snapshot,
                &frozen,
                now + std::time::Duration::from_secs(120)
            ));
        }
        let mut health = WebAdHealth::default();
        assert!(!health.observe(&snapshot, &frozen, now));
        snapshot.state = spotcore::PlaybackState::Paused;
        assert!(!health.observe(&snapshot, &frozen, now + std::time::Duration::from_secs(90)));
        snapshot.state = spotcore::PlaybackState::Playing;
        assert!(!health.observe(
            &snapshot,
            &frozen,
            now + std::time::Duration::from_secs(120)
        ));
        let mut health = WebAdHealth::default();
        assert!(!health.observe(&snapshot, &frozen, now));
        snapshot.track.as_mut().unwrap().uri = "spotify:ad:two".into();
        assert!(!health.observe(&snapshot, &frozen, now + std::time::Duration::from_secs(90)));
        snapshot.track.as_mut().unwrap().kind = spotcore::MediaKind::Track;
        snapshot.track.as_mut().unwrap().uri = "spotify:track:song".into();
        assert!(!health.observe(
            &snapshot,
            &frozen,
            now + std::time::Duration::from_secs(180)
        ));
        snapshot.track.as_mut().unwrap().kind = spotcore::MediaKind::Ad;
        assert!(!health.observe(
            &snapshot,
            &frozen,
            now + std::time::Duration::from_secs(240)
        ));
    }

    #[test]
    fn recovery_requires_state_and_delivers_it_before_ready() {
        assert!(playback_ready_events("local".into(), None, ConnectionPurpose::Recovery).is_err());
        assert!(
            playback_ready_events(
                "local".into(),
                Some(recovery_snapshot(None)),
                ConnectionPurpose::Recovery
            )
            .is_err()
        );
        let snapshot = recovery_snapshot(Some("local"));
        let events =
            playback_ready_events("local".into(), Some(snapshot), ConnectionPurpose::Recovery)
                .unwrap();
        assert!(
            matches!(&events[0], Event::Local(state) if state.playback == crate::player::Playback::Playing)
        );
        assert!(matches!(
            &events[1],
            Event::Playback(LocalPlayback::Ready { .. })
        ));
    }

    #[test]
    fn recovery_with_remote_playback_clears_frozen_local_state_without_transfer() {
        let snapshot = recovery_snapshot(Some("remote"));
        let events =
            playback_ready_events("local".into(), Some(snapshot), ConnectionPurpose::Recovery)
                .unwrap();
        assert!(
            matches!(&events[0], Event::Local(state) if state.track.is_none() && state.volume_unknown)
        );
        assert!(matches!(&events[1], Event::RemoteChanged));
        assert!(matches!(
            &events[2],
            Event::Playback(LocalPlayback::Ready { .. })
        ));
    }

    #[test]
    fn rebuilt_web_receiver_is_ready_when_spotify_reports_no_active_device() {
        for snapshot in [
            None,
            Some(ad_health_snapshot()).map(|mut stale| {
                stale.device_id = None;
                stale
            }),
        ] {
            let events = playback_ready_events(
                "rebuilt".into(),
                snapshot,
                ConnectionPurpose::RebuiltRecovery,
            )
            .unwrap();
            assert!(matches!(events.as_slice(), [
                Event::Local(state),
                Event::RemoteChanged,
                Event::Playback(LocalPlayback::Ready { device_id }),
            ] if state.track.is_none() && state.volume_unknown && device_id == "rebuilt"));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn playback_recovery_is_bounded_and_does_not_restart_itself() {
        let mut recovery = PlaybackRecovery::default();
        assert!(recovery.begin());
        assert!(!recovery.begin());
        assert!(recovery.failed());
        assert_eq!(
            recovery.next.unwrap() - tokio::time::Instant::now(),
            std::time::Duration::from_secs(2)
        );
        assert!(recovery.failed());
        assert_eq!(
            recovery.next.unwrap() - tokio::time::Instant::now(),
            std::time::Duration::from_secs(5)
        );
        assert!(!recovery.failed());
        assert!(recovery.blocked());
        assert!(recovery.next.is_none());
        assert!(!recovery.begin());
        recovery = PlaybackRecovery::default();
        assert!(recovery.begin());
    }

    #[tokio::test(start_paused = true)]
    async fn native_setup_retries_three_times_then_returns_the_last_timeout() {
        let mut attempts = 0;
        let result = connect_with_retries(true, async || {
            attempts += 1;
            Err(spotcore::Error::NativeStartupTimeout("pairing"))
        })
        .await;
        assert_eq!(attempts, 4);
        assert_eq!(
            result,
            Err(spotcore::Error::NativeStartupTimeout("pairing"))
        );
        assert!(!retry_native_setup(&spotcore::Error::Timeout, 3));
    }

    #[tokio::test(start_paused = true)]
    async fn native_setup_stops_on_success_and_manual_retry_has_a_fresh_budget() {
        for _ in 0..2 {
            let mut attempts = 0;
            let result = connect_with_retries(true, async || {
                attempts += 1;
                if attempts < 3 {
                    Err(spotcore::Error::Timeout)
                } else {
                    Ok(())
                }
            })
            .await;
            assert!(result.is_ok());
            assert_eq!(attempts, 3);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn setup_does_not_retry_web_or_errors_that_need_user_action() {
        for (native, error) in [
            (false, spotcore::Error::Timeout),
            (true, spotcore::Error::InvalidInput("invalid key")),
            (
                true,
                spotcore::Error::Backend("credential store locked".into()),
            ),
            (true, spotcore::Error::Unsupported),
            (true, spotcore::Error::NotAuthenticated),
        ] {
            let mut attempts = 0;
            let result = connect_with_retries(native, async || {
                attempts += 1;
                Err(error.clone())
            })
            .await;
            assert_eq!(result, Err(error));
            assert_eq!(attempts, 1);
        }
        assert!(retry_native_setup(
            &spotcore::Error::NativeStartupFailed {
                native: Box::new(spotcore::Error::NativeStartupTimeout("pairing")),
                fallback: Box::new(spotcore::Error::Unsupported),
            },
            0
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn changing_mode_cancels_the_retry_delay_without_another_start() {
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        let mut pending = std::collections::VecDeque::new();
        let mut attempts = 0;
        let startup = connect_with_retries(true, async || {
            attempts += 1;
            sender
                .send(Command::SdkEngine {
                    native: false,
                    key: None,
                })
                .unwrap();
            Err(spotcore::Error::Timeout)
        });
        assert!(
            await_login(startup, &mut receiver, &mut pending)
                .await
                .is_none()
        );
        assert_eq!(attempts, 1);
        assert!(matches!(
            pending.pop_front(),
            Some(Command::SdkEngine { native: false, .. })
        ));
    }

    #[tokio::test]
    async fn interactive_login_cancellation_drops_the_window_future_and_keeps_other_commands() {
        use std::sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        };
        struct Dropped(Arc<AtomicBool>);
        impl Drop for Dropped {
            fn drop(&mut self) {
                self.0.store(true, Ordering::SeqCst);
            }
        }
        let dropped = Arc::new(AtomicBool::new(false));
        let guard = Dropped(dropped.clone());
        let authentication = async move {
            let _guard = guard;
            std::future::pending::<Result<(), spotcore::Error>>().await
        };
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        sender.send(Command::NetworkStatus(true)).unwrap();
        sender.send(Command::CancelSignIn).unwrap();
        let mut pending = std::collections::VecDeque::new();
        assert!(
            await_login(authentication, &mut receiver, &mut pending)
                .await
                .is_none()
        );
        assert!(dropped.load(Ordering::SeqCst));
        assert!(matches!(pending.pop_front(), Some(Command::CancelSignIn)));
        assert!(matches!(
            pending.pop_front(),
            Some(Command::NetworkStatus(true))
        ));
    }

    #[tokio::test]
    async fn verified_login_returns_its_result_without_waiting_for_window_close_commands() {
        let (_sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        let mut pending = std::collections::VecDeque::new();
        assert_eq!(
            await_login(
                async { Ok::<_, spotcore::Error>("verified") },
                &mut receiver,
                &mut pending
            )
            .await
            .unwrap()
            .unwrap(),
            "verified"
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn sign_in_feedback_keeps_internal_errors_in_logs() {
        let error = spotcore::Error::Backend("SpotCore helper SDK CDP failure".into());
        assert_eq!(
            login_error(&error, false, false),
            "We couldn’t finish signing you in. Check your connection and try again."
        );
        assert_eq!(
            login_error(&spotcore::Error::NotAuthenticated, false, false),
            "Sign-in wasn’t completed. Please try signing in again."
        );
        assert!(
            login_error(&spotcore::Error::NotAuthenticated, true, false).contains("fresh cookie")
        );
        assert!(login_error(&error, false, true).contains("Saved accounts"));
    }

    #[test]
    fn native_restore_only_appends_missing_occurrences() {
        let saved: Vec<String> = ["a", "a", "b"].map(str::to_owned).to_vec();
        assert_eq!(
            missing_restored_queue(&saved, ["a", "b"].into_iter()),
            ["a"]
        );
        assert!(missing_restored_queue(&saved, ["a", "a", "b", "extra"].into_iter()).is_empty());
        assert_eq!(missing_restored_queue(&saved, std::iter::empty()), saved);
        assert_eq!(
            missing_restored_queue(&saved, ["b"].into_iter()),
            ["a", "a"]
        );
    }

    #[test]
    fn jam_cooldown_honors_retry_after_and_backs_off_without_it() {
        use std::time::{Duration, Instant};
        let now = Instant::now();
        let mut metadata = JamTraffic::default();
        let limited: Result<(), spotcore::Error> = Err(spotcore::Error::Http {
            status: 429,
            retry_after: Some(120),
        });
        assert!(metadata.observe(&limited).unwrap() >= Duration::from_secs(120));
        let mut traffic = JamTraffic::default();
        let first = traffic.rate_limited(None, now);
        assert!(first >= Duration::from_secs(15) && first < Duration::from_secs(16));
        let second = traffic.rate_limited(None, now);
        assert!(second >= Duration::from_secs(30) && second < Duration::from_secs(31));
        assert!(traffic.remaining(now).is_some());
        assert!(traffic.remaining(now + second).is_none());
        assert!(traffic.rate_limited(Some(120), now) >= Duration::from_secs(120));
        assert!(
            traffic.rate_limited(Some(1), now) >= Duration::from_secs(120),
            "a shorter response never shortens an existing cooldown"
        );
        let result: Result<(), spotcore::Error> = Ok(());
        traffic.observe(&result);
        assert_ne!(
            traffic.failures, 0,
            "one successful request does not reset a throttled endpoint"
        );
        traffic.retry_at = Some(now - Duration::from_secs(301));
        traffic.observe(&result);
        assert_eq!(traffic.failures, 0);
    }

    #[test]
    fn idle_and_moved_receivers_defer_reads() {
        assert!(!queue_receiver_ready(None, Some("local")));
        assert!(!queue_receiver_ready(Some(""), None));
        assert!(!queue_receiver_ready(Some("host"), Some("local")));
        assert!(queue_receiver_ready(Some("local"), Some("local")));
        assert!(queue_receiver_ready(Some("host"), None));
    }

    #[test]
    fn account_player_preferences_validate_tier_and_remove_keys_with_engine_fallback() {
        let mut profile = AccountProfile::new("account");
        profile.tier = Some(spotcore::AccountTier::Free);
        assert!(update_account_playback(&mut profile, Some(true), None).is_err());
        profile.tier = Some(spotcore::AccountTier::Premium);
        update_account_playback(&mut profile, Some(true), Some(Some(" test-key ".into()))).unwrap();
        assert_eq!(profile.prefer_native, Some(true));
        assert_eq!(
            profile.soloist.as_ref().unwrap().api_key.as_deref(),
            Some("test-key")
        );
        assert!(
            update_account_playback(&mut profile, None, Some(Some("bad\nkey".into()))).is_err()
        );
        update_account_playback(&mut profile, None, Some(None)).unwrap();
        assert!(profile.soloist.is_none());
        assert_eq!(profile.prefer_native, Some(false));
    }

    #[test]
    fn account_change_discards_old_playback_and_reads_but_keeps_global_work() {
        assert!(!survives_account_change(&Command::Api(
            crate::backend::ApiRequest::Me
        )));
        assert!(!survives_account_change(&Command::Player(
            crate::player::PlayerCommand::Next
        )));
        assert!(survives_account_change(&Command::InspectUpdate));
        assert!(survives_account_change(&Command::Shutdown));
        assert!(survives_account_change(&Command::SdkLogin));
    }

    #[test]
    fn account_paths_encode_identity_without_sharing_native_state() {
        let root = Paths::new("spotdesk-test");
        assert_ne!(
            account_paths(&root, "A").root(),
            account_paths(&root, "B").root()
        );
        assert_eq!(
            account_paths(&root, "../A").root().parent(),
            Some(root.root().join("sessions").as_path())
        );
    }

    #[test]
    fn playback_and_mutations_stay_ordered_while_metadata_can_run_in_parallel() {
        use crate::backend::ApiRequest;
        assert!(concurrent_read(&ApiRequest::Track { id: "track".into() }));
        assert!(concurrent_read(&ApiRequest::PlaybackState { seq: 1 }));
        assert!(concurrent_read(&ApiRequest::Queue {
            seq: 1,
            device: None,
            guest_jam: None,
        }));
        assert!(concurrent_read(&ApiRequest::PlaylistItems {
            id: "playlist".into(),
            offset: 0,
            generation: 1
        }));
        assert!(!concurrent_read(&ApiRequest::SetSaved {
            uris: vec!["spotify:track:track".into()],
            saved: true
        }));
        assert!(!concurrent_read(&ApiRequest::Transfer {
            device_id: "phone".into(),
            play: true
        }));
        assert!(!concurrent_read(&ApiRequest::AddToQueue {
            uri: "spotify:track:track".into(),
            device_id: None,
            label: String::new()
        }));
    }

    #[test]
    fn mode_bursts_coalesce_without_crossing_playback_commands() {
        use crate::player::{PlayerCommand, RepeatMode};
        let mut pending = std::collections::VecDeque::new();
        for request in [1, 2] {
            enqueue_playback_command(
                &mut pending,
                Command::Player(PlayerCommand::SetRepeat {
                    request,
                    mode: RepeatMode::Off,
                }),
            );
        }
        assert_eq!(pending.len(), 1);
        enqueue_playback_command(&mut pending, Command::Player(PlayerCommand::Next));
        enqueue_playback_command(
            &mut pending,
            Command::Player(PlayerCommand::SetRepeat {
                request: 3,
                mode: RepeatMode::Track,
            }),
        );
        assert_eq!(pending.len(), 3);
        assert!(matches!(
            pending.pop_front(),
            Some(Command::Player(PlayerCommand::SetRepeat { request: 2, .. }))
        ));
        assert!(matches!(
            pending.pop_front(),
            Some(Command::Player(PlayerCommand::Next))
        ));
        assert!(matches!(
            pending.pop_front(),
            Some(Command::Player(PlayerCommand::SetRepeat { request: 3, .. }))
        ));
    }

    #[test]
    fn pending_selections_keep_only_the_latest_without_losing_next_or_seek() {
        use crate::player::{LoadSpec, PlayerCommand};
        let mut pending = std::collections::VecDeque::new();
        enqueue_playback_command(
            &mut pending,
            Command::Player(PlayerCommand::Load(LoadSpec::default())),
        );
        enqueue_playback_command(&mut pending, Command::Player(PlayerCommand::Next));
        enqueue_playback_command(&mut pending, Command::Player(PlayerCommand::Seek(123)));
        enqueue_playback_command(
            &mut pending,
            Command::Player(PlayerCommand::Load(LoadSpec {
                context_uri: Some("spotify:playlist:new".into()),
                ..Default::default()
            })),
        );
        assert_eq!(pending.len(), 3);
        assert!(matches!(
            pending.pop_front(),
            Some(Command::Player(PlayerCommand::Next))
        ));
        assert!(matches!(
            pending.pop_front(),
            Some(Command::Player(PlayerCommand::Seek(123)))
        ));
        assert!(
            matches!(pending.pop_front(), Some(Command::Player(PlayerCommand::Load(spec))) if spec.context_uri.as_deref() == Some("spotify:playlist:new"))
        );
        enqueue_playback_command(
            &mut pending,
            Command::Player(PlayerCommand::SetPlaying(false)),
        );
        enqueue_playback_command(
            &mut pending,
            Command::Player(PlayerCommand::SetPlaying(true)),
        );
        assert_eq!(pending.len(), 1);
        assert!(matches!(
            pending.pop_front(),
            Some(Command::Player(PlayerCommand::SetPlaying(true)))
        ));
    }

    #[test]
    fn selection_coalescing_does_not_cross_a_session_change() {
        use crate::player::{LoadSpec, PlayerCommand};
        let mut pending = std::collections::VecDeque::new();
        enqueue_playback_command(
            &mut pending,
            Command::Player(PlayerCommand::Load(LoadSpec::default())),
        );
        pending.push_back(Command::SignOut(None));
        enqueue_playback_command(
            &mut pending,
            Command::Player(PlayerCommand::Load(LoadSpec::default())),
        );
        assert_eq!(pending.len(), 3);
    }

    #[test]
    fn buffered_states_cannot_undo_a_more_recent_observation() {
        assert!(snapshot_precedes(Some(10), Some(20)));
        assert!(!snapshot_precedes(Some(20), Some(20)));
        assert!(!snapshot_precedes(Some(30), Some(20)));
        assert!(!snapshot_precedes(None, Some(20)));
        assert!(!snapshot_precedes(Some(10), None));
    }

    #[test]
    fn remote_queue_clicks_never_activate_the_local_player() {
        use crate::player::PlayerCommand;
        assert!(needs_local_activation(&PlayerCommand::Transfer));
        assert!(needs_local_activation(&PlayerCommand::Toggle));
        assert!(needs_local_activation(&PlayerCommand::SetPlaying(true)));
        assert!(!needs_local_activation(&PlayerCommand::SetPlaying(false)));
        assert!(needs_local_activation(&PlayerCommand::PlayQueueItem {
            index: 0,
            uri: "spotify:track:one".into(),
            device: None
        }));
        assert!(!needs_local_activation(&PlayerCommand::PlayQueueItem {
            index: 0,
            uri: "spotify:track:one".into(),
            device: Some("phone".into())
        }));
        assert!(!needs_local_activation(&PlayerCommand::Seek(1000)));
    }

    #[test]
    fn cookie_services_wait_for_commands_instead_of_consuming_unsupported_events() {
        assert!(!consumes_events(spotcore::PlaybackMode::Web, false));
        assert!(consumes_events(spotcore::PlaybackMode::Web, true));
        assert!(consumes_events(spotcore::PlaybackMode::Native, false));
    }
}

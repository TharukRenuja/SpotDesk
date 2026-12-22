//! UI command/event channel. Spotify work is owned by SpotCore.
use crate::api::models::*;
use crate::api::{ApiError, NetActivity, PlayRequest};
use crate::http::Http;
use crate::images::ArtLoader;
use crate::model::{PlaylistCache, TopPeriod};
use crate::paths::AppDirs;
use crate::player::{EngineConfig, LocalState, PlayerCommand};
use crate::session_reads;
use crate::settings::ProxyConfig;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
pub type ApiResult<T> = Result<T, ApiError>;
pub const PLAYLIST_PAGE_SIZE: u32 = 50;
#[derive(Clone, Debug, PartialEq)]
pub enum AuthStatus {
    Starting,
    SignedOut,
    WaitingForBrowser {
        url: String,
    },
    Connecting,
    Connected {
        username: String,
    },
    Failed(String),
    /// Spotify turned the sign-in down for a reason the sign-in screen
    /// explains in the listener's language and shows how to fix.
    Refused(SignInProblem),
}

/// Why Spotify turned a sign-in down, for the sign-in screen to explain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInProblem {
    /// What was pasted is not shaped like a Client ID.
    MalformedClientId,
    /// Spotify has never issued the Client ID.
    UnknownClient,
    /// The personal app does not let this account in: it is not the
    /// account that created the app, or that account has no Premium.
    AccountNotAllowed,
    /// Spotify refused the grant from before 0.14.2 that came through the
    /// app SpotDesk used to share, and there is no personal app to go on.
    SharedRetired,
    /// Spotify refused the personal app's saved grant.
    Expired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteAction {
    AdVolume {
        request: u64,
    },
    Play,
    Pause,
    Next,
    Previous,
    Seek,
    /// Echo the adjustment's serial so late replies cannot settle a newer one.
    Volume {
        request: u64,
    },
    Shuffle {
        request: u64,
    },
    SmartShuffle {
        request: u64,
    },
    Repeat {
        request: u64,
    },
}

/// Which of the two readers of the recently-played endpoint an answer
/// belongs to: the shelf on Home, or the Recents tab in the queue panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecentsFor {
    Home,
    Panel,
}

#[derive(Clone, Debug)]
pub enum ApiRequest {
    UpdateProfile {
        id: String,
        name: String,
        image: Option<crate::playlist_cover::Cover>,
        serial: u64,
    },
    UserProfile {
        id: String,
        own: bool,
        serial: u64,
    },
    ChangeProfile {
        id: String,
        change: crate::profiles::Change,
        serial: u64,
    },
    Library(crate::model::LibraryAction),
    PlaylistMenu {
        uri: String,
        serial: u64,
    },
    HomeArtwork {
        generation: u64,
        uris: Vec<String>,
    },
    HomeFeed {
        facet: Option<String>,
        timezone: String,
        generation: u64,
    },
    BrowseCategories {
        generation: u64,
    },
    BrowseCategory {
        uri: String,
        offset: u32,
        generation: u64,
    },
    SetPlaybackSpeed {
        uri: String,
        device_id: Option<String>,
        percent: u16,
    },
    Me,
    Devices,
    PlaybackState {
        seq: u64,
    },
    Queue {
        seq: u64,
        device: Option<String>,
        guest_jam: Option<String>,
    },
    RecentlyPlayed {
        /// Request owner. Home and Recents use separate generation counters,
        /// so generation alone cannot route the response.
        who: RecentsFor,
        generation: u64,
        before: Option<String>,
        limit: u32,
    },
    TopTracks {
        period: TopPeriod,
        offset: u32,
        full: bool,
        generation: u64,
    },
    SpotifyRecents {
        offset: u32,
        generation: u64,
    },
    TrackCredits {
        uri: String,
        serial: u64,
    },
    StatsArtists {
        period: TopPeriod,
        generation: u64,
    },
    TopArtists {
        generation: u64,
    },
    Recommendations {
        seed_tracks: Vec<String>,
        seed_artists: Vec<String>,
        generation: u64,
    },
    MadeForYou {
        generation: u64,
        force: bool,
    },
    /// The latest releases from the artists the account follows.
    NewReleases {
        generation: u64,
    },
    /// Every song of these releases, for the New releases page.
    NewReleaseTracks {
        albums: Vec<Album>,
        generation: u64,
    },
    /// The songs hidden in Spotify's playlists, over the playback session.
    HiddenSongs {
        generation: u64,
    },
    /// Hide a song in one of Spotify's playlists, or show it again.
    SetHiddenInPlaylist {
        playlist_uri: String,
        track_uri: String,
        hidden: bool,
    },
    MyPlaylists {
        offset: u32,
        generation: u64,
    },
    Playlist {
        id: String,
        generation: u64,
    },
    PlaylistItems {
        id: String,
        offset: u32,
        generation: u64,
    },
    /// A slice of a playlist read only for who added its songs; the rows
    /// on screen stay untouched.
    PlaylistSample {
        id: String,
        offset: u32,
        generation: u64,
    },
    CreatePlaylist {
        name: String,
        public: bool,
        description: String,
    },
    UploadPlaylistCover {
        id: String,
        request: u64,
        previous_urls: Vec<String>,
        cover: crate::playlist_cover::Cover,
    },
    UpdatePlaylist {
        id: String,
        name: Option<String>,
        description: Option<String>,
        public: Option<bool>,
    },
    CheckPlaylistDuplicates {
        playlist_id: String,
        playlist_name: String,
        items: Vec<PlayableItem>,
        position: Option<u32>,
    },
    AddToPlaylist {
        playlist_id: String,
        playlist_name: String,
        uris: Vec<String>,
        position: Option<u32>,
    },
    RemoveFromPlaylist {
        playlist_id: String,
        uris: Vec<String>,
        snapshot_id: Option<String>,
    },
    ReorderPlaylist {
        playlist_id: String,
        range_start: u32,
        insert_before: u32,
        snapshot_id: Option<String>,
    },
    FollowPlaylist {
        id: String,
        follow: bool,
    },
    SavedTracks {
        offset: u32,
        generation: u64,
    },
    SavedAlbums {
        offset: u32,
    },
    FollowedArtists {
        after: Option<String>,
    },
    SavedShows {
        offset: u32,
    },
    SavedAudiobooks {
        offset: u32,
    },
    SavedEpisodes {
        offset: u32,
    },
    SetSaved {
        uris: Vec<String>,
        saved: bool,
    },
    Contains {
        uris: Vec<String>,
    },
    Search {
        query: String,
        serial: u64,
        include_spoken: bool,
    },
    SearchCatalogue {
        query: String,
        serial: u64,
        include_spoken: bool,
    },
    SearchPlaylists {
        query: String,
        serial: u64,
    },
    /// Search for one kind of thing and report the best match, to play it:
    /// how `spotdesk play-search` plays a song by its name.
    PlaySearch {
        kind: String,
        query: String,
        serial: u64,
    },
    Artist {
        id: String,
    },
    ArtistTopTracks {
        id: String,
        generation: u64,
    },
    ArtistAlbums {
        id: String,
        groups: String,
        offset: u32,
    },
    RelatedArtists {
        id: String,
    },
    Album {
        id: String,
    },
    AlbumTracks {
        id: String,
        offset: u32,
        generation: u64,
    },
    AlbumQueueTracks {
        id: String,
        offset: u32,
        request: u64,
    },
    Show {
        id: String,
    },
    ShowEpisodes {
        id: String,
        offset: u32,
        audiobook: bool,
    },
    /// The newest episodes of a few saved podcasts, for Home. The shows
    /// are read together, as many at once as the client lets requests
    /// run; a rate limit, quota or lost sign-in stops the rest.
    HomeEpisodes {
        shows: Vec<Show>,
        generation: u64,
    },
    Track {
        id: String,
    },
    /// One episode, asked for by a link to it: the podcast it belongs to
    /// is the page that opens.
    Episode {
        id: String,
    },
    QueueEpisode {
        uri: String,
    },
    Remote {
        action: RemoteAction,
        device_id: Option<String>,
        play: Option<PlayRequest>,
        position_ms: u32,
        percent: u8,
        flag: bool,
        repeat: String,
    },
    Transfer {
        device_id: String,
        play: bool,
    },
    /// Shuffle on, then start the context, one after the other: sent as two
    /// independent requests they race, and shuffle sometimes lost.
    ShufflePlay {
        device_id: Option<String>,
        play: PlayRequest,
    },
    AddToQueue {
        uri: String,
        device_id: Option<String>,
        label: String,
    },
    AddManyToQueue {
        request: u64,
        uris: Vec<String>,
        device_id: Option<String>,
    },
}

#[derive(Debug)]
pub enum ApiResponse {
    ProfileUpdated {
        id: String,
        name: String,
        image: Option<crate::playlist_cover::Cover>,
        serial: u64,
        result: ApiResult<()>,
    },
    UserProfile {
        id: String,
        serial: u64,
        result: ApiResult<Box<crate::profiles::Profile>>,
    },
    ProfileChanged {
        id: String,
        serial: u64,
        result: ApiResult<()>,
    },
    Library {
        action: crate::model::LibraryAction,
        result: ApiResult<Option<String>>,
    },
    PlaylistMenu {
        uri: String,
        serial: u64,
        state: crate::model::PlaylistMenuState,
    },
    HomeArtwork {
        generation: u64,
        results: Vec<(String, ApiResult<Vec<spotcore::Image>>)>,
    },
    HomeFeed {
        generation: u64,
        facet: Option<String>,
        result: ApiResult<spotcore::web::HomeFeed>,
    },
    BrowseCategories {
        generation: u64,
        result: ApiResult<Vec<spotcore::web::BrowseCategory>>,
    },
    BrowseCategory {
        uri: String,
        offset: u32,
        generation: u64,
        result: ApiResult<spotcore::web::BrowsePage>,
    },
    PlaybackSpeedSet {
        uri: String,
        percent: u16,
        result: ApiResult<()>,
    },
    QueueEpisode {
        uri: String,
        result: ApiResult<Episode>,
    },
    Me(ApiResult<User>),
    Devices(ApiResult<Vec<Device>>),
    PlaybackState {
        seq: u64,
        result: ApiResult<Option<PlaybackState>>,
    },
    Queue {
        seq: u64,
        result: ApiResult<Queue>,
    },
    /// No active matching receiver yet. Retain the preview and retry quietly.
    QueueDeferred {
        seq: u64,
    },
    RecentlyPlayed {
        who: RecentsFor,
        generation: u64,
        limit: u32,
        result: ApiResult<CursorPage<PlayHistory>>,
    },
    TopTracks {
        period: TopPeriod,
        offset: u32,
        full: bool,
        generation: u64,
        result: ApiResult<Page<Track>>,
    },
    SpotifyRecents {
        offset: u32,
        generation: u64,
        result: ApiResult<crate::spotify_recents::Page>,
    },
    TrackCredits {
        uri: String,
        serial: u64,
        result: ApiResult<serde_json::Value>,
    },
    StatsArtists {
        period: TopPeriod,
        generation: u64,
        result: ApiResult<Vec<Artist>>,
    },
    TopArtists {
        generation: u64,
        result: ApiResult<Vec<Artist>>,
    },
    Recommendations {
        generation: u64,
        result: ApiResult<Vec<Track>>,
    },
    MadeForYou {
        generation: u64,
        personalized: bool,
        result: ApiResult<Vec<Playlist>>,
        top_mixes: ApiResult<Vec<Playlist>>,
    },
    NewReleases {
        generation: u64,
        result: ApiResult<Vec<Album>>,
    },
    NewReleaseTracks {
        generation: u64,
        result: ApiResult<Vec<Track>>,
    },
    HiddenSongs {
        generation: u64,
        result: ApiResult<Vec<(String, String)>>,
    },
    HiddenInPlaylistSet {
        playlist_uri: String,
        track_uri: String,
        hidden: bool,
        result: ApiResult<()>,
    },
    MyPlaylists {
        offset: u32,
        generation: u64,
        result: ApiResult<Page<Playlist>>,
    },
    Playlist {
        id: String,
        generation: u64,
        result: ApiResult<Playlist>,
    },
    PlaylistItems {
        id: String,
        offset: u32,
        generation: u64,
        result: ApiResult<Page<PlaylistItem>>,
    },
    PlaylistSample {
        id: String,
        generation: u64,
        result: ApiResult<Page<PlaylistItem>>,
    },
    PlaylistCreated(ApiResult<Playlist>),
    PlaylistCoverUploaded {
        id: String,
        request: u64,
        previous_urls: Vec<String>,
        cover: crate::playlist_cover::Cover,
        result: ApiResult<()>,
    },
    PlaylistUpdated {
        id: String,
        result: ApiResult<()>,
    },
    PlaylistDuplicatesChecked {
        playlist_id: String,
        playlist_name: String,
        items: Vec<PlayableItem>,
        position: Option<u32>,
        result: ApiResult<Vec<String>>,
    },
    PlaylistItemsChanged {
        id: String,
        message: String,
        result: ApiResult<Option<String>>,
    },
    PlaylistFollowChanged {
        id: String,
        followed: bool,
        result: ApiResult<()>,
    },
    SavedTracks {
        offset: u32,
        generation: u64,
        account_id: Option<String>,
        result: ApiResult<Page<SavedTrack>>,
    },
    SavedAlbums {
        offset: u32,
        result: ApiResult<Page<SavedAlbum>>,
    },
    FollowedArtists {
        after: Option<String>,
        result: ApiResult<CursorPage<Artist>>,
    },
    SavedShows {
        offset: u32,
        result: ApiResult<Page<SavedShow>>,
    },
    SavedAudiobooks {
        offset: u32,
        result: ApiResult<Page<SavedShow>>,
    },
    SavedEpisodes {
        offset: u32,
        result: ApiResult<Page<SavedEpisode>>,
    },
    SavedChanged {
        uris: Vec<String>,
        saved: bool,
        result: ApiResult<()>,
    },
    Contains {
        uris: Vec<String>,
        result: ApiResult<Vec<bool>>,
    },
    SearchStarted {
        query: String,
        serial: u64,
        split: bool,
    },
    Search {
        query: String,
        serial: u64,
        result: ApiResult<SearchResults>,
    },
    SearchPlaylists {
        query: String,
        serial: u64,
        result: ApiResult<Page<Playlist>>,
    },
    /// The URI of the best match for a [`ApiRequest::PlaySearch`], or `None`
    /// when nothing matched.
    PlaySearch {
        query: String,
        serial: u64,
        result: ApiResult<Option<String>>,
    },
    Artist {
        id: String,
        result: ApiResult<Artist>,
    },
    ArtistTopTracks {
        id: String,
        generation: u64,
        result: ApiResult<Vec<Track>>,
    },
    ArtistAlbums {
        id: String,
        groups: String,
        offset: u32,
        result: ApiResult<Page<Album>>,
    },
    RelatedArtists {
        id: String,
        result: ApiResult<Vec<Artist>>,
    },
    Album {
        id: String,
        result: ApiResult<Album>,
    },
    AlbumTracks {
        id: String,
        offset: u32,
        generation: u64,
        result: ApiResult<Page<Track>>,
    },
    AlbumQueueTracks {
        offset: u32,
        request: u64,
        result: ApiResult<Page<Track>>,
    },
    Show {
        id: String,
        result: ApiResult<Show>,
    },
    ShowEpisodes {
        id: String,
        offset: u32,
        result: ApiResult<Page<Episode>>,
    },
    /// Each show with its newest episodes, in the order asked for.
    HomeEpisodes {
        generation: u64,
        result: ApiResult<Vec<(Show, Vec<Episode>)>>,
    },
    Track {
        id: String,
        result: ApiResult<Track>,
    },
    Episode {
        id: String,
        result: ApiResult<Episode>,
    },
    Remote {
        action: RemoteAction,
        result: ApiResult<()>,
    },
    Transferred {
        device_id: String,
        result: ApiResult<()>,
    },
    QueueAdded {
        label: String,
        result: ApiResult<()>,
    },
    QueueBatchAdded {
        request: u64,
        added: usize,
        result: ApiResult<()>,
    },
}

pub enum PlaylistCacheRows {
    Replace(Vec<PlaylistItem>),
    Append {
        previous_rows: usize,
        previous_offset: u32,
        items: Vec<PlaylistItem>,
    },
}

/// What the app asks of its login registration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutostartRequest {
    /// Read what the system has registered.
    Read,
    /// Register this way, or remove the registration with `None`.
    Set(Option<fastframe_autostart::Start>),
}

/// SpotDesk's registration to start at login. The hidden start passes
/// `--start-hidden`, which the command line takes.
pub fn autostart() -> fastframe_autostart::Autostart {
    fastframe_autostart::Autostart::new("spotdesk", "SpotDesk")
}

pub enum Command {
    NativeQueuePreview(crate::native_queue_preview::Scope),
    Equalizer {
        change: crate::model::EqualizerChange,
        serial: u64,
    },
    StreamingQuality {
        quality: Option<spotcore::AudioQuality>,
        serial: u64,
    },
    ChapterMarkers {
        uri: String,
        serial: u64,
    },
    Jam {
        action: crate::model::JamAction,
        serial: u64,
        session_id: Option<String>,
        known_join_token: Option<String>,
        local_device_id: Option<String>,
    },
    /// Resolve a Spotify share short link to its canonical content URI.
    PreviewBlend {
        id: String,
        account: String,
        serial: u64,
    },
    JoinInvitation {
        invitation: crate::link::Invitation,
        serial: u64,
    },
    ResolveSpotifyLink {
        url: String,
        serial: u64,
    },
    SelectAccount {
        account: Option<String>,
        saved: tokio::sync::oneshot::Receiver<bool>,
    },
    EditQueueOccurrence {
        request: u64,
        scope: spotcore::web::QueueScope,
        item: (String, String),
        before: Option<(String, String)>,
        after: Option<(String, String)>,
        manual: Option<bool>,
    },
    RestoreNativeQueue {
        request: u64,
        track: String,
        uris: Vec<String>,
    },
    ClearUpcomingQueue {
        request: u64,
        scope: spotcore::web::QueueScope,
        track: String,
    },
    InsertQueueItems {
        request: u64,
        manual: bool,
        scope: spotcore::web::QueueScope,
        uris: Vec<String>,
        before: Option<(String, String)>,
        after: Option<(String, String)>,
    },
    RemoveAccount(String),
    SaveAccountPlayback {
        id: String,
        native: Option<bool>,
        key: Option<Option<String>>,
    },
    AddAccountLogin {
        serial: u64,
        cookie: Option<String>,
    },
    CancelAddAccount,
    InspectSetupEngines,
    SdkLogin,
    SdkEngine {
        native: bool,
        key: Option<String>,
    },
    SdkSignIn {
        cookie: String,
    },
    Soloist {
        enabled: bool,
        key: Option<String>,
    },

    OpenThemesFolder,
    /// Read or change the login registration, off the UI thread: it reads
    /// and writes a file, the registry or D-Bus, and the Flatpak portal may
    /// ask the person first.
    Autostart(AutostartRequest),
    /// Read the names of this computer's audio outputs, off the UI thread.
    ListOutputDevices,

    CheckPlaylistCover {
        id: String,
        request: u64,
        cover: crate::playlist_cover::Cover,
        images: Vec<crate::api::models::Image>,
    },
    ChoosePlaylistCover {
        id: String,
        request: u64,
        selected:
            std::pin::Pin<Box<dyn std::future::Future<Output = Option<rfd::FileHandle>> + Send>>,
    },
    ChooseLocalFilesFolder {
        selected:
            std::pin::Pin<Box<dyn std::future::Future<Output = Option<rfd::FileHandle>> + Send>>,
    },
    /// Find the songs in the local files folder, off the UI thread, as the
    /// player does when it starts.
    ScanLocalFiles(std::path::PathBuf),
    /// Start (or restart) the Web API sign-in in the browser.
    SignIn {
        request: u64,
        config: ProxyConfig,
        /// The listener's own app, from the sign-in screen.
        client_id: Option<String>,
    },
    CancelSignIn,
    CancelPlaybackSetup,
    SignOut(Option<String>),
    /// Authorize local playback on this computer (a separate browser grant).
    AuthorizePlayback,
    /// Reload the engine config (audio settings changed).
    RestartEngine(EngineConfig),
    /// Remove cached audio on the disk worker, keeping the active cache's accounting.
    ClearAudioCache,

    /// Rebuild the HTTP client. Restart local playback only when its HTTP
    /// proxy changed; Off, System, and SOCKS5 share a direct engine connection.
    ApplyProxy {
        request: u64,
        config: ProxyConfig,
    },
    Player(PlayerCommand),
    Api(ApiRequest),

    Accent {
        url: String,
    },
    Shutdown,

    /// Internal: an engine connection attempt finished.

    /// OS reports network reachability changed.
    NetworkStatus(bool),
    /// Internal: librespot's session ended on its own.
    Reconnect,

    /// Look for Spotify Connect receivers on the local network.
    DiscoverReceivers,
    /// Send the account to a receiver so it joins Spotify Connect.
    ActivateReceiver(Box<crate::zeroconf::Receiver>),
    /// Ask GitHub whether a newer release exists. Manual checks report every
    /// outcome; the daily check only announces a new release.
    CheckForUpdates {
        manual: bool,
        source: crate::updates::Source,
    },
    InspectUpdate,
    DownloadUpdate {
        release: crate::updates::Release,
        source: crate::updates::Source,
    },
    InstallUpdate {
        prepared: Box<crate::updates::Prepared>,
        arguments: Vec<String>,
    },
    /// The words of a track, from Spotify through SpotCore.
    Lyrics(Box<LyricsRequest>),
    /// The account's playlist tree, folders and all, from the session.
    Rootlist {
        generation: u64,
    },

    /// Check that a reconnect's pickup really started, and try again if not.
    VerifyResume,
    /// Add, replace, or remove the optional personal Web API application.
    ConfigurePersonalWebApp(Option<String>),
    /// Read a playlist's cached items from disk.
    LoadPlaylistCache {
        id: String,
        generation: u64,
    },
    /// Remember a playlist prefix on disk under its snapshot.
    StorePlaylistCache {
        id: String,
        generation: u64,
        snapshot: String,
        rows: PlaylistCacheRows,
        total: u32,
        next_offset: Option<u32>,
    },
    /// Resolve user ids to display names through the streaming session.
    UserNames(Vec<String>),
    /// Read Spotify's play counts for an album's songs or an artist's
    /// popular songs, by the album's or the artist's URI.
    PlayCounts {
        uri: String,
        generation: u64,
    },
    /// Read what friends are listening to through the streaming session,
    /// for the app's request generation.
    FriendActivity(u64),
    LoadLikedSongsCache {
        generation: u64,
    },
    StoreLikedSongsCache(crate::liked::Cache),
    /// Read the verified account's last playlist list and Home shelves.
    LoadAccountCaches {
        generation: u64,
    },
    StoreLibraryCache(crate::account_cache::Cache<Vec<Playlist>>),
    StoreHomeCache(crate::account_cache::Cache<crate::model::HomeSnapshot>),
    /// Resolve the precise type of Web API singles through the streaming session.
    AlbumTypes(Vec<String>),
    /// Ask the streaming session which saved shows are audiobooks.
    AudiobookShows(Vec<String>),
    /// Read the headers of library playlists the Web API listed blank
    /// through the streaming session.
    PlaylistHeaders(Vec<String>),
    /// Resolve Spotify's radio seeded by `seed` through the streaming session.
    Radio {
        seed: String,
        generation: u64,
    },
    SetPrereleaseSaved {
        uri: String,
        saved: bool,
        generation: u64,
    },
    /// Remove exactly these rows of a playlist through the streaming
    /// session, leaving the song's other copies (#937). Answers as
    /// `ApiResponse::PlaylistItemsChanged`.
    RemovePlaylistRows {
        playlist_id: String,
        rows: Vec<session_reads::RemovedRow>,
    },

    /// Resolve a countdown page once local playback is ready.
    Prerelease {
        uri: String,
        generation: u64,
    },
}

pub struct LyricsRequest {
    /// The track the answer is for, so a stale one is ignored.
    pub uri: String,
    pub query: crate::lyrics::Query,
    /// The local file a `spotify:local:` track plays from, whose own
    /// lyrics come before LRCLIB's.
    pub local_file: Option<std::path::PathBuf>,
}

pub enum Event {
    NativeQueuePreview {
        scope: crate::native_queue_preview::Scope,
        preview: Option<crate::native_queue_preview::Preview>,
    },
    Equalizer {
        serial: u64,
        result: Result<crate::model::EqualizerInfo, String>,
    },
    PlaybackModeWritten {
        request: u64,
        result: ApiResult<()>,
    },
    StreamingQuality {
        serial: u64,
        result: Result<crate::model::StreamingQualityInfo, String>,
    },
    QueueOccurrenceEdited {
        request: u64,
        result: Result<(), String>,
    },
    SavedAccounts(Vec<crate::model::SavedAccount>),
    AccountUi {
        account: String,
        loaded: Box<crate::account_ui::Loaded>,
    },
    ChapterMarkers {
        uri: String,
        serial: u64,
        result: Result<Vec<crate::chapter_markers::ChapterMarker>, String>,
    },
    Jam {
        action: crate::model::JamAction,
        serial: u64,
        result: Result<(serde_json::Value, Option<String>), String>,
    },
    JamRateLimited {
        retry_after: std::time::Duration,
    },
    BlendPreview {
        serial: u64,
        account: String,
        result: Result<crate::link::InvitationPreview, String>,
    },
    InvitationJoined {
        serial: u64,
        result: Result<Option<String>, String>,
    },
    SpotifyLinkResolved {
        serial: u64,
        result: Result<String, String>,
    },
    AccountAdded {
        serial: u64,
        result: Result<(String, String), String>,
    },
    SetupEngines(crate::model::SetupRequirements),
    SoloistDownloading(bool),
    SoloistDownloadProgress {
        received: u64,
        total: Option<u64>,
    },
    NativeSetupStage(spotcore::NativeSetupStage),
    ThemesInstalled,
    QueueAppendWritten {
        uri: String,
        result: Result<(), String>,
    },
    ManualQueueWritten {
        uris: Vec<String>,
        result: Result<(), String>,
    },
    /// Local snapshots for the saved account, before network authentication.
    RestoringAccount {
        user: User,
        playlists: Option<Vec<Playlist>>,
        home: Box<Option<crate::model::HomeSnapshot>>,
        liked: Option<crate::liked::Cache>,
        playlist: Option<(String, crate::model::PlaylistCache)>,
    },
    QueueChanged,
    SdkEngineStatus {
        native: bool,
        fallback: Option<String>,
    },
    Soloist(crate::playback_status::Update),
    AudioCacheCleared(Result<crate::storage::AudioCleared, crate::storage::ClearAudioError>),
    /// The folder picked in the local files dialog; `None` when cancelled.
    LocalFilesFolderChosen(Option<std::path::PathBuf>),
    /// The songs in `folder`, by the `spotify:local:` URIs they play for.
    LocalFiles {
        folder: std::path::PathBuf,
        uris: Arc<std::collections::HashMap<String, std::path::PathBuf>>,
    },
    ProxyRestored {
        config: ProxyConfig,
        password: Option<crate::credentials::ProxyPassword>,
    },
    ProxyPasswordStored,
    ProxyStorageFailed(crate::credentials::Error),
    ProxyApplied {
        request: u64,
        config: ProxyConfig,
        result: Result<bool, String>,
    },
    UpdateSupport(Result<crate::updates::Installation, String>),
    UpdateProgress {
        received: u64,
        total: u64,
    },
    UpdateDownloaded(Result<Box<crate::updates::Prepared>, String>),
    UpdateInstalling(Result<(), String>),
    PlaylistCoverChecked {
        id: String,
        request: u64,
        images: Vec<crate::api::models::Image>,
        result: Result<bool, String>,
    },
    PlaylistCoverChosen {
        id: String,
        request: u64,
        result: Result<Option<crate::playlist_cover::Cover>, String>,
    },
    Auth(AuthStatus),
    Playback(LocalPlayback),
    /// Receivers seen on the local network that Spotify has not listed.
    Receivers(Vec<crate::zeroconf::Receiver>),
    /// This computer's audio outputs, for the device picker.
    OutputDevices(Result<Vec<crate::audio_ui::DeviceInfo>, String>),
    /// Local playback opened on the device an older build saved by `name`,
    /// whose `id` the setting holds from now on.
    AudioDeviceFound {
        name: String,
        id: String,
    },
    /// Cast advertisements ready before the final browse/probe reconciliation.
    ReceiversProgress(crate::zeroconf::ReceiverUpdates),
    /// The login registration after `request`: what the system has now, or
    /// why the change failed.
    Autostart {
        request: AutostartRequest,
        result: Result<fastframe_autostart::State, String>,
    },
    ReceiverActivated {
        name: String,
        result: Result<(), String>,
    },
    Local(Box<LocalState>),
    /// Playback on another device changed; poll it now rather than later.
    RemoteChanged,
    /// The volume Spotify pushed for the device playing elsewhere, by its
    /// Connect id, on librespot's 0 to 65535 scale.
    RemoteVolume {
        device_id: String,
        volume: u16,
    },
    Api(Box<ApiResponse>),
    Accent {
        url: String,
        color: [u8; 3],
        /// The cover's colours, the accent first, for the visualizer.
        palette: Vec<[u8; 3]>,
    },
    Error(String),
    UnsupportedPlaybackControl(crate::player::PlayerCommand),
    /// GitHub answered an update check, or the request failed.
    UpdateChecked {
        manual: bool,
        result: Result<Option<crate::updates::Release>, String>,
    },
    /// Track lyrics, or `None` when unavailable.
    Lyrics {
        uri: String,
        result: Result<Option<crate::lyrics::Lyrics>, String>,
    },
    /// The account's playlist tree, folders and all, and which of its
    /// playlists take songs from this account.
    Rootlist {
        generation: u64,
        result: Result<crate::player::Rootlist, String>,
    },
    /// The result of reading a playlist cache for this load generation.
    PlaylistCache {
        account_id: String,
        id: String,
        generation: u64,
        cache: Option<PlaylistCache>,
    },
    PlaylistCacheStored {
        account_id: String,
        id: String,
        generation: u64,
        snapshot: String,
        success: bool,
    },
    /// What friends are listening to, newest first, or why it could not be
    /// read, answering the request of `generation`.
    FriendActivity {
        generation: u64,
        result: Result<Vec<session_reads::FriendActivity>, String>,
    },
    /// A user id resolved to a display name and avatar (each `None` when
    /// nothing answers).
    UserName {
        id: String,
        name: Option<String>,
        image: Option<String>,
    },
    /// Play counts by track URI for the album or artist `uri`, or why they
    /// could not be read.
    PlayCounts {
        uri: String,
        generation: u64,
        result: Result<session_reads::PageMetadata, String>,
    },
    /// Saved shows that Spotify's metadata marks as audiobooks. librespot
    /// cannot play them, so the Podcasts shelf leaves them out.
    AudiobookShows(Vec<String>),
    /// The header the streaming session read for a library playlist the
    /// Web API listed blank.
    PlaylistHeader(Box<crate::api::models::Playlist>),
    /// The songs of the radio seeded by `seed`, for the request `generation`.
    Radio {
        seed: String,
        generation: u64,
        result: Result<Vec<crate::api::models::Track>, String>,
    },
    Prerelease {
        uri: String,
        generation: u64,
        result: Result<Box<crate::prerelease::Prerelease>, String>,
    },
    PrereleaseSaved {
        uri: String,
        saved: bool,
        generation: u64,
        result: Result<(), String>,
    },
    /// Whether Spotify's internal metadata positively identifies an album as an EP.
    AlbumType {
        uri: String,
        result: Result<bool, String>,
    },
    /// The verified personal Web API app, or `None` when it is disabled.
    WebApp {
        client_id: Option<String>,
    },
    /// Whether a shared grant from before 0.14.2 is signed in.
    SharedGrant(bool),
    LikedSongsCache {
        account_id: String,
        generation: u64,
        cache: Option<crate::liked::Cache>,
    },
    /// OS reports network reachability changed.
    NetworkStatus(bool),
    AccountCaches {
        account_id: String,
        generation: u64,
        playlists: Option<Vec<Playlist>>,
        home: Option<crate::model::HomeSnapshot>,
    },
}

/// The state of playback on this computer, independent of Web API sign-in.
#[derive(Clone, Debug, PartialEq)]
pub enum LocalPlayback {
    /// Not authorized; local playback is unavailable but the app still works.
    Unavailable,
    /// The browser is open for the playback grant.
    Authorizing,
    /// Connecting the librespot engine.
    Connecting,
    /// Network path is unavailable; reconnection suspended pending reachability.
    WaitingForNetwork,
    /// This computer is a ready Spotify Connect device.
    Ready {
        device_id: String,
    },
    Failed(String),
}

/// Background services (the runtime, MPRIS, the tray) outlive individual
/// windows: the window is destroyed when it closes to the tray and created
/// again on demand. They therefore hold this handle, which repaints
/// whichever window exists, instead of an `egui::Context`.
pub use fastframe_shell::Waker;

/// The interface's handle to the runtime.
pub struct Backend {
    pub soloist_output_volume: crate::playback_status::OutputVolume,
    commands: mpsc::UnboundedSender<Command>,
    events: crate::account_events::Receiver,
    art: ArtLoader,
    sleeves: crate::sleeves::Wall,
    activity: Arc<NetActivity>,
    thread: Option<std::thread::JoinHandle<()>>,
    offline: bool,
    #[cfg(test)]
    network_statuses: std::sync::Mutex<Vec<bool>>,
    #[cfg(test)]
    playlist_item_requests: std::sync::Mutex<Vec<(String, u32, u64)>>,
    #[cfg(test)]
    playlist_sample_requests: std::sync::Mutex<Vec<(String, u32, u64)>>,
    #[cfg(test)]
    playlist_add_requests: std::sync::Mutex<Vec<ApiRequest>>,
    #[cfg(test)]
    remote_play_requests: std::sync::Mutex<Vec<ApiRequest>>,
    #[cfg(test)]
    remote_shuffle_requests: std::sync::Mutex<Vec<ApiRequest>>,
    #[cfg(test)]
    transfer_requests: std::sync::Mutex<Vec<ApiRequest>>,
    #[cfg(test)]
    queue_requests: std::sync::Mutex<Vec<ApiRequest>>,
    #[cfg(test)]
    queued_tracks: std::sync::Mutex<Vec<String>>,
    #[cfg(test)]
    player_commands: std::sync::Mutex<Vec<PlayerCommand>>,
    #[cfg(test)]
    album_type_requests: std::sync::Mutex<Vec<Vec<String>>>,
    #[cfg(test)]
    home_episode_requests: std::sync::Mutex<Vec<(Vec<String>, u64)>>,
    #[cfg(test)]
    home_feed_requests: std::sync::Mutex<Vec<(Option<String>, u64)>>,
    #[cfg(test)]
    library_cache_stores: std::sync::Mutex<Vec<crate::account_cache::Cache<Vec<Playlist>>>>,
    #[cfg(test)]
    playlist_row_removals: std::sync::Mutex<Vec<(String, Vec<session_reads::RemovedRow>)>>,
    #[cfg(test)]
    home_cache_stores:
        std::sync::Mutex<Vec<crate::account_cache::Cache<crate::model::HomeSnapshot>>>,
    #[cfg(test)]
    top_tracks_requests: std::sync::Mutex<Vec<(TopPeriod, u32, bool, u64)>>,
}

impl Backend {
    pub fn spawn(
        dirs: AppDirs,
        engine_config: EngineConfig,
        waker: Waker,
        restore_sign_in: bool,
    ) -> Self {
        let (command_tx, command_rx) = mpsc::unbounded_channel();
        let (event_tx, event_rx) = crate::account_events::channel();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("spotdesk-runtime")
            .enable_all()
            .build()
            .expect("unable to start the async runtime");
        let http = Http::from_proxy(&engine_config.proxy).unwrap_or_else(Http::unavailable);
        let art = ArtLoader::new(http.clone(), runtime.handle().clone(), dirs.art_cache_dir());
        let sleeves = crate::sleeves::Wall::new(
            http,
            runtime.handle().clone(),
            dirs.cache.join("sleeves/wall-720p-vp9.webm"),
            waker.clone(),
        );
        let activity = Arc::new(NetActivity::default());
        let soloist_output_volume = crate::playback_status::OutputVolume::default();
        let worker_activity = activity.clone();
        let worker_art = art.clone();
        let thread = std::thread::Builder::new()
            .name("spotdesk-sdk".into())
            .spawn(move || {
                let local = tokio::task::LocalSet::new();
                local.block_on(
                    &runtime,
                    crate::sdk_runtime::run(
                        dirs,
                        engine_config,
                        command_rx,
                        (event_tx, waker),
                        restore_sign_in,
                        worker_activity,
                        worker_art,
                    ),
                );
                runtime.shutdown_timeout(Duration::from_secs(2));
            })
            .expect("unable to start SDK runtime");

        Self {
            soloist_output_volume,
            commands: command_tx,
            events: event_rx,
            art,
            sleeves,
            activity,
            thread: Some(thread),
            offline: false,
            #[cfg(test)]
            network_statuses: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            playlist_item_requests: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            playlist_sample_requests: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            playlist_add_requests: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            remote_play_requests: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            remote_shuffle_requests: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            transfer_requests: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            queue_requests: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            queued_tracks: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            player_commands: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            album_type_requests: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            home_episode_requests: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            home_feed_requests: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            library_cache_stores: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            playlist_row_removals: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            home_cache_stores: std::sync::Mutex::new(Vec::new()),
            #[cfg(test)]
            top_tracks_requests: std::sync::Mutex::new(Vec::new()),
        }
    }

    /// Live network activity, for the interface's busy indicator.
    pub fn activity(&self) -> &NetActivity {
        &self.activity
    }

    /// Stops Spotify-bound commands from leaving the process; artwork and
    /// shutdown still work. Used by the demo mode and by headless tests.
    #[cfg_attr(not(any(test, feature = "demo")), allow(dead_code))]
    pub fn set_offline(&mut self, offline: bool) {
        self.offline = offline;
    }

    pub fn send(&self, command: Command) {
        #[cfg(test)]
        if let Command::StoreLibraryCache(cache) = &command {
            self.library_cache_stores
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(cache.clone());
        }
        #[cfg(test)]
        if let Command::RemovePlaylistRows { playlist_id, rows } = &command {
            self.playlist_row_removals
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push((playlist_id.clone(), rows.clone()));
        }
        #[cfg(test)]
        if let Command::StoreHomeCache(cache) = &command {
            self.home_cache_stores
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(cache.clone());
        }
        if self.offline
            && !matches!(
                command,
                Command::Accent { .. }
                    | Command::ClearAudioCache
                    | Command::Shutdown
                    | Command::CheckForUpdates { .. }
                    | Command::InspectUpdate
                    | Command::DownloadUpdate { .. }
                    | Command::InstallUpdate { .. }
            )
        {
            return;
        }
        if matches!(
            &command,
            Command::SelectAccount { .. }
                | Command::SignOut(_)
                | Command::SdkLogin
                | Command::SdkSignIn { .. }
                | Command::CancelSignIn
        ) {
            self.events.retire();
        }
        if matches!(
            &command,
            Command::SdkEngine { .. } | Command::Soloist { .. } | Command::CancelPlaybackSetup
        ) {
            self.events.retire_playback();
        }
        let _ = self.commands.send(command);
    }

    /// Construct the native dialog on the UI thread, then await and read it
    /// on the runtime. AppKit requires its window lookup on the main thread.
    pub fn choose_playlist_cover(&self, id: String, request: u64) {
        if self.offline {
            return;
        }
        let selected = rfd::AsyncFileDialog::new()
            .set_title(if id.starts_with("profile:") {
                "Choose profile photo"
            } else {
                "Choose playlist cover"
            })
            .add_filter("JPEG or PNG image", &["jpg", "jpeg", "png"])
            .pick_file();
        self.send(Command::ChoosePlaylistCover {
            id,
            request,
            selected: Box::pin(selected),
        });
    }

    /// Construct the folder dialog on the UI thread, like the cover's.
    pub fn choose_local_files_folder(&self) {
        if self.offline {
            return;
        }
        let selected = rfd::AsyncFileDialog::new()
            .set_title("Choose the local files folder")
            .pick_folder();
        self.send(Command::ChooseLocalFilesFolder {
            selected: Box::pin(selected),
        });
    }

    pub fn api(&self, request: ApiRequest) {
        #[cfg(test)]
        if let ApiRequest::HomeFeed {
            facet, generation, ..
        } = &request
        {
            self.home_feed_requests
                .lock()
                .unwrap()
                .push((facet.clone(), *generation));
        }

        #[cfg(test)]
        if matches!(
            request,
            ApiRequest::AlbumQueueTracks { .. }
                | ApiRequest::AddToQueue { .. }
                | ApiRequest::AddManyToQueue { .. }
        ) {
            self.queue_requests.lock().unwrap().push(request.clone());
        }
        #[cfg(test)]
        if matches!(
            request,
            ApiRequest::Remote {
                action: RemoteAction::Play,
                ..
            } | ApiRequest::ShufflePlay { .. }
        ) {
            self.remote_play_requests
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(request.clone());
        }
        #[cfg(test)]
        if matches!(
            request,
            ApiRequest::Remote {
                action: RemoteAction::Shuffle { .. },
                ..
            }
        ) {
            self.remote_shuffle_requests
                .lock()
                .unwrap()
                .push(request.clone());
        }
        #[cfg(test)]
        if matches!(request, ApiRequest::Transfer { .. }) {
            self.transfer_requests.lock().unwrap().push(request.clone());
        }
        #[cfg(test)]
        if matches!(
            request,
            ApiRequest::AddToPlaylist { .. }
                | ApiRequest::CheckPlaylistDuplicates { .. }
                | ApiRequest::UpdatePlaylist { .. }
        ) {
            self.playlist_add_requests
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push(request.clone());
        }
        #[cfg(test)]
        if let ApiRequest::PlaylistItems {
            id,
            offset,
            generation,
        } = &request
        {
            self.playlist_item_requests
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push((id.clone(), *offset, *generation));
        }
        #[cfg(test)]
        if let ApiRequest::PlaylistSample {
            id,
            offset,
            generation,
        } = &request
        {
            self.playlist_sample_requests
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push((id.clone(), *offset, *generation));
        }
        #[cfg(test)]
        if let ApiRequest::HomeEpisodes { shows, generation } = &request {
            self.home_episode_requests
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push((
                    shows.iter().map(|show| show.id.clone()).collect(),
                    *generation,
                ));
        }
        #[cfg(test)]
        if let ApiRequest::TopTracks {
            period,
            offset,
            full,
            generation,
        } = &request
        {
            self.top_tracks_requests
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .push((*period, *offset, *full, *generation));
        }
        self.send(Command::Api(request));
    }

    #[cfg(test)]
    pub(crate) fn take_playlist_row_removals(
        &self,
    ) -> Vec<(String, Vec<session_reads::RemovedRow>)> {
        std::mem::take(
            &mut *self
                .playlist_row_removals
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    #[cfg(test)]
    pub(crate) fn take_library_cache_stores(
        &self,
    ) -> Vec<crate::account_cache::Cache<Vec<Playlist>>> {
        std::mem::take(
            &mut *self
                .library_cache_stores
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    #[cfg(test)]
    pub(crate) fn take_home_cache_stores(
        &self,
    ) -> Vec<crate::account_cache::Cache<crate::model::HomeSnapshot>> {
        std::mem::take(
            &mut *self
                .home_cache_stores
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    #[cfg(test)]
    pub(crate) fn take_home_feed_requests(&self) -> Vec<(Option<String>, u64)> {
        std::mem::take(&mut *self.home_feed_requests.lock().unwrap())
    }

    #[cfg(test)]
    pub(crate) fn take_home_episode_requests(&self) -> Vec<(Vec<String>, u64)> {
        std::mem::take(
            &mut *self
                .home_episode_requests
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    #[cfg(test)]
    pub(crate) fn take_top_tracks_requests(&self) -> Vec<(TopPeriod, u32, bool, u64)> {
        std::mem::take(
            &mut *self
                .top_tracks_requests
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    #[cfg(test)]
    pub fn take_playlist_item_requests(&self) -> Vec<(String, u32, u64)> {
        std::mem::take(
            &mut *self
                .playlist_item_requests
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    #[cfg(test)]
    pub fn take_playlist_sample_requests(&self) -> Vec<(String, u32, u64)> {
        std::mem::take(
            &mut *self
                .playlist_sample_requests
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    #[cfg(test)]
    pub fn take_playlist_add_requests(&self) -> Vec<ApiRequest> {
        std::mem::take(
            &mut *self
                .playlist_add_requests
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    #[cfg(test)]
    pub fn take_remote_play_requests(&self) -> Vec<ApiRequest> {
        std::mem::take(
            &mut *self
                .remote_play_requests
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    #[cfg(test)]
    pub fn take_transfer_requests(&self) -> Vec<ApiRequest> {
        std::mem::take(&mut *self.transfer_requests.lock().unwrap())
    }

    #[cfg(test)]
    pub fn take_remote_shuffle_requests(&self) -> Vec<ApiRequest> {
        std::mem::take(&mut *self.remote_shuffle_requests.lock().unwrap())
    }

    #[cfg(test)]
    pub(crate) fn take_queue_requests(&self) -> Vec<ApiRequest> {
        std::mem::take(&mut *self.queue_requests.lock().unwrap())
    }

    #[cfg(test)]
    pub(crate) fn take_queued_tracks(&self) -> Vec<String> {
        std::mem::take(&mut *self.queued_tracks.lock().unwrap())
    }

    #[cfg(test)]
    pub(crate) fn take_player_commands(&self) -> Vec<PlayerCommand> {
        std::mem::take(&mut *self.player_commands.lock().unwrap())
    }

    pub fn player(&self, command: PlayerCommand) {
        #[cfg(test)]
        self.player_commands.lock().unwrap().push(command.clone());
        #[cfg(test)]
        if let PlayerCommand::AddToQueue(uri) = &command {
            self.queued_tracks.lock().unwrap().push(uri.clone());
        }
        self.send(Command::Player(command));
    }

    /// Whether the system says the internet can be reached. Without it the
    /// engine waits for it to come back instead of retrying.
    pub fn network_status(&self, reachable: bool) {
        #[cfg(test)]
        self.network_statuses
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(reachable);
        self.send(Command::NetworkStatus(reachable));
    }

    #[cfg(test)]
    pub fn take_network_statuses(&self) -> Vec<bool> {
        std::mem::take(
            &mut *self
                .network_statuses
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    pub(crate) fn album_types(&self, uris: Vec<String>) {
        #[cfg(test)]
        self.album_type_requests
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(uris.clone());
        self.send(Command::AlbumTypes(uris));
    }

    #[cfg(test)]
    pub(crate) fn take_album_type_requests(&self) -> Vec<Vec<String>> {
        std::mem::take(
            &mut *self
                .album_type_requests
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    pub fn poll(&self) -> Vec<Event> {
        self.events.poll()
    }

    pub fn art(&self) -> &ArtLoader {
        &self.art
    }

    pub(crate) fn sleeves_frame(&self, animate: bool) -> crate::sleeves::Update {
        if self.offline {
            crate::sleeves::Update::default()
        } else {
            self.sleeves.frame(animate)
        }
    }

    pub fn shutdown(&mut self) {
        self.sleeves.stop();
        self.send(Command::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

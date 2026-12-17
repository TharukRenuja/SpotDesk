//! UI state, loaded data, and pending actions.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use crate::api::models::*;

#[derive(Default)]
pub struct LibraryNavigation {
    pub folder: Option<String>,
    pub search: String,
    searches: HashMap<Option<String>, String>,
}

impl LibraryNavigation {
    pub fn navigate(&mut self, folder: Option<String>) {
        if self.folder == folder {
            return;
        }
        self.searches
            .insert(self.folder.clone(), std::mem::take(&mut self.search));
        self.folder = folder;
        self.search = self.searches.get(&self.folder).cloned().unwrap_or_default();
    }
}

pub struct PendingLibraryTree {
    pub before: Vec<crate::player::RootlistEntry>,
    pub shown: Vec<crate::player::RootlistEntry>,
    pub at: Instant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibraryAction {
    CreateFolder(String),
    MovePlaylist { uri: String, folder: Option<String> },
    SetProfile { uri: String, published: bool },
    SetTaste { uri: String, excluded: bool },
    SetAccess { uri: String, public: bool },
    BlendInvite,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JamAction {
    Start,
    StartFrom(String),
    Refresh,
    End,
    Invite,
    QueueOnly(bool),
    VolumeControl(bool),
    RemoveMember(String),
    /// Look an invite up without joining it.
    Preview(String),
    Join {
        token: String,
        listen_on_device: bool,
    },
    Leave,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LibraryCreator {
    #[default]
    All,
    You,
    Spotify,
}

#[derive(Default)]
pub struct JamState {
    pub session: Option<serde_json::Value>,
    pub invite: Option<String>,
    pub qr: Option<qrcodegen::QrCode>,
    pub show_invite: bool,
    pub show_members: bool,
    pub card_dismissed: bool,
    pub rate_limit_notified: bool,
    pub busy: bool,
    pub refreshing: bool,
    pub serial: u64,
    pub checked: Option<Instant>,
    pub retry_at: Option<Instant>,
    /// The invite being previewed, until it is joined or dismissed.
    pub preview: Option<JamJoinPreview>,
    /// Whether this account joined the guest Jam to play here rather than on
    /// the host's device. SpotDesk's own choice at join; the session does not
    /// report it back.
    pub local_playback: bool,
    /// Identifies the short-link resolution whose answer may be used.
    pub link_serial: u64,
}

/// What a Jam invite's preview says before the account joins it.
#[derive(Clone, Default)]
pub struct JamJoinPreview {
    pub token: String,
    pub session_id: Option<String>,
    pub host: String,
    pub image: Option<String>,
    /// The host's active device, as Spotify names it.
    pub device: String,
    /// Everyone already in the Jam, host first as the server lists them.
    pub members: Vec<JamMember>,
    /// The invite still names a live Jam. SpotCore answers a dead one with a
    /// null body, which is not the same as a live Jam with no member rows.
    pub active: bool,
    /// Play on this account's own device rather than the host's.
    pub listen_on_device: bool,
    pub error: Option<String>,
}

#[derive(Clone, serde::Deserialize)]
pub struct JamMember {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub username: String,
    #[serde(default, alias = "displayName")]
    pub display_name: String,
    #[serde(alias = "imageUrl")]
    pub image_url: Option<String>,
    #[serde(alias = "largeImageUrl")]
    pub large_image_url: Option<String>,
}

pub(crate) fn jam_account_id(value: &str) -> &str {
    value.strip_prefix("spotify:user:").unwrap_or(value)
}

impl JamMember {
    pub fn matches_account(&self, account: &str) -> bool {
        let account = jam_account_id(account);
        !account.is_empty()
            && [self.username.as_str(), self.id.as_str()]
                .iter()
                .any(|id| jam_account_id(id) == account)
    }

    pub fn removal_id(&self) -> &str {
        if self.id.is_empty() {
            &self.username
        } else {
            &self.id
        }
    }

    pub fn name(&self) -> &str {
        if !self.display_name.is_empty() {
            &self.display_name
        } else if !self.username.is_empty() {
            &self.username
        } else {
            &self.id
        }
    }

    pub fn image(&self) -> Option<&str> {
        self.large_image_url
            .as_deref()
            .filter(|url| !url.is_empty())
            .or(self.image_url.as_deref().filter(|url| !url.is_empty()))
    }
}

/// A session flag that Spotify's two Jam services spell in different cases.
pub(crate) fn jam_flag(session: &serde_json::Value, snake: &str, camel: &str) -> Option<bool> {
    session
        .get(snake)
        .and_then(serde_json::Value::as_bool)
        .or_else(|| session.get(camel).and_then(serde_json::Value::as_bool))
}

impl JamState {
    pub fn session_id(&self) -> Option<&str> {
        let session = self.session.as_ref()?;
        session["session_id"]
            .as_str()
            .or_else(|| session["sessionId"].as_str())
            .filter(|id| !id.is_empty())
    }

    pub fn mutation_pending(&self) -> bool {
        self.busy && !self.refreshing
    }

    /// True when the signed-in account joined someone else's Jam.
    pub fn is_guest(&self) -> bool {
        self.session.as_ref().is_some_and(|session| {
            jam_flag(session, "is_session_owner", "isSessionOwner") == Some(false)
        })
    }

    /// True when this account is in a guest Jam that plays on the host's
    /// device, so playback and queue writes have to follow the host.
    pub fn follows_host(&self) -> bool {
        self.is_guest() && !self.local_playback
    }

    /// The session's "Let others change what's playing" switch, as it last
    /// reported it. `None` until the session says.
    pub fn queue_only(&self) -> Option<bool> {
        let session = self.session.as_ref()?;
        jam_flag(session, "queue_only_mode", "queueOnlyMode")
    }

    /// Whether this account may change what plays in the Jam. A guest sharing
    /// the host's receiver follows the host's "Let others change what's
    /// playing" switch; a guest listening here still owns this computer.
    pub fn controls_allowed(&self) -> bool {
        if !self.follows_host() {
            return true;
        }
        let Some(session) = self.session.as_ref() else {
            return true;
        };
        if jam_flag(session, "active", "active") == Some(false) {
            return false;
        }
        self.queue_only() != Some(true)
    }

    /// The session's "Let others change the volume" switch. None when the
    /// host's speaker cannot set volume, which is when Spotify hides it.
    pub fn volume_control(&self) -> Option<bool> {
        let session = self.session.as_ref()?;
        match session["participantVolumeControl"]
            .as_str()
            .or_else(|| session["participant_volume_control"].as_str())?
        {
            "ENABLED" => Some(true),
            "DISABLED" => Some(false),
            _ => None,
        }
    }

    pub fn volume_allowed(&self) -> bool {
        !self.follows_host()
            || (self.volume_control() == Some(true)
                && self
                    .session
                    .as_ref()
                    .is_none_or(|session| session["active"] != false))
    }

    /// Whether the Jam's audio is paused, as the session reports it. A guest
    /// may not receive the host's Connect playback state, and this is the
    /// only sign of playing versus paused it gets.
    pub fn is_paused(&self) -> Option<bool> {
        let session = self.session.as_ref()?;
        jam_flag(session, "is_paused", "isPaused")
            .or_else(|| jam_flag(session, "is_jam_paused", "isJamPaused"))
    }

    /// The device the host's Jam plays on. Spotify names it in the session.
    pub fn host_device_id(&self) -> Option<&str> {
        let session = self.session.as_ref()?;
        session["hostActiveDeviceId"]
            .as_str()
            .or_else(|| session["host_active_device_id"].as_str())
            .or_else(|| session["hostDeviceInfo"]["deviceId"].as_str())
            .or_else(|| session["host_device_info"]["device_id"].as_str())
            .filter(|id| !id.is_empty())
    }

    /// The token another account needs to join this Jam, when the session
    /// reports it. An invite link carries the same token.
    pub fn join_token(&self) -> Option<&str> {
        let session = self.session.as_ref()?;
        let token = ["join_session_token", "joinSessionToken"]
            .iter()
            .find_map(|key| session.get(*key).and_then(serde_json::Value::as_str));
        let uri = ["join_session_uri", "joinSessionUri"]
            .iter()
            .find_map(|key| session.get(*key).and_then(serde_json::Value::as_str))
            .and_then(|uri| uri.strip_prefix("spotify:socialsession:"));
        token
            .or(uri)
            .map(str::trim)
            .filter(|token| !token.is_empty())
    }

    /// A full Spotify invite works without the short-link service.
    pub fn share_link(&self) -> Option<String> {
        let token = self.join_token()?;
        let uri = crate::link::parse(&format!("spotify:socialsession:{token}"))?;
        Some(format!(
            "https://open.spotify.com/socialsession/{}",
            uri.strip_prefix("spotify:socialsession:")?
        ))
    }

    /// The host, as the session's member list reports them.
    pub fn owner(&self) -> Option<JamMember> {
        self.session.as_ref().and_then(jam_owner)
    }

    pub fn members(&self) -> Vec<JamMember> {
        self.session.as_ref().map(jam_members).unwrap_or_default()
    }
}

/// Membership deltas require two usable lists from the same live session.
pub(crate) fn jam_member_changes(
    before: &serde_json::Value,
    after: &serde_json::Value,
    own: &str,
) -> (Vec<JamMember>, Vec<JamMember>) {
    let id = |session: &serde_json::Value| {
        session["session_id"]
            .as_str()
            .or_else(|| session["sessionId"].as_str())
            .map(str::to_owned)
            .filter(|id| !id.is_empty())
    };
    if id(before).is_none() || id(before) != id(after) || after["active"] == false {
        return (Vec::new(), Vec::new());
    }
    let complete = |session: &serde_json::Value| -> Option<Vec<JamMember>> {
        let rows = session
            .get("session_members")
            .and_then(serde_json::Value::as_array)
            .or_else(|| {
                session
                    .get("sessionMembers")
                    .and_then(serde_json::Value::as_array)
            })?;
        if rows.iter().any(|row| {
            serde_json::from_value::<JamMember>(row.clone())
                .ok()
                .is_none_or(|member| member.id.is_empty() && member.username.is_empty())
        }) {
            return None;
        }
        Some(jam_members(session))
    };
    let (Some(before), Some(after)) = (complete(before), complete(after)) else {
        return (Vec::new(), Vec::new());
    };
    if before.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let contains = |members: &[JamMember], candidate: &JamMember| {
        members.iter().any(|member| {
            member.matches_account(&candidate.id) || member.matches_account(&candidate.username)
        })
    };
    let joined = after
        .iter()
        .filter(|member| !member.matches_account(own) && !contains(&before, member))
        .cloned()
        .collect();
    let left = before
        .iter()
        .filter(|member| !member.matches_account(own) && !contains(&after, member))
        .cloned()
        .collect();
    (joined, left)
}

/// The rows a session reports, in server order and one per account. An invite
/// preview and a joined session share this shape.
pub fn jam_members(session: &serde_json::Value) -> Vec<JamMember> {
    let mut seen = std::collections::HashSet::new();
    // The Connect session and the official client's invite preview spell
    // these the same way in different cases.
    session["session_members"]
        .as_array()
        .or_else(|| session["sessionMembers"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|row| serde_json::from_value::<JamMember>(row.clone()).ok())
        .filter(|member| {
            let key = if member.username.is_empty() {
                &member.id
            } else {
                &member.username
            };
            !key.is_empty() && seen.insert(key.clone())
        })
        .collect()
}

/// The session's host, matched by the owner id the session reports. The
/// server lists the host first, so an unreadable owner id still names them
/// rather than the sheet falling back to "Friend".
pub fn jam_owner(session: &serde_json::Value) -> Option<JamMember> {
    let owner = session["session_owner_id"]
        .as_str()
        .or_else(|| session["sessionOwnerId"].as_str())
        .filter(|id| !id.is_empty());
    let members = jam_members(session);
    owner
        .and_then(|owner| {
            members
                .iter()
                .find(|member| member.id == owner || member.username == owner)
                .cloned()
        })
        .or_else(|| members.into_iter().next())
}

/// The preview of an invite `session_info` answered with. The account's own
/// tier picks the playback target the sheet opens on.
pub fn jam_preview(token: String, info: &serde_json::Value, premium: bool) -> JamJoinPreview {
    let info = info.get("session").unwrap_or(info);
    let owner = jam_owner(info);
    JamJoinPreview {
        token,
        session_id: info
            .get("session_id")
            .or_else(|| info.get("sessionId"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        host: owner
            .as_ref()
            .map(|member| member.name().to_owned())
            .unwrap_or_default(),
        image: owner
            .as_ref()
            .and_then(|member| member.image().map(str::to_owned)),
        device: info["host_device_info"]["device_name"]
            .as_str()
            .or_else(|| info["hostDeviceInfo"]["deviceName"].as_str())
            .unwrap_or_default()
            .to_owned(),
        members: jam_members(info),
        // The server's "this session is gone" answer is an empty body, which
        // SpotCore maps from a 404 to null. Member rows are not the signal.
        active: info.is_object(),
        listen_on_device: premium,
        error: None,
    }
}

pub fn jam_can_remove(session: &serde_json::Value, member_id: &str) -> bool {
    let Some(owner) = session["session_owner_id"]
        .as_str()
        .or_else(|| session["sessionOwnerId"].as_str())
        .filter(|id| !id.is_empty())
    else {
        return false;
    };
    jam_flag(session, "is_session_owner", "isSessionOwner") == Some(true)
        && !member_id.is_empty()
        && member_id != owner
        && jam_members(session).iter().any(|member| {
            member.removal_id() == member_id && member.id != owner && member.username != owner
        })
}

#[derive(Default)]
pub struct ChapterMarkers {
    pub uri: Option<String>,
    pub rows: Loadable<Arc<Vec<crate::chapter_markers::ChapterMarker>>>,
    pub serial: u64,
}

/// One table row: the playable, when it was added, who added it.
pub type TableItem = (PlayableItem, Option<String>, Option<String>);

/// Cached track-table rows for one page.
///
/// Lives on the app, not in egui temp data, so it dies with page eviction,
/// sign-out, and `reset_data`. A generation token stops a recreated page
/// from reusing a stale copy that still has the old revision number.
pub struct TableRowsCache {
    pub generation: u64,
    pub items_revision: u64,
    pub user_names_revision: u64,
    pub items: Arc<Vec<TableItem>>,
    /// Playlist rows retain their server slots, including gaps for unavailable items.
    pub playlist_positions: Option<Arc<Vec<usize>>>,
    pub playlist_raw_count: usize,
    pub playlist_duration_ms: u64,
    pub playlist_owner: Option<(Option<String>, String)>,
    /// Set only when the next revision extends this cached playlist prefix.
    pub playlist_append_revision: Option<u64>,
}

impl TableRowsCache {
    /// Retained heap for this cache: nested track/episode metadata, not just
    /// the top-level URI and title.
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.items.capacity() * std::mem::size_of::<TableItem>()
            + self.playlist_positions.as_ref().map_or(0, |positions| {
                positions.capacity() * std::mem::size_of::<usize>()
            })
            + self.playlist_owner.as_ref().map_or(0, |(id, name)| {
                id.as_ref().map_or(0, String::len) + name.len()
            })
            + self
                .items
                .iter()
                .map(|(item, added, by)| {
                    playable_retained_bytes(item)
                        + added.as_ref().map(String::len).unwrap_or(0)
                        + by.as_ref().map(String::len).unwrap_or(0)
                })
                .sum::<usize>()
    }
}

fn playable_retained_bytes(item: &PlayableItem) -> usize {
    match item {
        PlayableItem::Track(track) => track_retained_bytes(track),
        PlayableItem::Episode(episode) => episode_retained_bytes(episode),
    }
}

// Estimates include retained vector/string storage; allocator and tree-node overhead is approximate.
fn vec_heap_bytes<T>(items: &Vec<T>, nested: impl Fn(&T) -> usize) -> usize {
    items.capacity() * std::mem::size_of::<T>() + items.iter().map(nested).sum::<usize>()
}

fn optional_string_bytes(value: &Option<String>) -> usize {
    value.as_ref().map_or(0, String::capacity)
}

fn loaded_heap_bytes<T>(value: &Loadable<T>, nested: impl Fn(&T) -> usize) -> usize {
    match value {
        Loadable::Loaded(value) => nested(value),
        Loadable::Failed(error) => error.capacity(),
        _ => 0,
    }
}

fn paged_heap_bytes<T>(list: &PagedList<T>, nested: fn(&T) -> usize) -> usize {
    vec_heap_bytes(&list.items, nested)
        + list
            .windows
            .values()
            .map(|items| vec_heap_bytes(items, nested))
            .sum::<usize>()
        + list.windows.len()
            * (std::mem::size_of::<(u32, Vec<T>)>() + 3 * std::mem::size_of::<usize>())
        + optional_string_bytes(&list.error)
}

fn artist_ref_retained_bytes(artist: &ArtistRef) -> usize {
    artist.name.capacity() + optional_string_bytes(&artist.id) + optional_string_bytes(&artist.uri)
}

fn image_retained_bytes(images: &Vec<Image>) -> usize {
    vec_heap_bytes(images, |image| image.url.capacity())
}

fn album_retained_bytes(album: &Album) -> usize {
    album.id.capacity()
        + album.name.capacity()
        + album.uri.capacity()
        + optional_string_bytes(&album.album_type)
        + optional_string_bytes(&album.album_group)
        + optional_string_bytes(&album.release_date)
        + optional_string_bytes(&album.label)
        + optional_string_bytes(&album.external_urls.spotify)
        + image_retained_bytes(&album.images)
        + vec_heap_bytes(&album.artists, artist_ref_retained_bytes)
        + vec_heap_bytes(&album.genres, String::capacity)
        + album.tracks.as_ref().map_or(0, |page| {
            vec_heap_bytes(&page.items, track_retained_bytes) + optional_string_bytes(&page.next)
        })
}

fn track_retained_bytes(track: &Track) -> usize {
    track.name.capacity()
        + track.uri.capacity()
        + optional_string_bytes(&track.id)
        + optional_string_bytes(&track.queue_added_by)
        + optional_string_bytes(&track.queue_uid)
        + optional_string_bytes(&track.external_ids.isrc)
        + optional_string_bytes(&track.external_urls.spotify)
        + track.linked_from.as_ref().map_or(0, |linked| {
            linked.uri.capacity() + optional_string_bytes(&linked.id)
        })
        + vec_heap_bytes(&track.artists, artist_ref_retained_bytes)
        + track.album.as_ref().map_or(0, album_retained_bytes)
}

fn show_retained_bytes(show: &Show) -> usize {
    show.id.capacity()
        + show.name.capacity()
        + show.uri.capacity()
        + show.publisher.capacity()
        + show.description.capacity()
        + image_retained_bytes(&show.images)
        + optional_string_bytes(&show.external_urls.spotify)
        + show.episodes.as_ref().map_or(0, |page| {
            vec_heap_bytes(&page.items, episode_retained_bytes) + optional_string_bytes(&page.next)
        })
}

fn episode_retained_bytes(episode: &Episode) -> usize {
    episode.id.capacity()
        + episode.name.capacity()
        + episode.uri.capacity()
        + episode.description.capacity()
        + optional_string_bytes(&episode.queue_added_by)
        + optional_string_bytes(&episode.queue_uid)
        + optional_string_bytes(&episode.release_date)
        + optional_string_bytes(&episode.external_urls.spotify)
        + image_retained_bytes(&episode.images)
        + episode.show.as_ref().map_or(0, show_retained_bytes)
}

fn playlist_item_heap_bytes(row: &PlaylistItem) -> usize {
    row.item
        .iter()
        .chain(&row.track)
        .map(playable_retained_bytes)
        .sum::<usize>()
        + optional_string_bytes(&row.added_at)
        + row
            .added_by
            .as_ref()
            .map_or(0, |user| optional_string_bytes(&user.id))
}

fn playlist_heap_bytes(playlist: &Playlist) -> usize {
    playlist.id.capacity()
        + playlist.name.capacity()
        + playlist.uri.capacity()
        + optional_string_bytes(&playlist.description)
        + optional_string_bytes(&playlist.snapshot_id)
        + optional_string_bytes(&playlist.owner.id)
        + optional_string_bytes(&playlist.owner.display_name)
        + optional_string_bytes(&playlist.owner.uri)
        + optional_string_bytes(&playlist.external_urls.spotify)
        + image_retained_bytes(&playlist.images)
}

fn artist_heap_bytes(artist: &Artist) -> usize {
    artist.id.capacity()
        + artist.name.capacity()
        + artist.uri.capacity()
        + image_retained_bytes(&artist.images)
        + vec_heap_bytes(&artist.genres, String::capacity)
        + optional_string_bytes(&artist.external_urls.spotify)
}

impl PlaylistPage {
    pub(crate) fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + paged_heap_bytes(&self.items, playlist_item_heap_bytes)
            + loaded_heap_bytes(&self.playlist, playlist_heap_bytes)
            + self.filter.capacity()
            + self
                .contributors
                .iter()
                .chain(&self.local_additions)
                .map(|value| {
                    value.capacity()
                        + std::mem::size_of::<String>()
                        + 3 * std::mem::size_of::<usize>()
                })
                .sum::<usize>()
            + optional_string_bytes(&self.optimistic_snapshot)
            + self
                .cache_write_pending
                .as_ref()
                .map_or(0, |pending| pending.snapshot.capacity())
            + self.pending_cache.as_ref().map_or(0, |cache| {
                cache.snapshot.capacity() + vec_heap_bytes(&cache.items, playlist_item_heap_bytes)
            })
    }
}

impl AlbumPage {
    pub(crate) fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + loaded_heap_bytes(&self.album, album_retained_bytes)
            + paged_heap_bytes(&self.tracks, track_retained_bytes)
            + self.prerelease.as_ref().map_or(0, |release| {
                release.uri.capacity()
                    + album_retained_bytes(&release.album)
                    + vec_heap_bytes(&release.tracks, |track| {
                        track.as_ref().map_or(0, track_retained_bytes)
                    })
                    + optional_string_bytes(&release.save_error)
                    + optional_string_bytes(&release.artist_image)
            })
    }
}

impl ArtistPage {
    pub(crate) fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + loaded_heap_bytes(&self.artist, artist_heap_bytes)
            + loaded_heap_bytes(&self.top_tracks, |tracks| {
                vec_heap_bytes(tracks, track_retained_bytes)
            })
            + loaded_heap_bytes(&self.related, |artists| {
                vec_heap_bytes(artists, artist_heap_bytes)
            })
            + self.albums.capacity() * std::mem::size_of::<(String, PagedList<Album>)>()
            + self
                .albums
                .iter()
                .map(|(name, albums)| {
                    name.capacity() + paged_heap_bytes(albums, album_retained_bytes)
                })
                .sum::<usize>()
    }
}

impl ShowPage {
    pub(crate) fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + loaded_heap_bytes(&self.show, show_retained_bytes)
            + paged_heap_bytes(&self.episodes, episode_retained_bytes)
    }
}

impl RadioPage {
    pub(crate) fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + loaded_heap_bytes(&self.songs, |tracks| {
                vec_heap_bytes(tracks, track_retained_bytes)
            })
            + optional_string_bytes(&self.name)
            + image_retained_bytes(&self.images)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProfileSection {
    Playlists,
    Followers,
    Following,
}

/// Every screen the central panel can show.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Home,
    TopSongs,
    /// The songs of the latest releases from followed artists.
    NewReleases,
    Search,
    Browse(String),
    LikedSongs,
    Albums,
    Artists,
    Podcasts,
    Episodes,
    Playlist(String),
    Album(String),
    Artist(String),
    Profile(String),
    ProfileSection(String, ProfileSection),
    ArtistDiscography(String),
    Show(String),
    /// Spotify's radio seeded by a song, playlist, album, or artist, by the
    /// seed's URI.
    Radio(String),
    Queue,
    Settings,
}

impl Page {
    pub fn encode(&self) -> String {
        match self {
            Page::Home => "home".into(),
            Page::TopSongs => "stats".into(),
            Page::NewReleases => "new-releases".into(),
            Page::Search => "search".into(),
            Page::Browse(uri) => format!("browse:{uri}"),
            Page::LikedSongs => "liked".into(),
            Page::Albums => "albums".into(),
            Page::Artists => "artists".into(),
            Page::Podcasts => "podcasts".into(),
            Page::Episodes => "episodes".into(),
            Page::Playlist(id) => format!("playlist:{id}"),
            Page::Album(id) => format!("album:{id}"),
            Page::Artist(id) => format!("artist:{id}"),
            Page::Profile(id) => format!("profile:{id}"),
            Page::ProfileSection(id, section) => {
                let kind = match section {
                    ProfileSection::Playlists => "profile-playlists",
                    ProfileSection::Followers => "profile-followers",
                    ProfileSection::Following => "profile-following",
                };
                format!("{kind}:{id}")
            }
            Page::ArtistDiscography(id) => format!("artist-discography:{id}"),
            Page::Show(id) => format!("show:{id}"),
            Page::Radio(seed) => format!("radio:{seed}"),
            Page::Queue => "queue".into(),
            Page::Settings => "settings".into(),
        }
    }

    pub fn decode(text: &str) -> Option<Self> {
        Some(match text {
            "home" => Page::Home,
            "top-songs" | "stats" => Page::TopSongs,
            "new-releases" => Page::NewReleases,
            "search" => Page::Search,
            "liked" => Page::LikedSongs,
            "albums" => Page::Albums,
            "artists" => Page::Artists,
            "podcasts" => Page::Podcasts,
            "episodes" => Page::Episodes,
            "queue" => Page::Queue,
            "settings" => Page::Settings,
            other => {
                let (kind, id) = other.split_once(':')?;
                match kind {
                    "browse"
                        if id.starts_with("spotify:genre:")
                            || id.starts_with("spotify:page:")
                            || id.starts_with("spotify:section:") =>
                    {
                        Page::Browse(id.into())
                    }
                    "playlist" => Page::Playlist(id.into()),
                    "album" => Page::Album(id.into()),
                    "artist" => Page::Artist(id.into()),
                    "profile" => Page::Profile(id.into()),
                    "profile-playlists" => {
                        Page::ProfileSection(id.into(), ProfileSection::Playlists)
                    }
                    "profile-followers" => {
                        Page::ProfileSection(id.into(), ProfileSection::Followers)
                    }
                    "profile-following" => {
                        Page::ProfileSection(id.into(), ProfileSection::Following)
                    }
                    "artist-discography" => Page::ArtistDiscography(id.into()),
                    "show" => Page::Show(id.into()),
                    "radio" if crate::util::station_uri(id).is_some() => Page::Radio(id.into()),
                    _ => return None,
                }
            }
        })
    }

    /// Opens whatever a Spotify URI points at.
    pub fn from_uri(uri: &str) -> Option<Self> {
        if crate::util::is_saved_episodes(uri) {
            return Some(Page::Episodes);
        }
        let mut parts = uri.split(':');
        let _ = parts.next()?;
        let kind = parts.next()?;
        let id = parts.next()?.to_string();
        Some(match kind {
            "playlist" => Page::Playlist(id),
            "album" => Page::Album(id),
            "artist" => Page::Artist(id),
            "user" => Page::Profile(id),
            "show" => Page::Show(id),
            "audiobook" => Page::Show(uri.to_owned()),
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum QueueTab {
    #[default]
    Queue,
    Recents,
}

impl QueueTab {
    pub fn encode(self) -> &'static str {
        match self {
            Self::Queue => "queue",
            Self::Recents => "recents",
        }
    }

    pub fn decode(text: &str) -> Option<Self> {
        match text {
            "queue" => Some(Self::Queue),
            "recents" => Some(Self::Recents),
            // Backward compatibility with the old tab name.
            "recently_played" => Some(Self::Recents),
            _ => None,
        }
    }
}

pub fn streaming_quality_options(premium: bool) -> &'static [spotcore::AudioQuality] {
    use spotcore::AudioQuality::*;
    if premium {
        &[Auto, Low, Normal, High, VeryHigh]
    } else {
        &[Auto, Low, Normal, High]
    }
}

#[derive(Clone, Debug)]
pub struct StreamingQualityInfo {
    pub available: Option<Vec<spotcore::AudioQuality>>,
    pub reported: Option<spotcore::AudioQuality>,
    pub lossless: bool,
    pub bitrate_bps: Option<u64>,
    pub sample_rate_hz: Option<u32>,
}

impl StreamingQualityInfo {
    /// A reported stream rate, or the quality preset's nominal display value.
    pub fn bitrate_kbps(&self) -> Option<u32> {
        if let Some(rate) = self.bitrate_bps.filter(|rate| *rate > 0) {
            return u32::try_from(rate / 1000).ok().filter(|rate| *rate > 0);
        }
        use spotcore::AudioQuality::*;
        match self.reported? {
            Low => Some(24),
            Normal => Some(96),
            High => Some(256),
            VeryHigh => Some(320),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct EqualizerInfo {
    pub enabled: bool,
    pub gains: [f64; 6],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EqualizerChange {
    Read,
    Enabled(bool),
    Gains([f64; 6]),
    Preset(spotcore::web::EqualizerPreset),
}

#[derive(Default)]
pub struct Equalizer {
    pub state: Loadable<EqualizerInfo>,
    pub pending: Option<EqualizerChange>,
    pub selected: Option<Option<spotcore::web::EqualizerPreset>>,
    pub serial: u64,
}
impl Equalizer {
    pub fn reset(&mut self) {
        *self = Self {
            serial: self.serial.wrapping_add(1),
            ..Default::default()
        };
    }
}

#[derive(Default)]
pub struct StreamingQuality {
    pub state: Loadable<StreamingQualityInfo>,
    pub pending: Option<spotcore::AudioQuality>,
    pub restore_attempted: bool,
    pub refreshing: bool,
    pub checked: Option<Instant>,
    pub sampled_track: Option<String>,
    pub serial: u64,
}
impl StreamingQuality {
    pub fn reset(&mut self) {
        *self = Self {
            serial: self.serial.wrapping_add(1),
            ..Default::default()
        };
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Loadable<T> {
    #[default]
    NotLoaded,
    Loading,
    Loaded(T),
    Failed(String),
}

impl<T> Loadable<T> {
    pub fn get(&self) -> Option<&T> {
        match self {
            Loadable::Loaded(value) => Some(value),
            _ => None,
        }
    }

    pub fn get_mut(&mut self) -> Option<&mut T> {
        match self {
            Loadable::Loaded(value) => Some(value),
            _ => None,
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, Loadable::Loading)
    }

    pub fn needs_load(&self) -> bool {
        matches!(self, Loadable::NotLoaded | Loadable::Failed(_))
    }

    pub fn from_result<E: std::fmt::Display>(result: Result<T, E>) -> Self {
        match result {
            Ok(value) => Loadable::Loaded(value),
            Err(error) => Loadable::Failed(error.to_string()),
        }
    }

    /// Keeps an already loaded value when a refresh fails.
    pub fn refresh<E: std::fmt::Display>(&mut self, result: Result<T, E>) {
        if result.is_ok() || self.get().is_none() {
            *self = Self::from_result(result);
        }
    }
}

/// An offset-paginated list that loads on demand as the user scrolls.
#[derive(Clone, Debug)]
pub struct PagedList<T> {
    pub items: Vec<T>,
    /// Spotify offset of the first item. Nonzero for a directly opened page.
    pub base_offset: u32,
    pub windows: std::collections::BTreeMap<u32, Vec<T>>,
    pub window_request: Option<u32>,
    pub total: Option<u32>,
    pub next_offset: Option<u32>,
    pub loading: bool,
    pub error: Option<String>,
    pub loaded_once: bool,
    pub revision: u64,
}

impl<T> Default for PagedList<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            base_offset: 0,
            windows: Default::default(),
            window_request: None,
            total: None,
            next_offset: Some(0),
            loading: false,
            error: None,
            loaded_once: false,
            revision: 0,
        }
    }
}

impl<T> PagedList<T> {
    /// Select a cached window, or reserve a direct request for the visible row.
    /// Adjacent windows merge on arrival, so a viewport can cross page edges.
    pub fn window_at(&mut self, position: u32, size: u32) -> Option<u32> {
        if self.loading
            || self.error.is_some()
            || size == 0
            || self.total.is_none_or(|total| position >= total)
            || (self.base_offset..self.base_offset.saturating_add(self.items.len() as u32))
                .contains(&position)
        {
            return None;
        }
        let cached = self
            .windows
            .range(..=position)
            .next_back()
            .filter(|(start, items)| position < start.saturating_add(items.len() as u32))
            .map(|(start, _)| *start);
        if let Some(start) = cached {
            self.save_window();
            self.items = self.windows.remove(&start).unwrap();
            self.base_offset = start;
            self.loaded_once = true;
            self.join_windows();
            self.revision = self.revision.wrapping_add(1);
            return None;
        }
        let offset = position / size * size;
        let end = self.base_offset.saturating_add(self.items.len() as u32);
        // Adjacent reads extend the visible window; only a distant jump swaps it.
        if offset > end || offset.saturating_add(size) < self.base_offset {
            self.save_window();
            self.base_offset = offset;
            self.loaded_once = false;
            self.next_offset = Some(offset);
            self.revision = self.revision.wrapping_add(1);
        }
        self.window_request = Some(offset);
        self.loading = true;
        Some(offset)
    }

    fn save_window(&mut self) {
        if !self.items.is_empty() {
            self.windows
                .insert(self.base_offset, std::mem::take(&mut self.items));
        }
    }

    /// Edits or refreshes invalidate other windows' server positions.
    pub fn clear_windows(&mut self) {
        self.windows.clear();
        self.window_request = None;
    }

    fn join_windows(&mut self) {
        // The incoming page wins overlaps; retain cached rows on either side.
        loop {
            let end = self.base_offset.saturating_add(self.items.len() as u32);
            let adjacent = self
                .windows
                .iter()
                .find(|(start, items)| {
                    **start <= end && start.saturating_add(items.len() as u32) >= self.base_offset
                })
                .map(|(start, _)| *start);
            let Some(start) = adjacent else {
                break;
            };
            let mut other = self.windows.remove(&start).unwrap();
            let other_end = start.saturating_add(other.len() as u32);
            if start < self.base_offset {
                let tail = if other_end > end {
                    other.split_off((end - start) as usize)
                } else {
                    Vec::new()
                };
                other.truncate((self.base_offset - start) as usize);
                other.append(&mut self.items);
                other.extend(tail);
                self.items = other;
                self.base_offset = start;
            } else if other_end > end {
                self.items
                    .extend(other.into_iter().skip((end - start) as usize));
            }
        }
        self.next_offset = Some(self.base_offset.saturating_add(self.items.len() as u32))
            .filter(|end| self.total.is_some_and(|total| *end < total));
    }

    pub fn reset(&mut self) {
        *self = Self {
            revision: self.revision.wrapping_add(1),
            ..Default::default()
        };
    }

    pub fn can_load_more(&self) -> bool {
        !self.loading && (self.window_request.is_some() || self.next_offset.is_some())
    }

    pub fn is_complete(&self) -> bool {
        self.loaded_once && self.base_offset == 0 && self.next_offset.is_none()
    }

    pub fn absorb(&mut self, offset: u32, page: Page_<T>) {
        let window = self.window_request.take().is_some();
        let next_offset = page.next_offset();
        if window {
            if self.total.is_some_and(|total| total != page.total) {
                self.clear_windows();
                self.items.clear();
            } else {
                self.save_window();
            }
            self.base_offset = offset;
            self.items = page.items;
        } else {
            if offset == 0 {
                self.clear_windows();
                self.items.clear();
                self.base_offset = 0;
            } else if !self.loaded_once {
                self.items.clear();
                self.base_offset = offset;
            }
            let relative = offset.saturating_sub(self.base_offset) as usize;
            if relative < self.items.len() {
                self.items.truncate(relative);
            }
            self.items.extend(page.items);
        }
        self.total = Some(page.total);
        self.next_offset = next_offset;
        if window || !self.windows.is_empty() {
            self.join_windows();
        }
        self.loading = false;
        self.error = None;
        self.loaded_once = true;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn retain<F>(&mut self, f: F)
    where
        F: FnMut(&T) -> bool,
    {
        self.items.retain(f);
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn reorder(&mut self, from: usize, to: usize) {
        if from < self.items.len() && to <= self.items.len() {
            let item = self.items.remove(from);
            let insert_at = if to > from { to - 1 } else { to };
            self.items.insert(insert_at.min(self.items.len()), item);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Adopt a disk prefix without replacing a distant viewport or its request.
    pub fn adopt_cached_prefix(&mut self, items: Vec<T>, total: u32, next_offset: Option<u32>) {
        if self.base_offset == 0 && self.window_request.is_none() {
            self.restore_cached(items, total, next_offset);
        } else {
            if self.base_offset == 0 {
                self.items = items;
                self.next_offset = next_offset;
                self.loaded_once = true;
            } else {
                self.windows.insert(0, items);
            }
            self.total = Some(total);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn restore_cached(&mut self, items: Vec<T>, total: u32, next_offset: Option<u32>) {
        self.clear_windows();
        self.items = items;
        self.base_offset = 0;
        self.total = Some(total);
        self.next_offset = next_offset;
        self.loading = false;
        self.loaded_once = true;
        self.error = None;
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn fail(&mut self, error: String) {
        self.loading = false;
        self.error = Some(error);
        self.loaded_once = true;
    }

    pub fn reset_at(&mut self, offset: u32) {
        self.reset();
        self.base_offset = offset;
        self.next_offset = Some(offset);
    }
}

type Page_<T> = crate::api::models::Page<T>;

/// Selected track-table rows for batch actions.
///
/// Selection belongs to one page and clears when sorting, filtering, or paging
/// changes the row order.
#[derive(Clone, Debug, Default)]
pub struct RowSelection {
    pub rows: std::collections::BTreeSet<usize>,
    /// Row used as the anchor for shift-click ranges.
    pub anchor: Option<usize>,
}

/// Selection behavior for a row click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowPick {
    /// Select only this row.
    Only,
    /// Toggle this row.
    Toggle,
    /// Everything from the anchor to here.
    Range,
}

/// A cursor-paginated list (followed artists).
#[derive(Clone, Debug)]
pub struct CursorList<T> {
    pub items: Vec<T>,
    pub after: Option<String>,
    pub loading: bool,
    pub error: Option<String>,
    pub loaded_once: bool,
    pub complete: bool,
}

impl<T> Default for CursorList<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            after: None,
            loading: false,
            error: None,
            loaded_once: false,
            complete: false,
        }
    }
}

impl<T> CursorList<T> {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn can_load_more(&self) -> bool {
        !self.loading && !self.complete
    }
}

#[derive(Clone, Debug, Default)]
pub struct PlaylistMenuState {
    pub public: Option<bool>,
    pub published: Option<bool>,
    pub excluded: Option<bool>,
}

#[derive(Default)]
pub struct Library {
    pub busy: bool,
    pub playlist_menu_serial: u64,
    pub playlist_menu: HashMap<String, (Instant, u64, Loadable<PlaylistMenuState>)>,
    pub blend_invite: Loadable<String>,
    pub blend_copied_at: Option<Instant>,
    pub pending_tree: Option<PendingLibraryTree>,
    pub playlists: Loadable<Vec<Playlist>>,
    pub playlists_next: Option<u32>,
    /// Which load of the playlists the pages on their way belong to. Every
    /// load from the top takes a new one, so a page asked for by an earlier
    /// load is not taken into the new list, even at the same offset.
    pub playlists_generation: u64,
    /// The later playlist page on its way, so a second answer for a page
    /// already taken adds nothing.
    pub playlists_asked: Option<u32>,
    /// When the load on its way began, or `None` when none is.
    pub playlists_loading_since: Option<Instant>,
    /// The pages of a reload while the previous list stays shown. The new
    /// list replaces it whole once its last page arrives, so the sidebar
    /// never shrinks to the first page and grows back.
    pub playlists_incoming: Option<Vec<Playlist>>,
    /// Playlists created or removed here, held over loads that may not
    /// show the change yet.
    pub playlists_edits: Vec<PlaylistEdit>,
    /// When a load that Spotify turned away is asked for again.
    pub playlists_retry_at: Option<Instant>,
    /// The list shown is whole: every page of one load, or a restored
    /// cache. Only a whole list is saved for the next start.
    pub playlists_whole: bool,
    pub liked: PagedList<SavedTrack>,
    pub albums: PagedList<SavedAlbum>,
    pub artists: CursorList<Artist>,
    pub shows: PagedList<SavedShow>,
    pub audiobooks: PagedList<SavedShow>,
    pub episodes: PagedList<SavedEpisode>,
    pub filter: String,
}

/// A playlist created or removed here, shown that way whatever a load that
/// began before Spotify confirmed it says.
#[derive(Clone, Debug)]
pub struct PlaylistEdit {
    pub uri: String,
    /// The playlist to list, or `None` when it was removed.
    pub added: Option<Playlist>,
    /// The first load that can tell of the change: one asked for after
    /// Spotify confirmed it. `None` while it is unconfirmed.
    pub settled_by: Option<u64>,
}

/// Time range for top tracks affinity rankings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TopPeriod {
    #[default]
    ShortTerm,
    MediumTerm,
    LongTerm,
}

impl TopPeriod {
    pub const ALL: [TopPeriod; 3] = [Self::ShortTerm, Self::MediumTerm, Self::LongTerm];

    pub fn as_spotify(self) -> &'static str {
        match self {
            Self::ShortTerm => "short_term",
            Self::MediumTerm => "medium_term",
            Self::LongTerm => "long_term",
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::ShortTerm => 0,
            Self::MediumTerm => 1,
            Self::LongTerm => 2,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::MediumTerm,
            2 => Self::LongTerm,
            _ => Self::ShortTerm,
        }
    }

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::gettext;
        match self {
            Self::ShortTerm => gettext(locale, "Last 4 weeks"),
            Self::MediumTerm => gettext(locale, "Last 6 months"),
            Self::LongTerm => gettext(locale, "All Time"),
        }
    }

    pub fn subtitle(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::gettext;
        match self {
            Self::ShortTerm => gettext(
                locale,
                "Calculated from your listening over approximately the last 4 weeks.",
            ),
            Self::MediumTerm => gettext(
                locale,
                "Calculated from your listening over approximately the last 6 months.",
            ),
            Self::LongTerm => gettext(
                locale,
                "Calculated from several years of listening history.",
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatsTab {
    #[default]
    Songs,
    Artists,
    History,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatsSort {
    #[default]
    Rank,
    Title,
    Artist,
    Album,
    Duration,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HistoryPeriod {
    #[default]
    All,
    Day,
    Week,
    Month,
    Year,
}

impl HistoryPeriod {
    pub const ALL: [Self; 5] = [Self::All, Self::Day, Self::Week, Self::Month, Self::Year];

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::gettext;
        match self {
            Self::All => gettext(locale, "All Time"),
            Self::Day => gettext(locale, "Past 24 hours"),
            Self::Week => gettext(locale, "Past week"),
            Self::Month => gettext(locale, "Past month"),
            Self::Year => gettext(locale, "Past year"),
        }
    }

    pub fn seconds(self) -> Option<i64> {
        match self {
            Self::All => None,
            Self::Day => Some(86_400),
            Self::Week => Some(7 * 86_400),
            Self::Month => Some(30 * 86_400),
            Self::Year => Some(365 * 86_400),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatsOptions {
    pub tab: StatsTab,
    pub query: String,
    pub liked_only: bool,
    pub sort: StatsSort,
    pub descending: bool,
    pub history_period: HistoryPeriod,
}

#[derive(Default)]
pub struct StatsData {
    pub recents: PagedList<crate::spotify_recents::Row>,
    pub recents_generation: u64,
    pub credits_serial: u64,
    pub options: StatsOptions,
    pub artists: [Loadable<Vec<Artist>>; 3],
    pub generations: [u64; 3],
    pub loading: [bool; 3],
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct CachedHomeFeed {
    pub feed: Arc<spotcore::web::HomeFeed>,
    pub fetched_at: i64,
}

impl CachedHomeFeed {
    pub fn fresh_at(&self, now: i64) -> bool {
        (0..600).contains(&now.saturating_sub(self.fetched_at))
    }
}

#[derive(Default)]
pub struct HomeData {
    /// Missing artwork in priority order; invalidated when feeds or artwork change.
    pub artwork_missing: Option<Vec<String>>,
    pub artwork: std::collections::HashMap<String, Vec<spotcore::Image>>,
    pub artwork_attempts: std::collections::HashMap<String, u8>,
    pub artwork_loading: bool,
    pub artwork_due: Option<Instant>,
    pub feeds: std::collections::BTreeMap<String, CachedHomeFeed>,
    pub feed_due: Option<Instant>,
    pub feed_retry_at: Option<Instant>,
    pub feed_failures: u32,
    pub new_releases_at: i64,
    pub stats: StatsData,
    pub feed: Loadable<Arc<spotcore::web::HomeFeed>>,
    pub feed_filters: Vec<spotcore::web::HomeFilter>,
    pub feed_generation: u64,
    pub feed_loading: bool,
    pub feed_error: Option<String>,
    pub facet: Option<String>,
    pub recently_played: Loadable<Vec<PlayHistory>>,
    pub top_artists: Loadable<Vec<Artist>>,
    /// Active period selected for top songs.
    pub top_period: TopPeriod,
    /// Whether the user has chosen a period during this session, preventing
    /// late cache restoration from overriding their selection.
    pub top_period_selected: bool,
    /// The 20-track preview shown on Home for the active period.
    pub top_tracks: Loadable<Vec<Track>>,
    /// Cached 20-track previews for each period.
    pub top_tracks_by_period: [Loadable<Vec<Track>>; 3],
    /// Generations for each period's Home top tracks requests.
    pub top_tracks_generations: [u64; 3],
    /// The separately loaded, complete ranking shown by the Top Songs page for the active period.
    pub top_songs: Loadable<Vec<Track>>,
    /// Cached complete rankings for each period.
    pub top_songs_by_period: [Loadable<Vec<Track>>; 3],
    pub top_songs_loading: bool,
    pub top_songs_complete: bool,
    pub top_songs_by_period_loading: [bool; 3],
    pub top_songs_by_period_complete: [bool; 3],
    pub recommendations: Loadable<Vec<Track>>,
    pub made_for_you: Loadable<Vec<Playlist>>,
    /// Whether the displayed cards came from the personalized session route.
    pub made_for_you_personalized: bool,
    /// Independent request serial: playback readiness can supersede a fallback.
    pub made_for_you_generation: u64,
    /// One outstanding shelf answer counts toward the Home refresh.
    pub made_for_you_loading: bool,
    /// Whether playback was ready when the current shelf request began.
    pub made_for_you_session_requested: bool,
    pub top_mixes: Loadable<Vec<Playlist>>,
    /// The latest releases from followed artists, newest first.
    pub new_releases: Loadable<Vec<Album>>,
    pub new_releases_generation: u64,
    /// One outstanding New releases answer counts toward the Home refresh.
    pub new_releases_loading: bool,
    /// The songs of `new_releases`, for the New releases page, and the
    /// releases they were read for.
    pub new_release_tracks: Loadable<Vec<Track>>,
    pub new_release_tracks_for: Vec<String>,
    pub new_release_tracks_generation: u64,
    /// Saved podcasts with their newest episodes, in library order, for the
    /// podcast shelf. A refresh replaces them only once it answers.
    pub podcasts: Vec<(Show, Vec<Episode>)>,
    /// The Home generation whose podcast episodes were last asked for.
    pub podcasts_generation: u64,
    pub generation: u64,
    pub top_songs_generation: u64,
    pub top_songs_generations: [u64; 3],
    pub requested: bool,
    pub loaded_at: Option<Instant>,
    /// Answers the current refresh still waits for.
    pub awaiting: usize,
    /// An answer of the current refresh failed, so the shelves may show
    /// older, cached rows: the network coming back reads them again.
    pub refresh_failed: bool,
    /// Spotify answered for the podcasts, or there are none to ask about,
    /// so a late cache does not bring back what it showed before.
    pub podcasts_answered: bool,
}

/// What the top bar's spinner says the app is waiting for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackgroundActivity {
    /// The playlist list or Home is being read again behind what it shows.
    Library,
    /// A check for a newer release.
    Updates,
    /// Any other request to Spotify.
    Spotify,
}

/// Account-scoped Home content and freshness stamps, restored before background refresh.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct HomeSnapshot {
    pub feeds: std::collections::BTreeMap<String, CachedHomeFeed>,
    pub new_releases_at: i64,
    pub podcasts_available: Option<bool>,
    pub audiobooks_available: Option<bool>,
    /// `None` for a shelf Spotify had not answered for, so it loads again
    /// at the next start instead of showing as empty.
    pub recently_played: Option<Vec<PlayHistory>>,
    pub top_artists: Option<Vec<Artist>>,
    /// Last 4 weeks top tracks preview (retained for backward compatibility).
    pub top_tracks: Option<Vec<Track>>,
    /// Last 6 months top tracks preview.
    pub top_tracks_medium: Option<Vec<Track>>,
    /// Past year top tracks preview.
    pub top_tracks_long: Option<Vec<Track>>,
    /// Active period selected for top songs.
    pub top_period: TopPeriod,
    /// The ordered shelf and its origin, retained across restarts.
    pub made_for_you: Option<Vec<Playlist>>,
    pub made_for_you_personalized: bool,
    pub top_mixes: Option<Vec<Playlist>>,
    pub new_releases: Option<Vec<Album>>,
    /// Legacy search shelves, read for compatibility with older cache files.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub discover: std::collections::BTreeMap<String, Vec<Playlist>>,
    pub podcasts: Vec<(Show, Vec<Episode>)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchFilter {
    #[default]
    All,
    Songs,
    Artists,
    Albums,
    Playlists,
    Podcasts,
    Episodes,
}

impl SearchFilter {
    pub const ALL: [SearchFilter; 7] = [
        Self::All,
        Self::Songs,
        Self::Artists,
        Self::Albums,
        Self::Playlists,
        Self::Podcasts,
        Self::Episodes,
    ];

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::{gettext, pgettext};
        match self {
            Self::All => pgettext(locale, "filter", "All"),
            Self::Songs => gettext(locale, "Songs"),
            Self::Artists => gettext(locale, "Artists"),
            Self::Albums => gettext(locale, "Albums"),
            Self::Playlists => gettext(locale, "Playlists"),
            Self::Podcasts => gettext(locale, "Podcasts"),
            Self::Episodes => gettext(locale, "Episodes"),
        }
    }
}

#[derive(Default)]
pub struct SearchState {
    pub browse_categories: Loadable<Arc<[spotcore::web::BrowseCategory]>>,
    pub browse_categories_generation: u64,
    pub browse_uri: Option<String>,
    pub browse_page: Loadable<Arc<spotcore::web::BrowsePage>>,
    pub browse_generation: u64,
    pub browse_loading: bool,
    pub browse_error: Option<String>,
    pub query: String,
    pub committed: String,
    pub serial: u64,
    pub results: Loadable<SearchResults>,
    pub results_serial: u64,
    pub playlists: Option<(u64, crate::api::models::Page<Playlist>)>,
    pub catalogue_pending: bool,
    pub playlists_pending: bool,
    pub error: Option<String>,
    pub filter: SearchFilter,
    pub typed_at: Option<Instant>,
    /// Counts runs of typing in the search field. A run ends when the field
    /// is emptied, its selected text is typed over, or the query is
    /// submitted.
    pub edit_run: u64,
    /// The run the committed query came from, and whether it is still being
    /// typed. None for a recent search or a link.
    pub committed_run: Option<(u64, bool)>,
    /// The Recent searches entry a run recorded. A pause while typing commits
    /// a prefix; the next query of the same run replaces it.
    pub typed_entry: Option<(u64, String)>,
    pub focus_requested: bool,
}

#[derive(Default)]
pub struct PlaylistPage {
    pub generation: u64,
    /// Generation that produced the rows, which may lag during refresh.
    pub items_generation: u64,
    pub playlist: Loadable<Playlist>,
    pub items: PagedList<PlaylistItem>,
    pub filter: String,
    /// Contributor IDs from loaded pages and a sample of the final page.
    pub contributors: std::collections::BTreeSet<String>,
    /// Whether contributors were sampled from the final page.
    pub tail_checked: bool,
    /// Whether this generation's disk cache read has finished.
    pub cache_checked: bool,
    /// The Spotify offset through which this snapshot is saved on disk.
    pub cache_saved_through: Option<u32>,
    pub cache_saved_total: Option<u32>,
    /// Number of rows in that checkpoint. Spotify offsets may skip positions.
    pub cache_saved_rows: usize,
    /// Identifies an in-flight checkpoint across generation resets until it completes.
    /// One checkpoint at a time lets failed appends be retried safely.
    pub cache_write_pending: Option<PlaylistCachePending>,
    /// False when existing rows may have changed since the saved checkpoint.
    pub cache_append_valid: bool,
    /// End of the prefix restored for this generation. An initial response
    /// below it is stale and must not replace the longer cached prefix.
    pub cache_restored_through: Option<u32>,
    /// Items read from disk, waiting for the live snapshot to confirm.
    pub pending_cache: Option<PlaylistCache>,
    /// Songs added here that may sit beyond the loaded prefix. They are known
    /// members immediately, even before Spotify's next read catches up.
    pub local_additions: std::collections::BTreeSet<String>,
    /// Snapshot returned by the latest successful write. A lagging metadata
    /// read must not replace it with the snapshot from before that write.
    pub optimistic_snapshot: Option<String>,
    /// Writes still awaiting a result. Keep their optimistic rows in memory
    /// even when navigation moves beyond the usual page-cache limit.
    pub pending_writes: usize,
    /// A manual refresh waiting for pending writes and their snapshot to be
    /// confirmed before requesting replacement rows.
    pub refresh_after_write: bool,
    /// Number of metadata reads made while Spotify still reported the
    /// pre-write snapshot.
    pub snapshot_rechecks: u8,
    /// When to read the metadata again while Spotify still reports the
    /// pre-write snapshot.
    pub snapshot_recheck_at: Option<Instant>,
}

/// A contiguous playlist prefix on disk, valid for exactly one snapshot.
#[derive(Clone, Debug)]
pub struct PlaylistCache {
    pub snapshot: String,
    pub items: Vec<PlaylistItem>,
    pub total: u32,
    pub next_offset: Option<u32>,
    /// The on-disk prefix can accept new blocks without a full rewrite.
    pub appendable: bool,
}

pub struct PlaylistCachePending {
    pub generation: u64,
    pub snapshot: String,
    pub through: u32,
    pub rows: usize,
    pub total: u32,
    pub replacing: bool,
}

#[derive(Default)]
pub struct AlbumPage {
    pub generation: u64,
    pub album: Loadable<Album>,
    pub prerelease: Option<crate::prerelease::Prerelease>,
    pub tracks: PagedList<Track>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiscographyFilter {
    #[default]
    All,
    Albums,
    Singles,
    Compilations,
    AppearsOn,
}

impl DiscographyFilter {
    pub const ALL: [DiscographyFilter; 5] = [
        Self::All,
        Self::Albums,
        Self::Singles,
        Self::Compilations,
        Self::AppearsOn,
    ];

    pub fn label(self, locale: crate::i18n::Locale) -> std::borrow::Cow<'static, str> {
        use crate::i18n::{gettext, pgettext};
        match self {
            Self::All => pgettext(locale, "filter", "All"),
            Self::Albums => gettext(locale, "Albums"),
            Self::Singles => gettext(locale, "Singles & EPs"),
            Self::Compilations => gettext(locale, "Compilations"),
            Self::AppearsOn => gettext(locale, "Appears On"),
        }
    }

    pub fn groups(self) -> &'static str {
        match self {
            Self::All => "album,single,compilation",
            Self::Albums => "album",
            Self::Singles => "single",
            Self::Compilations => "compilation",
            Self::AppearsOn => "appears_on",
        }
    }
}

#[derive(Default)]
pub struct ArtistPage {
    pub artist: Loadable<Artist>,
    pub top_tracks: Loadable<Vec<Track>>,
    /// The pending or failed read can be retried once the session is ready.
    pub top_tracks_without_session: bool,
    /// Identity of the current request, allocated outside the page.
    pub top_tracks_generation: u64,
    pub albums: HashMap<String, PagedList<Album>>,
    pub related: Loadable<Vec<Artist>>,
    pub filter: DiscographyFilter,
    pub show_all_top: bool,
}

/// A radio page: the songs Spotify mixed for its seed, which are the songs
/// its Play button plays.
#[derive(Default)]
pub struct RadioPage {
    pub songs: Loadable<Vec<Track>>,
    /// The name and artwork known when the page opened, kept should the
    /// seed's own details be let go while the page stays.
    pub name: Option<String>,
    pub images: Vec<crate::api::models::Image>,
    /// Identifies the request whose answer may fill `songs`.
    pub generation: u64,
    /// A new mix is on its way; the songs shown stay until it arrives.
    pub refreshing: bool,
}

#[derive(Default)]
pub struct ShowPage {
    pub show: Loadable<Show>,
    pub episodes: PagedList<Episode>,
}

/// A table's sort, chosen by clicking a column heading.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TableSort {
    pub column: SortColumn,
    pub ascending: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SortColumn {
    Title,
    Artist,
    Album,
    Added,
    Duration,
    AddedBy,
    /// Spotify's play count, where the list shows one.
    Plays,
    /// The list's own order, for playing it reversed from the # heading.
    Index,
}

/// Playback and action context for a track row.
#[derive(Clone, Debug, PartialEq)]
pub enum RowContext {
    /// A Spotify context (playlist, album) that can be played from an offset.
    Context {
        uri: String,
        /// The playlist id when the user owns it, enabling removal.
        editable_playlist: Option<(String, Option<String>)>,
    },
    /// A loose list of tracks, played as a queue of URIs.
    Uris(Arc<[String]>),
    /// A Next up row. Playing it consumes that row and all rows before it.
    Queue,
    /// A sorted or filtered context view that plays the displayed rows.
    View {
        uris: Arc<[String]>,
        context_uri: String,
        /// The playlist id when the user can edit it, enabling removal.
        /// Screen positions no longer match server positions, so moves
        /// stay disabled; removal is URI-based and safe.
        editable_playlist: Option<(String, Option<String>)>,
    },
}

/// Track data held during a drag.
#[derive(Clone, Debug)]
pub struct DragTrack {
    pub title: String,
    /// Cover art for the drag preview.
    pub image: Option<String>,
    /// Full row data, so dropping can update an open playlist immediately.
    /// A picked table row carries the whole selection in table order.
    pub items: Vec<PlayableItem>,
    /// Source playlist ID and row index for moves within an editable playlist.
    pub from: Option<(String, u32)>,
    /// The editable playlist the rows were dragged from, however many there
    /// are. Several rows have no `from`, and dropping them back into their
    /// own playlist must not add copies of them (#669).
    pub source_playlist: Option<String>,
}

/// Where the playing songs come from, as the queue's header names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayingFrom {
    pub name: String,
    /// The page that opens on click, when there is one.
    pub page: Option<Page>,
}

/// Sidebar entry held during a drag.
#[derive(Clone, Debug)]
pub struct DragEntry {
    pub uri: String,
    pub title: String,
    pub image: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SetupRequirements {
    pub qt: bool,
    pub chromium: bool,
    pub widevine: bool,
    pub native_supported: bool,
}

#[derive(Clone, Debug)]
pub enum Dialog {
    CreateFolder {
        name: String,
    },
    CreateBlend,
    JoinInvitation {
        invitation: crate::link::Invitation,
        preview: Option<crate::link::InvitationPreview>,
        account: String,
        serial: u64,
        error: Option<String>,
    },
    UpdateSoloist {
        id: String,
        key: String,
    },
    RemoveSoloist {
        id: String,
        name: String,
    },
    ConfirmSignOut {
        id: String,
        name: String,
    },
    Credits {
        uri: String,
        serial: u64,
        data: Loadable<serde_json::Value>,
    },
    EpisodeDescription(Box<Episode>),
    /// A page's header cover, enlarged. Clicking anywhere or Esc closes it.
    CoverArt {
        /// The largest artwork Spotify has.
        url: String,
        /// The header's own artwork, already loaded, shown until `url` is.
        shown: Option<String>,
        title: String,
        round: bool,
    },
    CreatePlaylist {
        name: String,
        description: String,
        cover: crate::playlist_cover::Draft,
        public: bool,
        add_uris: Vec<String>,
    },
    EditProfile {
        id: String,
        name: String,
        cover: crate::playlist_cover::Draft,
    },
    EditPlaylist {
        cover: crate::playlist_cover::Draft,
        id: String,
        name: String,
        description: String,
        /// `None` while nothing has said whether the playlist is public;
        /// left untouched on save unless the switch is used.
        public: Option<bool>,
    },
    ConfirmDeletePlaylist {
        id: String,
        name: String,
        owned: bool,
    },
    ConfirmPlaylistDuplicates {
        playlist_id: String,
        playlist_name: String,
        items: Vec<PlayableItem>,
        position: Option<u32>,
        duplicate_uris: Vec<String>,
    },
    Shortcuts,
    /// Ending a Jam disconnects everyone listening, so ask first.
    ConfirmEndJam,
    /// The signed-in account is not Premium, so nothing will play.
    PremiumNeeded,
    /// Introduce personal Spotify apps to eligible listeners once.
    PersonalAppIntro,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Loading,
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub created: Instant,
    pub action: Option<(String, Box<Action>)>,
}

impl Toast {
    pub fn lifetime(&self) -> std::time::Duration {
        std::time::Duration::from_millis(match self.kind {
            ToastKind::Error => 8000,
            ToastKind::Warning => 6000,
            _ => 3200,
        })
    }
}

#[derive(Clone, Debug)]
pub struct SavedAccount {
    pub native: bool,
    pub key_suffix: Option<String>,
    pub premium: bool,
    pub id: String,
    pub name: String,
    pub image: Option<String>,
}

/// Actions emitted while drawing and applied afterward to avoid borrow conflicts.
#[derive(Clone, Debug)]
pub enum Action {
    SubmitCreatePlaylist,
    Library(LibraryAction),
    ReadPlaylistMenu(String),
    SetMuteAds(bool),
    SetEqualizerGains([f64; 6]),
    SetEqualizerPreset(spotcore::web::EqualizerPreset),
    LoadEqualizer,
    SetEqualizerEnabled(bool),
    LoadStreamingQuality,
    SetStreamingQuality(spotcore::AudioQuality),
    ManageAccounts,
    ChangeProfile {
        id: String,
        change: crate::profiles::Change,
    },
    SettingsCategory(crate::ui::settings::Category),
    Toast(String),
    ToastWarning(String),
    ToastError(String),
    SaveAccountPlayback {
        id: String,
        native: Option<bool>,
        key: Option<Option<String>>,
    },
    AddAccount,
    AddAccountLogin(Option<String>),
    CloseAddAccount,
    ConfirmAddedAccountSwitch(bool),
    SwitchAccount(String),
    RemoveAccount(String),
    LoadChapterMarkers(String),
    Jam(JamAction),
    JamMembers,
    DismissJamInvite,
    JamChooseTarget(bool),
    JamToggleCard,
    JamCloseCard,
    LoadHomeFeed(Option<String>),
    LoadBrowseCategories,
    BrowseCategory(Option<String>),
    LoadMoreBrowse,
    SpotifyLogin,
    SpotifyCookie(String),
    SetupSoloist(String),
    SkipSoloist,
    StartListening,
    SetupStep(crate::settings::SetupStep),
    SetInterfaceZoom(f32),
    Open(Page),
    /// Opens the radio of a song shown in a list, after caching the row's
    /// song so the page has its name and cover (#644).
    OpenSongRadio {
        uri: String,
        track: Box<Track>,
    },
    /// Extracts a page's tint while its library row is hovered.
    PrepareTint(String),
    OpenUri(String),
    /// A Spotify link from outside the app: its page opens and the window
    /// comes forward, once the account is signed in.
    OpenLink(String),
    JoinInvitation,
    Back,
    Forward,
    PlayContext {
        uri: String,
        offset_uri: Option<String>,
        offset_index: Option<u32>,
    },
    /// Search one kind of thing and play the best match, as
    /// `spotifast play-search` asks. Queued like the other play actions so
    /// it takes precedence in the order it was asked for.
    PlaySearch {
        kind: String,
        query: String,
    },
    /// The match a play-search found, played only if nothing has taken
    /// precedence since: a newer play queued in the same frame as the
    /// answer must still win.
    PlaySearchMatch {
        uri: String,
        serial: u64,
    },
    /// Play one episode, from `resume_ms` when the row, card or button
    /// that asked showed it as started.
    PlayEpisode {
        uri: String,
        resume_ms: Option<u32>,
    },
    PlayUris {
        uris: Vec<String>,
        index: u32,
    },
    PlayFromRow {
        context: RowContext,
        uri: String,
        index: u32,
    },
    ShufflePlay(String),
    TogglePlay,
    Next,
    Previous,
    Seek(u32),
    SetPlaybackSpeed(u16),
    SeekBy(i64),
    SetVolume(u8),
    /// Preview volume locally during a drag; send it to Spotify on release.
    PreviewVolume(u8),
    VolumeBy(i8),
    ToggleMute,
    ToggleShuffle,
    CycleRepeat,
    SetShuffle(bool),
    SetRepeat(crate::player::RepeatMode),
    AddToQueue {
        uri: String,
        label: String,
    },
    ToggleSaved(String),
    /// Queue several songs in order and show one notification.
    QueueMany {
        songs: Vec<(String, String)>,
    },
    /// Put songs first in the manual queue, in order, only on this computer.
    PlayNext {
        items: Vec<PlayableItem>,
    },
    /// Move a row within the manually queued "Playing next" section, from a
    /// drag dropped back on the queue. Only applied while the local player
    /// is the active target; see [`crate::app::App::queue_locally_reorderable`].
    MoveQueueOccurrence {
        from: usize,
        to: usize,
        manual: bool,
    },
    MoveInQueue {
        from: usize,
        to: usize,
    },
    /// Insert dragged songs into "Playing next" at a position, instead of
    /// always appending like `QueueMany`. Falls back to appending when the
    /// local player is not the active target.
    InsertInQueue {
        items: Vec<PlayableItem>,
        position: usize,
    },
    InsertInContextQueue {
        items: Vec<PlayableItem>,
        position: usize,
    },
    /// Take rows out of the manually queued "Playing next" section, each
    /// named by its index in the queue and the song it holds there. Only
    /// applied while the local player is the active target; see
    /// [`crate::app::App::queue_locally_reorderable`].
    RemoveFromQueue {
        rows: Vec<(usize, String)>,
    },
    /// Set saved state for several songs explicitly.
    SetSavedMany {
        uris: Vec<String>,
        saved: bool,
    },
    AddToPlaylist {
        playlist_id: String,
        playlist_name: String,
        items: Vec<PlayableItem>,
    },
    /// Copy dragged songs into an open playlist at an absolute position.
    InsertInPlaylist {
        playlist_id: String,
        position: u32,
        items: Vec<PlayableItem>,
    },
    ConfirmAddToPlaylist {
        playlist_id: String,
        playlist_name: String,
        items: Vec<PlayableItem>,
        position: Option<u32>,
    },
    RemoveFromPlaylist {
        playlist_id: String,
        uris: Vec<String>,
        /// The picked rows' server positions, one for each of `uris`, when
        /// the view knows them; empty otherwise. With them, a song the list
        /// holds more than once loses only the picked copies.
        positions: Vec<u32>,
    },
    MoveInPlaylist {
        playlist_id: String,
        from: u32,
        to: u32,
    },
    ShowDialog(Dialog),
    CloseDialog,
    CreatePlaylist {
        name: String,
        public: bool,
        add_uris: Vec<String>,
    },
    ChoosePlaylistCover(String),
    SubmitProfile,
    UploadPlaylistCover(String),
    UpdatePlaylist {
        id: String,
        name: String,
        description: String,
        public: Option<bool>,
    },
    DeletePlaylist(String),
    Transfer(String),
    /// Send the account to a receiver found on the local network.
    ActivateReceiver(Box<crate::zeroconf::Receiver>),
    RefreshDevices,
    /// List this computer's audio outputs for the device picker.
    ListOutputDevices,
    /// Start SpotDesk when the person logs in, this way, or not at all.
    SetStartWithComputer(Option<fastframe_autostart::Start>),
    /// Play through this output, by name; `None` is the system default.
    SetAudioDevice(Option<String>),
    /// Empty Next up of its queued songs, keeping the context's own.
    ClearQueue,
    ClearUpcomingQueue,
    /// Save the current and upcoming queue as a playlist.
    SaveQueueAsPlaylist,
    /// Save a radio page's songs to a new playlist, by the seed's URI.
    SaveRadio(String),
    /// Hide a song in one of Spotify's playlists, or show it again (#779).
    SetHiddenInPlaylist {
        playlist_uri: String,
        track_uri: String,
        hidden: bool,
    },
    RefreshQueue,
    CopyLink(String),
    /// Copy plain text, such as a song title or its artists.
    CopyText(String),
    /// Copy picked songs' links, one per line, and remember the songs so a
    /// paste of the same links can show their rows at once.
    CopySongs(Vec<PlayableItem>),
    /// Append the Spotify song links in pasted text to an editable playlist.
    PasteSongs {
        playlist_id: String,
        text: String,
    },
    /// Open a web page in the browser.
    OpenUrl(String),
    /// Read page metadata after drawing, with the existing per-URI retry guard.
    RequestPlayCounts(String),
    SetPrereleaseSaved {
        uri: String,
        saved: bool,
    },
    OpenInSpotify(String),
    Search(String),
    /// The search field was emptied or its selection typed over, so the
    /// next query starts a new run of typing.
    EndSearchRun,
    ForgetSearch(String),
    SetSearchFilter(SearchFilter),
    SetTopPeriod(TopPeriod),
    SetStatsOptions(StatsOptions),
    LoadStats,
    LoadSpotifyRecents,
    OpenCredits(String),
    FocusSearch,
    LoadMore(Page),
    LoadMoreAudiobooks,
    LoadWindow {
        page: Page,
        position: u32,
    },
    RetryWindow(Page),
    LoadMoreRecents,
    ReloadRecents,
    SetQueueTab(QueueTab),
    LoadMoreArtistAlbums(String),
    SetDiscographyFilter {
        artist_id: String,
        filter: DiscographyFilter,
    },
    ToggleShowAllTop(String),
    Reload(Page),
    SignIn,
    CancelSignIn,
    CancelPlaybackSetup,
    SignOut,
    /// Add, replace, or remove the optional personal Web API app.
    ConfigurePersonalWebApp,
    OpenPersonalAppSetup,
    /// The listener closed the "Spotify is being slow" banner.
    CloseSlowBanner,
    /// The listener closed the banner saying Spotify refused a song's
    /// audio key.
    CloseAudioKeyBanner,
    /// Opens the device picker, to play on a device that fetches its own
    /// audio. Unlike [`Action::ToggleDevicesPopup`] it never closes it.
    PlayOnAnotherDevice,
    ToggleSidebar,
    ToggleLibraryExpanded,
    SetExpandedLibraryFilter {
        shelf: Option<crate::settings::LibraryShelf>,
        creator: LibraryCreator,
    },
    ToggleQueuePanel,
    ToggleLyricsPanel,
    /// Show or hide what friends are listening to, in the right panel.
    ToggleFriendsPanel,
    SetLyricsFullscreen(bool),
    LyricsLineShown(Option<usize>),
    FollowLyrics,
    PauseLyricsFollow,
    RetryLyrics,
    ToggleDevicesPopup,
    /// Ask GitHub for the latest release and report the result to the user.
    CheckForUpdates,
    ShowUpdate,
    DownloadUpdate,
    InstallUpdate,
    SettingsChanged,
    SetInterfaceFont(Option<String>),
    SetTheme(crate::settings::ThemeChoice),
    SetThemeMode(crate::settings::ThemeChoice),
    SetAccentSource(crate::settings::AccentSource),
    SetCustomAccent([u8; 3]),
    SetLyricsFollowAccent(bool),
    SetLyricsAccentSource(crate::settings::AccentSource),
    SetLyricsCustomAccent([u8; 3]),
    /// Draw the interface in this language from the next frame on.
    SetLanguage(crate::settings::LanguageChoice),
    OpenThemesFolder,
    SetCustomTheme(String),
    /// Follow system shows this palette file (or Spotifast's own with
    /// `None`) while the system is in this appearance.
    SetPairTheme(fastframe_theme::Base, Option<String>),
    ReloadThemes,
    SetLibraryByYou(bool),
    SetLibrarySort {
        shelf: crate::settings::LibraryShelf,
        sort: crate::settings::LibrarySort,
    },
    SetLibraryGrid(bool),
    OpenLibraryFolder(Option<String>),
    ToggleLibraryFolder(String),
    ArrangeLibrary {
        pinned: Vec<String>,
        /// A drag outside the pin block selects this local playlist order.
        playlist_order: Option<Vec<String>>,
    },
    SetSoloist(bool),
    RetrySoloist,
    StartSoloistSetup,
    EnableSoloist,
    LeaveSoloistSetup,
    FinishSoloistSetup,
    UseBuiltInPlayer,
    RestartEngine,
    /// Rebuild the HTTP client with the proxy in settings. Local playback
    /// restarts only when its HTTP proxy changed.
    ApplyProxy,
    ProxyEdited,
    EnablePlayback,
    ReconnectPlayback,
    ShowWindow,
    HideWindow,
    ClearArtCache,
    ClearAudioCache,
    /// Clear local play history.
    ClearPlayHistory,
    /// Open or close the Winamp window.
    ToggleWinampWindow,
    /// The pointer or a key on a view of a Windows Media Player skin.
    WmpInput {
        view: u32,
        input: crate::skin::wmp::runtime::Input,
        modifiers: crate::skin::wmp::runtime::Modifiers,
    },
    /// Select a skin, or the built-in skin for `None`.
    SetSkin(Option<String>),
    /// Install and select a skin file.
    InstallSkin(std::path::PathBuf),
    /// Screen pixels per skin pixel in the Winamp window.
    SetSkinScale(u8),
    ToggleWinampOnTop,
    SetWinampTaskbar(bool),
    /// Windows: draw SpotDesk's own title bar instead of the standard one.
    SetCustomTitlebar(bool),
    OpenSkinsFolder,
    /// Pick the folder a playlist's local files play from.
    ChooseLocalFilesFolder,
    /// Stop playing local files.
    ForgetLocalFilesFolder,
    OpenLocalFilesFolder,
    /// Pick a different skin each time the mini player opens.
    SetRandomSkin(bool),
    /// Cycle bars, scope, and off.
    CycleVisualiser,
    /// A click on the player bar's empty space: spectrum, waveform, off.
    CyclePlayerBarVis,
    /// Set the visualizer mode directly.
    SetVisualiser(crate::settings::VisMode),
    /// Open or close the playlist window under the mini player.
    ToggleWinampPlaylist,
    /// The playlist window's height, in skin pixels.
    SetPlaylistHeight(u32),
    /// Open or close the equalizer window under the mini player.
    ToggleWinampEq,
    /// Switch the equalizer's effect on the sound on or off.
    ToggleEq,
    SetEqBand(usize, f32),
    SetEqPreamp(f32),
    /// One of Winamp's presets, by its place in the list.
    ApplyEqPreset(usize),
    /// A preset saved here, by name: its preamp and bands.
    ApplyUserEqPreset(String),
    /// Save the preamp and bands as a preset of this name, replacing one
    /// already saved under it.
    SaveEqPreset(String),
    /// Forget a saved preset, by name.
    DeleteEqPreset(String),
    /// The balance, -1 all left to 1 all right.
    SetBalance(f32),
    ToggleMono,
    /// Roll the playlist window up to its title bar, or down again.
    ToggleWinampPlaylistShade,
    /// Roll the equalizer window up to its title bar, or down again.
    ToggleWinampEqShade,
    /// Close the window the way its close button does: into the tray when
    /// that is on, out of the app otherwise.
    CloseWindow,
    /// Roll the main window up to its title bar, or down again.
    ToggleWinampShade,

    Quit,
}

#[cfg(test)]
mod finite_scroll_tests {
    use super::*;

    fn page(offset: u32, count: u32, total: u32) -> Page_<u32> {
        Page_ {
            items: (offset..offset + count).collect(),
            offset,
            limit: count,
            total,
            next: (offset + count < total).then(|| "next".into()),
        }
    }

    #[test]
    fn guest_volume_requires_explicit_host_permission() {
        let mut jam = JamState {
            session: Some(serde_json::json!({"is_session_owner":false,"active":true})),
            ..Default::default()
        };
        assert!(!jam.volume_allowed());
        for (permission, allowed) in [
            ("ENABLED", true),
            ("DISABLED", false),
            ("UNAVAILABLE", false),
        ] {
            jam.session.as_mut().unwrap()["participantVolumeControl"] = permission.into();
            assert_eq!(jam.volume_allowed(), allowed);
        }
        jam.session.as_mut().unwrap()["participantVolumeControl"] = "ENABLED".into();
        jam.session.as_mut().unwrap()["active"] = false.into();
        assert!(!jam.volume_allowed());
        jam.local_playback = true;
        assert!(jam.volume_allowed());
        jam.local_playback = false;
        jam.session.as_mut().unwrap()["is_session_owner"] = true.into();
        assert!(jam.volume_allowed());
    }

    #[test]
    fn a_failed_backward_window_can_retry_from_the_end() {
        let mut list = PagedList::default();
        list.absorb(950, page(950, 50, 1000));
        assert_eq!(list.next_offset, None);
        assert_eq!(list.window_at(920, 50), Some(900));
        list.fail("Offline".into());
        assert!(list.can_load_more());
        assert_eq!(list.window_request, Some(900));
    }

    #[test]
    fn late_cache_preserves_an_adjacent_request_and_its_cached_tail() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 50, 1000));
        list.window_at(60, 50);
        list.adopt_cached_prefix((0..500).collect(), 1000, Some(500));
        assert!(list.loading);
        list.absorb(50, page(50, 50, 1000));
        assert_eq!(list.items.len(), 500);
        assert_eq!(list.items[60], 60);
    }

    #[test]
    fn catalog_pages_keep_rows_when_nulls_shorten_a_page() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 49, 100));
        list.absorb(50, page(50, 50, 100));
        assert_eq!(list.base_offset, 0);
        assert_eq!(list.items.len(), 99);
        assert_eq!(list.items[0], 0);
    }

    #[test]
    fn distant_windows_keep_the_total_and_return_without_a_request() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 50, 1000));
        assert_eq!(list.window_at(720, 50), Some(700));
        assert_eq!(list.total, Some(1000));
        list.absorb(700, page(700, 50, 1000));
        assert_eq!(list.items[20], 720);
        assert_eq!(list.window_at(10, 50), None);
        assert_eq!(list.base_offset, 0);
        assert_eq!(list.items[10], 10);
        assert_eq!(list.window_at(720, 50), None);
        assert_eq!(list.base_offset, 700);
    }

    #[test]
    fn adjacent_windows_join_in_both_directions() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 50, 200));
        assert_eq!(list.window_at(55, 50), Some(50));
        list.absorb(50, page(50, 50, 200));
        assert_eq!(list.base_offset, 0);
        assert_eq!(list.items, (0..100).collect::<Vec<_>>());
        assert_eq!(list.window_at(155, 50), Some(150));
        list.absorb(150, page(150, 50, 200));
        assert!(!list.is_complete());
        assert_eq!(list.window_at(120, 50), Some(100));
        list.absorb(100, page(100, 50, 200));
        assert_eq!(list.items, (0..200).collect::<Vec<_>>());
        assert!(list.is_complete());
    }

    #[test]
    fn overlapping_initial_album_page_is_replaced_by_the_full_window() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 20, 200));
        assert_eq!(list.window_at(25, 50), Some(0));
        list.absorb(0, page(0, 50, 200));
        assert!(
            list.windows.is_empty(),
            "superseded prefix must not stay cached"
        );
    }

    #[test]
    fn filling_a_partial_window_keeps_existing_rows_visible() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 49, 1000));
        assert_eq!(list.window_at(49, 50), Some(0));
        assert_eq!(list.items, (0..49).collect::<Vec<_>>());
        list.absorb(0, page(0, 50, 1000));
        assert_eq!(list.items, (0..50).collect::<Vec<_>>());
    }

    #[test]
    fn overlapping_windows_keep_server_positions_after_an_edit() {
        let mut list = PagedList::default();
        list.absorb(701, page(701, 50, 1000));
        assert_eq!(list.window_at(700, 50), Some(700));
        assert_eq!(
            list.items[0], 701,
            "loaded songs stay visible during the request"
        );
        list.absorb(700, page(700, 50, 1000));
        assert_eq!(list.base_offset, 700);
        assert_eq!(list.items, (700..751).collect::<Vec<_>>());
    }

    #[test]
    fn failed_window_does_not_retry_every_frame() {
        let mut list = PagedList::default();
        list.absorb(0, page(0, 50, 200));
        assert_eq!(list.window_at(150, 50), Some(150));
        assert_eq!(list.window_at(150, 50), None);
        list.fail("offline".into());
        assert_eq!(list.window_at(150, 50), None);
    }
}

#[cfg(test)]
mod jam_tests {
    use super::*;

    #[test]
    fn only_host_can_remove_another_current_member() {
        let mut session = serde_json::json!({"is_session_owner":true,"session_owner_id":"host-id",
        "session_members":[
            {"id":"host-id","username":"host"},
            {"id":"guest-id","username":"guest"}
        ]});
        assert!(jam_can_remove(&session, "guest-id"));
        assert!(!jam_can_remove(&session, "host-id"));
        assert!(!jam_can_remove(&session, "unknown"));
        session["is_session_owner"] = serde_json::json!(false);
        assert!(!jam_can_remove(&session, "guest-id"));
        session["is_session_owner"] = serde_json::json!(true);
        session["session_owner_id"] = serde_json::json!("host");
        assert!(!jam_can_remove(&session, "host-id"));
        assert!(!jam_can_remove(&serde_json::Value::Null, "guest-id"));
    }

    /// The invite preview comes from a different service than the Connect
    /// session and spells its fields in camel case, so the sheet must read
    /// both or it falls back to "Friend's Jam" with no device or participants.
    #[test]
    fn a_preview_reads_the_host_from_camel_case_fields() {
        let info = serde_json::json!({"session": {
            "sessionOwnerId": "host-id",
            "sessionMembers": [
                {"id": "host-id", "displayName": "Host", "imageUrl": "https://i.scdn.co/host"},
                {"id": "guest-id", "username": "guest"}
            ],
            "hostDeviceInfo": {"deviceName": "Kitchen speaker"}
        }});
        let preview = jam_preview("token".into(), &info, false);
        assert_eq!(preview.host, "Host");
        assert_eq!(preview.image.as_deref(), Some("https://i.scdn.co/host"));
        assert_eq!(preview.device, "Kitchen speaker");
        assert_eq!(preview.members.len(), 2);
        assert!(preview.active);
        // The server lists the host first, so a row that does not spell the
        // owner id still names them.
        let unnamed = serde_json::json!({"session_members": [
            {"id": "host-id", "display_name": "Host"}
        ]});
        assert_eq!(jam_preview("token".into(), &unnamed, false).host, "Host");
    }

    #[test]
    fn a_guest_sees_the_host_and_not_its_own_name() {
        let session = serde_json::json!({
            "is_session_owner": false,
            "session_owner_id": "host-id",
            "session_members": [
                {"id": "host-id", "display_name": "Host", "image_url": "https://i.scdn.co/host"},
                {"id": "guest-id", "username": "guest"}
            ],
            "hostActiveDeviceId": "host-device",
            "join_session_token": "invite-token",
            "host_device_info": {"device_name": "Kitchen speaker", "device_type": "SPEAKER"}
        });
        let mut state = JamState {
            session: Some(session.clone()),
            ..Default::default()
        };
        assert!(state.is_guest());
        assert!(state.follows_host());
        assert!(state.controls_allowed());
        assert_eq!(state.is_paused(), None);
        assert_eq!(state.host_device_id(), Some("host-device"));
        assert_eq!(state.join_token(), Some("invite-token"));
        state.session.as_mut().unwrap()["join_session_token"] = serde_json::json!("abcdef123456");
        assert_eq!(
            state.share_link().as_deref(),
            Some("https://open.spotify.com/socialsession/abcdef123456")
        );
        assert_eq!(
            state.owner().map(|host| host.name().to_owned()),
            Some("Host".into())
        );
        let preview = jam_preview("token".into(), &session, false);
        assert_eq!(preview.host, "Host");
        assert_eq!(preview.image.as_deref(), Some("https://i.scdn.co/host"));
        assert_eq!(preview.device, "Kitchen speaker");
        assert_eq!(preview.members.len(), 2);
        assert_eq!(preview.members[0].name(), "Host");
        assert!(preview.active);
        assert!(!preview.listen_on_device);
        assert!(jam_preview("token".into(), &session, true).listen_on_device);
        // An expired invite answers with a null body, never a blank sheet.
        let dead = jam_preview("token".into(), &serde_json::Value::Null, true);
        assert!(!dead.active);
        assert!(dead.members.is_empty() && dead.host.is_empty());

        let host = JamState {
            session: Some(serde_json::json!({"is_session_owner": true})),
            ..Default::default()
        };
        assert!(!host.is_guest());
        assert!(!host.follows_host());
        assert!(host.owner().is_none());
        assert!(!JamState::default().is_guest());
        assert!(!JamState::default().follows_host());
        // A Premium guest listening on its own device keeps playing here.
        let here = JamState {
            session: state.session.clone(),
            local_playback: true,
            ..Default::default()
        };
        assert!(!here.follows_host());
        assert_eq!(here.host_device_id(), Some("host-device"));
        assert!(
            here.controls_allowed(),
            "a guest listening here owns this player"
        );
        let mut quiet = state.session.clone().unwrap();
        quiet["queue_only_mode"] = serde_json::json!(true);
        let mut only_queue = JamState {
            session: Some(quiet),
            ..Default::default()
        };
        assert!(!only_queue.controls_allowed());
        only_queue.session.as_mut().unwrap()["active"] = serde_json::json!(false);
        only_queue.session.as_mut().unwrap()["queue_only_mode"] = serde_json::json!(false);
        assert!(
            !only_queue.controls_allowed(),
            "an ended session takes its controls with it"
        );
        let mut playing = only_queue.session.clone().unwrap();
        playing["is_paused"] = serde_json::json!(false);
        playing["active"] = serde_json::json!(true);
        let playing = JamState {
            session: Some(playing),
            ..Default::default()
        };
        assert_eq!(playing.is_paused(), Some(false));
        // The session service can spell these in camel case; a guest still
        // has to be recognized or its controls never follow the host.
        let camel = JamState {
            session: Some(serde_json::json!({
                "isSessionOwner": false,
                "active": true,
                "queueOnlyMode": true,
                "hostActiveDeviceId": "host-device"
            })),
            ..Default::default()
        };
        assert!(camel.is_guest() && camel.follows_host());
        assert_eq!(camel.queue_only(), Some(true));
        assert!(!camel.controls_allowed());
        // The volume switch only exists when the host's speaker takes it.
        let mut volume = JamState {
            session: Some(serde_json::json!({"participantVolumeControl": "ENABLED"})),
            ..Default::default()
        };
        assert_eq!(volume.volume_control(), Some(true));
        volume.session.as_mut().unwrap()["participantVolumeControl"] = "DISABLED".into();
        assert_eq!(volume.volume_control(), Some(false));
        volume.session.as_mut().unwrap()["participantVolumeControl"] = "UNAVAILABLE".into();
        assert_eq!(volume.volume_control(), None);
        volume.session = None;
        assert_eq!(volume.volume_control(), None);
        assert_eq!(camel.host_device_id(), Some("host-device"));
    }

    #[test]
    fn jam_membership_deltas_ignore_partial_replaced_and_initial_snapshots() {
        let member = |id: &str, username: &str| serde_json::json!({"id":id,"username":username,"display_name":"Listener"});
        let before = serde_json::json!({"session_id":"same","session_members":[member("host", "host"), member("alice", "alice")]});
        for after in [
            serde_json::json!({"session_id":"same"}),
            serde_json::json!({"session_id":"other","session_members":[member("host","host")]}),
            serde_json::json!({"session_id":"same","session_members":[{}]}),
        ] {
            let (joined, left) = jam_member_changes(&before, &after, "host");
            assert!(joined.is_empty() && left.is_empty());
        }
        let aliases = serde_json::json!({"sessionId":"same","sessionMembers":[member("host","spotify:user:host"), member("alice","spotify:user:alice")]});
        let (joined, left) = jam_member_changes(&before, &aliases, "host");
        assert!(joined.is_empty() && left.is_empty());
        let initial = serde_json::json!({"session_id":"same","session_members":[]});
        let (joined, left) = jam_member_changes(&initial, &before, "host");
        assert!(joined.is_empty() && left.is_empty());
    }

    #[test]
    fn jam_contributors_match_bare_ids_and_spotify_user_uris() {
        let member: JamMember = serde_json::from_value(serde_json::json!({
            "username":"guest", "id":"spotify:user:guest"
        }))
        .unwrap();
        assert!(member.matches_account("guest"));
        assert!(member.matches_account("spotify:user:guest"));
        assert!(!member.matches_account("other"));
        assert!(!member.matches_account(""));
        assert!(!member.matches_account("spotify:user:"));
        let uri_only: JamMember = serde_json::from_value(serde_json::json!({
            "id":"spotify:user:guest"
        }))
        .unwrap();
        assert!(uri_only.matches_account("guest"));
    }

    #[test]
    fn jam_members_keep_server_order_and_deduplicate_accounts() {
        let state = JamState {
            session: Some(serde_json::json!({"session_members":[
                {"id":"one","username":"host","display_name":"Host","image_url":"https://i.scdn.co/host"},
                {"id":"two","username":"guest","large_image_url":"https://i.scdn.co/guest"},
                {"id":"three","username":"guest"},
                {"display_name":"Missing account identity"},
                null
            ]})),
            ..Default::default()
        };
        let members = state.members();
        assert_eq!(members.len(), 2);
        assert_eq!(members[0].name(), "Host");
        assert_eq!(members[1].name(), "guest");
        assert_eq!(members[1].image(), Some("https://i.scdn.co/guest"));
        assert!(JamState::default().members().is_empty());
    }
}

#[cfg(test)]
mod quality_display_tests {
    use super::*;

    #[test]
    fn quality_display_uses_reports_then_confirmed_presets_and_leaves_unknown_blank() {
        use spotcore::AudioQuality::*;
        let mut info = StreamingQualityInfo {
            available: None,
            reported: Some(High),
            lossless: false,
            bitrate_bps: None,
            sample_rate_hz: None,
        };
        for (quality, expected) in [
            (Low, Some(24)),
            (Normal, Some(96)),
            (High, Some(256)),
            (VeryHigh, Some(320)),
            (Auto, None),
            (Lossless, None),
            (HiRes, None),
        ] {
            info.reported = Some(quality);
            assert_eq!(info.bitrate_kbps(), expected);
        }
        info.reported = Some(High);
        info.bitrate_bps = Some(128_000);
        assert_eq!(info.bitrate_kbps(), Some(128));
        info.bitrate_bps = Some(0);
        assert_eq!(info.bitrate_kbps(), Some(256));
        info.reported = None;
        assert_eq!(info.bitrate_kbps(), None);
    }
}

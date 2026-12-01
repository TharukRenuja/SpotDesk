//! SpotCore backend integration for SpotDesk.
//!
//! Provides conversion between SpotCore SDK domain types and SpotDesk's models,
//! as well as dispatching `ApiRequest`s to SpotCore's typed domains:
//! `users()`, `devices()`, `catalog()`, `playlists()`, `library()`, `home()`, `recents()`.

use spotcore::web::{
    AlbumInfo, ArtistInfo, EpisodeInfo, LibraryEntry, PlaylistInfo, ShowInfo, TrackInfo,
};

use crate::api::client::ApiError;
use crate::api::models::*;
use crate::backend::PLAYLIST_PAGE_SIZE;

/// Converts a SpotCore `Error` to SpotDesk's `ApiError`.
pub fn convert_spotcore_error(err: spotcore::Error) -> ApiError {
    match err {
        spotcore::Error::NotAuthenticated => ApiError::NotSignedIn,
        spotcore::Error::Http {
            status: 429,
            retry_after: Some(seconds),
        } => ApiError::RetryAfter { seconds },
        spotcore::Error::Http { status: 429, .. } => ApiError::RateLimited,
        spotcore::Error::Http { status, .. } => ApiError::Status {
            status,
            message: format!("HTTP error: {status}"),
        },
        spotcore::Error::Disconnected => ApiError::Network("Disconnected from Spotify".into()),
        spotcore::Error::Timeout => ApiError::Network("Request timed out".into()),
        spotcore::Error::AccountRestricted(msg) => ApiError::Status {
            status: 403,
            message: msg.to_string(),
        },
        spotcore::Error::FeatureUnavailable { feature, reason } => ApiError::Status {
            status: 403,
            message: format!("{feature}: {reason}"),
        },
        spotcore::Error::Backend(message) => ApiError::Decode(message),
        other => ApiError::Decode(other.to_string()),
    }
}

pub fn convert_account_to_user(account: spotcore::web::Account) -> User {
    let availability = account.availability();
    let flag = |value: spotcore::web::Availability| match value {
        spotcore::web::Availability::Available => Some(true),
        spotcore::web::Availability::Unavailable(_) => Some(false),
        spotcore::web::Availability::Unknown => None,
    };
    User {
        podcasts_available: flag(availability.podcasts),
        // Unknown audiobook policy hides entry points rather than reviving an old cached flag.
        audiobooks_available: Some(matches!(
            availability.audiobooks,
            spotcore::web::Availability::Available
        )),
        id: account.username.clone(),
        display_name: Some(account.name),
        images: account
            .images
            .into_iter()
            .map(|img| Image {
                url: img.url,
                width: img.width,
                height: img.height,
            })
            .collect(),
        product: Some(match account.tier {
            spotcore::AccountTier::Premium => "premium".into(),
            spotcore::AccountTier::Free => "free".into(),
            _ => "unknown".into(),
        }),
        country: account.country,
        uri: Some(account.uri),
    }
}

pub fn convert_device(d: spotcore::web::Device) -> Device {
    Device {
        id: Some(d.id),
        name: d.name,
        is_active: d.active,
        is_restricted: d.restricted,
        volume_percent: d
            .volume
            .map(|v| (v * 100.0).round().clamp(0.0, 100.0) as u8),
        supports_volume: Some(d.supports_volume),
        kind: d.kind,
    }
}

fn media_artists(item: &spotcore::MediaItem) -> Vec<ArtistRef> {
    item.metadata()
        .artists
        .into_iter()
        .map(|artist| ArtistRef {
            id: artist
                .uri
                .as_deref()
                .and_then(|uri| uri.rsplit(':').next())
                .map(str::to_owned),
            uri: artist.uri,
            name: artist.name,
        })
        .collect()
}
fn media_is_ad(item: &spotcore::MediaItem) -> bool {
    item.metadata().advertisement
}

pub fn convert_media_item_to_track(item: spotcore::MediaItem) -> Track {
    let artists = media_artists(&item);
    let is_ad = media_is_ad(&item);
    let album = item
        .raw
        .get("albumOfTrack")
        .or_else(|| item.raw.get("album"))
        .or_else(|| item.raw.pointer("/decorations/parent/entity"))
        .map(|album| {
            let uri = album["uri"].as_str().unwrap_or_default().to_owned();
            Album {
                id: uri.rsplit(':').next().unwrap_or_default().into(),
                name: album
                    .get("name")
                    .or_else(|| album.pointer("/decorations/identity/name"))
                    .and_then(|name| name.as_str())
                    .unwrap_or_default()
                    .into(),
                uri,
                images: item
                    .images
                    .iter()
                    .map(|image| Image {
                        url: image.url.clone(),
                        width: image.width,
                        height: image.height,
                    })
                    .collect(),
                ..Default::default()
            }
        })
        .or_else(|| {
            (!item.images.is_empty()).then(|| Album {
                images: item
                    .images
                    .iter()
                    .map(|image| Image {
                        url: image.url.clone(),
                        width: image.width,
                        height: image.height,
                    })
                    .collect(),
                ..Default::default()
            })
        });
    Track {
        is_ad,
        id: item.uri.rsplit(':').next().map(str::to_owned),
        name: item.name,
        uri: item.uri,
        duration_ms: item.duration_ms.unwrap_or(0).min(u32::MAX as u64) as u32,
        artists: if is_ad {
            vec![ArtistRef {
                name: "Ads by Spotify".into(),
                ..Default::default()
            }]
        } else {
            artists
        },
        album,
        explicit: item.raw["explicit"] == true
            || item
                .raw
                .pointer("/contentRating/label")
                .and_then(|value| value.as_str())
                == Some("EXPLICIT"),
        is_playable: if is_ad {
            Some(false)
        } else {
            item.raw
                .pointer("/playability/playable")
                .and_then(|value| value.as_bool())
        },
        ..Default::default()
    }
}

pub fn convert_track_info_to_track(info: TrackInfo, id: &str) -> Track {
    let artists = info
        .artists
        .into_iter()
        .map(|a| ArtistRef {
            id: Some(a.id),
            name: a.name,
            uri: Some(a.uri),
        })
        .collect();
    let images: Vec<Image> = info
        .album_images
        .into_iter()
        .map(|image| Image {
            url: image.url,
            width: image.width,
            height: image.height,
        })
        .collect();
    let album = info.album.map(|album| Album {
        id: album.uri.rsplit(':').next().unwrap_or_default().into(),
        name: album.name,
        uri: album.uri,
        ..Default::default()
    });
    let album = if album.is_some() || !images.is_empty() {
        Some(Album {
            images,
            ..album.unwrap_or_default()
        })
    } else {
        None
    };
    Track {
        id: Some(id.to_string()),
        name: info.name,
        uri: info.uri,
        duration_ms: info.duration_ms.unwrap_or(0) as u32,
        explicit: info.explicit,
        artists,
        album,
        track_number: info.track_number,
        disc_number: info.disc_number,
        is_local: info.local,
        is_playable: info.playable,
        popularity: info.popularity,
        ..Default::default()
    }
}

pub fn convert_album_info_to_album(info: AlbumInfo, id: &str) -> Album {
    let artists = info
        .artists
        .into_iter()
        .map(|a| ArtistRef {
            id: Some(a.id),
            name: a.name,
            uri: Some(a.uri),
        })
        .collect();
    let images = info
        .images
        .into_iter()
        .map(|img| Image {
            url: img.url,
            width: img.width,
            height: img.height,
        })
        .collect();
    let copyrights = info
        .copyrights
        .into_iter()
        .map(|c| Copyright {
            text: c.text,
            kind: c.kind.unwrap_or_default(),
        })
        .collect();
    Album {
        id: id.to_string(),
        name: info.name,
        uri: info.uri,
        album_type: info.album_type,
        total_tracks: info.total_tracks,
        images,
        artists,
        release_date: info.release_date,
        label: info.label,
        genres: info.genres,
        popularity: info.popularity,
        copyrights,
        ..Default::default()
    }
}

pub fn convert_artist_info_to_artist(info: ArtistInfo, id: &str) -> Artist {
    let images = info
        .images
        .into_iter()
        .map(|img| Image {
            url: img.url,
            width: img.width,
            height: img.height,
        })
        .collect();
    Artist {
        id: id.to_string(),
        name: info.name,
        uri: info.uri,
        images,
        genres: info.genres,
        followers: info.followers.map(|total| Followers { total }),
        popularity: info.popularity,
        ..Default::default()
    }
}

pub fn convert_playlist_info_to_playlist(info: PlaylistInfo, id: &str) -> Playlist {
    let images = info
        .images
        .into_iter()
        .map(|img| Image {
            url: img.url,
            width: img.width,
            height: img.height,
        })
        .collect();
    Playlist {
        id: id.to_string(),
        name: info.name,
        uri: info.uri,
        description: info.description,
        images,
        owner: match info.owner {
            Some(o) => Owner {
                id: o.id.or_else(|| {
                    o.uri
                        .as_ref()
                        .map(|u| u.rsplit(':').next().unwrap_or_default().to_string())
                }),
                display_name: o.name,
                uri: o.uri,
            },
            None => Owner::default(),
        },
        public: info.public,
        collaborative: info.collaborative.unwrap_or(false),
        snapshot_id: info.snapshot_id,
        tracks: info.total_items.map(|total| TrackCount {
            total: total as u32,
        }),
        items_count: info.total_items.map(|total| TrackCount {
            total: total as u32,
        }),
        followers: info.followers.map(|total| Followers { total }),
        ..Default::default()
    }
}

pub fn convert_show_info_to_show(info: ShowInfo, id: &str) -> Show {
    let is_audiobook = info.uri.starts_with("spotify:audiobook:")
        || info.raw["__typename"] == "Audiobook"
        || info.raw["isAudiobook"] == true;
    let images = info
        .images
        .into_iter()
        .map(|img| Image {
            url: img.url,
            width: img.width,
            height: img.height,
        })
        .collect();
    Show {
        is_audiobook,
        id: id.to_string(),
        name: info.name,
        uri: info.uri,
        publisher: info
            .publisher
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| audiobook_authors(&info.raw)),
        description: info.description.unwrap_or_default(),
        images,
        total_episodes: info.total_episodes.or_else(|| {
            info.raw
                .pointer("/chaptersV2/totalCount")
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| value.try_into().ok())
        }),
        ..Default::default()
    }
}

pub fn convert_episode_info_to_episode(info: EpisodeInfo, id: &str) -> Episode {
    let parent = info
        .raw
        .pointer("/audiobookV2/data")
        .or_else(|| info.raw.pointer("/podcastV2/data"))
        .unwrap_or(&serde_json::Value::Null);
    let mut images: Vec<_> = info
        .images
        .into_iter()
        .map(|img| Image {
            url: img.url,
            width: img.width,
            height: img.height,
        })
        .collect();
    if pick_image(&images, 64).is_none() {
        images = graphql_images(parent.pointer("/coverArt/sources"));
    }
    let parent_ref = info.show.or_else(|| {
        Some(spotcore::web::MediaRef {
            uri: parent.get("uri")?.as_str()?.to_owned(),
            name: parent.get("name")?.as_str()?.to_owned(),
        })
    });
    let show = parent_ref.map(|s| Show {
        is_audiobook: parent["__typename"] == "Audiobook" || parent["isAudiobook"] == true,
        publisher: parent
            .pointer("/publisher/name")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| audiobook_authors(parent)),
        id: s.uri.rsplit(':').next().unwrap_or_default().to_string(),
        name: s.name,
        uri: s.uri,
        ..Default::default()
    });
    Episode {
        id: id.to_string(),
        name: info.name,
        uri: info.uri,
        duration_ms: info.duration_ms.unwrap_or(0) as u32,
        description: info.description.unwrap_or_default(),
        images,
        release_date: info.release_date,
        explicit: info.explicit,
        resume_point: info.resume_position_ms.map(|pos| ResumePoint {
            fully_played: false,
            resume_position_ms: pos as u32,
        }),
        show,
        ..Default::default()
    }
}

pub fn audiobook_authors(raw: &serde_json::Value) -> String {
    raw.get("authorsV2")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|author| author.get("name").and_then(serde_json::Value::as_str))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn audiobook_show(item: &spotcore::MediaItem) -> Option<Show> {
    if item.raw["__typename"] != "Audiobook"
        && item.raw["isAudiobook"] != true
        && !item.uri.starts_with("spotify:audiobook:")
    {
        return None;
    }
    let publisher = audiobook_authors(&item.raw);
    Some(Show {
        is_audiobook: true,
        id: item.uri.rsplit(':').next().unwrap_or_default().into(),
        uri: item.uri.clone(),
        name: item.name.clone(),
        publisher,
        description: item.raw["description"].as_str().unwrap_or_default().into(),
        images: item
            .images
            .iter()
            .map(|image| Image {
                url: image.url.clone(),
                width: image.width,
                height: image.height,
            })
            .collect(),
        total_episodes: item
            .raw
            .pointer("/chaptersV2/totalCount")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| value.try_into().ok()),
        ..Default::default()
    })
}

pub fn convert_media_item_to_playable_item(item: spotcore::MediaItem) -> PlayableItem {
    if media_is_ad(&item) {
        return PlayableItem::Track(convert_media_item_to_track(item));
    }
    if let Some(show) = audiobook_show(&item) {
        return PlayableItem::Episode(Episode {
            id: show.id.clone(),
            uri: show.uri.clone(),
            name: show.name.clone(),
            duration_ms: item
                .duration_ms
                .or_else(|| {
                    item.raw
                        .pointer("/audiobookDuration/totalMilliseconds")
                        .and_then(serde_json::Value::as_u64)
                })
                .unwrap_or(0)
                .min(u64::from(u32::MAX)) as u32,
            description: show.description.clone(),
            images: show.images.clone(),
            show: Some(show),
            ..Default::default()
        });
    }
    if item.kind == spotcore::MediaKind::Episode
        || item.uri.starts_with("spotify:episode:")
        || item.uri.starts_with("spotify:chapter:")
    {
        let mut details = item.clone();
        if let Some(id) = item.uri.strip_prefix("spotify:chapter:") {
            details.uri = format!("spotify:episode:{id}");
            if !details.raw.is_object() {
                details.raw = serde_json::json!({});
            }
            details.raw["uri"] = details.uri.clone().into();
        }
        if let Ok(info) = EpisodeInfo::try_from(details) {
            let id = item.uri.rsplit(':').next().unwrap_or_default();
            let mut episode = convert_episode_info_to_episode(info, id);
            episode.uri = item.uri.clone();
            return PlayableItem::Episode(episode);
        }
        PlayableItem::Episode(Episode {
            id: item.uri.rsplit(':').next().unwrap_or_default().to_string(),
            name: item.name,
            uri: item.uri,
            duration_ms: item.duration_ms.unwrap_or(0) as u32,
            images: item
                .images
                .into_iter()
                .map(|img| Image {
                    url: img.url,
                    width: img.width,
                    height: img.height,
                })
                .collect(),
            ..Default::default()
        })
    } else {
        PlayableItem::Track(convert_media_item_to_track(item))
    }
}

pub fn convert_media_item_to_playlist(item: spotcore::MediaItem) -> Playlist {
    let raw_owner = item
        .raw
        .pointer("/ownerV2/data")
        .or_else(|| item.raw.get("owner"));
    let owner = raw_owner
        .map(|value| {
            let uri = value["uri"].as_str().map(str::to_owned);
            Owner {
                id: value["id"]
                    .as_str()
                    .map(str::to_owned)
                    .or_else(|| value["username"].as_str().map(str::to_owned))
                    .or_else(|| {
                        uri.as_deref()
                            .and_then(|uri| uri.strip_prefix("spotify:user:"))
                            .map(str::to_owned)
                    }),
                display_name: value["displayName"]
                    .as_str()
                    .or_else(|| value["name"].as_str())
                    .map(str::to_owned),
                uri,
            }
        })
        .unwrap_or_default();
    let id = item.uri.rsplit(':').next().unwrap_or_default().to_string();
    let images = item
        .images
        .into_iter()
        .map(|img| Image {
            url: img.url,
            width: img.width,
            height: img.height,
        })
        .collect();
    Playlist {
        id,
        name: item.name,
        uri: item.uri,
        images,
        owner,
        ..Default::default()
    }
}

pub fn convert_media_item_to_album(item: spotcore::MediaItem) -> Album {
    let artists = media_artists(&item);
    let id = item.uri.rsplit(':').next().unwrap_or_default().to_string();
    let images = item
        .images
        .into_iter()
        .map(|img| Image {
            url: img.url,
            width: img.width,
            height: img.height,
        })
        .collect();
    Album {
        id,
        name: item.name,
        uri: item.uri,
        images,
        artists,
        ..Default::default()
    }
}

pub fn convert_library_entry_to_playlist(entry: LibraryEntry) -> Option<Playlist> {
    if !entry.kind.eq_ignore_ascii_case("playlist") {
        return None;
    }
    let uri = entry.uri.unwrap_or_default();
    let id = uri.rsplit(':').next().unwrap_or_default().to_string();
    Some(Playlist {
        id,
        name: entry.name,
        uri,
        images: entry
            .images
            .into_iter()
            .map(|image| Image {
                url: image.url,
                width: image.width,
                height: image.height,
            })
            .collect(),
        ..Default::default()
    })
}

pub fn convert_playlist_rows_page(
    page: spotcore::Page<spotcore::web::PlaylistRow>,
) -> Page<PlaylistItem> {
    let offset = page.offset;
    let total = page.total.unwrap_or(0).min(u64::from(u32::MAX)) as u32;
    let next = page.next_offset.map(|offset| format!("?offset={offset}"));
    Page {
        items: page
            .items
            .into_iter()
            .map(|row| {
                let added_at = row.item.as_ref().and_then(collection_added_at);
                let added_by = row.item.as_ref().and_then(collection_added_by);
                let item = row.item.map(convert_media_item_to_playable_item);
                PlaylistItem {
                    uid: row.uid,
                    added_at,
                    added_by,
                    item: item.clone(),
                    track: item,
                    ..Default::default()
                }
            })
            .collect(),
        offset,
        total,
        limit: PLAYLIST_PAGE_SIZE,
        next,
    }
}

fn collection_added_at(item: &spotcore::MediaItem) -> Option<String> {
    item.raw
        .pointer("/addedAt/isoString")
        .or_else(|| item.raw.get("addedAt").filter(|value| value.is_string()))
        .or_else(|| item.raw.get("added_at"))
        .and_then(serde_json::Value::as_str)
        .filter(|date| !date.is_empty() && !date.starts_with("1970-01-01"))
        .map(str::to_owned)
}

fn collection_added_by(item: &spotcore::MediaItem) -> Option<UserRef> {
    let raw = &item.raw;
    let uri = raw
        .pointer("/addedBy/data/uri")
        .or_else(|| raw.pointer("/addedBy/uri"))
        .or_else(|| raw.pointer("/addedBy/data/username"))
        .or_else(|| raw.pointer("/addedBy/username"))
        .or_else(|| raw.pointer("/added_by/id"))
        .and_then(serde_json::Value::as_str)?;
    let id = uri.strip_prefix("spotify:user:").unwrap_or(uri);
    (!id.is_empty()).then(|| UserRef {
        id: Some(id.to_owned()),
    })
}

pub fn convert_media_items_to_playlist_items_page(
    page: spotcore::Page<spotcore::MediaItem>,
    offset: u32,
) -> Page<PlaylistItem> {
    let items = page
        .items
        .into_iter()
        .map(|item| {
            let added_at = collection_added_at(&item);
            let added_by = collection_added_by(&item);
            let uid = item.uid.clone();
            let playable = convert_media_item_to_playable_item(item);
            PlaylistItem {
                uid,
                added_at,
                added_by,
                is_local: false,
                item: Some(playable.clone()),
                track: Some(playable),
            }
        })
        .collect();
    Page {
        items,
        total: page.total.unwrap_or(0) as u32,
        limit: PLAYLIST_PAGE_SIZE,
        offset,
        next: page.next_offset.map(|o| format!("?offset={o}")),
    }
}

pub fn convert_media_items_to_saved_tracks(
    page: spotcore::Page<spotcore::MediaItem>,
    offset: u32,
) -> Page<SavedTrack> {
    let items = page
        .items
        .into_iter()
        .map(|item| SavedTrack {
            added_at: collection_added_at(&item),
            track: convert_media_item_to_track(item),
        })
        .collect();
    Page {
        items,
        total: page.total.unwrap_or(0) as u32,
        limit: 50,
        offset,
        next: page.next_offset.map(|o| format!("?offset={o}")),
    }
}

pub fn convert_media_items_to_saved_albums(
    page: spotcore::Page<spotcore::MediaItem>,
    offset: u32,
) -> Page<SavedAlbum> {
    let items = page
        .items
        .into_iter()
        .map(|item| SavedAlbum {
            added_at: None,
            album: convert_media_item_to_album(item),
        })
        .collect();
    Page {
        items,
        total: page.total.unwrap_or(0) as u32,
        limit: 50,
        offset,
        next: page.next_offset.map(|o| format!("?offset={o}")),
    }
}

pub fn convert_media_items_to_artists_cursor(
    page: spotcore::Page<spotcore::MediaItem>,
) -> CursorPage<Artist> {
    let items = page
        .items
        .into_iter()
        .map(|i| Artist {
            id: i.uri.rsplit(':').next().unwrap_or_default().to_string(),
            name: i.name,
            uri: i.uri,
            images: i
                .images
                .into_iter()
                .map(|img| Image {
                    url: img.url,
                    width: img.width,
                    height: img.height,
                })
                .collect(),
            ..Default::default()
        })
        .collect();
    CursorPage {
        items,
        total: page.total.map(|t| t as u32),
        next: page.next_offset.map(|o| format!("?offset={o}")),
        cursors: page.next_offset.map(|offset| Cursors {
            after: Some(format!("sdk-offset:{offset}")),
            before: None,
        }),
    }
}

pub fn convert_media_items_to_saved_shows(
    page: spotcore::Page<spotcore::MediaItem>,
    offset: u32,
) -> Page<SavedShow> {
    let items = page
        .items
        .into_iter()
        .map(|i| SavedShow {
            added_at: None,
            show: Show {
                is_audiobook: i.raw["__typename"] == "Audiobook" || i.raw["isAudiobook"] == true,
                publisher: if i.raw["__typename"] == "Audiobook" || i.raw["isAudiobook"] == true {
                    audiobook_authors(&i.raw)
                } else {
                    i.raw
                        .pointer("/publisher/name")
                        .or_else(|| i.raw.get("publisher"))
                        .and_then(serde_json::Value::as_str)
                        .filter(|name| !name.trim().is_empty())
                        .unwrap_or_default()
                        .to_owned()
                },
                id: i.uri.rsplit(':').next().unwrap_or_default().to_string(),
                name: i.name,
                uri: i.uri,
                images: i
                    .images
                    .into_iter()
                    .map(|img| Image {
                        url: img.url,
                        width: img.width,
                        height: img.height,
                    })
                    .collect(),
                ..Default::default()
            },
        })
        .collect();
    Page {
        items,
        total: page.total.unwrap_or(0) as u32,
        limit: 50,
        offset,
        next: page.next_offset.map(|o| format!("?offset={o}")),
    }
}

pub fn convert_media_items_to_tracks_page(
    page: spotcore::Page<spotcore::MediaItem>,
    offset: u32,
) -> Page<Track> {
    Page {
        items: page
            .items
            .into_iter()
            .map(convert_media_item_to_track)
            .collect(),
        total: page.total.unwrap_or(0) as u32,
        limit: 50,
        offset,
        next: page.next_offset.map(|o| format!("?offset={o}")),
    }
}

pub fn convert_media_items_to_albums_page(
    page: spotcore::Page<spotcore::MediaItem>,
    offset: u32,
) -> Page<Album> {
    Page {
        items: page
            .items
            .into_iter()
            .map(convert_media_item_to_album)
            .collect(),
        total: page.total.unwrap_or(0) as u32,
        limit: 50,
        offset,
        next: page.next_offset.map(|o| format!("?offset={o}")),
    }
}

pub fn convert_media_items_to_episodes_page(
    page: spotcore::Page<spotcore::MediaItem>,
    offset: u32,
) -> Page<Episode> {
    Page {
        items: page
            .items
            .into_iter()
            .filter_map(|item| match convert_media_item_to_playable_item(item) {
                PlayableItem::Episode(episode) => Some(episode),
                _ => None,
            })
            .collect(),
        total: page.total.unwrap_or(0).min(u64::from(u32::MAX)) as u32,
        limit: 50,
        offset,
        next: page.next_offset.map(|offset| format!("?offset={offset}")),
    }
}

pub fn convert_media_items_to_playlists_page(
    page: spotcore::Page<spotcore::MediaItem>,
) -> Page<Playlist> {
    Page {
        items: page
            .items
            .into_iter()
            .map(convert_media_item_to_playlist)
            .collect(),
        total: page.total.unwrap_or(0) as u32,
        limit: 20,
        offset: page.offset,
        next: page.next_offset.map(|o| format!("?offset={o}")),
    }
}

fn snapshot_speed(snapshot: &spotcore::PlayerSnapshot) -> u16 {
    snapshot
        .playback_speed()
        .map_or(100, |speed| (speed * 100.0).round() as u16)
}

pub fn convert_snapshot_to_playback_state(snapshot: spotcore::PlayerSnapshot) -> PlaybackState {
    let speed_percent = snapshot_speed(&snapshot);
    let playing_type = snapshot.track.as_ref().map(|item| {
        match item.kind {
            _ if media_is_ad(item) => "ad",
            spotcore::MediaKind::Episode => "episode",
            _ if item.uri.starts_with("spotify:chapter:") => "episode",
            spotcore::MediaKind::Ad => "ad",
            _ => "track",
        }
        .to_owned()
    });
    let item = snapshot.track.map(|mut item| {
        if item.duration_ms.is_none_or(|duration| duration == 0) {
            item.duration_ms = snapshot.duration_ms;
        }
        convert_media_item_to_playable_item(item)
    });
    let is_playing = snapshot.state == spotcore::PlaybackState::Playing;
    let progress_ms = Some(snapshot.position_ms as u32);
    let repeat_state = match snapshot.repeat {
        spotcore::RepeatMode::Off => "off".into(),
        spotcore::RepeatMode::Context => "context".into(),
        spotcore::RepeatMode::Track => "track".into(),
        _ => "off".into(),
    };
    let device = snapshot.device_id.map(|id| Device {
        id: Some(id),
        name: snapshot.device_name.unwrap_or_default(),
        is_active: true,
        volume_percent: snapshot
            .volume
            .map(|v| (v * 100.0).round().clamp(0.0, 100.0) as u8),
        supports_volume: Some(snapshot.capabilities.volume),
        ..Default::default()
    });
    let context = snapshot.context_uri.map(|uri| Context {
        uri,
        ..Default::default()
    });
    PlaybackState {
        speed_percent,
        can_set_speed: snapshot.capabilities.speed,
        can_seek: snapshot.capabilities.seek,
        device,
        repeat_state,
        shuffle_state: snapshot.shuffle,
        smart_shuffle: snapshot.smart_shuffle.unwrap_or(false),
        can_smart_shuffle: snapshot.capabilities.smart_shuffle,
        context,
        timestamp: snapshot.timestamp_ms.unwrap_or(0),
        progress_ms,
        is_playing,
        item,
        currently_playing_type: playing_type,
    }
}

pub fn convert_player_snapshot_to_local_state(
    snapshot: &spotcore::PlayerSnapshot,
) -> crate::player::LocalState {
    let playback = match snapshot.state {
        spotcore::PlaybackState::Playing => crate::player::Playback::Playing,
        spotcore::PlaybackState::Paused => crate::player::Playback::Paused,
        spotcore::PlaybackState::Idle | _ => crate::player::Playback::Stopped,
    };
    let repeat = match snapshot.repeat {
        spotcore::RepeatMode::Off => crate::player::RepeatMode::Off,
        spotcore::RepeatMode::Context => crate::player::RepeatMode::Context,
        spotcore::RepeatMode::Track => crate::player::RepeatMode::Track,
        _ => crate::player::RepeatMode::Off,
    };
    let track = snapshot.track.as_ref().map(|item| {
        let images: Vec<Image> = item
            .images
            .iter()
            .map(|image| Image {
                url: image.url.clone(),
                width: image.width,
                height: image.height,
            })
            .collect();
        let art_url = pick_image(&images, 640).map(str::to_owned);
        let art_small_url = pick_image(&images, 64).map(str::to_owned);
        let is_episode =
            item.kind == spotcore::MediaKind::Episode || item.uri.starts_with("spotify:chapter:");
        let metadata = convert_media_item_to_track(item.clone());
        crate::player::LocalTrack {
            is_ad: metadata.is_ad(),
            uri: item.uri.clone(),
            title: item.name.clone(),
            artists: metadata.artists,
            album: metadata.album.map(|album| album.name).unwrap_or_default(),
            art_url,
            art_small_url,
            duration_ms: snapshot.duration_ms.or(item.duration_ms).unwrap_or(0) as u32,
            is_episode,
        }
    });
    let volume = snapshot
        .volume
        .map(|v| (v * 65535.0).round().clamp(0.0, 65535.0) as u16)
        .unwrap_or(65535);
    crate::player::LocalState {
        speed_percent: snapshot_speed(snapshot),
        can_set_speed: snapshot.capabilities.speed,
        can_seek: snapshot.capabilities.seek,
        playback,
        track,
        position_ms: snapshot.position_ms as u32,
        position_at: if playback == crate::player::Playback::Playing {
            Some(std::time::Instant::now())
        } else {
            None
        },
        volume,
        volume_unknown: snapshot.volume.is_none(),
        shuffle: snapshot.shuffle,
        smart_shuffle: snapshot.smart_shuffle.unwrap_or(false),
        can_smart_shuffle: snapshot.capabilities.smart_shuffle,
        repeat,
        connected: true,
        username: String::new(),
        active_client: snapshot.device_name.clone().unwrap_or_default(),
        error: None,
        seek_sequence: 0,
        loading: false,
        track_sequence: 0,
        replay_pending: false,
    }
}

fn queue_playable(item: spotcore::MediaItem, manual: bool) -> PlayableItem {
    let contributor = manual
        .then(|| {
            // The receiver names the account that queued a Jam track here.
            item.raw
                .pointer("/metadata/queued_by")
                .and_then(serde_json::Value::as_str)
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
        })
        .flatten();
    let uid = item.uid.clone();
    let mut playable = convert_media_item_to_playable_item(item);
    match &mut playable {
        PlayableItem::Track(track) => {
            track.queue_added_by = contributor;
            track.queue_uid = uid;
        }
        PlayableItem::Episode(episode) => {
            episode.queue_added_by = contributor;
            episode.queue_uid = uid;
        }
    }
    playable
}

pub fn convert_queue(q: spotcore::Queue) -> Queue {
    let manual_count = q.queued.iter().filter(|item| !media_is_ad(item)).count();
    let currently_playing = q.current.map(|item| {
        let manual = item.raw["metadata"]["is_queued"] == true
            || item.raw["metadata"]["is_queued"] == "true";
        queue_playable(item, manual)
    });
    let mut queue = Vec::new();
    for item in q.queued.into_iter().filter(|item| !media_is_ad(item)) {
        queue.push(queue_playable(item, true));
    }
    for item in q.next_up.into_iter().filter(|item| !media_is_ad(item)) {
        queue.push(queue_playable(item, false));
    }
    Queue {
        context_uri: q.context_uri,
        manual_count: Some(manual_count),
        currently_playing,
        queue,
    }
}

pub fn convert_search_results(results: spotcore::web::SearchResults) -> SearchResults {
    let tracks = Some(Page {
        items: results
            .tracks
            .items
            .into_iter()
            .map(convert_media_item_to_track)
            .collect(),
        total: results.tracks.total.unwrap_or(0) as u32,
        offset: results.tracks.offset,
        limit: 10,
        next: results.tracks.next_offset.map(|o| format!("?offset={o}")),
    });
    let artists = Some(Page {
        items: results
            .artists
            .items
            .into_iter()
            .map(|i| Artist {
                id: i.uri.rsplit(':').next().unwrap_or_default().to_string(),
                name: i.name,
                uri: i.uri,
                images: i
                    .images
                    .into_iter()
                    .map(|img| Image {
                        url: img.url,
                        width: img.width,
                        height: img.height,
                    })
                    .collect(),
                ..Default::default()
            })
            .collect(),
        total: results.artists.total.unwrap_or(0) as u32,
        offset: results.artists.offset,
        limit: 10,
        next: results.artists.next_offset.map(|o| format!("?offset={o}")),
    });
    let albums = Some(Page {
        items: results
            .albums
            .items
            .into_iter()
            .map(convert_media_item_to_album)
            .collect(),
        total: results.albums.total.unwrap_or(0) as u32,
        offset: results.albums.offset,
        limit: 10,
        next: results.albums.next_offset.map(|o| format!("?offset={o}")),
    });
    let playlists = Some(Page {
        items: results
            .playlists
            .items
            .into_iter()
            .map(convert_media_item_to_playlist)
            .collect(),
        total: results.playlists.total.unwrap_or(0) as u32,
        offset: results.playlists.offset,
        limit: 10,
        next: results
            .playlists
            .next_offset
            .map(|o| format!("?offset={o}")),
    });
    let shows = Some(Page {
        items: results
            .shows
            .items
            .into_iter()
            .map(|i| Show {
                id: i.uri.rsplit(':').next().unwrap_or_default().to_string(),
                name: i.name,
                uri: i.uri,
                images: i
                    .images
                    .into_iter()
                    .map(|img| Image {
                        url: img.url,
                        width: img.width,
                        height: img.height,
                    })
                    .collect(),
                ..Default::default()
            })
            .collect(),
        total: results.shows.total.unwrap_or(0) as u32,
        offset: results.shows.offset,
        limit: 10,
        next: results.shows.next_offset.map(|o| format!("?offset={o}")),
    });
    let episodes = Some(Page {
        items: results
            .episodes
            .items
            .into_iter()
            .map(|i| Episode {
                id: i.uri.rsplit(':').next().unwrap_or_default().to_string(),
                name: i.name,
                uri: i.uri,
                images: i
                    .images
                    .into_iter()
                    .map(|img| Image {
                        url: img.url,
                        width: img.width,
                        height: img.height,
                    })
                    .collect(),
                ..Default::default()
            })
            .collect(),
        total: results.episodes.total.unwrap_or(0) as u32,
        offset: results.episodes.offset,
        limit: 10,
        next: results.episodes.next_offset.map(|o| format!("?offset={o}")),
    });
    SearchResults {
        tracks,
        artists,
        albums,
        playlists,
        shows,
        episodes,
    }
}

pub fn library_playlists(entries: Vec<LibraryEntry>) -> Vec<Playlist> {
    let mut playlists = Vec::new();
    for mut entry in entries {
        let children = std::mem::take(&mut entry.items);
        if let Some(playlist) = convert_library_entry_to_playlist(entry) {
            playlists.push(playlist);
        }
        playlists.extend(library_playlists(children));
    }
    playlists
}

pub fn rootlist(entries: Vec<LibraryEntry>) -> crate::player::Rootlist {
    fn visit(entries: Vec<LibraryEntry>, root: &mut crate::player::Rootlist) {
        for mut entry in entries {
            if entry.kind == "folder" {
                root.entries
                    .push(crate::player::RootlistEntry::FolderStart {
                        id: entry.uri.unwrap_or_default(),
                        name: entry.name,
                    });
                visit(entry.items, root);
                root.entries.push(crate::player::RootlistEntry::FolderEnd);
            } else if let Some(uri) = entry
                .uri
                .take()
                .filter(|uri| uri.starts_with("spotify:playlist:"))
            {
                if entry.editable {
                    root.editable.insert(uri.clone());
                }
                root.entries
                    .push(crate::player::RootlistEntry::Playlist(uri));
            }
        }
    }
    let mut root = crate::player::Rootlist::default();
    visit(entries, &mut root);
    root
}

/// GraphQL artist responses differ from Web API artist objects.
pub fn convert_graphql_artist(row: &serde_json::Value) -> Option<Artist> {
    let data = row.get("data").unwrap_or(row);
    let uri = data["uri"].as_str()?;
    Some(Artist {
        id: uri.rsplit(':').next()?.into(),
        uri: uri.into(),
        name: data
            .pointer("/profile/name")
            .or_else(|| data.get("name"))?
            .as_str()?
            .into(),
        images: graphql_images(
            data.pointer("/visuals/avatarImage/sources")
                .or_else(|| data.get("images")),
        ),
        ..Default::default()
    })
}

fn graphql_images(value: Option<&serde_json::Value>) -> Vec<Image> {
    value
        .and_then(|value| value.as_array())
        .into_iter()
        .flatten()
        .filter_map(|image| {
            Some(Image {
                url: image["url"].as_str()?.into(),
                width: image["width"].as_u64().and_then(|v| v.try_into().ok()),
                height: image["height"].as_u64().and_then(|v| v.try_into().ok()),
            })
        })
        .collect()
}

pub fn convert_top_track(row: &serde_json::Value) -> Option<Track> {
    let data = row.get("data").unwrap_or(row);
    let images = graphql_images(data.pointer("/albumOfTrack/coverArt/sources"));
    Some(convert_media_item_to_track(spotcore::MediaItem {
        uri: data["uri"].as_str()?.into(),
        name: data["name"].as_str()?.into(),
        kind: spotcore::MediaKind::Track,
        images: images
            .into_iter()
            .map(|image| spotcore::Image {
                url: image.url,
                width: image.width,
                height: image.height,
            })
            .collect(),
        duration_ms: data
            .pointer("/duration/totalMilliseconds")
            .and_then(|value| value.as_u64()),
        uid: None,
        raw: data.clone(),
    }))
}

pub fn convert_related_artists(body: &serde_json::Value) -> Vec<Artist> {
    body.pointer("/data/artistUnion/relatedContent/relatedArtists/items")
        .and_then(|value| value.as_array())
        .into_iter()
        .flatten()
        .filter_map(convert_graphql_artist)
        .collect()
}

#[cfg(test)]
mod error_classification_tests {
    #[test]
    fn spotify_retry_after_survives_error_conversion() {
        let error = super::convert_spotcore_error(spotcore::Error::Http {
            status: 429,
            retry_after: Some(123),
        });
        assert_eq!(
            error.retry_delay(),
            Some(std::time::Duration::from_secs(123))
        );
        assert_eq!(error.status(), Some(429));
    }

    #[test]
    fn unsupported_and_malformed_responses_are_not_connectivity_errors() {
        for error in [
            spotcore::Error::Unsupported,
            spotcore::Error::Backend("missing collection items".into()),
        ] {
            assert!(!super::convert_spotcore_error(error).is_network());
        }
        assert!(super::convert_spotcore_error(spotcore::Error::Disconnected).is_network());
    }
}

#[cfg(test)]
mod collection_metadata_tests {
    use super::*;

    fn item() -> spotcore::MediaItem {
        spotcore::MediaItem {
            uri: "spotify:track:test".into(),
            name: "Test".into(),
            kind: spotcore::MediaKind::Track,
            images: vec![],
            duration_ms: Some(123000),
            uid: Some("occurrence".into()),
            raw: serde_json::json!({"addedAt":{"isoString":"2026-11-12T10:00:00Z"},"addedBy":{"data":{"username":"listener"}}}),
        }
    }

    #[test]
    fn sparse_playback_keeps_snapshot_duration_and_volume_permission() {
        for duration in [None, Some(0)] {
            let mut track = item();
            track.duration_ms = duration;
            let snapshot = spotcore::PlayerSnapshot {
                state: spotcore::PlaybackState::Playing,
                track: Some(track),
                context_uri: None,
                position_ms: 15_000,
                duration_ms: Some(180_000),
                timestamp_ms: None,
                device_id: Some("host".into()),
                device_name: None,
                volume: Some(0.5),
                buffering: false,
                shuffle: false,
                smart_shuffle: None,
                repeat: spotcore::RepeatMode::Off,
                capabilities: spotcore::Capabilities::default(),
                raw: serde_json::Value::Null,
            };
            assert!(!convert_player_snapshot_to_local_state(&snapshot).volume_unknown);
            let mut missing_volume = snapshot.clone();
            missing_volume.volume = None;
            assert!(convert_player_snapshot_to_local_state(&missing_volume).volume_unknown);
            let state = convert_snapshot_to_playback_state(snapshot);
            assert_eq!(state.item.unwrap().duration_ms(), 180_000);
            assert_eq!(state.progress_ms, Some(15_000));
            assert_eq!(state.device.unwrap().supports_volume, Some(false));
            assert!(state.is_playing);
        }
    }

    #[test]
    fn positional_playlist_rows_keep_dates_and_contributors() {
        let page = convert_playlist_rows_page(spotcore::Page {
            items: vec![
                spotcore::web::PlaylistRow {
                    uid: Some("first".into()),
                    item: Some(item()),
                },
                spotcore::web::PlaylistRow {
                    uid: Some("missing".into()),
                    item: None,
                },
                spotcore::web::PlaylistRow {
                    uid: Some("duplicate".into()),
                    item: Some(item()),
                },
            ],
            offset: 50,
            total: Some(100),
            next_offset: Some(53),
        });
        assert_eq!(page.offset, 50);
        assert_eq!(page.items.len(), 3);
        assert_eq!(
            page.items[0].added_at.as_deref(),
            Some("2026-11-12T10:00:00Z")
        );
        assert_eq!(
            page.items[0].added_by.as_ref().unwrap().id.as_deref(),
            Some("listener")
        );
        assert!(page.items[1].playable().is_none());
        assert!(page.items[1].added_at.is_none());
        assert_eq!(page.items[2].uid.as_deref(), Some("duplicate"));
        assert_eq!(page.items[2].added_by, page.items[0].added_by);
    }

    #[test]
    fn queue_ads_are_filtered_without_changing_the_manual_split() {
        let mut ad = item();
        ad.kind = spotcore::MediaKind::Ad;
        let mut metadata_ad = item();
        metadata_ad.raw = serde_json::json!({"metadata":{"is_advertisement":"true"}});
        let queue = convert_queue(spotcore::Queue {
            context_uri: None,
            current: Some(ad.clone()),
            queued: vec![ad, item()],
            next_up: vec![metadata_ad, item()],
        });
        assert_eq!(queue.manual_count, Some(1));
        assert_eq!(queue.queue.len(), 2);
        assert!(queue.queue.iter().all(|item| !item.is_ad()));
        assert!(queue.currently_playing.unwrap().is_ad());
    }

    #[test]
    fn radio_track_conversion_keeps_completed_artist_credits() {
        let mut row = item();
        row.raw = serde_json::json!({"artists":{"items":[{"uri":"spotify:artist:one","profile":{"name":"Artist"}}]}});
        let track = convert_media_item_to_track(row);
        assert_eq!(track.artists.len(), 1);
        assert_eq!(track.artists[0].name, "Artist");
        assert_eq!(track.artists[0].id.as_deref(), Some("one"));
        assert_eq!(track.artists[0].uri.as_deref(), Some("spotify:artist:one"));
    }

    #[test]
    fn saved_albums_keep_their_credited_artists() {
        let mut page = page();
        page.items[0].kind = spotcore::MediaKind::Album;
        page.items[0].uri = "spotify:album:album".into();
        page.items[0].raw = serde_json::json!({"artists":{"items":[
            {"uri":"spotify:artist:main","profile":{"name":"Main Artist"}},
            {"uri":"spotify:artist:guest","profile":{"name":"Guest Artist"}}
        ]}});
        let saved = convert_media_items_to_saved_albums(page, 0);
        let artists = &saved.items[0].album.artists;
        assert_eq!(
            artists
                .iter()
                .map(|artist| artist.name.as_str())
                .collect::<Vec<_>>(),
            ["Main Artist", "Guest Artist"]
        );
        assert_eq!(artists[0].id.as_deref(), Some("main"));
    }

    #[test]
    fn saved_podcasts_keep_the_publisher_and_books_keep_their_authors() {
        for publisher in [
            serde_json::json!({"name":"Podcast Host"}),
            serde_json::json!("Podcast Host"),
        ] {
            let mut page = page();
            page.items[0].kind = spotcore::MediaKind::Show;
            page.items[0].uri = "spotify:show:podcast".into();
            page.items[0].raw = serde_json::json!({"publisher":publisher});
            let saved = convert_media_items_to_saved_shows(page, 0);
            assert_eq!(saved.items[0].show.publisher, "Podcast Host");
        }
        let mut page = page();
        page.items[0].raw = serde_json::json!({"__typename":"Audiobook","publisher":{"name":"Book Publisher"},"authorsV2":[{"name":"Book Author"}]});
        let saved = convert_media_items_to_saved_shows(page, 0);
        assert_eq!(saved.items[0].show.publisher, "Book Author");
    }

    #[test]
    fn playlist_conversion_preserves_owner_for_library_filter() {
        let mut row = item();
        row.raw = serde_json::json!({"ownerV2":{"data":{"uri":"spotify:user:listener","name":"Listener"}}});
        let playlist = convert_media_item_to_playlist(row);
        assert!(playlist.owned_by("listener"));
        assert!(!playlist.owned_by("someone-else"));
        assert_eq!(playlist.owner_name(), "Listener");
    }

    #[test]
    fn manual_queue_occurrences_preserve_their_own_contributors() {
        let mut first = item();
        first.uid = Some("one".into());
        first.raw = serde_json::json!({"metadata":{"queued_by":"one", "is_queued":"true"}});
        let mut second = first.clone();
        second.uid = Some("two".into());
        second.raw["metadata"]["queued_by"] = serde_json::json!("two");
        let queue = convert_queue(spotcore::Queue {
            context_uri: None,
            current: Some(first.clone()),
            queued: vec![first.clone(), second],
            next_up: vec![first],
        });
        assert_eq!(
            queue.currently_playing.unwrap().queue_added_by(),
            Some("one")
        );
        assert_eq!(queue.manual_count, Some(2));
        assert_eq!(queue.queue[0].queue_uid(), Some("one"));
        assert_eq!(queue.queue[1].queue_uid(), Some("two"));
        assert_eq!(queue.queue[0].queue_added_by(), Some("one"));
        assert_eq!(queue.queue[1].queue_added_by(), Some("two"));
        assert_eq!(queue.queue[2].queue_added_by(), None);
        assert_eq!(queue.queue[0].uri(), queue.queue[1].uri());
    }

    fn page() -> spotcore::Page<spotcore::MediaItem> {
        spotcore::Page {
            items: vec![item()],
            offset: 0,
            total: Some(1),
            next_offset: None,
        }
    }

    #[test]
    fn saved_and_playlist_rows_preserve_dates_and_contributors() {
        let saved = convert_media_items_to_saved_tracks(page(), 0);
        assert_eq!(
            saved.items[0].added_at.as_deref(),
            Some("2026-11-12T10:00:00Z")
        );
        let playlist = convert_media_items_to_playlist_items_page(page(), 0);
        assert_eq!(playlist.items[0].added_at, saved.items[0].added_at);
        assert_eq!(
            playlist.items[0].added_by.as_ref().unwrap().id.as_deref(),
            Some("listener")
        );
        assert_eq!(playlist.items[0].uid.as_deref(), Some("occurrence"));
        let mut unknown = item();
        unknown.raw = serde_json::json!({"added_at":"1970-01-01T00:00:00Z"});
        assert_eq!(collection_added_at(&unknown), None);
        assert_eq!(collection_added_by(&unknown), None);
    }
}

#[cfg(test)]
mod episode_metadata_tests {
    use super::*;

    #[test]
    fn playlist_episodes_keep_their_show_and_duration_in_the_app() {
        let item = spotcore::MediaItem {
            uri: "spotify:episode:one".into(),
            name: "Episode one".into(),
            kind: spotcore::MediaKind::Episode,
            images: vec![],
            duration_ms: None,
            uid: Some("row".into()),
            raw: serde_json::json!({"episodeDuration":{"totalMilliseconds":7500000},"description":"Description", "podcastV2":{"data":{"uri":"spotify:show:parent","name":"Parent show"}}}),
        };
        let PlayableItem::Episode(episode) = convert_media_item_to_playable_item(item) else {
            panic!("episode became a track");
        };
        assert_eq!(episode.duration_ms, 7500000);
        assert_eq!(episode.description, "Description");
        assert_eq!(episode.show.unwrap().name, "Parent show");
    }
}

#[cfg(test)]
mod audiobook_metadata_tests {
    use super::*;
    #[test]
    fn books_using_show_uris_keep_spoken_metadata_in_playlists() {
        let item = spotcore::MediaItem {
            uri: "spotify:show:book".into(),
            name: "Book".into(),
            kind: spotcore::MediaKind::Show,
            images: vec![],
            duration_ms: None,
            uid: Some("occurrence".into()),
            raw: serde_json::json!({"__typename":"Audiobook","authorsV2":[{"name":"Author"}],"audiobookDuration":{"totalMilliseconds":100000},"description":"About the book"}),
        };
        let PlayableItem::Episode(book) = convert_media_item_to_playable_item(item) else {
            panic!("book became music");
        };
        assert_eq!(book.uri, "spotify:show:book");
        assert_eq!(book.duration_ms, 100000);
        assert_eq!(book.description, "About the book");
        let parent = book.show.unwrap();
        assert!(parent.is_audiobook);
        assert_eq!(parent.publisher, "Author");
    }
    #[test]
    fn chapter_metadata_keeps_its_chapter_uri() {
        let item = spotcore::MediaItem {
            uri: "spotify:chapter:one".into(),
            name: "One".into(),
            kind: spotcore::MediaKind::Episode,
            images: vec![],
            duration_ms: None,
            uid: None,
            raw: serde_json::json!({"__typename":"Chapter","episodeDuration":{"totalMilliseconds":123000},"description":"Chapter description","audiobookV2":{"data":{"__typename":"Audiobook","uri":"spotify:show:book","name":"Book","authorsV2":[{"name":"Author"}]}}}),
        };
        let page = convert_media_items_to_episodes_page(
            spotcore::Page {
                items: vec![item.clone()],
                offset: 0,
                total: Some(1),
                next_offset: None,
            },
            0,
        );
        assert_eq!(page.items[0].description, "Chapter description");
        assert_eq!(page.items[0].show.as_ref().unwrap().publisher, "Author");
        let PlayableItem::Episode(chapter) = convert_media_item_to_playable_item(item) else {
            panic!("chapter became music");
        };
        assert_eq!(chapter.uri, "spotify:chapter:one");
        assert_eq!(chapter.duration_ms, 123000);
        assert_eq!(chapter.description, "Chapter description");
        assert!(chapter.show.unwrap().is_audiobook);
    }
}

#[cfg(test)]
mod sdk_availability_tests {
    use super::*;
    #[test]
    fn audiobook_entry_points_follow_sdk_market_policy() {
        for (country, enabled) in [
            (Some("US"), Some(true)),
            (Some("LK"), Some(false)),
            (None, Some(false)),
        ] {
            let account = spotcore::web::Account {
                uri: "spotify:user:test".into(),
                username: "test".into(),
                name: "Test".into(),
                tier: spotcore::AccountTier::Premium,
                country: country.map(str::to_owned),
                images: vec![],
                raw: serde_json::json!({"account":{"attributes":{"hasAudiobooksAvailable":true,"hasPodcastsAvailable":true}}}),
            };
            let user = convert_account_to_user(account);
            assert_eq!(user.audiobooks_available, enabled);
            assert_eq!(user.podcasts_available, Some(true));
        }
    }
}

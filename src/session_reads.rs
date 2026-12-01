//! UI models populated by the SpotCore adapter.
use std::collections::HashMap;

pub(crate) fn seed_first(station: &str, uris: Vec<String>) -> Vec<String> {
    let Some(seed) = crate::util::station_seed(station)
        .filter(|seed| crate::util::uri_kind(seed) == Some("track"))
    else {
        return uris;
    };
    std::iter::once(seed.clone())
        .chain(uris.into_iter().filter(|uri| uri != &seed))
        .collect()
}

#[derive(Debug, Default)]
pub struct PageMetadata {
    /// Songs' play counts by track URI, and an artist's monthly listeners
    /// under the artist's own URI.
    pub play_counts: HashMap<String, u64>,
    pub upcoming: Option<crate::prerelease::UpcomingRelease>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedRow {
    pub uid: Option<String>,
    pub snapshot_id: Option<String>,
    pub uri: String,
    pub position: u32,
    pub copy: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserProfile {
    pub name: Option<String>,
    pub image_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FriendActivity {
    pub user_uri: String,
    pub user_name: String,
    pub image_url: Option<String>,
    /// Milliseconds since the epoch.
    pub timestamp_ms: i64,
    /// Whether the friend is playing the song right now. Only the live feed
    /// says so; the older buddy list never does.
    pub playing: bool,
    pub track_uri: String,
    pub track_name: String,
    pub artist_uri: Option<String>,
    pub artist_name: String,
    pub album_uri: Option<String>,
    pub cover_url: Option<String>,
    pub context_uri: Option<String>,
    pub context_name: Option<String>,
}

pub fn friends_from_json(json: &serde_json::Value) -> Vec<FriendActivity> {
    let text = |value: &serde_json::Value, key: &str| {
        value
            .get(key)
            .and_then(|value| value.as_str())
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    let mut friends: Vec<FriendActivity> = json
        .get("friends")
        .and_then(|friends| friends.as_array())
        .into_iter()
        .flatten()
        .filter_map(|friend| {
            let user = friend.get("user")?;
            let track = friend.get("track")?;
            let context = track.get("context");
            let artist = track.get("artist");
            Some(FriendActivity {
                user_uri: text(user, "uri")?,
                user_name: text(user, "name").or_else(|| text(user, "uri"))?,
                image_url: crate::profiles::image(user),
                timestamp_ms: friend.get("timestamp")?.as_i64()?,
                playing: false,
                track_uri: text(track, "uri")?,
                track_name: text(track, "name")?,
                artist_uri: artist.and_then(|artist| text(artist, "uri")),
                artist_name: artist
                    .and_then(|artist| text(artist, "name"))
                    .unwrap_or_default(),
                album_uri: track.get("album").and_then(|album| text(album, "uri")),
                cover_url: text(track, "imageUrl"),
                context_uri: context.and_then(|context| text(context, "uri")),
                context_name: context.and_then(|context| text(context, "name")),
            })
        })
        .collect();
    friends.sort_by_key(|friend| std::cmp::Reverse(friend.timestamp_ms));
    friends
}

//! Spotify user profiles and their account-scoped loading state.
use crate::api::models::{Artist, Track};
use crate::model::Loadable;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Follow(bool),
    Block(bool),
}

#[derive(Clone, Debug)]
pub struct Card {
    pub uri: String,
    pub name: String,
    pub image: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Profile {
    pub name: String,
    pub image: Option<String>,
    pub follower_count: Option<u64>,
    pub following_count: Option<u64>,
    pub following: Option<bool>,
    pub blocked: Option<bool>,
    pub playlists: Option<Vec<Card>>,
    pub followers: Option<Vec<Card>>,
    pub follows: Option<Vec<Card>>,
    pub recent_artists: Option<Vec<Card>>,
    pub top_artists: Vec<Artist>,
    pub top_tracks: Vec<Track>,
}

#[derive(Default)]
pub struct Entry {
    pub state: Loadable<std::sync::Arc<Profile>>,
    pub serial: u64,
    pub pending: Option<Change>,
}

fn text(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        value
            .get(*key)?
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    })
}
pub(crate) fn image(value: &Value) -> Option<String> {
    [
        "large_image_url",
        "largeImageUrl",
        "image_url",
        "imageUrl",
        "image",
    ]
    .into_iter()
    .filter_map(|key| value.get(key).and_then(Value::as_str))
    .chain(
        value
            .get("images")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|image| image.get("url").and_then(Value::as_str)),
    )
    .find_map(|url| {
        let normalized = crate::images::artwork_url(url.trim());
        let parsed = reqwest::Url::parse(&normalized).ok()?;
        (matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some())
            .then_some(normalized)
    })
}
fn cards(value: &Value, keys: &[&str]) -> Option<Vec<Card>> {
    let rows = keys.iter().find_map(|key| value.get(*key)?.as_array())?;
    Some(
        rows.iter()
            .filter_map(|row| {
                let uri = text(row, &["uri"])
                    .or_else(|| text(row, &["username"]).map(|id| format!("spotify:user:{id}")))?;
                uri.strip_prefix("spotify:")?;
                let uri = crate::link::parse(&uri)?;
                crate::model::Page::from_uri(&uri)?;
                Some(Card {
                    name: text(row, &["name", "display_name", "displayName"])
                        .unwrap_or_else(|| uri.rsplit(':').next().unwrap_or_default().into()),
                    image: image(row),
                    uri,
                })
            })
            .collect(),
    )
}
impl Profile {
    pub fn read(
        id: &str,
        value: &Value,
        followers: Option<&Value>,
        follows: Option<&Value>,
    ) -> Self {
        Self {
            name: text(value, &["name", "display_name", "displayName"])
                .unwrap_or_else(|| id.into()),
            image: image(value),
            follower_count: value["followers_count"].as_u64(),
            following_count: value["following_count"].as_u64(),
            following: value["is_following"].as_bool(),
            blocked: None,
            playlists: cards(value, &["public_playlists", "playlists"]),
            followers: followers.and_then(|v| cards(v, &["profiles", "items"])),
            follows: follows.and_then(|v| cards(v, &["profiles", "items"])),
            recent_artists: cards(value, &["recently_played_artists"]),
            top_artists: vec![],
            top_tracks: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn avatars_prefer_large_images_and_fall_back_when_invalid() {
        let mut value = serde_json::json!({"image_url":"https://example.com/small", "large_image_url":"https://example.com/large"});
        assert_eq!(image(&value).as_deref(), Some("https://example.com/large"));
        value["large_image_url"] = serde_json::json!("invalid");
        assert_eq!(image(&value).as_deref(), Some("https://example.com/small"));
    }

    #[test]
    fn profile_playlist_artwork_uses_valid_fallbacks_and_normalizes_spotify_images() {
        let image_id = "0123456789abcdef0123456789abcdef01234567";
        let value = serde_json::json!({"public_playlists":[
            {"uri":"spotify:playlist:first", "image_url":"", "images":[
                {"url":" "}, {"url":"https://example.com/cover.jpg"}]},
            {"uri":"spotify:playlist:second", "image_url":format!("spotify:image:{image_id}")},
            {"uri":"spotify:playlist:third", "image_url":"spotify:mosaic:unresolved"}
        ]});
        let profile = Profile::read("listener", &value, None, None);
        let cards = profile.playlists.unwrap();
        assert_eq!(cards.len(), 3);
        assert_eq!(
            cards[0].image.as_deref(),
            Some("https://example.com/cover.jpg")
        );
        assert_eq!(
            cards[1].image,
            Some(format!("https://i.scdn.co/image/{image_id}"))
        );
        assert!(
            cards[2].image.is_none(),
            "unresolved artwork needs playlist metadata"
        );
        assert_eq!(cards[2].uri, "spotify:playlist:third");
    }

    #[test]
    fn profile_pages_round_trip_and_accept_spotify_user_uris() {
        let page = crate::model::Page::Profile("listener".into());
        assert_eq!(
            crate::model::Page::decode(&page.encode()),
            Some(page.clone())
        );
        assert_eq!(
            crate::model::Page::from_uri("spotify:user:listener"),
            Some(page)
        );
    }

    #[test]
    fn profile_preserves_unknown_sections_and_routes_other_users() {
        let value = serde_json::json!({"name":"Listener", "followers_count":3,
            "public_playlists":[{"uri":"spotify:playlist:list", "name":"Mix"}]});
        let following = serde_json::json!({"profiles":[{"username":"other", "name":"Other"}]});
        let profile = Profile::read("me", &value, None, Some(&following));
        assert_eq!(profile.name, "Listener");
        assert_eq!(profile.follower_count, Some(3));
        assert!(profile.followers.is_none());
        assert_eq!(profile.follows.unwrap()[0].uri, "spotify:user:other");
        assert_eq!(profile.playlists.unwrap()[0].name, "Mix");
    }
}

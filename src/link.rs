//! Spotify links as they arrive from outside: the desktop's URL handler,
//! the command line, and a second launch handing one to the running
//! instance.
//!
//! Every shape Spotify hands out comes back as the one canonical URI,
//! `spotify:<kind>:<id>` or `spotify:search:<encoded query>`, or nothing
//! when it is not something the app can open.

/// A social invitation, kept distinct from ordinary playlist navigation.
#[derive(Clone, PartialEq, Eq)]
pub enum Invitation {
    Blend { id: String },
    Collaboration { uri: String, token: String },
}

impl std::fmt::Debug for Invitation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Blend { .. } => "Blend(<redacted>)",
            Self::Collaboration { .. } => "Collaboration(<redacted>)",
        })
    }
}
impl Invitation {
    pub fn canonical(&self) -> String {
        match self {
            Self::Blend { id } => format!("spotify:blend:{id}"),
            Self::Collaboration { uri, token } => format!(
                "{uri}?pt={}",
                percent_encoding::utf8_percent_encode(token, percent_encoding::NON_ALPHANUMERIC)
            ),
        }
    }
}

pub fn invitation(text: &str) -> Option<Invitation> {
    let text = text.trim();
    let url = reqwest::Url::parse(text).ok()?;
    if !url.username().is_empty() || url.password().is_some() || url.port().is_some() {
        return None;
    }
    let mut parts: Vec<_> = url.path().trim_matches('/').split('/').collect();
    let blend_id = if let Some(id) = resource_uri(text).strip_prefix("spotify:blend:") {
        Some(id)
    } else if matches!(url.scheme(), "https" | "http")
        && matches!(
            url.host_str(),
            Some("open.spotify.com" | "blend.spotify.com")
        )
    {
        if parts.first().is_some_and(|part| part.starts_with("intl-")) {
            parts.remove(0);
        }
        match parts.as_slice() {
            ["blend", "taste-match" | "invitation", id] => Some(*id),
            [id] if url.host_str() == Some("blend.spotify.com") => Some(*id),
            _ => None,
        }
    } else {
        None
    };
    if let Some(id) = blend_id {
        return ((8..=256).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric()))
            .then(|| Invitation::Blend { id: id.to_owned() });
    }
    let token = collaboration_token(text)?;
    let base = resource_uri(text);
    // Parsing only the resource avoids recursively parsing the invitation.
    let uri = parse(base)?;
    uri.starts_with("spotify:playlist:")
        .then_some(Invitation::Collaboration { uri, token })
}

pub(crate) fn collaboration_token(text: &str) -> Option<String> {
    let url = reqwest::Url::parse(text.trim()).ok()?;
    let token = url
        .query_pairs()
        .find(|(key, _)| key == "pt")?
        .1
        .into_owned();
    (!token.is_empty() && token.len() <= 4096 && !token.chars().any(char::is_control))
        .then_some(token)
}

/// Read only explicit invitation identity and membership information.
#[derive(Clone, Debug, Default)]
pub struct InvitationPreview {
    pub inviter: Option<String>,
    pub playlist: Option<String>,
    pub already_joined: bool,
}

pub(crate) fn blend_preview(value: &serde_json::Value, account: &str) -> InvitationPreview {
    let inviter = value
        .get("inviter")
        .and_then(|inviter| {
            ["display_name", "displayName", "name"]
                .iter()
                .find_map(|key| inviter.get(key).and_then(serde_json::Value::as_str))
        })
        .filter(|name| !name.trim().is_empty())
        .map(str::to_owned);
    let already_joined = ["is_member", "isMember", "already_joined", "alreadyJoined"]
        .iter()
        .any(|key| value.get(key).and_then(serde_json::Value::as_bool) == Some(true))
        || value
            .get("members")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|members| {
                !account.is_empty()
                    && members.iter().any(|member| {
                        member.get("id").and_then(serde_json::Value::as_str) == Some(account)
                            || member.get("uri").and_then(serde_json::Value::as_str)
                                == Some(format!("spotify:user:{account}").as_str())
                    })
            });
    InvitationPreview {
        inviter,
        playlist: invitation_playlist(value),
        already_joined,
    }
}

/// Spotify's join responses vary; use only explicit playlist destinations.
pub(crate) fn invitation_playlist(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(text) => parse(text)
            .filter(|uri| uri.starts_with("spotify:playlist:"))
            .map(|uri| resource_uri(&uri).to_owned()),
        serde_json::Value::Object(fields) => {
            for key in ["playlistId", "playlist_id"] {
                if let Some(id) = fields
                    .get(key)
                    .and_then(|v| v.as_str())
                    .filter(|id| is_id(id))
                {
                    return Some(format!("spotify:playlist:{id}"));
                }
            }
            if let Some(id) = fields
                .get("playlist")
                .and_then(|v| v.get("id"))
                .and_then(|v| v.as_str())
                .filter(|id| is_id(id))
            {
                return Some(format!("spotify:playlist:{id}"));
            }
            for key in [
                "playlist",
                "playlistUri",
                "playlist_uri",
                "uri",
                "url",
                "result",
                "data",
                "group",
                "blend",
            ] {
                if let Some(uri) = fields.get(key).and_then(invitation_playlist) {
                    return Some(uri);
                }
            }
            None
        }
        _ => None,
    }
}

/// Resource pages. Search links carry text instead of a resource id.
const KINDS: [&str; 11] = [
    "track",
    "album",
    "artist",
    "playlist",
    "show",
    "episode",
    "audiobook",
    "chapter",
    "prerelease",
    "user",
    "socialsession",
];

/// A Spotify share short link. Its destination is resolved on the runtime;
/// the short code alone does not identify the content type.
pub fn short_link(text: &str) -> Option<String> {
    let text = text.trim();
    let url = reqwest::Url::parse(text).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !matches!(url.host_str(), Some("spotify.link" | "spotify.app.link"))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    if url.query_pairs().any(|(key, _)| key == "pt") && collaboration_token(text).is_none() {
        return None;
    }
    let code = url.path().trim_start_matches('/');
    let token = if url.host_str() == Some("spotify.app.link") {
        code.strip_prefix("e/").unwrap_or(code)
    } else {
        code
    };
    (!token.is_empty()
        && !token.contains('/')
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)))
    .then(|| {
        let mut link = format!("https://{}/{code}", url.host_str().unwrap());
        if let Some(ms) = position_ms(text) {
            link.push_str(&format!("?t={}", f64::from(ms) / 1000.0));
        }
        if let Some(token) = collaboration_token(text) {
            link.push(if link.contains('?') { '&' } else { '?' });
            link.push_str(&format!(
                "pt={}",
                percent_encoding::utf8_percent_encode(&token, percent_encoding::NON_ALPHANUMERIC)
            ));
        }
        link
    })
}

/// The canonical form of a context URI Spotify reports as playing.
/// Personalized playlists report their context with the owner embedded,
/// `spotify:user:NAME:playlist:ID`, while the app's models hold the plain
/// `spotify:playlist:ID`; strict comparisons need the one shape.
pub fn canonical_context_uri(uri: &str) -> String {
    if let Some(rest) = uri.strip_prefix("spotify:user:") {
        const PLAYLIST: &str = ":playlist:";
        if let Some(at) = rest.find(PLAYLIST) {
            let id = &rest[at + PLAYLIST.len()..];
            if !id.is_empty() && !id.contains(':') {
                return format!("spotify:playlist:{id}");
            }
        }
    }
    uri.to_owned()
}

/// The canonical `spotify:<kind>:<id>` behind `text`, or `None` when it is
/// not a link to a track, album, artist, playlist, show, episode, prerelease,
/// Jam invite, or search.
///
/// Accepted: `spotify:track:ID`, the old `spotify:user:NAME:playlist:ID`,
/// `spotify://track/ID`, and `https://open.spotify.com/track/ID` with or
/// without a locale segment (`/intl-de/`), a query string, or the old
/// `/user/NAME/playlist/ID` shape. Share short links are returned for asynchronous resolution. Playback
/// timestamps are retained; tracking parameters are discarded.
pub fn parse(text: &str) -> Option<String> {
    parse_nested(text, 0)
}

fn parse_nested(text: &str, depth: u8) -> Option<String> {
    if depth > 3 || text.len() > 8192 {
        return None;
    }
    if let Some(link) = short_link(text) {
        return Some(link);
    }
    if let Some(invitation) = invitation(text) {
        return Some(invitation.canonical());
    }
    if reqwest::Url::parse(text.trim())
        .ok()
        .is_some_and(|url| url.query_pairs().any(|(key, _)| key == "pt"))
    {
        return None;
    }
    if let Ok(url) = reqwest::Url::parse(text.trim()) {
        if matches!(url.scheme(), "http" | "https")
            && is_web_host(url.host_str().unwrap_or(""))
            && url.path() == "/oembed"
            && url.username().is_empty()
            && url.password().is_none()
        {
            let inner = url.query_pairs().find(|(key, _)| key == "url")?.1;
            return parse_nested(&inner, depth + 1);
        }
        if url.scheme() == "https"
            && matches!(url.host_str(), Some("open.spotify.com" | "www.spotify.com"))
            && url.path() == "/redirect"
            && url.username().is_empty()
            && url.password().is_none()
        {
            let inner = url
                .query_pairs()
                .find(|(key, _)| key == "uri" || key == "url")?
                .1;
            return parse_nested(&inner, depth + 1);
        }
        if url.scheme() == "https"
            && url.host_str() == Some("scannables.scdn.co")
            && url.username().is_empty()
            && url.password().is_none()
            && url.path().starts_with("/uri/plain/")
        {
            let start = url.path().find("spotify:")?;
            return parse_nested(&url.path()[start..], depth + 1);
        }
    }
    if let Some(query) = search_query(text) {
        return Some(format!(
            "spotify:search:{}",
            percent_encoding::utf8_percent_encode(&query, percent_encoding::NON_ALPHANUMERIC)
        ));
    }
    let text = text.trim();
    let mut segments: Vec<&str> = if let Some(rest) = text.strip_prefix("spotify://") {
        // The URL shape of the URI: `spotify://track/ID`, or the web
        // address with its scheme swapped.
        let mut segments = path_segments(rest);
        if segments.first().is_some_and(|host| is_web_host(host)) {
            segments.remove(0);
        }
        segments
    } else if let Some(rest) = text.strip_prefix("spotify:") {
        rest.split(['?', '#'])
            .next()?
            .split(':')
            .filter(|part| !part.is_empty())
            .collect()
    } else {
        let rest = text
            .strip_prefix("https://")
            .or_else(|| text.strip_prefix("http://"))?;
        let mut segments = path_segments(rest);
        if !segments.first().is_some_and(|host| is_web_host(host)) {
            return None;
        }
        segments.remove(0);
        segments
    };
    if segments
        .first()
        .is_some_and(|first| first.starts_with("intl-"))
    {
        segments.remove(0);
    }
    if segments.first() == Some(&"embed") {
        segments.remove(0);
    }
    if segments.len() >= 4 && segments[0] == "user" && segments[2] == "playlist" {
        segments.drain(..2);
    }
    let [kind, id, ..] = segments.as_slice() else {
        return None;
    };
    let kind = kind.to_ascii_lowercase();
    let valid_id = if kind == "user" {
        !id.is_empty()
            && id.len() <= 256
            && !matches!(*id, "." | "..")
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    } else {
        is_id(id)
    };
    if !KINDS.contains(&kind.as_str()) || !valid_id {
        return None;
    }
    let uri = format!("spotify:{kind}:{id}");
    if matches!(kind.as_str(), "track" | "episode" | "chapter")
        && let Some(ms) = position_ms(text)
    {
        return Some(format!("{uri}?t={}", f64::from(ms) / 1000.0));
    }
    Some(uri)
}

/// Playback timestamps are seconds in share links; tracking fields are ignored.
pub fn position_ms(text: &str) -> Option<u32> {
    let url = reqwest::Url::parse(text.trim()).ok()?;
    let value = url.query_pairs().find(|(key, _)| key == "t")?.1;
    let seconds: f64 = value.parse().ok()?;
    let ms = seconds * 1000.0;
    (ms.is_finite() && (0.0..=f64::from(u32::MAX)).contains(&ms)).then_some(ms as u32)
}

pub fn resource_uri(uri: &str) -> &str {
    uri.split(['?', '#']).next().unwrap_or(uri)
}

/// Decodes a search link once. A path's `+` is literal, not a form-encoded
/// space. Canonical links encode the whole query so delimiters and Unicode
/// survive command-line, D-Bus, Apple Event and line-based socket delivery.
pub fn search_query(text: &str) -> Option<String> {
    let text = text.trim();
    let encoded = if text.starts_with("spotify:") && !text.starts_with("spotify://") {
        let (kind, query) = text.strip_prefix("spotify:")?.split_once(':')?;
        if !kind.eq_ignore_ascii_case("search") {
            return None;
        }
        query
    } else {
        let path = if let Some(rest) = text.strip_prefix("spotify://") {
            match rest.split_once('/') {
                Some((host, path)) if is_web_host(host) => path,
                _ => rest,
            }
        } else {
            let rest = text
                .strip_prefix("https://")
                .or_else(|| text.strip_prefix("http://"))?;
            let (host, path) = rest.split_once('/')?;
            if !is_web_host(host) {
                return None;
            }
            path
        };
        let path = &path[..path.find(['?', '#']).unwrap_or(path.len())];
        let path = if path.starts_with("intl-") {
            path.split_once('/')?.1
        } else {
            path
        };
        let (kind, query) = path.split_once('/').unwrap_or((path, ""));
        if !kind.eq_ignore_ascii_case("search") {
            return None;
        }
        query
    };
    let query = percent_encoding::percent_decode_str(encoded)
        .decode_utf8()
        .ok()?;
    (!query.chars().any(char::is_control)).then(|| query.into_owned())
}

/// The path of a web address split at slashes, its query and fragment
/// dropped, empty segments (a trailing slash) with them.
fn path_segments(rest: &str) -> Vec<&str> {
    let end = rest.find(['?', '#']).unwrap_or(rest.len());
    rest[..end]
        .split('/')
        .filter(|part| !part.is_empty())
        .collect()
}

fn is_web_host(host: &str) -> bool {
    matches!(
        host.to_ascii_lowercase().as_str(),
        "open.spotify.com" | "play.spotify.com"
    )
}

/// Spotify ids are base62; anything else on a link is not one, whatever
/// hands it over.
fn is_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audiobook_and_chapter_links_preserve_the_resource_kind() {
        for kind in ["audiobook", "chapter"] {
            let uri = format!("spotify:{kind}:abc123");
            assert_eq!(parse(&uri), Some(uri.clone()));
            assert_eq!(
                parse(&format!("https://open.spotify.com/{kind}/abc123")),
                Some(uri)
            );
            assert!(parse(&format!("https://example.com/{kind}/abc123")).is_none());
            assert!(parse(&format!("spotify:{kind}:bad/id")).is_none());
        }
    }

    #[test]
    fn prerelease_web_and_protocol_links_keep_the_prerelease_id() {
        for link in [
            "spotify:prerelease:0kRaNkRxpO16BjxJU0IQAL",
            "spotify://prerelease/0kRaNkRxpO16BjxJU0IQAL",
            "https://open.spotify.com/prerelease/0kRaNkRxpO16BjxJU0IQAL?si=ignored&go=1",
            "https://open.spotify.com/intl-ru/prerelease/0kRaNkRxpO16BjxJU0IQAL",
        ] {
            assert_eq!(
                parse(link).as_deref(),
                Some("spotify:prerelease:0kRaNkRxpO16BjxJU0IQAL")
            );
        }
        assert!(parse("https://open.spotify.com/prerelease/invalid-id").is_none());
    }

    /// Every shape Spotify's own apps and site hand out lands on the one
    /// URI the app navigates by.
    #[test]
    fn every_link_shape_becomes_the_one_uri() {
        // #given / #when / #then
        for (link, uri) in [
            ("spotify:user:carmine", "spotify:user:carmine"),
            (
                "https://open.spotify.com/user/listener.name-1",
                "spotify:user:listener.name-1",
            ),
            (
                "https://open.spotify.com/user/carmine",
                "spotify:user:carmine",
            ),
            (
                "spotify:track:4uLU6hMCjMI75M1A2tKUQC",
                "spotify:track:4uLU6hMCjMI75M1A2tKUQC",
            ),
            (
                "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
                "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
            ),
            (
                "spotify:user:carmine:playlist:37i9dQZF1DXcBWIGoYBM5M",
                "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
            ),
            (
                "spotify://album/1DFixLWuPkv3KT3TnV35m3",
                "spotify:album:1DFixLWuPkv3KT3TnV35m3",
            ),
            (
                "spotify://open.spotify.com/artist/4Z8W4fKeB5YxbusRsdQVPb",
                "spotify:artist:4Z8W4fKeB5YxbusRsdQVPb",
            ),
            (
                "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC",
                "spotify:track:4uLU6hMCjMI75M1A2tKUQC",
            ),
            (
                "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=abc123&nd=1",
                "spotify:track:4uLU6hMCjMI75M1A2tKUQC",
            ),
            (
                "https://open.spotify.com/intl-it/album/1DFixLWuPkv3KT3TnV35m3/",
                "spotify:album:1DFixLWuPkv3KT3TnV35m3",
            ),
            (
                "https://open.spotify.com/user/carmine/playlist/37i9dQZF1DXcBWIGoYBM5M",
                "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M",
            ),
            (
                "http://play.spotify.com/show/4rOoJ6Egrf8K2IrywzwOMk",
                "spotify:show:4rOoJ6Egrf8K2IrywzwOMk",
            ),
            (
                "https://OPEN.SPOTIFY.COM/episode/512ojhOuo1ktJprKbVcKyQ#top",
                "spotify:episode:512ojhOuo1ktJprKbVcKyQ",
            ),
            (
                "  spotify:Artist:4Z8W4fKeB5YxbusRsdQVPb\n",
                "spotify:artist:4Z8W4fKeB5YxbusRsdQVPb",
            ),
        ] {
            assert_eq!(parse(link).as_deref(), Some(uri), "{link}");
        }
    }

    /// What is not a page here, or not Spotify's at all, is refused rather
    /// than guessed at.
    #[test]
    fn what_is_not_a_page_is_refused() {
        // #given / #when / #then
        for link in [
            "",
            "spotify:",
            "spotify:track",
            "spotify:track:",
            "spotify:search:bad%0Aquery",
            "spotify:station:track:4uLU6hMCjMI75M1A2tKUQC",
            "spotify:local:Artist:Album:Song:180",
            "spotify:track:4uLU6hMCjMI75M1A2tKUQC/../etc",
            "spotify:track:a b",
            "https://example.com/track/4uLU6hMCjMI75M1A2tKUQC",
            "https://open.spotify.com/",
            "https://open.spotify.com/intl-it/",
            "file:///etc/passwd",
            "4uLU6hMCjMI75M1A2tKUQC",
        ] {
            assert_eq!(parse(link), None, "{link:?}");
        }
        let long = format!("spotify:track:{}", "x".repeat(65));
        assert_eq!(parse(&long), None);
    }

    #[test]
    fn search_links_preserve_the_query_across_normalization_and_delivery() {
        for (link, query) in [
            (
                "https://open.spotify.com/search/here%20comes%20the%20sun",
                "here comes the sun",
            ),
            (
                "https://open.spotify.com/intl-de/search/artist%3ABj%C3%B6rk?si=share#top",
                "artist:Björk",
            ),
            (
                "spotify:search:artist:Radiohead year:1997",
                "artist:Radiohead year:1997",
            ),
            ("spotify://search/%E6%9D%B1%E4%BA%AC", "東京"),
            ("spotify://open.spotify.com/search/AC%2FDC", "AC/DC"),
            ("http://play.spotify.com/search/C%2B%2B+100%25", "C+++100%"),
            ("spotify:search:%2520", "%20"),
            ("https://open.spotify.com/search", ""),
            ("https://open.spotify.com/search/", ""),
            ("spotify:search:", ""),
        ] {
            assert_eq!(search_query(link).as_deref(), Some(query), "{link}");
            let canonical = parse(link).unwrap();
            assert_eq!(search_query(&canonical).as_deref(), Some(query));
            assert_eq!(parse(&canonical).as_ref(), Some(&canonical));
            assert!(canonical.is_ascii() && !canonical.contains(['\n', ' ']));
        }
        for invalid in [
            "https://example.com/search/song",
            "https://open.spotify.com.evil/search/song",
            "https://user@open.spotify.com/search/song",
            "file:///search/song",
            "spotify:search:bad%FFutf8",
            "https://open.spotify.com/search/line%0Abreak",
            "spotify:search:zero%00byte",
        ] {
            assert_eq!(parse(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn jam_invites_keep_the_session_token() {
        for link in [
            "spotify:socialsession:6p47XeZs7uGESIghHXRKQ0",
            "spotify://socialsession/6p47XeZs7uGESIghHXRKQ0",
            "https://open.spotify.com/socialsession/6p47XeZs7uGESIghHXRKQ0?si=share",
            "https://open.spotify.com/intl-de/socialsession/6p47XeZs7uGESIghHXRKQ0",
        ] {
            assert_eq!(
                parse(link).as_deref(),
                Some("spotify:socialsession:6p47XeZs7uGESIghHXRKQ0"),
                "{link}"
            );
        }
        assert!(parse("https://open.spotify.com/socialsession/").is_none());
    }

    #[test]
    fn jam_short_links_wait_for_their_redirect() {
        assert_eq!(
            short_link(" https://spotify.link/TmmLb12L97b?utm_source=share ").as_deref(),
            Some("https://spotify.link/TmmLb12L97b")
        );
        assert_eq!(
            parse("https://spotify.link/TmmLb12L97b").as_deref(),
            Some("https://spotify.link/TmmLb12L97b")
        );
        for other in [
            "https://example.com/TmmLb12L97b",
            "https://spotify.link/",
            "https://spotify.link/a/b",
            "spotify.link/TmmLb12L97b",
        ] {
            assert!(short_link(other).is_none(), "{other}");
        }
    }
    #[test]
    fn shared_embed_code_and_oembed_urls_open_their_content() {
        for kind in KINDS {
            for prefix in ["", "intl-en/", "embed/", "intl-en/embed/"] {
                let link = format!("https://open.spotify.com/{prefix}{kind}/abc123?si=tracking");
                assert_eq!(
                    parse(&link),
                    Some(format!("spotify:{kind}:abc123")),
                    "{link}"
                );
            }
        }
        for link in [
            "https://open.spotify.com/oembed?url=https://open.spotify.com/track/abc123",
            "https://open.spotify.com/oembed?url=https%3A%2F%2Fopen.spotify.com%2Ftrack%2Fabc123",
            "https://scannables.scdn.co/uri/plain/png/000000/white/640/spotify:track:abc123",
        ] {
            assert_eq!(
                parse(link).as_deref(),
                Some("spotify:track:abc123"),
                "{link}"
            );
        }
        assert_eq!(
            parse("https://open.spotify.com/intl-en/user/owner/playlist/abc123").as_deref(),
            Some("spotify:playlist:abc123")
        );
        assert_eq!(
            parse("spotify:track:abc123?si=tracking").as_deref(),
            Some("spotify:track:abc123")
        );
        assert_eq!(
            short_link("https://spotify.app.link/abc123?si=tracking").as_deref(),
            Some("https://spotify.app.link/abc123")
        );
        assert_eq!(
            short_link("https://spotify.app.link/e/abc123").as_deref(),
            Some("https://spotify.app.link/e/abc123")
        );
        for invalid in [
            "https://example.com/oembed?url=https://open.spotify.com/track/abc123",
            "https://open.spotify.com/oembed?url=https://example.com/track/abc123",
            "https://spotify.link.evil/abc123",
            "https://user@spotify.link/abc123",
            "https://scannables.scdn.co.evil/uri/plain/png/000000/white/640/spotify:track:abc123",
        ] {
            assert!(parse(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn timestamps_survive_normalization_without_becoming_part_of_the_id() {
        assert_eq!(
            parse("https://spotify.link/code?t=90&si=ignored").as_deref(),
            Some("https://spotify.link/code?t=90")
        );
        for kind in ["track", "episode", "chapter"] {
            let link = format!("https://open.spotify.com/{kind}/abc123?si=ignored&t=90.5");
            let canonical = parse(&link).unwrap();
            assert_eq!(canonical, format!("spotify:{kind}:abc123?t=90.5"));
            assert_eq!(position_ms(&canonical), Some(90500));
            assert_eq!(resource_uri(&canonical), format!("spotify:{kind}:abc123"));
            assert_eq!(parse(&canonical).as_ref(), Some(&canonical));
        }
        for value in ["-1", "NaN", "inf", "999999999999999", "invalid"] {
            assert_eq!(
                position_ms(&format!("spotify:episode:abc123?t={value}")),
                None
            );
        }
    }
    #[test]
    fn invitation_links_preserve_tokens_without_treating_them_as_tracking() {
        assert_eq!(
            parse("https://spotify.link/code?pt=secret&si=tracking").as_deref(),
            Some("https://spotify.link/code?pt=secret")
        );
        for text in [
            "https://open.spotify.com/playlist/abc123?si=tracking&pt=a%2Bb%2Fc%3D",
            "https://open.spotify.com/intl-en/playlist/abc123?pt=a%2Bb%2Fc%3D",
            "spotify:playlist:abc123?pt=a%2Bb%2Fc%3D",
        ] {
            let canonical = parse(text).unwrap();
            let invite = invitation(&canonical).unwrap();
            assert_eq!(
                invite,
                Invitation::Collaboration {
                    uri: "spotify:playlist:abc123".into(),
                    token: "a+b/c=".into()
                }
            );
            assert!(!format!("{invite:?}").contains("a+b"));
            assert_eq!(parse(&canonical).as_ref(), Some(&canonical));
        }
        for text in [
            "https://open.spotify.com/blend/taste-match/abcdefgh1234?si=tracking",
            "https://open.spotify.com/intl-en/blend/invitation/abcdefgh1234",
            "https://blend.spotify.com/abcdefgh1234",
            "spotify:blend:abcdefgh1234",
        ] {
            assert_eq!(
                parse(text).as_deref(),
                Some("spotify:blend:abcdefgh1234"),
                "{text}"
            );
        }
        for text in [
            "https://open.spotify.com/playlist/abc123?pt=",
            "https://open.spotify.com/playlist/abc123?pt=bad%0Atoken",
            "https://example.com/playlist/abc123?pt=secret",
            "https://open.spotify.com.evil/blend/invitation/abcdefgh1234",
            "https://open.spotify.com/blend/taste-match/short",
        ] {
            assert!(parse(text).is_none(), "{text}");
        }
        assert_eq!(
            parse("https://open.spotify.com/playlist/abc123?si=tracking").as_deref(),
            Some("spotify:playlist:abc123")
        );
    }

    #[test]
    fn blend_preview_requires_explicit_membership_and_reads_the_inviter() {
        let preview = blend_preview(
            &serde_json::json!({
                "inviter": {"displayName": "Freya"},
                "playlistUri": "spotify:playlist:shared",
                "members": [{"uri": "spotify:user:me"}]
            }),
            "me",
        );
        assert_eq!(preview.inviter.as_deref(), Some("Freya"));
        assert_eq!(preview.playlist.as_deref(), Some("spotify:playlist:shared"));
        assert!(preview.already_joined);
        assert!(
            !blend_preview(
                &serde_json::json!({
                    "playlistUri": "spotify:playlist:shared",
                    "members": [{"id": "someoneElse"}]
                }),
                "me"
            )
            .already_joined
        );
        assert!(!blend_preview(&serde_json::Value::Null, "me").already_joined);
        assert!(blend_preview(&serde_json::json!({"isMember": true}), "me").already_joined);
    }

    #[test]
    fn collaboration_token_survives_tracking_parameters() {
        let url =
            "https://open.spotify.com/playlist/2TIZginVlaj9iF0ChVsN2g?si=tracking&pt=inviteToken";
        let canonical = parse(url).unwrap();
        assert_eq!(
            invitation(&canonical),
            Some(Invitation::Collaboration {
                uri: "spotify:playlist:2TIZginVlaj9iF0ChVsN2g".into(),
                token: "inviteToken".into(),
            })
        );
        assert!(
            invitation("https://open.spotify.com/playlist/2TIZginVlaj9iF0ChVsN2g?si=tracking")
                .is_none()
        );
    }

    #[test]
    fn join_destinations_only_use_explicit_playlist_fields_or_links() {
        for value in [
            serde_json::json!({"playlistUri":"spotify:playlist:joined"}),
            serde_json::json!({"playlistId":"joined"}),
            serde_json::json!({"playlist":{"id":"joined"}}),
            serde_json::json!({"result":{"url":"https://open.spotify.com/playlist/joined"}}),
        ] {
            assert_eq!(
                invitation_playlist(&value).as_deref(),
                Some("spotify:playlist:joined")
            );
        }
        assert_eq!(
            invitation_playlist(&serde_json::json!({"groupId":"notAPlaylist","id":"notAPlaylist"})),
            None
        );
        assert_eq!(
            invitation_playlist(
                &serde_json::json!({"members":[{"uri":"spotify:playlist:unrelated"}]})
            ),
            None
        );
    }
}

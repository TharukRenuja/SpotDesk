//! Presentation policy for the Home sections selected for SpotDesk.

use spotcore::web::HomeFeed;
use spotcore::{MediaItem, MediaKind};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Music,
    Podcasts,
    Audiobooks,
}
impl View {
    pub fn from_filter(facet: Option<&str>, filters: &[spotcore::web::HomeFilter]) -> Self {
        let direct = Self::from_facet(facet);
        if direct != Self::Music || facet.is_none() {
            return direct;
        }
        let label = filters
            .iter()
            .find(|filter| Some(filter.id.as_str()) == facet)
            .and_then(|filter| filter.label.as_deref());
        Self::from_facet(label)
    }
    pub fn from_facet(facet: Option<&str>) -> Self {
        let facet = facet.unwrap_or_default().to_ascii_lowercase();
        if facet.contains("audiobook") {
            Self::Audiobooks
        } else if facet.contains("podcast") {
            Self::Podcasts
        } else {
            Self::Music
        }
    }
}

pub struct Shelf<'a> {
    pub uri: Option<&'a str>,
    pub title: &'a str,
    pub items: Vec<&'a MediaItem>,
    pub next_offset: Option<u32>,
    rank: u8,
}

pub fn is_audiobook(item: &MediaItem) -> bool {
    item.uri.starts_with("spotify:audiobook:")
        || item.raw["__typename"] == "Audiobook"
        || item.raw["isAudiobook"] == true
}

fn belongs(item: &MediaItem, view: View) -> bool {
    match view {
        View::Music => matches!(
            item.kind,
            MediaKind::Track | MediaKind::Album | MediaKind::Artist | MediaKind::Playlist
        ),
        View::Podcasts => {
            matches!(item.kind, MediaKind::Show | MediaKind::Episode)
                && !is_audiobook(item)
                && !item.uri.starts_with("spotify:chapter:")
        }
        View::Audiobooks => is_audiobook(item),
    }
}

// These are display families requested for Home, not translations of Spotify's section titles.
type Family = (u8, String, Option<(&'static str, usize)>);
fn family(title: &str, view: View) -> Option<Family> {
    let title = title.trim().to_lowercase();
    let fixed = |rank, key: &str| Some((rank, key.to_owned(), None));
    match view {
        View::Music => match title.as_str() {
            "discover" => fixed(0, "discover"),
            value if value.starts_with("made for ") => fixed(1, "personalized"),
            "your top mixes" => fixed(2, "top-mixes"),
            "your playlists" => fixed(3, "playlists"),
            "recommended stations" => fixed(4, "stations"),
            "popular radio" => fixed(5, "popular-radio"),
            "happy" | "sad" | "chill" | "focus" | "energy" => fixed(6, "mood"),
            value if value.contains("throwback") => fixed(7, "throwback"),
            "jump back in" => fixed(8, "jump-back-in"),
            "recommended for today"
            | "based on your recent listening"
            | "based on your recent listening history" => fixed(9, "recent-listening"),
            "albums featuring songs you like" => fixed(10, "liked-albums"),
            _ => None,
        },
        View::Podcasts => match title.as_str() {
            "your shows" => fixed(0, "shows"),
            "similar to your interests" | "similar to your recent listening" => {
                fixed(1, "interests")
            }
            "episodes you might like" => fixed(2, "episodes"),
            value if value.starts_with("popular with listeners of ") => {
                Some((3, value.into(), Some(("listeners", 3))))
            }
            "shows you might like" => fixed(4, "suggested-shows"),
            value if value.starts_with("more like ") => {
                Some((5, value.into(), Some(("recent-episode", 1))))
            }
            _ => None,
        },
        View::Audiobooks => match title.as_str() {
            "discover" => fixed(0, "discover"),
            value if value.starts_with("more like ") => {
                Some((1, value.into(), Some(("more-like", 3))))
            }
            "audiobooks for you" => fixed(2, "for-you"),
            value if value.starts_with("more from ") => fixed(3, value),
            value if value.starts_with("based on your interest") => {
                Some((4, value.into(), Some(("interests", 3))))
            }
            "trending audiobooks" => fixed(5, "trending"),
            value if value.starts_with("quick listens") => fixed(6, "quick"),
            "great first audiobooks" => fixed(7, "first"),
            value if value.starts_with("popular with listeners of ") => {
                Some((8, value.into(), Some(("listeners", 3))))
            }
            "listen before you watch" => fixed(9, "watch"),
            "hottest books of the season" => fixed(10, "season"),
            "audiobooks people are sharing" => fixed(11, "sharing"),
            "most popular books in your country" | "most popular in your country" => {
                fixed(12, "country")
            }
            _ => None,
        },
    }
}

/// Spotify's shortcut section, or the account's own shows when no shortcut row is supplied.
pub fn quick_items(feed: &HomeFeed, view: View) -> Vec<&MediaItem> {
    let mut seen = HashSet::new();
    feed.shelves
        .items
        .iter()
        .filter(|section| {
            section.kind.as_deref() == Some("HomeShortsSectionData")
                || (view == View::Podcasts
                    && section
                        .title
                        .as_deref()
                        .is_some_and(|title| title.eq_ignore_ascii_case("Your shows")))
        })
        .flat_map(|section| &section.items.items)
        .filter(|item| {
            item.kind == MediaKind::Show
                && belongs(item, view)
                && !item.name.trim().is_empty()
                && seen.insert(item.uri.clone())
        })
        .take(8)
        .collect()
}

pub fn shelves(feed: &HomeFeed, view: View) -> Vec<Shelf<'_>> {
    let mut result: Vec<Shelf<'_>> = Vec::new();
    let mut positions = HashMap::<String, usize>::new();
    let mut caps = HashMap::<&str, usize>::new();
    for section in &feed.shelves.items {
        if section.kind.as_deref() == Some("HomeShortsSectionData") {
            continue;
        }
        let title = section.title.as_deref().unwrap_or("Discover");
        if section.title.is_none() && positions.contains_key("discover") {
            continue;
        }
        let items: Vec<_> = section
            .items
            .items
            .iter()
            .filter(|item| belongs(item, view))
            .collect();
        if items.is_empty() {
            continue;
        }
        let Some((rank, key, cap)) = family(title, view) else {
            continue;
        };
        if let Some(index) = positions.get(&key).copied() {
            let existing = &mut result[index];
            let mut seen: HashSet<String> =
                existing.items.iter().map(|item| item.uri.clone()).collect();
            existing.items.extend(
                items
                    .into_iter()
                    .filter(|item| seen.insert(item.uri.clone())),
            );
            existing.next_offset = None;
        } else {
            if let Some((name, limit)) = cap {
                let count = caps.entry(name).or_default();
                if *count >= limit {
                    continue;
                }
                *count += 1;
            }
            positions.insert(key, result.len());
            result.push(Shelf {
                uri: section.uri.as_deref(),
                title,
                items,
                next_offset: section.items.next_offset,
                rank,
            });
        }
    }
    if view == View::Music {
        result.retain(|shelf| shelf.items.len() >= 2);
    }
    result.sort_by_key(|shelf| shelf.rank);
    result
}

pub fn page(feed: &HomeFeed, view: View, uri: &str) -> Option<spotcore::web::BrowsePage> {
    let shelf = shelves(feed, view)
        .into_iter()
        .find(|shelf| shelf.uri == Some(uri))?;
    let items: Vec<_> = shelf.items.into_iter().cloned().collect();
    Some(spotcore::web::BrowsePage {
        uri: uri.into(),
        title: Some(shelf.title.into()),
        raw: serde_json::Value::Null,
        shelves: spotcore::Page {
            items: vec![spotcore::web::Shelf {
                uri: Some(uri.into()),
                title: Some(shelf.title.into()),
                kind: None,
                raw: serde_json::Value::Null,
                items: spotcore::Page {
                    items,
                    offset: 0,
                    total: None,
                    next_offset: shelf.next_offset,
                },
            }],
            offset: 0,
            total: None,
            next_offset: shelf.next_offset,
        },
    })
}

/// Enrich every cached occurrence, including cards copied into Show all.
pub fn merge_feed_artwork(
    feed: &mut std::sync::Arc<HomeFeed>,
    known: &HashMap<String, Vec<spotcore::Image>>,
) -> bool {
    if let Some(feed) = std::sync::Arc::get_mut(feed) {
        return merge_artwork(&mut feed.shelves.items, known);
    }
    // A snapshot can still be queued for a disk write. Keep sharing its
    // feed unless there is actually a cover to fill in.
    if feed.shelves.items.iter().any(|shelf| {
        shelf
            .items
            .items
            .iter()
            .any(|item| !has_artwork(item) && known.contains_key(&item.uri))
    }) {
        let feed = std::sync::Arc::make_mut(feed);
        return merge_artwork(&mut feed.shelves.items, known);
    }
    false
}

pub fn merge_artwork(
    shelves: &mut [spotcore::web::Shelf],
    known: &HashMap<String, Vec<spotcore::Image>>,
) -> bool {
    let mut changed = false;
    for shelf in shelves {
        for item in &mut shelf.items.items {
            if !has_artwork(item)
                && let Some(images) = known.get(&item.uri)
            {
                item.images = images.clone();
                changed = true;
            }
        }
    }
    changed
}

pub fn has_artwork(item: &MediaItem) -> bool {
    item.images.iter().any(|image| !image.url.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn feed(titles: &[&str], kind: &str, prefix: &str) -> HomeFeed {
        let sections: Vec<_> = titles.iter().enumerate().map(|(index,title)| serde_json::json!({
            "uri":format!("spotify:section:{index}"),"title":title,"kind":null,"raw":{},
            "items":{"offset":0,"total":1,"next_offset":null,"items":[{
                "uri":format!("spotify:{prefix}:{index}"),"name":"Item","kind":kind,"images":[],"duration_ms":null,"uid":null,"raw":{}
            }]}
        })).collect();
        serde_json::from_value(serde_json::json!({"greeting":null,"filters":[],"raw":{},"shelves":{"items":sections,"offset":0,"total":null,"next_offset":null}})).unwrap()
    }
    #[test]
    fn spoken_shortcuts_keep_view_identity_and_do_not_turn_recommendations_into_tiles() {
        let mut feed = feed(&["Your shows", "More like a show", ""], "Show", "show");
        let duplicate = feed.shelves.items[0].items.items[0].clone();
        feed.shelves.items[0].items.items.push(duplicate);
        feed.shelves.items[2].kind = Some("HomeShortsSectionData".into());
        feed.shelves.items[2].items.items[0].raw = serde_json::json!({"__typename":"Audiobook"});
        let podcasts = quick_items(&feed, View::Podcasts);
        assert_eq!(podcasts.len(), 1);
        assert_eq!(podcasts[0].uri, "spotify:show:0");
        let books = quick_items(&feed, View::Audiobooks);
        assert_eq!(books.len(), 1);
        assert_eq!(books[0].uri, "spotify:show:2");
        assert!(quick_items(&feed, View::Music).is_empty());
        assert!(
            shelves(&feed, View::Audiobooks).is_empty(),
            "shortcut cards were duplicated as a shelf"
        );
    }

    #[test]
    fn current_recommendation_titles_keep_the_requested_home_families() {
        let feed = feed(
            &[
                "Similar to your recent listening",
                "Similar to your interests",
            ],
            "Episode",
            "episode",
        );
        let rows = shelves(&feed, View::Podcasts);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].items.len(), 2);
        let mut feed = feed;
        feed.shelves.items[0].title = Some("Recommended for today".into());
        feed.shelves.items[1].title = Some("Based on your recent listening".into());
        for item in feed
            .shelves
            .items
            .iter_mut()
            .flat_map(|shelf| &mut shelf.items.items)
        {
            item.kind = MediaKind::Album;
        }
        assert_eq!(shelves(&feed, View::Music)[0].items.len(), 2);
    }

    #[test]
    fn opaque_filter_ids_use_the_returned_filter_label() {
        let filters = vec![spotcore::web::HomeFilter {
            id: "opaque".into(),
            label: Some("Audiobooks".into()),
        }];
        assert_eq!(
            View::from_filter(Some("opaque"), &filters),
            View::Audiobooks
        );
        assert_eq!(View::from_filter(None, &filters), View::Music);
    }
    #[test]
    fn music_combines_single_card_families_before_hiding_sparse_rows() {
        let mut feed = feed(
            &[
                "Made for you",
                "Made for you",
                "Made for you",
                "Based on your recent listening",
                "Based on your recent listening",
                "Happy",
                "Unselected recommendation",
            ],
            "Playlist",
            "playlist",
        );
        let duplicate = feed.shelves.items[0].items.items[0].clone();
        feed.shelves.items[2].items.items[0] = duplicate;
        let rows = shelves(&feed, View::Music);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].title, "Made for you");
        assert_eq!(rows[0].items.len(), 2);
        assert_eq!(rows[1].items.len(), 2);
        assert!(rows.iter().all(|row| row.next_offset.is_none()));
        let expanded = page(&feed, View::Music, "spotify:section:0").unwrap();
        assert_eq!(expanded.shelves.items[0].items.items.len(), 2);
    }

    #[test]
    fn podcast_recommendations_combine_and_listener_sources_are_capped() {
        let feed = feed(
            &[
                "Similar to your interests",
                "Similar to your interests",
                "Episodes you might like",
                "Popular with listeners of A",
                "Popular with listeners of B",
                "Popular with listeners of C",
                "Popular with listeners of D",
            ],
            "Episode",
            "episode",
        );
        let shelves = shelves(&feed, View::Podcasts);
        assert_eq!(shelves[0].items.len(), 2);
        assert_eq!(shelves.iter().filter(|shelf| shelf.rank == 3).count(), 3);
        assert_eq!(
            page(&feed, View::Podcasts, "spotify:section:0")
                .unwrap()
                .shelves
                .items[0]
                .items
                .items
                .len(),
            2
        );
    }
    #[test]
    fn audiobook_limits_apply_independently_to_each_family() {
        let feed = feed(
            &[
                "More like A",
                "More like B",
                "More like C",
                "More like D",
                "Based on your interest in A",
                "Based on your interest in B",
                "Based on your interest in C",
                "Based on your interest in D",
                "Popular with listeners of A",
                "Popular with listeners of B",
                "Popular with listeners of C",
                "Popular with listeners of D",
            ],
            "Show",
            "audiobook",
        );
        let shelves = shelves(&feed, View::Audiobooks);
        assert_eq!(shelves.len(), 9);
    }
}

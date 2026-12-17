//! Presentation records from Spotify's Recents list, separate from local play history.
use base64::Engine;
use serde_json::{Value, json};
use spotcore::{Image, MediaItem, MediaKind};

#[derive(Clone, Debug)]
pub struct Row {
    pub date: String,
    pub item: MediaItem,
    pub group: Option<String>,
    pub children_group: Option<String>,
    pub count: Option<u64>,
    pub saved: bool,
    pub shared: bool,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub rows: Vec<Row>,
    pub next_offset: Option<u32>,
    pub total: Option<u32>,
}

fn attribute<'a>(row: &'a Value, key: &str) -> Option<&'a str> {
    row["formatListAttributes"]
        .as_array()?
        .iter()
        .find(|a| a["key"] == key)?
        .get("value")?
        .as_str()
}

fn count(value: &str) -> Option<u64> {
    if value.len() > 4096 {
        return None;
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(value)
        .ok()?;
    // Spotify GroupMetadata starts with field 1 (itemsCount), a protobuf varint.
    if bytes.first() != Some(&8) {
        return None;
    }
    let mut n = 0u64;
    for (i, b) in bytes.iter().skip(1).take(10).enumerate() {
        if i == 9 && *b > 1 {
            return None;
        }
        n |= u64::from(b & 127) << (i * 7);
        if b & 128 == 0 {
            return Some(n);
        }
    }
    None
}

pub fn media(row: &Value) -> Option<MediaItem> {
    let data = row.pointer("/entity/data")?;
    let uri = data["uri"].as_str()?.to_owned();
    let kind = match uri.split(':').nth(1)? {
        "ad" => MediaKind::Ad,
        "track" => MediaKind::Track,
        "episode" | "chapter" => MediaKind::Episode,
        "playlist" => MediaKind::Playlist,
        "album" => MediaKind::Album,
        "artist" => MediaKind::Artist,
        "show" | "audiobook" => MediaKind::Show,
        "user" if uri.ends_with(":collection") => MediaKind::Playlist,
        "collection" => MediaKind::Playlist,
        _ => MediaKind::Unknown,
    };
    let name = data
        .pointer("/identityTrait/name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let mut images: Vec<Image> = data
        .pointer("/visualIdentityTrait/squareCoverImage/image/data/sources")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| {
            Some(Image {
                url: crate::images::artwork_url(v["url"].as_str()?.trim()),
                width: v["maxWidth"].as_u64().and_then(|n| n.try_into().ok()),
                height: v["maxHeight"].as_u64().and_then(|n| n.try_into().ok()),
            })
        })
        .collect();
    if images.is_empty() {
        images = data
            .pointer("/visualIdentityTrait/squareCoverImage/originalInstances")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| {
                Some(Image {
                    url: crate::images::artwork_url(
                        v.pointer("/flatFile/cdnUrl")?.as_str()?.trim(),
                    ),
                    width: None,
                    height: None,
                })
            })
            .collect();
    }
    let duration = data.pointer("/consumptionExperienceTrait/duration");
    let seconds = duration.and_then(|v| {
        v["seconds"]
            .as_u64()
            .or_else(|| v["seconds"].as_str()?.parse().ok())
    });
    let duration_ms = seconds.and_then(|s| s.checked_mul(1000)).and_then(|s| {
        s.checked_add(
            duration
                .and_then(|v| v["nanoSeconds"].as_u64())
                .unwrap_or(0)
                / 1_000_000,
        )
    });
    let mut raw = data.clone();
    raw["artists"] = data
        .pointer("/identityTrait/contributors/items")
        .cloned()
        .unwrap_or(json!([]));
    if let Some(parent) = data.pointer("/identityTrait/contentHierarchyParent") {
        raw["albumOfTrack"] =
            json!({"uri":parent["uri"],"name":parent.pointer("/identityTrait/name")});
    }
    Some(MediaItem {
        uri,
        name,
        kind,
        images,
        duration_ms,
        uid: None,
        raw,
    })
}

pub fn parse(body: &Value, offset: u32) -> Result<Page, String> {
    let list = body
        .pointer("/data/lists/0")
        .ok_or("Spotify returned no Recents list")?;
    let items = list
        .pointer("/items/items")
        .and_then(Value::as_array)
        .ok_or("Spotify returned no Recents rows")?;
    let mut rows = Vec::new();
    for row in items {
        let Some(item) = media(row) else {
            continue;
        };
        if item.kind == MediaKind::Ad {
            continue;
        }
        let date = &row["addedAt"];
        let Some(date) = date["year"]
            .as_i64()
            .zip(date["month"].as_i64())
            .zip(date["day"].as_i64())
            .and_then(|((y, m), d)| {
                jiff::civil::Date::new(y.try_into().ok()?, m.try_into().ok()?, d.try_into().ok()?)
                    .ok()
            })
        else {
            continue;
        };
        let group = row["formatListAttributes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| a["key"].as_str()?.strip_prefix("group_id_"))
            .next()
            .map(str::to_owned);
        rows.push(Row {
            date: date.to_string(),
            item,
            group,
            children_group: attribute(row, "children_group_id").map(str::to_owned),
            count: attribute(row, "group_metadata").and_then(count),
            saved: attribute(row, "recent_type_saved").is_some(),
            shared: attribute(row, "recent_type_shared").is_some(),
        });
    }
    let next_offset = list
        .pointer("/items/pagingInfo/nextOffset")
        .and_then(Value::as_u64)
        .map(u32::try_from)
        .transpose()
        .map_err(|_| "Recents offset overflow")?;
    if next_offset.is_some_and(|next| next <= offset) {
        return Err("Spotify returned a non-advancing Recents page".into());
    }
    Ok(Page {
        rows,
        next_offset,
        total: list
            .pointer("/items/totalCount")
            .and_then(Value::as_u64)
            .and_then(|n| n.try_into().ok()),
    })
}

pub struct Group<'a> {
    pub row: &'a Row,
    pub children: Vec<&'a Row>,
}
impl<'a> Group<'a> {
    pub fn includes_root(&self) -> bool {
        matches!(self.row.item.kind, MediaKind::Track | MediaKind::Episode)
            && self.row.children_group.is_none()
    }

    pub fn played_count(&self) -> u64 {
        let loaded = self.children.len() as u64 + u64::from(self.includes_root());
        self.row.count.unwrap_or(0).max(loaded)
    }

    pub fn entries(&self) -> impl Iterator<Item = &'a Row> + '_ {
        self.includes_root()
            .then_some(self.row)
            .into_iter()
            .chain(self.children.iter().copied())
    }

    fn is_standalone_song(&self) -> bool {
        self.row.item.kind == MediaKind::Track
            && !self.row.saved
            && !self.row.shared
            && self.played_count() == 1
            && self.entries().any(|row| row.item.kind == MediaKind::Track)
    }
}

pub fn groups(rows: &[Row]) -> Vec<Group<'_>> {
    let mut groups: Vec<Group<'_>> = Vec::new();
    for row in rows {
        if let Some(id) = row.group.as_deref().filter(|id| *id != "0")
            && let Some(parent) = groups
                .iter_mut()
                .rev()
                .find(|g| g.row.date == row.date && g.row.children_group.as_deref() == Some(id))
        {
            parent.children.push(row);
        } else {
            groups.push(Group {
                row,
                children: Vec::new(),
            });
        }
    }

    // Resolve Spotify's parent groups before merging adjacent one-song rows.
    // A standalone play can carry a group ID without a returned parent.
    let mut merged: Vec<Group<'_>> = Vec::with_capacity(groups.len());
    let mut previous_standalone = false;
    for group in groups {
        let standalone = group.is_standalone_song();
        if standalone
            && previous_standalone
            && let Some(previous) = merged
                .last_mut()
                .filter(|previous| previous.row.date == group.row.date)
        {
            previous.children.extend(group.entries());
        } else {
            merged.push(group);
        }
        previous_standalone = standalone;
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn standalone_plays_group_by_date_without_losing_repeats() {
        let make = |day| json!({"addedAt":{"year":2026,"month":11,"day":day},"entity":{"data":{"uri":"spotify:track:t","identityTrait":{"name":"Song"}}}});
        let body = json!({"data":{"lists":[{"items":{"items":[make(25),make(25),make(24)],"pagingInfo":{}}}]}});
        let page = parse(&body, 0).unwrap();
        let grouped = groups(&page.rows);
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].played_count(), 2);
        assert_eq!(grouped[0].entries().count(), 2);
        assert_eq!(grouped[1].played_count(), 1);
    }

    #[test]
    fn adjacent_single_song_groups_merge_without_crossing_a_playlist() {
        let make = |uri: &str, group: &str, children: Option<&str>| {
            let mut attrs = vec![
                json!({"key": format!("group_id_{group}")}),
                json!({"key": "group_metadata", "value": "CAE="}),
            ];
            if let Some(id) = children {
                attrs.push(json!({"key": "children_group_id", "value": id}));
            }
            json!({"addedAt":{"year":2026,"month":11,"day":25},
                "entity":{"data":{"uri":uri}}, "formatListAttributes":attrs})
        };
        let body = json!({"data":{"lists":[{"items":{"items":[
            make("spotify:track:a", "8", None),
            make("spotify:track:b", "0", Some("9")),
            make("spotify:track:b", "9", None),
            make("spotify:playlist:p", "0", Some("10")),
            make("spotify:track:c", "10", None),
            make("spotify:track:d", "11", None),
        ],"pagingInfo":{}}}]}});
        let page = parse(&body, 0).unwrap();
        let grouped = groups(&page.rows);
        assert_eq!(grouped.len(), 3);
        assert_eq!(grouped[0].played_count(), 2);
        assert_eq!(
            grouped[0]
                .entries()
                .map(|row| row.item.uri.as_str())
                .collect::<Vec<_>>(),
            ["spotify:track:a", "spotify:track:b"]
        );
        assert_eq!(grouped[1].row.item.uri, "spotify:playlist:p");
        assert_eq!(grouped[2].row.item.uri, "spotify:track:d");
    }

    #[test]
    fn rejects_ads_and_groups_across_page_boundaries_without_deduplicating() {
        let row = |uri: &str, group: &str, children: Option<&str>| {
            let mut attrs = vec![json!({"key":format!("group_id_{group}"),"value":""})];
            if let Some(id) = children {
                attrs.push(json!({"key":"children_group_id","value":id}));
            }
            json!({"addedAt":{"year":2026,"month":11,"day":25},"entity":{"data":{"uri":uri,"identityTrait":{"name":"Example"}}},"formatListAttributes":attrs})
        };
        let body = |items: Vec<Value>, next| json!({"data":{"lists":[{"items":{"items":items,"pagingInfo":{"nextOffset":next},"totalCount":4}}]}});
        let mut first = parse(
            &body(vec![row("spotify:playlist:p", "0", Some("1"))], Some(1)),
            0,
        )
        .unwrap();
        let second = parse(
            &body(
                vec![
                    row("spotify:track:t", "1", None),
                    row("spotify:track:t", "1", None),
                    row("spotify:ad:a", "1", None),
                ],
                None::<u32>,
            ),
            1,
        )
        .unwrap();
        first.rows.extend(second.rows);
        let grouped = groups(&first.rows);
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0].children.len(), 2);
        assert!(count("CA==").is_none());
        assert!(count("invalid").is_none());
    }

    #[test]
    fn recents_preserves_dates_groups_and_raw_paging() {
        let entity = json!({"data":{"uri":"spotify:track:t","identityTrait":{"name":"Song","contributors":{"items":[]}}}});
        let body = json!({"data":{"lists":[{"items":{"items":[
            {"addedAt":{"year":2026,"month":11,"day":25},"entity":entity,"formatListAttributes":[{"key":"group_id_0","value":""},{"key":"children_group_id","value":"1"},{"key":"group_metadata","value":"CAo="}]},
            {"addedAt":{"year":2026,"month":11,"day":25},"entity":entity,"formatListAttributes":[{"key":"group_id_1","value":""}]}
        ],"pagingInfo":{"nextOffset":2},"totalCount":8}}]}});
        let page = parse(&body, 0).unwrap();
        assert_eq!(page.next_offset, Some(2));
        assert_eq!(page.rows[0].count, Some(10));
        let grouped = groups(&page.rows);
        assert_eq!(grouped[0].children.len(), 1);
        assert_eq!(grouped[0].played_count(), 10);
        assert_eq!(grouped[0].entries().count(), 1);
        assert!(parse(&body, 2).is_err());
        assert!(parse(&json!({}), 0).is_err());
    }
}

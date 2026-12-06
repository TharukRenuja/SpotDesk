//! Supplementary UI metadata through the SDK's HTTP-capable domains.
use crate::session_reads::PageMetadata;
use serde_json::Value;
use spotcore::{Paging, SpotCore};

pub(crate) async fn page_metadata(sdk: &SpotCore, uri: &str) -> Result<PageMetadata, String> {
    let mut result = PageMetadata::default();
    match crate::util::uri_kind(uri) {
        Some("album") => {
            let stats = sdk
                .catalog()
                .statistics(uri)
                .await
                .map_err(|error| error.to_string())?;
            result.play_counts.extend(stats.play_counts);
        }
        Some("artist") => {
            let body = sdk
                .catalog()
                .artist_page(uri)
                .await
                .map_err(|e| e.to_string())?;
            let artist = body
                .pointer("/data/artistUnion")
                .ok_or("Spotify returned no artist overview")?;
            collect_counts(
                artist
                    .pointer("/discography/topTracks")
                    .ok_or("Spotify returned no popular tracks")?,
                &mut result,
            )?;
            if let Some(count) = artist.pointer("/stats/monthlyListeners").and_then(count) {
                result.play_counts.insert(uri.to_owned(), count);
            }
            result.upcoming = crate::prerelease::UpcomingRelease::from_artist(artist)
                .unwrap_or_else(|error| {
                    log::debug!("Upcoming release metadata unavailable: {error}");
                    None
                });
        }
        _ => return Err("Play counts require an album or artist URI".into()),
    }
    Ok(result)
}
fn count(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.parse().ok())
}
fn collect_counts(page: &Value, result: &mut PageMetadata) -> Result<usize, String> {
    let rows = page["items"]
        .as_array()
        .ok_or("Spotify returned no track rows")?;
    for row in rows {
        let track = &row["track"];
        if let (Some(uri), Some(count)) = (
            track["uri"]
                .as_str()
                .filter(|uri| uri.starts_with("spotify:track:")),
            track.get("playcount").and_then(count),
        ) {
            result.play_counts.insert(uri.to_owned(), count);
        }
    }
    Ok(rows.len())
}

pub(crate) fn prerelease_album(
    body: &Value,
    expected: &str,
) -> Result<(String, Option<i64>), String> {
    fn find<'a>(value: &'a Value, uri: &str) -> Option<&'a Value> {
        if value["uri"].as_str() == Some(uri) {
            return Some(value);
        }
        match value {
            Value::Object(fields) => fields.values().find_map(|value| find(value, uri)),
            Value::Array(rows) => rows.iter().find_map(|value| find(value, uri)),
            _ => None,
        }
    }
    let node = find(
        body.get("data").ok_or("Missing countdown response")?,
        expected,
    )
    .ok_or("Spotify returned no matching countdown page")?;
    let album = node
        .get("preReleaseContent")
        .or_else(|| node.get("album"))
        .ok_or("Countdown page has no album mapping")?;
    let uri = album["uri"]
        .as_str()
        .filter(|uri| {
            uri.starts_with("spotify:album:") && crate::link::parse(uri).as_deref() == Some(*uri)
        })
        .ok_or("Countdown page has an invalid album mapping")?;
    let release = node
        .pointer("/releaseDate/isoString")
        .and_then(Value::as_str)
        .map(|value| {
            value
                .parse::<jiff::Timestamp>()
                .map(|time| time.as_second())
                .map_err(|e| e.to_string())
        })
        .transpose()?;
    Ok((uri.to_owned(), release))
}

pub(crate) async fn prerelease(
    sdk: &SpotCore,
    uri: &str,
) -> Result<Box<crate::prerelease::Prerelease>, String> {
    let body = sdk
        .extras()
        .prerelease(uri)
        .await
        .map_err(|e| e.to_string())?;
    let (album_uri, release_unix) = prerelease_album(&body, uri)?;
    let album = sdk
        .catalog()
        .album_info(&album_uri)
        .await
        .map_err(|e| e.to_string())?;
    let mut page = crate::prerelease::Prerelease {
        uri: uri.into(),
        album: super::convert_album_info_to_album(
            album,
            crate::util::uri_id(&album_uri).ok_or("Invalid album URI")?,
        ),
        release_unix,
        ..Default::default()
    };
    let mut offset = 0;
    loop {
        let body = sdk
            .catalog()
            .album_page(&album_uri, Paging { offset, limit: 50 })
            .await
            .map_err(|e| e.to_string())?;
        let (rows, total) = page.album_preview(&body).map_err(|e| e.to_string())?;
        if offset > 0 && page.album.total_tracks != Some(total) {
            return Err("Album changed while loading".into());
        }
        let count = rows.len() as u32;
        offset += count;
        page.album.total_tracks = Some(total);
        page.tracks.extend(rows);
        if offset >= total {
            break;
        }
        if offset >= 1000 || count == 0 {
            return Err("Incomplete countdown track list".into());
        }
    }
    match sdk.library().contains(&[album_uri]).await {
        Ok(saved) if saved.len() == 1 => page.saved = Some(saved[0]),
        _ => page.save_error = Some("Could not check pre-save state. Retry the page.".into()),
    }
    Ok(Box::new(page))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn counts_preserve_large_values_and_unavailable_positions() {
        let mut output = PageMetadata::default();
        assert_eq!(collect_counts(&json!({"items":[{"track":{"uri":"spotify:track:t","playcount":"9876543210"}},{"track":null}]}), &mut output).unwrap(), 2);
        assert_eq!(output.play_counts["spotify:track:t"], 9876543210);
        assert!(collect_counts(&json!({}), &mut output).is_err());
    }
    #[test]
    fn countdown_id_is_never_used_as_an_album_id() {
        let countdown = "spotify:prerelease:1234567890123456789012";
        let body = json!({"data":{"preRelease":{"uri":countdown,"preReleaseContent":{"uri":"spotify:album:abcdefghijklmnopqrstuv"}}}});
        assert_eq!(
            prerelease_album(&body, countdown).unwrap().0,
            "spotify:album:abcdefghijklmnopqrstuv"
        );
        assert!(prerelease_album(&body, "spotify:prerelease:other").is_err());
        assert!(prerelease_album(&json!({"data":{"preRelease":{"uri":countdown,"preReleaseContent":{"uri":countdown}}}}), countdown).is_err());
    }
}

//! UI service requests mapped onto SDK domains.
use super::mapping::*;
use super::playback::dispatch_play_request;
use crate::api::models::*;
use crate::backend::{ApiRequest, ApiResponse, PLAYLIST_PAGE_SIZE, RemoteAction};
use std::time::Duration;
fn playlist_menu_state(
    access: Option<&serde_json::Value>,
    published: Option<&serde_json::Value>,
    taste: Option<&serde_json::Value>,
) -> crate::model::PlaylistMenuState {
    crate::model::PlaylistMenuState {
        public: access.and_then(|value| match value.as_str()? {
            "BLOCKED" => Some(false),
            "VIEWER" | "CONTRIBUTOR" => Some(true),
            _ => None,
        }),
        published: published.and_then(serde_json::Value::as_bool),
        excluded: taste.and_then(|value| value.pointer("/found/0")?.as_bool()),
    }
}

fn created_playlist_uri(value: &serde_json::Value) -> Result<&str, spotcore::Error> {
    value
        .as_str()
        .or_else(|| value.get("uri").and_then(|uri| uri.as_str()))
        .filter(|uri| {
            uri.strip_prefix("spotify:playlist:").is_some_and(|id| {
                !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
            })
        })
        .ok_or_else(|| {
            spotcore::Error::Backend(
                "Playlist creation returned no valid URI; check your library before retrying"
                    .into(),
            )
        })
}

fn blend_invite_url(value: &serde_json::Value) -> Result<&str, spotcore::Error> {
    value
        .as_str()
        .or_else(|| value.get("invite").and_then(|v| v.as_str()))
        .or_else(|| value.get("url").and_then(|v| v.as_str()))
        .or_else(|| value.get("invitation_url").and_then(|v| v.as_str()))
        .or_else(|| value.get("invitationUrl").and_then(|v| v.as_str()))
        .filter(|url| {
            [
                "https://open.spotify.com/blend/",
                "https://blend.spotify.com/",
            ]
            .iter()
            .any(|prefix| {
                url.strip_prefix(prefix)
                    .is_some_and(|tail| !tail.is_empty() && !tail.contains(char::is_whitespace))
            })
        })
        .ok_or_else(|| {
            spotcore::Error::Backend("Spotify returned no valid Blend invitation link".into())
        })
}

fn seed_uris(seeds: Vec<String>, kind: &str) -> Vec<String> {
    seeds
        .into_iter()
        .map(|seed| {
            if seed.starts_with("spotify:") {
                seed
            } else {
                format!("spotify:{kind}:{seed}")
            }
        })
        .collect()
}

pub async fn dispatch_spotcore_request(
    client: &mut spotcore::SpotCore,
    request: ApiRequest,
) -> Option<ApiResponse> {
    match request {
        ApiRequest::UpdateProfile {
            id,
            name,
            image,
            serial,
        } => {
            let result = async {
                if client.users().me().await?.username != id {
                    return Err(spotcore::Error::InvalidInput(
                        "profile belongs to another account",
                    ));
                }
                client
                    .users()
                    .update_profile(&name, image.as_ref().map(|image| image.jpeg.as_ref()))
                    .await
            }
            .await
            .map_err(convert_spotcore_error);
            Some(ApiResponse::ProfileUpdated {
                id,
                name,
                image,
                serial,
                result,
            })
        }
        ApiRequest::ChangeProfile { id, change, serial } => {
            let uri = format!("spotify:user:{id}");
            let result = match change {
                crate::profiles::Change::Follow(true) => client.users().follow(&[uri]).await,
                crate::profiles::Change::Follow(false) => client.users().unfollow(&[uri]).await,
                crate::profiles::Change::Block(blocked) => {
                    client.users().set_blocked(&uri, blocked).await
                }
            }
            .map(|_| ())
            .map_err(convert_spotcore_error);
            Some(ApiResponse::ProfileChanged { id, serial, result })
        }

        ApiRequest::SetPlaybackSpeed {
            uri,
            device_id,
            percent,
        } => {
            let result = if !(50..=350).contains(&percent) {
                Err(spotcore::Error::InvalidInput(
                    "playback speed must be 0.5 to 3.5",
                ))
            } else {
                let command = spotcore::Command::SetSpeed(f64::from(percent) / 100.0);
                match device_id {
                    Some(device) => client.execute_on(&device, command).await,
                    None => client.execute(command).await,
                }
            };
            Some(ApiResponse::PlaybackSpeedSet {
                uri,
                percent,
                result: result.map_err(convert_spotcore_error),
            })
        }
        ApiRequest::Remote {
            action,
            play,
            device_id,
            position_ms,
            percent,
            flag,
            repeat,
            ..
        } => {
            let res = match action {
                RemoteAction::Play if play.is_some() => {
                    dispatch_play_request(client, device_id.as_deref(), play.as_ref().unwrap())
                        .await
                }
                RemoteAction::Play => match device_id {
                    Some(dev) => client.execute_on(dev, spotcore::Command::Resume).await,
                    None => client.resume().await,
                },
                RemoteAction::Pause => match device_id {
                    Some(dev) => client.execute_on(dev, spotcore::Command::Pause).await,
                    None => client.pause().await,
                },
                RemoteAction::Next => match device_id {
                    Some(dev) => client.execute_on(dev, spotcore::Command::Next).await,
                    None => client.next().await,
                },
                RemoteAction::Previous => match device_id {
                    Some(dev) => client.execute_on(dev, spotcore::Command::Previous).await,
                    None => client.previous().await,
                },
                RemoteAction::Seek => {
                    let dur = Duration::from_millis(position_ms as u64);
                    match device_id {
                        Some(dev) => client.execute_on(dev, spotcore::Command::Seek(dur)).await,
                        None => client.seek(dur).await,
                    }
                }
                RemoteAction::AdVolume { .. } => {
                    async {
                        if client.playback_mode() != spotcore::PlaybackMode::Web {
                            return Err(spotcore::Error::Unsupported);
                        }
                        let device = client
                            .local_device()
                            .await?
                            .ok_or(spotcore::Error::Disconnected)?;
                        if device_id.as_deref() != Some(device.id.as_str()) {
                            return Err(spotcore::Error::Disconnected);
                        }
                        // Match the manual slider's Web player volume path after verifying ownership.
                        client.set_volume(f64::from(percent) / 100.0).await
                    }
                    .await
                }
                RemoteAction::Volume { .. } => {
                    let vol = percent as f64 / 100.0;
                    match device_id {
                        Some(dev) => {
                            client
                                .execute_on(dev, spotcore::Command::SetVolume(vol))
                                .await
                        }
                        None => client.set_volume(vol).await,
                    }
                }
                RemoteAction::SmartShuffle { .. } => match device_id {
                    Some(dev) => {
                        client
                            .execute_on(
                                dev,
                                spotcore::Command::SetShuffleMode(spotcore::ShuffleMode::Smart),
                            )
                            .await
                    }
                    None => client.set_shuffle_mode(spotcore::ShuffleMode::Smart).await,
                },
                RemoteAction::Shuffle { .. } => match device_id {
                    Some(dev) => {
                        client
                            .execute_on(dev, spotcore::Command::SetShuffle(flag))
                            .await
                    }
                    None => client.set_shuffle(flag).await,
                },
                RemoteAction::Repeat { .. } => {
                    let mode = match repeat.as_str() {
                        "track" => spotcore::RepeatMode::Track,
                        "context" => spotcore::RepeatMode::Context,
                        _ => spotcore::RepeatMode::Off,
                    };
                    match device_id {
                        Some(dev) => {
                            client
                                .execute_on(dev, spotcore::Command::SetRepeat(mode))
                                .await
                        }
                        None => client.set_repeat(mode).await,
                    }
                }
            };
            Some(ApiResponse::Remote {
                action,
                result: res.map_err(convert_spotcore_error),
            })
        }
        ApiRequest::AddToQueue {
            uri,
            device_id,
            label,
        } => {
            let command = spotcore::Command::AddToQueue(vec![uri]);
            let res = match device_id.as_deref() {
                Some(id) => client.execute_on(id, command).await,
                None => client.execute(command).await,
            };
            Some(ApiResponse::QueueAdded {
                label,
                result: res.map_err(convert_spotcore_error),
            })
        }
        ApiRequest::AddManyToQueue {
            request,
            uris,
            device_id,
        } => {
            let mut added = 0;
            let mut res = Ok(());
            for uri in uris {
                let command = spotcore::Command::AddToQueue(vec![uri]);
                res = match device_id.as_deref() {
                    Some(id) => client.execute_on(id, command).await,
                    None => client.execute(command).await,
                };
                if res.is_err() {
                    break;
                }
                added += 1;
            }
            Some(ApiResponse::QueueBatchAdded {
                request,
                added,
                result: res.map_err(convert_spotcore_error),
            })
        }
        ApiRequest::ShufflePlay { device_id, play } => {
            let result = async {
                match device_id.as_deref() {
                    Some(id) => {
                        client
                            .execute_on(id, spotcore::Command::SetShuffle(true))
                            .await?
                    }
                    None => client.set_shuffle(true).await?,
                }
                dispatch_play_request(client, device_id.as_deref(), &play).await
            }
            .await
            .map_err(convert_spotcore_error);
            Some(ApiResponse::Remote {
                action: RemoteAction::Play,
                result,
            })
        }
        request => dispatch_service_request(&client.api, request).await,
    }
}

pub async fn dispatch_service_request(
    client: &spotcore::Api,
    request: ApiRequest,
) -> Option<ApiResponse> {
    match request {
        ApiRequest::UserProfile { id, own, serial } => {
            let uri = format!("spotify:user:{id}");
            let result = async {
                let value = client.users().profile(&uri).await?;
                let followers = client.users().followers(&uri).await.ok();
                let follows = client.users().following(&uri).await.ok();
                let mut profile = crate::profiles::Profile::read(
                    &id,
                    &value,
                    followers.as_ref(),
                    follows.as_ref(),
                );
                if let Some(playlists) = &mut profile.playlists {
                    let fill = async |card: Option<&mut crate::profiles::Card>| {
                        if let Some(card) = card
                            && let Ok(playlist) = client.playlists().playlist(&card.uri).await
                        {
                            card.image = playlist
                                .images
                                .first()
                                .map(|image| crate::images::artwork_url(&image.url));
                        }
                    };
                    let _ = tokio::time::timeout(Duration::from_secs(5), async {
                        let mut missing = playlists
                            .iter_mut()
                            .filter(|card| card.image.is_none())
                            .take(50);
                        while let Some(first) = missing.next() {
                            tokio::join!(
                                fill(Some(first)),
                                fill(missing.next()),
                                fill(missing.next()),
                                fill(missing.next())
                            );
                        }
                    })
                    .await;
                }
                profile.blocked = client.users().is_blocked(&uri).await.ok();
                if let Ok(value) = client
                    .users()
                    .is_following(std::slice::from_ref(&uri))
                    .await
                {
                    profile.following = value
                        .pointer("/data/isFollowingUsers/0")
                        .and_then(serde_json::Value::as_bool)
                        .or_else(|| {
                            value
                                .pointer("/data/isFollowingUsers/0/isFollowing")
                                .and_then(serde_json::Value::as_bool)
                        })
                        .or(profile.following);
                }
                if own && let Ok(top) = client.users().top(spotcore::TimeRange::ShortTerm, 10).await
                {
                    if let Some(rows) = top
                        .pointer("/data/me/profile/topArtists/items")
                        .and_then(serde_json::Value::as_array)
                    {
                        profile.top_artists =
                            rows.iter().filter_map(convert_graphql_artist).collect();
                    }
                    if let Some(rows) = top
                        .pointer("/data/me/profile/topTracks/items")
                        .and_then(serde_json::Value::as_array)
                    {
                        profile.top_tracks = rows.iter().filter_map(convert_top_track).collect();
                    }
                }
                Ok::<_, spotcore::Error>(Box::new(profile))
            }
            .await
            .map_err(convert_spotcore_error);
            Some(ApiResponse::UserProfile { id, serial, result })
        }

        ApiRequest::PlaylistMenu { uri, serial } => {
            let uris = [uri.clone()];
            let state = if crate::util::uri_kind(&uri) == Some("track") {
                let taste = client.extras().is_excluded_from_taste(&uris).await;
                playlist_menu_state(None, None, taste.ok().as_ref())
            } else {
                let playlists = client.playlists();
                let extras = client.extras();
                let (access, published, taste) = tokio::join!(
                    playlists.access(&uri),
                    playlists.published(&uri),
                    extras.is_excluded_from_taste(&uris),
                );
                playlist_menu_state(
                    access.ok().as_ref(),
                    published.ok().as_ref(),
                    taste.ok().as_ref(),
                )
            };
            Some(ApiResponse::PlaylistMenu { uri, serial, state })
        }
        ApiRequest::Library(action) => {
            use crate::model::LibraryAction;
            let result = async {
                match &action {
                    LibraryAction::CreateFolder(name) => {
                        let value = client.library().create_folder(name).await?;
                        let uri = value.get("uri").and_then(|value| value.as_str()).filter(|uri| uri.starts_with("spotify:") && uri.contains(":folder:"))
                            .ok_or_else(|| spotcore::Error::Backend("Folder was created without a valid URI; check your library before retrying".into()))?;
                        return Ok(Some(uri.to_owned()));
                    }
                    LibraryAction::MovePlaylist { uri, folder } => { client.library().move_to_folder(uri, folder.as_deref()).await?; }
                    LibraryAction::SetProfile { uri, published } => { client.playlists().set_published(uri, *published).await?; }
                    LibraryAction::SetTaste { uri, excluded } => { client.extras().set_excluded_from_taste(uri, *excluded).await?; }
                    LibraryAction::SetAccess { uri, public } => {
                        client.playlists().set_access(uri, if *public {
                            spotcore::web::PlaylistAccess::Public
                        } else { spotcore::web::PlaylistAccess::Private }).await?;
                    }
                    LibraryAction::BlendInvite => {
                        let value = client.blends().invite().await?;
                        return blend_invite_url(&value).map(|url| Some(url.to_owned()));
                    }
                }
                Ok(None)
            }.await.map_err(convert_spotcore_error);
            Some(ApiResponse::Library { action, result })
        }
        ApiRequest::Me => {
            let res = client.users().me().await;
            Some(ApiResponse::Me(
                res.map(convert_account_to_user)
                    .map_err(convert_spotcore_error),
            ))
        }
        ApiRequest::Devices => {
            let res = client.devices().list().await;
            Some(ApiResponse::Devices(
                res.map(|list| list.into_iter().map(convert_device).collect())
                    .map_err(convert_spotcore_error),
            ))
        }
        ApiRequest::PlaybackState { seq } => {
            let res = client.devices().playback_state().await;
            Some(ApiResponse::PlaybackState {
                seq,
                result: res
                    .map(|state| state.map(convert_snapshot_to_playback_state))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::Queue { seq, .. } => {
            let res = client.devices().queue_snapshot().await;
            Some(ApiResponse::Queue {
                seq,
                result: res.map(convert_queue).map_err(convert_spotcore_error),
            })
        }
        ApiRequest::RecentlyPlayed {
            who,
            generation,
            before: _,
            limit,
        } => {
            let res = client
                .recents()
                .entries(spotcore::Paging { offset: 0, limit })
                .await;
            Some(ApiResponse::RecentlyPlayed {
                who,
                generation,
                limit,
                result: res
                    .map(|val| {
                        let mut items = Vec::new();
                        if let Some(entries) = val
                            .pointer("/data/recents/items")
                            .and_then(|v| v.as_array())
                        {
                            for row in entries {
                                if let Some(track_val) =
                                    row.get("track").or_else(|| row.get("item"))
                                    && let Ok(mut track) =
                                        serde_json::from_value::<Track>(track_val.clone())
                                {
                                    track.is_ad |= track_val["type"] == "ad";
                                    if track.is_ad() {
                                        continue;
                                    }
                                    items.push(PlayHistory {
                                        track,
                                        played_at: row
                                            .get("played_at")
                                            .and_then(|v| v.as_str())
                                            .map(str::to_string),
                                        context: None,
                                    });
                                }
                            }
                        }
                        CursorPage {
                            items,
                            total: None,
                            next: None,
                            cursors: None,
                        }
                    })
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::TopTracks {
            period,
            offset,
            full,
            generation,
        } => {
            let range = match period {
                crate::model::TopPeriod::ShortTerm => spotcore::TimeRange::ShortTerm,
                crate::model::TopPeriod::MediumTerm => spotcore::TimeRange::MediumTerm,
                crate::model::TopPeriod::LongTerm => spotcore::TimeRange::LongTerm,
            };
            let limit = if full { 50 } else { 20 };
            let result = client
                .users()
                .rankings(range, limit)
                .await
                .map(|rankings| Page {
                    items: rankings
                        .tracks
                        .into_iter()
                        .map(convert_media_item_to_track)
                        .collect(),
                    total: limit,
                    limit,
                    offset,
                    next: None,
                })
                .map_err(convert_spotcore_error);
            Some(ApiResponse::TopTracks {
                period,
                offset,
                full,
                generation,
                result,
            })
        }
        ApiRequest::SpotifyRecents { offset, generation } => {
            let result = match client
                .recents()
                .entries(spotcore::Paging { offset, limit: 50 })
                .await
            {
                Ok(body) => crate::spotify_recents::parse(&body, offset)
                    .map_err(crate::api::ApiError::Decode),
                Err(error) => Err(convert_spotcore_error(error)),
            };
            Some(ApiResponse::SpotifyRecents {
                offset,
                generation,
                result,
            })
        }
        ApiRequest::TrackCredits { uri, serial } => {
            let result = client
                .extras()
                .credits(&uri)
                .await
                .map_err(convert_spotcore_error);
            Some(ApiResponse::TrackCredits {
                uri,
                serial,
                result,
            })
        }
        ApiRequest::StatsArtists { period, generation } => {
            let range = match period {
                crate::model::TopPeriod::ShortTerm => spotcore::TimeRange::ShortTerm,
                crate::model::TopPeriod::MediumTerm => spotcore::TimeRange::MediumTerm,
                crate::model::TopPeriod::LongTerm => spotcore::TimeRange::LongTerm,
            };
            let result = client
                .users()
                .rankings(range, 50)
                .await
                .map(|rankings| {
                    rankings
                        .artists
                        .iter()
                        .filter_map(|item| convert_graphql_artist(&item.raw))
                        .collect()
                })
                .map_err(convert_spotcore_error);
            Some(ApiResponse::StatsArtists {
                period,
                generation,
                result,
            })
        }
        ApiRequest::TopArtists { generation } => {
            let result = client
                .users()
                .rankings(spotcore::TimeRange::MediumTerm, 20)
                .await
                .map(|rankings| {
                    rankings
                        .artists
                        .iter()
                        .filter_map(|item| convert_graphql_artist(&item.raw))
                        .collect()
                })
                .map_err(convert_spotcore_error);
            Some(ApiResponse::TopArtists { generation, result })
        }
        ApiRequest::Recommendations {
            seed_tracks,
            seed_artists,
            generation,
        } => {
            let res = client
                .catalog()
                .radio_blend(
                    &seed_uris(seed_tracks, "track"),
                    &seed_uris(seed_artists, "artist"),
                    20,
                )
                .await;
            Some(ApiResponse::Recommendations {
                generation,
                result: res
                    .map(|items| items.into_iter().map(convert_media_item_to_track).collect())
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::MadeForYou {
            generation,
            force: _,
        } => {
            let mfy = client
                .home()
                .made_for_you(
                    "UTC",
                    spotcore::Paging {
                        offset: 0,
                        limit: 30,
                    },
                )
                .await;
            let top_mixes = client
                .home()
                .top_mixes(
                    "UTC",
                    spotcore::Paging {
                        offset: 0,
                        limit: 30,
                    },
                )
                .await;
            Some(ApiResponse::MadeForYou {
                generation,
                personalized: true,
                result: mfy
                    .map(|p| {
                        p.items
                            .into_iter()
                            .filter(|item| item.kind == spotcore::MediaKind::Playlist)
                            .map(convert_media_item_to_playlist)
                            .collect()
                    })
                    .map_err(convert_spotcore_error),
                top_mixes: top_mixes
                    .map(|p| {
                        p.items
                            .into_iter()
                            .filter(|item| item.kind == spotcore::MediaKind::Playlist)
                            .map(convert_media_item_to_playlist)
                            .collect()
                    })
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::HomeArtwork { generation, uris } => {
            let results = match client
                .recover_media(
                    &uris,
                    spotcore::Paging {
                        offset: 0,
                        limit: 4,
                    },
                )
                .await
            {
                Ok(page) => page
                    .items
                    .into_iter()
                    .map(|resolution| {
                        let result = match resolution.error {
                            Some(error) => Err(convert_spotcore_error(error)),
                            None => Ok(resolution.item.map(|item| item.images).unwrap_or_default()),
                        };
                        (resolution.uri, result)
                    })
                    .collect(),
                Err(error) => {
                    let error = convert_spotcore_error(error);
                    uris.into_iter()
                        .map(|uri| (uri, Err(error.clone())))
                        .collect()
                }
            };
            Some(ApiResponse::HomeArtwork {
                generation,
                results,
            })
        }
        ApiRequest::HomeFeed {
            facet,
            timezone,
            generation,
        } => {
            let result = client
                .home()
                .feed_info(&timezone, facet.as_deref(), 12)
                .await;
            let result = result.map_err(convert_spotcore_error);
            Some(ApiResponse::HomeFeed {
                generation,
                facet,
                result,
            })
        }
        ApiRequest::BrowseCategories { generation } => {
            let result = client.home().browse_categories().await.and_then(|items| {
                if items.is_empty() {
                    Err(spotcore::Error::Backend(
                        "Spotify returned no readable Browse cards. Please retry.".into(),
                    ))
                } else {
                    Ok(items)
                }
            });
            Some(ApiResponse::BrowseCategories {
                generation,
                result: result.map_err(convert_spotcore_error),
            })
        }
        ApiRequest::BrowseCategory {
            uri,
            offset,
            generation,
        } => {
            let result = if uri.starts_with("spotify:section:") {
                let timezone = jiff::Zoned::now()
                    .time_zone()
                    .iana_name()
                    .unwrap_or("UTC")
                    .to_owned();
                client
                    .home()
                    .section(&uri, &timezone, spotcore::Paging { offset, limit: 50 })
                    .await
                    .map(|items| {
                        let next_offset = items.next_offset;
                        spotcore::web::BrowsePage {
                            uri: uri.clone(),
                            title: None,
                            shelves: spotcore::Page {
                                items: vec![spotcore::web::Shelf {
                                    uri: Some(uri.clone()),
                                    title: None,
                                    kind: None,
                                    items,
                                    raw: serde_json::Value::Null,
                                }],
                                offset,
                                total: None,
                                next_offset,
                            },
                            raw: serde_json::Value::Null,
                        }
                    })
            } else {
                client
                    .home()
                    .browse_page(
                        &uri,
                        spotcore::Paging { offset, limit: 10 },
                        spotcore::Paging {
                            offset: 0,
                            limit: 12,
                        },
                    )
                    .await
            }
            .map_err(convert_spotcore_error);
            Some(ApiResponse::BrowseCategory {
                uri,
                offset,
                generation,
                result,
            })
        }
        ApiRequest::NewReleases { generation } => {
            let res = client
                .home()
                .new_releases(spotcore::Paging {
                    offset: 0,
                    limit: 50,
                })
                .await;
            Some(ApiResponse::NewReleases {
                generation,
                result: res
                    .map(|p| {
                        p.items
                            .into_iter()
                            .map(convert_media_item_to_album)
                            .collect()
                    })
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::NewReleaseTracks { albums, generation } => {
            let result = async {
                let mut tracks = Vec::new();
                for album in &albums {
                    let page = client
                        .catalog()
                        .album_tracks(
                            &album.uri,
                            spotcore::Paging {
                                offset: 0,
                                limit: 50,
                            },
                        )
                        .await?;
                    tracks.extend(page.items.into_iter().map(convert_media_item_to_track));
                }
                Ok::<_, spotcore::Error>(tracks)
            }
            .await
            .map_err(convert_spotcore_error);
            Some(ApiResponse::NewReleaseTracks { generation, result })
        }
        ApiRequest::HiddenSongs { generation } => {
            let result = async {
                let mut cursor = None;
                let mut rows = Vec::new();
                loop {
                    let page = client
                        .library()
                        .hidden_songs(cursor.as_deref(), 100)
                        .await?;
                    rows.extend(
                        page.items
                            .into_iter()
                            .map(|row| (row.context_uri, row.track_uri)),
                    );
                    cursor = page.next_cursor;
                    if cursor.is_none() {
                        break;
                    }
                }
                Ok::<_, spotcore::Error>(rows)
            }
            .await
            .map_err(convert_spotcore_error);
            Some(ApiResponse::HiddenSongs { generation, result })
        }
        ApiRequest::SetHiddenInPlaylist {
            playlist_uri,
            track_uri,
            hidden,
        } => {
            let res = client
                .playlists()
                .set_hidden(&playlist_uri, &track_uri, hidden)
                .await;
            Some(ApiResponse::HiddenInPlaylistSet {
                playlist_uri,
                track_uri,
                hidden,
                result: res.map(|_| ()).map_err(convert_spotcore_error),
            })
        }
        ApiRequest::MyPlaylists { offset, generation } => {
            let result = client
                .library()
                .all_playlists()
                .await
                .map(|items| {
                    Page::whole(
                        items
                            .into_iter()
                            .map(convert_media_item_to_playlist)
                            .collect(),
                    )
                })
                .map_err(convert_spotcore_error);
            Some(ApiResponse::MyPlaylists {
                offset,
                generation,
                result,
            })
        }
        ApiRequest::Playlist { id, generation } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:playlist:{id}")
            };
            let res = client.playlists().playlist_info(&uri).await;
            Some(ApiResponse::Playlist {
                id: id.clone(),
                generation,
                result: res
                    .map(|info| convert_playlist_info_to_playlist(info, &id))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::PlaylistItems {
            id,
            offset,
            generation,
        } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:playlist:{id}")
            };
            let res = async {
                let mut page = client
                    .playlists()
                    .rows(
                        &uri,
                        spotcore::Paging {
                            offset,
                            limit: PLAYLIST_PAGE_SIZE,
                        },
                    )
                    .await?;
                let reads = async {
                    for item in page
                        .items
                        .iter_mut()
                        .filter_map(|row| row.item.as_mut())
                        .filter(|item| item.kind == spotcore::MediaKind::Show)
                    {
                        if let Ok(full) = client.podcasts().show(&item.uri).await {
                            if !full.name.is_empty() {
                                item.name = full.name;
                            }
                            if !full.images.is_empty() {
                                item.images = full.images;
                            }
                            item.duration_ms = full.duration_ms.or(item.duration_ms);
                            if let Some(fields) = full.raw.as_object() {
                                if !item.raw.is_object() {
                                    item.raw = serde_json::json!({});
                                }
                                for (key, value) in fields {
                                    if !matches!(
                                        key.as_str(),
                                        "addedAt" | "added_at" | "addedBy" | "added_by" | "uid"
                                    ) {
                                        item.raw[key] = value.clone();
                                    }
                                }
                            }
                        }
                    }
                };
                let _ = tokio::time::timeout(Duration::from_secs(8), reads).await;
                Ok::<_, spotcore::Error>(page)
            }
            .await;
            Some(ApiResponse::PlaylistItems {
                id: id.clone(),
                offset,
                generation,
                result: res
                    .map(convert_playlist_rows_page)
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::PlaylistSample {
            id,
            offset,
            generation,
        } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:playlist:{id}")
            };
            let result = client
                .playlists()
                .added_by(
                    &uri,
                    spotcore::Paging {
                        offset,
                        limit: PLAYLIST_PAGE_SIZE,
                    },
                )
                .await
                .map(|page| Page {
                    items: page
                        .items
                        .into_iter()
                        .map(|adder| PlaylistItem {
                            added_by: Some(UserRef {
                                id: Some(adder.username),
                            }),
                            ..Default::default()
                        })
                        .collect(),
                    offset,
                    limit: PLAYLIST_PAGE_SIZE,
                    total: page.total.unwrap_or(0).min(u32::MAX as u64) as u32,
                    next: page.next_offset.map(|offset| format!("?offset={offset}")),
                })
                .map_err(convert_spotcore_error);
            Some(ApiResponse::PlaylistSample {
                id,
                generation,
                result,
            })
        }
        ApiRequest::CreatePlaylist {
            name,
            public,
            description,
        } => {
            let result = async {
                let value = client.playlists().create(&name, None).await?;
                let uri = created_playlist_uri(&value)?;
                let setup = async {
                    if !description.is_empty() { client.playlists().set_description(uri, &description).await?; }
                    client.playlists().set_access(uri, if public { spotcore::web::PlaylistAccess::Public } else { spotcore::web::PlaylistAccess::Private }).await?;
                    if public { client.playlists().set_published(uri, true).await?; }
                    Ok::<_, spotcore::Error>(())
                }.await;
                setup.map_err(|error| spotcore::Error::Backend(format!("Playlist was created but setup failed ({error}); check your library before retrying")))?;
                Ok::<_, spotcore::Error>(Playlist {
                    id: uri.rsplit(':').next().unwrap_or_default().into(),
                    name,
                    uri: uri.into(),
                    description: Some(description),
                    public: Some(public),
                    ..Default::default()
                })
            }
            .await
            .map_err(convert_spotcore_error);
            Some(ApiResponse::PlaylistCreated(result))
        }
        ApiRequest::UploadPlaylistCover {
            id,
            request,
            previous_urls,
            cover,
        } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:playlist:{id}")
            };
            let res = client.playlists().set_cover(&uri, Some(&cover.jpeg)).await;
            Some(ApiResponse::PlaylistCoverUploaded {
                id,
                request,
                previous_urls,
                cover,
                result: res.map(|_| ()).map_err(convert_spotcore_error),
            })
        }
        ApiRequest::UpdatePlaylist {
            id,
            name,
            description,
            public,
        } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:playlist:{id}")
            };
            let result = async {
                if let Some(n) = &name {
                    client.playlists().rename(&uri, n).await?;
                }
                if let Some(d) = &description {
                    client.playlists().set_description(&uri, d).await?;
                }
                if let Some(p) = public {
                    client
                        .playlists()
                        .set_access(
                            &uri,
                            if p {
                                spotcore::web::PlaylistAccess::Public
                            } else {
                                spotcore::web::PlaylistAccess::Private
                            },
                        )
                        .await?;
                }
                Ok::<(), spotcore::Error>(())
            }
            .await
            .map_err(convert_spotcore_error);
            Some(ApiResponse::PlaylistUpdated { id, result })
        }
        ApiRequest::AddToPlaylist {
            playlist_id,
            playlist_name: _,
            uris,
            position,
        } => {
            let uri = if playlist_id.starts_with("spotify:") {
                playlist_id.clone()
            } else {
                format!("spotify:playlist:{playlist_id}")
            };
            let res = async {
                if let Some(position) = position {
                    let (_, rows) = stable_playlist_rows(client, &uri).await?;
                    if position as usize > rows.len() {
                        return Err(spotcore::Error::InvalidInput(
                            "playlist insertion position changed",
                        ));
                    }
                    if let Some(row) = rows.get(position as usize) {
                        let uid = row
                            .uid
                            .as_deref()
                            .ok_or(spotcore::Error::InvalidInput("playlist row has no UID"))?;
                        return client.playlists().insert_tracks(&uri, &uris, uid).await;
                    }
                }
                client.playlists().add_tracks(&uri, &uris).await
            }
            .await;
            Some(ApiResponse::PlaylistItemsChanged {
                id: playlist_id,
                message: "Added to playlist".into(),
                result: res.map(|_| None).map_err(convert_spotcore_error),
            })
        }
        ApiRequest::RemoveFromPlaylist {
            playlist_id,
            uris,
            snapshot_id: _,
        } => {
            let uri = if playlist_id.starts_with("spotify:") {
                playlist_id.clone()
            } else {
                format!("spotify:playlist:{playlist_id}")
            };
            let res = async {
                let rows = playlist_rows(client, &uri).await?;
                let uids: Result<Vec<_>, _> = rows
                    .into_iter()
                    .filter(|row| uris.contains(&row.uri))
                    .map(|row| {
                        row.uid
                            .ok_or(spotcore::Error::Backend("playlist row has no UID".into()))
                    })
                    .collect();
                client.playlists().remove_tracks(&uri, &uids?).await
            }
            .await;
            Some(ApiResponse::PlaylistItemsChanged {
                id: playlist_id,
                message: "Removed from playlist".into(),
                result: res.map(|_| None).map_err(convert_spotcore_error),
            })
        }
        ApiRequest::ReorderPlaylist {
            playlist_id,
            range_start,
            insert_before,
            snapshot_id,
        } => {
            let uri = if playlist_id.starts_with("spotify:") {
                playlist_id.clone()
            } else {
                format!("spotify:playlist:{playlist_id}")
            };
            let res = async {
                let expected = snapshot_id.as_deref().ok_or(spotcore::Error::Unsupported)?;
                let before_info = client.playlists().playlist_info(&uri).await?;
                if before_info.snapshot_id.as_deref() != Some(expected) {
                    return Err(spotcore::Error::InvalidInput(
                        "playlist changed; refresh it before reordering",
                    ));
                }
                let (_, rows) = stable_playlist_rows(client, &uri).await?;
                let after_info = client.playlists().playlist_info(&uri).await?;
                if after_info.snapshot_id.as_deref() != Some(expected) {
                    return Err(spotcore::Error::InvalidInput(
                        "playlist changed while resolving rows",
                    ));
                }
                let moved = rows
                    .get(range_start as usize)
                    .and_then(|row| row.uid.as_ref())
                    .ok_or(spotcore::Error::InvalidInput(
                        "playlist row is no longer available",
                    ))?;
                let before = rows
                    .get(insert_before as usize)
                    .map(|row| {
                        row.uid
                            .as_deref()
                            .ok_or(spotcore::Error::Backend("playlist row has no UID".into()))
                    })
                    .transpose()?;
                client
                    .playlists()
                    .move_tracks(&uri, std::slice::from_ref(moved), before)
                    .await
            }
            .await;
            Some(ApiResponse::PlaylistItemsChanged {
                id: playlist_id,
                message: "Reordered playlist".into(),
                result: res.map(|_| None).map_err(convert_spotcore_error),
            })
        }
        ApiRequest::FollowPlaylist { id, follow } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:playlist:{id}")
            };
            let res = if follow {
                client.playlists().follow(&uri).await
            } else {
                client.playlists().unfollow(&uri).await
            };
            Some(ApiResponse::PlaylistFollowChanged {
                id,
                followed: follow,
                result: res.map(|_| ()).map_err(convert_spotcore_error),
            })
        }
        ApiRequest::SavedTracks { offset, generation } => {
            let res = client
                .library()
                .liked_tracks(spotcore::Paging { offset, limit: 50 })
                .await;
            Some(ApiResponse::SavedTracks {
                offset,
                generation,
                account_id: None,
                result: res
                    .map(|page| convert_media_items_to_saved_tracks(page, offset))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::SavedAlbums { offset } => {
            let res = client
                .library()
                .items(
                    Some("Albums"),
                    "Recents",
                    None,
                    spotcore::Paging { offset, limit: 50 },
                )
                .await;
            Some(ApiResponse::SavedAlbums {
                offset,
                result: res
                    .map(|page| convert_media_items_to_saved_albums(page, offset))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::FollowedArtists { after } => {
            let res = async {
                let offset = match after.as_deref() {
                    None => 0,
                    Some(cursor) => cursor
                        .strip_prefix("sdk-offset:")
                        .and_then(|value| value.parse().ok())
                        .ok_or(spotcore::Error::InvalidInput(
                            "invalid library continuation; refresh artists",
                        ))?,
                };
                client
                    .library()
                    .items(
                        Some("Artists"),
                        "Recents",
                        None,
                        spotcore::Paging { offset, limit: 50 },
                    )
                    .await
            }
            .await;
            Some(ApiResponse::FollowedArtists {
                after,
                result: res
                    .map(convert_media_items_to_artists_cursor)
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::SavedShows { offset } => {
            let res = client
                .library()
                .items(
                    Some("Podcasts & Shows"),
                    "Recents",
                    None,
                    spotcore::Paging { offset, limit: 50 },
                )
                .await;
            Some(ApiResponse::SavedShows {
                offset,
                result: res
                    .map(|page| convert_media_items_to_saved_shows(page, offset))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::SavedAudiobooks { offset } => {
            let res = client
                .library()
                .items(
                    Some("Audiobooks"),
                    "Recents",
                    None,
                    spotcore::Paging { offset, limit: 50 },
                )
                .await;
            Some(ApiResponse::SavedAudiobooks {
                offset,
                result: res
                    .map(|page| convert_media_items_to_saved_shows(page, offset))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::SavedEpisodes { offset } => {
            let result = async {
                let response = client.podcasts().saved_episodes().await?;
                let rows = response.as_array().ok_or(spotcore::Error::Backend(
                    "saved episodes response is not an array".into(),
                ))?;
                let total = rows.len().min(u32::MAX as usize) as u32;
                let mut items = Vec::new();
                for row in rows.iter().skip(offset as usize).take(50) {
                    let uri = row["uri"]
                        .as_str()
                        .ok_or(spotcore::Error::Backend("saved episode has no URI".into()))?;
                    let info = client.podcasts().episode_info(uri).await?;
                    let id = uri.rsplit(':').next().unwrap_or_default();
                    items.push(SavedEpisode {
                        added_at: None,
                        episode: convert_episode_info_to_episode(info, id),
                    });
                }
                Ok::<_, spotcore::Error>(Page {
                    items,
                    total,
                    offset,
                    limit: 50,
                    next: (offset.saturating_add(50) < total)
                        .then(|| format!("?offset={}", offset.saturating_add(50))),
                })
            }
            .await
            .map_err(convert_spotcore_error);
            Some(ApiResponse::SavedEpisodes { offset, result })
        }
        ApiRequest::SetSaved { uris, saved } => {
            let res = if saved {
                client.library().add(&uris).await
            } else {
                client.library().remove(&uris).await
            };
            Some(ApiResponse::SavedChanged {
                uris,
                saved,
                result: res.map(|_| ()).map_err(convert_spotcore_error),
            })
        }
        ApiRequest::Contains { uris } => {
            let res = client.library().contains(&uris).await;
            Some(ApiResponse::Contains {
                uris,
                result: res.map_err(convert_spotcore_error),
            })
        }
        ApiRequest::Search {
            query,
            serial,
            include_spoken,
        }
        | ApiRequest::SearchCatalogue {
            query,
            serial,
            include_spoken,
        } => {
            let res = async {
                let search = client.search();
                let paging = spotcore::Paging {
                    offset: 0,
                    limit: 10,
                };
                let empty = || spotcore::Page {
                    items: Vec::new(),
                    offset: 0,
                    total: Some(0),
                    next_offset: None,
                };
                let (tracks, artists, albums, playlists, episodes, shows) = tokio::try_join!(
                    search.query(spotcore::SearchKind::Tracks, &query, paging),
                    search.query(spotcore::SearchKind::Artists, &query, paging),
                    search.query(spotcore::SearchKind::Albums, &query, paging),
                    search.query(spotcore::SearchKind::Playlists, &query, paging),
                    async {
                        if include_spoken {
                            search
                                .query(spotcore::SearchKind::Episodes, &query, paging)
                                .await
                        } else {
                            Ok(empty())
                        }
                    },
                    async {
                        if include_spoken {
                            search
                                .query(spotcore::SearchKind::Shows, &query, paging)
                                .await
                        } else {
                            Ok(empty())
                        }
                    },
                )?;
                Ok::<_, spotcore::Error>(spotcore::web::SearchResults {
                    tracks,
                    artists,
                    albums,
                    playlists,
                    episodes,
                    shows,
                    audiobooks: empty(),
                    users: empty(),
                    genres: empty(),
                })
            }
            .await;
            Some(ApiResponse::Search {
                query,
                serial,
                result: res
                    .map(convert_search_results)
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::SearchPlaylists { query, serial } => {
            let res = client
                .search()
                .query(
                    spotcore::SearchKind::Playlists,
                    &query,
                    spotcore::Paging {
                        offset: 0,
                        limit: 20,
                    },
                )
                .await;
            Some(ApiResponse::SearchPlaylists {
                query,
                serial,
                result: res
                    .map(convert_media_items_to_playlists_page)
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::PlaySearch {
            kind,
            query,
            serial,
        } => {
            let search_kind = match kind.as_str() {
                "track" => spotcore::SearchKind::Tracks,
                "album" => spotcore::SearchKind::Albums,
                "artist" => spotcore::SearchKind::Artists,
                "playlist" => spotcore::SearchKind::Playlists,
                _ => spotcore::SearchKind::Tracks,
            };
            let res = client
                .search()
                .query(
                    search_kind,
                    &query,
                    spotcore::Paging {
                        offset: 0,
                        limit: 1,
                    },
                )
                .await;
            Some(ApiResponse::PlaySearch {
                query,
                serial,
                result: res
                    .map(|p| p.items.first().map(|i| i.uri.clone()))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::Artist { id } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:artist:{id}")
            };
            let res = client.catalog().artist_info(&uri).await;
            Some(ApiResponse::Artist {
                id: id.clone(),
                result: res
                    .map(|info| convert_artist_info_to_artist(info, &id))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::ArtistTopTracks { id, generation } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:artist:{id}")
            };
            let res = client.catalog().artist_top_tracks(&uri).await;
            Some(ApiResponse::ArtistTopTracks {
                id,
                generation,
                result: res
                    .map(|items| items.into_iter().map(convert_media_item_to_track).collect())
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::ArtistAlbums { id, groups, offset } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:artist:{id}")
            };
            let res = client
                .catalog()
                .discography(&uri, spotcore::Paging { offset, limit: 50 })
                .await;
            Some(ApiResponse::ArtistAlbums {
                id,
                groups,
                offset,
                result: res
                    .map(|page| convert_media_items_to_albums_page(page, offset))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::RelatedArtists { id } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:artist:{id}")
            };
            let res = client.catalog().related_artists(&uri).await;
            Some(ApiResponse::RelatedArtists {
                id,
                result: res
                    .map(|value| convert_related_artists(&value))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::Album { id } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:album:{id}")
            };
            let res = client.catalog().album_info(&uri).await;
            Some(ApiResponse::Album {
                id: id.clone(),
                result: res
                    .map(|info| convert_album_info_to_album(info, &id))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::AlbumTracks {
            id,
            offset,
            generation,
        } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:album:{id}")
            };
            let res = client
                .catalog()
                .album_tracks(&uri, spotcore::Paging { offset, limit: 50 })
                .await;
            Some(ApiResponse::AlbumTracks {
                id,
                offset,
                generation,
                result: res
                    .map(|page| convert_media_items_to_tracks_page(page, offset))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::Show { id } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:show:{id}")
            };
            let res = if uri.starts_with("spotify:audiobook:") {
                client.podcasts().show(&uri).await.and_then(|item| {
                    audiobook_show(&item).ok_or_else(|| {
                        spotcore::Error::Backend("Spotify returned no audiobook metadata".into())
                    })
                })
            } else {
                client
                    .podcasts()
                    .show_info(&uri)
                    .await
                    .map(|info| convert_show_info_to_show(info, &id))
            };
            Some(ApiResponse::Show {
                id,
                result: res.map_err(convert_spotcore_error),
            })
        }
        ApiRequest::ShowEpisodes {
            id,
            offset,
            audiobook,
        } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:show:{id}")
            };
            let res = if audiobook || uri.starts_with("spotify:audiobook:") {
                client
                    .podcasts()
                    .chapters(&uri, spotcore::Paging { offset, limit: 50 })
                    .await
            } else {
                client
                    .podcasts()
                    .episodes(&uri, spotcore::Paging { offset, limit: 50 })
                    .await
            };
            Some(ApiResponse::ShowEpisodes {
                id,
                offset,
                result: res
                    .map(|page| convert_media_items_to_episodes_page(page, offset))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::Track { id } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:track:{id}")
            };
            let res = client.catalog().track_info(&uri).await;
            Some(ApiResponse::Track {
                id: id.clone(),
                result: res
                    .map(|info| convert_track_info_to_track(info, &id))
                    .map_err(convert_spotcore_error),
            })
        }
        ApiRequest::Episode { id } => {
            let uri = if id.starts_with("spotify:") {
                id.clone()
            } else {
                format!("spotify:episode:{id}")
            };
            let res = client.podcasts().episode(&uri).await.and_then(|item| {
                match convert_media_item_to_playable_item(item) {
                    PlayableItem::Episode(episode) => Ok(episode),
                    _ => Err(spotcore::Error::Backend(
                        "Spotify returned no episode or chapter metadata".into(),
                    )),
                }
            });
            Some(ApiResponse::Episode {
                id,
                result: res.map_err(convert_spotcore_error),
            })
        }
        ApiRequest::QueueEpisode { uri } => {
            let result = if uri.starts_with("spotify:chapter:") {
                client.podcasts().episode(&uri).await.and_then(|item| {
                    match convert_media_item_to_playable_item(item) {
                        PlayableItem::Episode(episode) => Ok(episode),
                        _ => Err(spotcore::Error::Backend(
                            "Spotify returned non-chapter metadata".into(),
                        )),
                    }
                })
            } else {
                client.podcasts().episode_info(&uri).await.map(|info| {
                    convert_episode_info_to_episode(
                        info,
                        uri.rsplit(':').next().unwrap_or_default(),
                    )
                })
            }
            .map_err(convert_spotcore_error);
            Some(ApiResponse::QueueEpisode { uri, result })
        }
        ApiRequest::Transfer { device_id, play } => {
            let res = client.devices().transfer(&device_id, play).await;
            Some(ApiResponse::Transferred {
                device_id,
                result: res.map(|_| ()).map_err(convert_spotcore_error),
            })
        }
        ApiRequest::AlbumQueueTracks {
            id,
            offset,
            request,
        } => {
            let result = client
                .catalog()
                .album_tracks(
                    &format!("spotify:album:{id}"),
                    spotcore::Paging { offset, limit: 50 },
                )
                .await
                .map(|page| convert_media_items_to_tracks_page(page, offset))
                .map_err(convert_spotcore_error);
            Some(ApiResponse::AlbumQueueTracks {
                offset,
                request,
                result,
            })
        }
        ApiRequest::HomeEpisodes { shows, generation } => {
            let result = async {
                let mut rows = Vec::new();
                for show in shows {
                    let page = client
                        .podcasts()
                        .episodes(
                            &show.uri,
                            spotcore::Paging {
                                offset: 0,
                                limit: 5,
                            },
                        )
                        .await?;
                    let episodes = convert_media_items_to_episodes_page(page, 0).items;
                    rows.push((show, episodes));
                }
                Ok::<_, spotcore::Error>(rows)
            }
            .await
            .map_err(convert_spotcore_error);
            Some(ApiResponse::HomeEpisodes { generation, result })
        }
        ApiRequest::CheckPlaylistDuplicates {
            playlist_id,
            playlist_name,
            items,
            position,
        } => {
            let result = async {
                let mut paging = spotcore::Paging {
                    offset: 0,
                    limit: 100,
                };
                let mut duplicates = std::collections::BTreeSet::new();
                loop {
                    let page = client
                        .playlists()
                        .tracks(&format!("spotify:playlist:{playlist_id}"), paging)
                        .await?;
                    for row in page.items {
                        if items.iter().any(|item| item.uri() == row.uri) {
                            duplicates.insert(row.uri);
                        }
                    }
                    match page.next_offset {
                        Some(offset) => paging.offset = offset,
                        None => break,
                    }
                }
                Ok::<_, spotcore::Error>(duplicates.into_iter().collect())
            }
            .await
            .map_err(convert_spotcore_error);
            Some(ApiResponse::PlaylistDuplicatesChecked {
                playlist_id,
                playlist_name,
                items,
                position,
                result,
            })
        }
        ApiRequest::UpdateProfile { .. }
        | ApiRequest::ChangeProfile { .. }
        | ApiRequest::SetPlaybackSpeed { .. }
        | ApiRequest::Remote { .. }
        | ApiRequest::ShufflePlay { .. }
        | ApiRequest::AddToQueue { .. }
        | ApiRequest::AddManyToQueue { .. } => None,
    }
}

pub(crate) async fn playlist_rows(
    client: &spotcore::Api,
    uri: &str,
) -> Result<Vec<spotcore::MediaItem>, spotcore::Error> {
    let mut paging = spotcore::Paging {
        offset: 0,
        limit: 100,
    };
    let mut rows = Vec::new();
    loop {
        let page = client.playlists().tracks(uri, paging).await?;
        rows.extend(page.items);
        match page.next_offset {
            Some(offset) => paging.offset = offset,
            None => break,
        }
    }
    Ok(rows)
}

async fn stable_playlist_rows(
    client: &spotcore::Api,
    uri: &str,
) -> Result<(String, Vec<spotcore::web::PlaylistRow>), spotcore::Error> {
    let revision = client
        .playlists()
        .playlist_info(uri)
        .await?
        .snapshot_id
        .ok_or(spotcore::Error::InvalidInput(
            "playlist revision is unavailable",
        ))?;
    let mut rows = Vec::new();
    let mut offset = 0;
    loop {
        let page = client
            .playlists()
            .rows(uri, spotcore::Paging { offset, limit: 100 })
            .await?;
        rows.extend(page.items);
        match page.next_offset {
            Some(next) if next > offset && rows.len() <= 100_000 => offset = next,
            Some(_) => {
                return Err(spotcore::Error::InvalidInput(
                    "playlist pagination did not finish",
                ));
            }
            None => break,
        }
    }
    if client
        .playlists()
        .playlist_info(uri)
        .await?
        .snapshot_id
        .as_deref()
        != Some(revision.as_str())
    {
        return Err(spotcore::Error::InvalidInput(
            "playlist changed while resolving rows",
        ));
    }
    Ok((revision, rows))
}

fn playlist_selections(
    selected: &[crate::session_reads::RemovedRow],
) -> Vec<spotcore::web::PlaylistSelection> {
    selected
        .iter()
        .map(|row| spotcore::web::PlaylistSelection {
            uid: row.uid.clone(),
            snapshot_id: row.snapshot_id.clone(),
            uri: row.uri.clone(),
            position: row.position,
        })
        .collect()
}

pub(crate) async fn remove_playlist_rows(
    client: &spotcore::Api,
    playlist_id: &str,
    selected: &[crate::session_reads::RemovedRow],
) -> Result<(), spotcore::Error> {
    let uri = if playlist_id.starts_with("spotify:") {
        playlist_id.to_owned()
    } else {
        format!("spotify:playlist:{playlist_id}")
    };
    client
        .playlists()
        .remove_rows(&uri, playlist_selections(selected))
        .await
}

#[cfg(test)]
mod row_edit_tests {
    use super::*;

    #[test]
    fn playlist_menu_reads_independent_states_without_guessing_missing_flags() {
        let state = playlist_menu_state(
            Some(&serde_json::json!("VIEWER")),
            Some(&serde_json::json!(false)),
            Some(&serde_json::json!({"found":[true]})),
        );
        assert_eq!(state.public, Some(true));
        assert_eq!(state.published, Some(false));
        assert_eq!(state.excluded, Some(true));
        let private = playlist_menu_state(Some(&serde_json::json!("BLOCKED")), None, None);
        assert_eq!(private.public, Some(false));
        assert_eq!(private.published, None);
        assert_eq!(private.excluded, None);
        let unknown = playlist_menu_state(
            Some(&serde_json::json!("UNKNOWN")),
            Some(&serde_json::json!({})),
            Some(&serde_json::json!({"found":[]})),
        );
        assert_eq!(unknown.public, None);
        assert_eq!(unknown.published, None);
        assert_eq!(unknown.excluded, None);
    }

    #[test]
    fn blend_invitations_only_copy_supported_spotify_links() {
        for value in [
            serde_json::json!({"invite":"https://open.spotify.com/blend/taste-match/example"}),
            serde_json::json!({"url":"https://open.spotify.com/blend/taste-match/example"}),
            serde_json::json!("https://blend.spotify.com/example"),
        ] {
            assert!(blend_invite_url(&value).is_ok());
        }
        for value in [
            serde_json::json!({}),
            serde_json::json!({"url":"https://open.spotify.com.evil.test/blend/example"}),
            serde_json::json!({"url":"javascript:alert(1)"}),
        ] {
            assert!(blend_invite_url(&value).is_err());
        }
    }

    #[test]
    fn playlist_creation_accepts_sdk_uri_strings_and_rejects_missing_identity() {
        assert_eq!(
            created_playlist_uri(&serde_json::json!("spotify:playlist:abc")).unwrap(),
            "spotify:playlist:abc"
        );
        assert_eq!(
            created_playlist_uri(&serde_json::json!({"uri":"spotify:playlist:abc"})).unwrap(),
            "spotify:playlist:abc"
        );
        assert!(created_playlist_uri(&serde_json::json!({})).is_err());
        assert!(created_playlist_uri(&serde_json::json!("spotify:track:abc")).is_err());
    }

    #[test]
    fn recommendation_seeds_accept_app_ids_and_keep_existing_uris() {
        assert_eq!(
            seed_uris(vec!["abc".into(), "spotify:track:def".into()], "track"),
            vec!["spotify:track:abc", "spotify:track:def"]
        );
        assert_eq!(
            seed_uris(vec!["abc".into()], "artist"),
            vec!["spotify:artist:abc"]
        );
    }

    #[test]
    fn removal_selection_preserves_duplicate_identity_and_revision() {
        let selected = crate::session_reads::RemovedRow {
            uid: Some("second".into()),
            snapshot_id: Some("revision".into()),
            uri: "spotify:track:same".into(),
            position: 1,
            copy: 1,
        };
        let rows = playlist_selections(&[selected]);
        assert_eq!(rows[0].uid.as_deref(), Some("second"));
        assert_eq!(rows[0].snapshot_id.as_deref(), Some("revision"));
        assert_eq!(rows[0].position, 1);
    }
}

#[cfg(test)]
mod home_art_tests {

    #[test]
    fn missing_home_art_is_filled_without_replacing_existing_covers() {
        let mut feed: spotcore::web::HomeFeed = serde_json::from_value(serde_json::json!({
            "greeting":null,"filters":[],"raw":{},
            "shelves":{"offset":0,"total":1,"next_offset":null,"items":[{
                "uri":"spotify:section:test","title":"Discover","kind":null,"raw":{},
                "items":{"offset":0,"total":3,"next_offset":null,"items":[
                    {"uri":"spotify:playlist:a","name":"A","kind":"Playlist","images":[],"raw":{}},
                    {"uri":"spotify:playlist:a","name":"A","kind":"Playlist","images":[{"url":"  ","width":null,"height":null}],"raw":{}},
                    {"uri":"spotify:playlist:b","name":"B","kind":"Playlist","images":[{"url":"https://example.org/original","width":null,"height":null}],"raw":{}}
                ]}
            }]}
        })).unwrap();
        let replacement = vec![spotcore::Image {
            url: "https://example.org/fallback".into(),
            width: None,
            height: None,
        }];
        let known = std::collections::HashMap::from([
            ("spotify:playlist:a".into(), replacement.clone()),
            ("spotify:playlist:b".into(), replacement.clone()),
        ]);
        crate::home_feed::merge_artwork(&mut feed.shelves.items, &known);
        let items = &feed.shelves.items[0].items.items;
        assert_eq!(items[0].images, replacement);
        assert_eq!(items[1].images, replacement);
        assert_eq!(items[2].images[0].url, "https://example.org/original");
    }
}

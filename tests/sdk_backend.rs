use serde_json::json;
use spotcore::{Capabilities, MediaItem, MediaKind, PlaybackState, PlayerSnapshot, RepeatMode};
use spotdesk::spotcore::{
    convert_player_snapshot_to_local_state, convert_snapshot_to_playback_state, library_playlists,
    rootlist,
};

#[test]
fn account_content_flags_remain_independent_and_audiobooks_follow_market_policy() {
    let mut account = spotcore::web::Account {
        uri: "spotify:user:listener".into(),
        username: "listener".into(),
        name: "Listener".into(),
        tier: spotcore::AccountTier::Free,
        country: Some("US".into()),
        images: vec![],
        raw: json!({"account":{"attributes":{"hasPodcastsAvailable":false,"hasAudiobooksAvailable":true}}}),
    };
    let user = spotdesk::spotcore::convert_account_to_user(account.clone());
    assert_eq!(user.podcasts_available, Some(false));
    assert_eq!(user.audiobooks_available, Some(true));
    account.raw = json!({});
    let user = spotdesk::spotcore::convert_account_to_user(account);
    assert_eq!(user.podcasts_available, None);
    assert_eq!(user.audiobooks_available, Some(false));
}

#[test]
fn chapter_uris_keep_spoken_audio_metadata_instead_of_becoming_music_tracks() {
    let item = MediaItem {
        uri: "spotify:chapter:chapter".into(),
        name: "Chapter one".into(),
        kind: MediaKind::Unknown,
        images: vec![],
        duration_ms: Some(123_000),
        uid: None,
        raw: json!({}),
    };
    let spotdesk::api::models::PlayableItem::Episode(chapter) =
        spotdesk::spotcore::convert_media_item_to_playable_item(item)
    else {
        panic!("chapter became a music track")
    };
    assert_eq!(chapter.uri, "spotify:chapter:chapter");
    assert_eq!(chapter.name, "Chapter one");
    assert_eq!(chapter.duration_ms, 123_000);
}

fn snapshot(kind: MediaKind) -> PlayerSnapshot {
    PlayerSnapshot {
        state: PlaybackState::Paused,
        track: Some(MediaItem {
            uri: "spotify:episode:item".into(),
            name: "Episode".into(),
            kind,
            images: vec![],
            duration_ms: Some(100_000),
            uid: None,
            raw: json!({"artists":[{"uri":"spotify:artist:artist", "name":"Artist"}],"album":{"uri":"spotify:album:album","name":"Album"}}),
        }),
        context_uri: None,
        position_ms: 5000,
        duration_ms: Some(100_000),
        timestamp_ms: None,
        device_id: Some("device".into()),
        device_name: Some("SpotDesk".into()),
        volume: Some(0.5),
        buffering: false,
        shuffle: false,
        smart_shuffle: Some(false),
        repeat: RepeatMode::Off,
        capabilities: Capabilities::default(),
        raw: json!({}),
    }
}

#[test]
fn spoken_audio_identity_and_snapshot_metadata_reach_the_ui() {
    let state = snapshot(MediaKind::Episode);
    let remote = convert_snapshot_to_playback_state(state.clone());
    assert_eq!(remote.currently_playing_type.as_deref(), Some("episode"));
    assert!(!remote.is_playing);
    let local = convert_player_snapshot_to_local_state(&state);
    assert!(local.track.as_ref().unwrap().is_episode);
    assert_eq!(local.track.as_ref().unwrap().artists[0].name, "Artist");
    assert_eq!(local.track.as_ref().unwrap().album, "Album");
    assert_eq!(local.volume, 32768);
    assert!(local.position_at.is_none());
}

#[test]
fn speed_and_supported_controls_reach_both_playback_models() {
    let mut state = snapshot(MediaKind::Episode);
    state.raw = json!({"speed":1.75});
    state.capabilities.speed = true;
    state.capabilities.seek = true;
    let local = convert_player_snapshot_to_local_state(&state);
    let remote = convert_snapshot_to_playback_state(state);
    assert_eq!(local.speed_percent, 175);
    assert_eq!(remote.speed_percent, 175);
    assert!(local.can_set_speed && local.can_seek);
    assert!(remote.can_set_speed && remote.can_seek);
}

#[test]
fn folder_children_keep_order_and_edit_permissions() {
    let playlist = |id: &str, editable| spotcore::web::LibraryEntry {
        uri: Some(format!("spotify:playlist:{id}")),
        name: id.into(),
        kind: "playlist".into(),
        description: None,
        owner: None,
        images: vec![],
        total_length: None,
        editable,
        items: vec![],
        raw: json!({}),
    };
    let folder = spotcore::web::LibraryEntry {
        uri: Some("spotify:user:user:folder:folder".into()),
        name: "Folder".into(),
        kind: "folder".into(),
        description: None,
        owner: None,
        images: vec![],
        total_length: None,
        editable: false,
        items: vec![playlist("child", true)],
        raw: json!({}),
    };
    let entries = vec![playlist("first", false), folder];
    let playlists = library_playlists(entries.clone());
    assert_eq!(
        playlists
            .iter()
            .map(|row| row.id.as_str())
            .collect::<Vec<_>>(),
        ["first", "child"]
    );
    let tree = rootlist(entries);
    assert_eq!(tree.entries.len(), 4);
    assert!(tree.editable.contains("spotify:playlist:child"));
    assert!(!tree.editable.contains("spotify:playlist:first"));
}

#[test]
fn signed_out_worker_checks_updates_and_shuts_down_without_a_spotify_engine() {
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    let path = std::env::temp_dir().join(format!(
        "spotifast-sdk-test-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&path).unwrap();
    let dirs = spotdesk::paths::AppDirs {
        config: path.join("config"),
        state: path.join("state"),
        cache: path.join("cache"),
    };
    let settings = spotdesk::settings::Settings::default();
    let config = spotdesk::app::engine_config(
        &dirs,
        &settings,
        spotdesk::settings::ProxyConfig::Off,
        spotdesk::vis::AudioTap::new(),
        spotdesk::eq::shared(),
    );
    let mut backend =
        spotdesk::backend::Backend::spawn(dirs, config, fastframe_shell::Waker::default(), false);
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if backend.poll().iter().any(|event| {
            matches!(
                event,
                spotdesk::backend::Event::Auth(spotdesk::backend::AuthStatus::SignedOut)
            )
        }) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "SDK worker did not report signed-out state"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    use std::io::{Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let request = std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut buffer = [0; 4096];
        let count = stream.read(&mut buffer).unwrap();
        assert!(String::from_utf8_lossy(&buffer[..count]).starts_with("GET /latest.json "));
        let body = r#"{"tag_name":"v0.0.1","html_url":"https://github.com/TharukRenuja/SpotDesk/releases/tag/v0.0.1"}"#;
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    });
    backend.send(spotdesk::backend::Command::CheckForUpdates {
        manual: true,
        source: spotdesk::updates::Source::local(&format!("http://{address}/")).unwrap(),
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(result) = backend.poll().into_iter().find_map(|event| match event {
            spotdesk::backend::Event::UpdateChecked {
                manual: true,
                result,
            } => Some(result),
            _ => None,
        }) {
            assert_eq!(result.unwrap(), None);
            break;
        }
        assert!(Instant::now() < deadline, "Update check never completed");
        std::thread::sleep(Duration::from_millis(10));
    }
    request.join().unwrap();
    assert_eq!(
        spotdesk::updates::CONFIG.repository,
        "TharukRenuja/SpotDesk"
    );
    backend.shutdown();
    assert!(!path.join("state/spotcore/native/spotcore-native").exists());
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn graphql_search_metadata_keeps_artist_and_album_names() {
    let mut state = snapshot(MediaKind::Track);
    state.track.as_mut().unwrap().raw = json!({
        "artists":{"items":[{"uri":"spotify:artist:artist", "profile":{"name":"GraphQL Artist"}}]},
        "albumOfTrack":{"uri":"spotify:album:album", "name":"GraphQL Album"},
        "contentRating":{"label":"EXPLICIT"}, "playability":{"playable":true}
    });
    let track = spotdesk::spotcore::convert_media_item_to_track(state.track.unwrap());
    assert_eq!(track.artists[0].name, "GraphQL Artist");
    assert_eq!(track.album.unwrap().name, "GraphQL Album");
    assert!(track.explicit);
    assert_eq!(track.is_playable, Some(true));
}

#[test]
fn artist_pagination_exposes_the_sdk_offset_as_a_ui_continuation() {
    let page = spotcore::Page {
        items: vec![],
        offset: 0,
        total: Some(80),
        next_offset: Some(50),
    };
    let ui = spotdesk::spotcore::convert_media_items_to_artists_cursor(page);
    assert_eq!(ui.cursors.unwrap().after.as_deref(), Some("sdk-offset:50"));
}

#[test]
fn sidebar_playlists_keep_sdk_artwork() {
    let entries = vec![spotcore::web::LibraryEntry {
        uri: Some("spotify:playlist:p".into()),
        name: "Playlist".into(),
        kind: "playlist".into(),
        description: None,
        owner: None,
        images: vec![spotcore::Image {
            url: "https://example.com/playlist".into(),
            width: Some(300),
            height: Some(300),
        }],
        total_length: None,
        editable: false,
        items: vec![],
        raw: json!({}),
    }];
    assert_eq!(
        library_playlists(entries)[0].images[0].url,
        "https://example.com/playlist"
    );
}

#[test]
fn podcast_library_actions_keep_the_show_uri() {
    let info = spotcore::web::ShowInfo {
        uri: "spotify:show:show".into(),
        name: "Podcast".into(),
        publisher: None,
        description: None,
        images: vec![],
        total_episodes: None,
        external_urls: Default::default(),
        raw: json!({}),
    };
    let show = spotdesk::spotcore::convert_show_info_to_show(info, "show");
    assert_eq!(show.uri, "spotify:show:show");
}

#[test]
fn related_artists_and_top_tracks_decode_graphql_wrappers() {
    use spotdesk::spotcore::{convert_related_artists, convert_top_track};
    let artist = json!({"data":{"uri":"spotify:artist:a","profile":{"name":"Artist"},
        "visuals":{"avatarImage":{"sources":[{"url":"https://example.com/artist"}]}}}});
    let related = convert_related_artists(
        &json!({"data":{"artistUnion":{"relatedContent":{"relatedArtists":{"items":[artist]}}}}}),
    );
    assert_eq!(related[0].name, "Artist");
    assert_eq!(related[0].images[0].url, "https://example.com/artist");
    let track = convert_top_track(&json!({"data":{"uri":"spotify:track:t","name":"Song",
        "albumOfTrack":{"uri":"spotify:album:a","name":"Album","coverArt":{"sources":[{"url":"https://example.com/album"}]}}
    }})).unwrap();
    assert_eq!(
        track.album.unwrap().images[0].url,
        "https://example.com/album"
    );
}

#[test]
fn native_decorations_supply_playing_artist_album_and_a_moving_clock() {
    let mut native = snapshot(MediaKind::Track);
    native.state = PlaybackState::Playing;
    native.duration_ms = Some(180_000);
    native.track.as_mut().unwrap().raw = json!({"decorations":{
        "parent":{"entity":{"uri":"spotify:album:album","decorations":{"identity":{"name":"Album"}}}},
        "creators":[{"entity":{"uri":"spotify:artist:artist","decorations":{"identity":{"name":"Artist"}}}}]
    }});
    let state = convert_player_snapshot_to_local_state(&native);
    let track = state.track.as_ref().unwrap();
    assert_eq!(track.artists[0].name, "Artist");
    assert_eq!(track.album, "Album");
    assert_eq!(track.duration_ms, 180_000);
    assert!(state.position_at.is_some());
}

#[test]
fn sparse_queue_metadata_does_not_replace_occurrence_identity() {
    use spotdesk::api::models::{Album, ArtistRef, Image, Track};
    let mut queued = Track {
        uri: "spotify:track:original".into(),
        id: Some("original".into()),
        ..Default::default()
    };
    queued.fill_blank_from(&Track {
        uri: "spotify:track:relinked".into(),
        id: Some("relinked".into()),
        name: "Song".into(),
        duration_ms: 180000,
        artists: vec![ArtistRef {
            name: "Artist".into(),
            ..Default::default()
        }],
        album: Some(Album {
            name: "Album".into(),
            images: vec![Image {
                url: "https://example.com/cover".into(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(queued.uri, "spotify:track:original");
    assert_eq!(queued.id.as_deref(), Some("original"));
    assert_eq!(queued.name, "Song");
    assert_eq!(queued.duration_ms, 180000);
    assert_eq!(queued.artists[0].name, "Artist");
    assert!(queued.image(64).is_some());
}

#[test]
fn standalone_sdk_artwork_survives_without_an_album_object() {
    let track = spotdesk::spotcore::convert_media_item_to_track(MediaItem {
        uri: "spotify:track:cover".into(),
        name: "Song".into(),
        kind: MediaKind::Track,
        images: vec![spotcore::Image {
            url: "https://example.com/cover".into(),
            width: Some(64),
            height: Some(64),
        }],
        duration_ms: Some(1000),
        uid: None,
        raw: json!({}),
    });
    assert_eq!(track.image(64), Some("https://example.com/cover"));
}

#[test]
fn sdk_manual_queue_boundary_survives_ui_conversion() {
    let item = snapshot(MediaKind::Track).track.unwrap();
    let queue = spotdesk::spotcore::convert_queue(spotcore::Queue {
        context_uri: None,
        current: None,
        queued: vec![item.clone(), item.clone()],
        next_up: vec![item],
    });
    assert_eq!(queue.manual_count, Some(2));
    assert_eq!(queue.queue.len(), 3);
}

#[test]
fn queue_context_is_preserved_for_stale_response_checks() {
    let queue = spotdesk::spotcore::convert_queue(spotcore::Queue {
        context_uri: Some("spotify:album:next".into()),
        current: None,
        queued: vec![],
        next_up: vec![],
    });
    assert_eq!(queue.context_uri.as_deref(), Some("spotify:album:next"));
}

#[test]
fn typed_track_artwork_survives_a_missing_album_reference() {
    let info: spotcore::web::TrackInfo = serde_json::from_value(json!({
        "uri":"spotify:track:cover","name":"Song","artists":[],"album":null,
        "album_images":[{"url":"https://example.com/cover","width":64,"height":64}],
        "track_number":null,"disc_number":null,"duration_ms":1000,"explicit":false,"playable":true,
        "popularity":null,"local":false,"play_count":null,"external_urls":{},"raw":{}
    }))
    .unwrap();
    assert_eq!(
        spotdesk::spotcore::convert_track_info_to_track(info, "cover").image(64),
        Some("https://example.com/cover")
    );
}

#[tokio::test]
async fn signed_out_account_removal_forgets_the_requested_account_and_keeps_the_other() {
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    let root = std::env::temp_dir().join(format!(
        "spotdesk-remove-account-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let dirs = spotdesk::paths::AppDirs {
        config: root.join("config"),
        state: root.join("state"),
        cache: root.join("cache"),
    };
    let paths = spotcore::Paths::new(dirs.state.join("spotcore"));
    let manager = spotcore::AccountManager::new(paths.clone()).unwrap();
    manager
        .add(spotcore::AccountProfile::new("failed-login"))
        .await
        .unwrap();
    manager
        .add(spotcore::AccountProfile::new("other"))
        .await
        .unwrap();
    drop(manager);
    let config = spotdesk::app::engine_config(
        &dirs,
        &spotdesk::settings::Settings::default(),
        spotdesk::settings::ProxyConfig::Off,
        spotdesk::vis::AudioTap::new(),
        spotdesk::eq::shared(),
    );
    let mut backend =
        spotdesk::backend::Backend::spawn(dirs, config, fastframe_shell::Waker::default(), false);
    backend.send(spotdesk::backend::Command::SignOut(Some(
        "failed-login".into(),
    )));
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let events = backend.poll();
        if events.iter().any(|event| matches!(event, spotdesk::backend::Event::SavedAccounts(accounts) if accounts.len() == 1 && accounts[0].id == "other")) { break; }
        assert!(Instant::now() < deadline, "saved account was not removed");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    backend.shutdown();
    let manager = spotcore::AccountManager::new(paths).unwrap();
    let accounts = manager.list().await.unwrap();
    assert_eq!(accounts.len(), 1);
    assert_eq!(accounts[0].canonical_username, "other");
    drop(manager);
    std::fs::remove_dir_all(root).unwrap();
}

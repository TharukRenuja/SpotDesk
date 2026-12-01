//! Playback commands mapped onto the SDK facade.
use std::time::Duration;

fn web_queue_device(devices: &[spotcore::web::Device]) -> Result<&str, spotcore::Error> {
    let mut local = devices.iter().filter(|device| device.local);
    let device = local.next().ok_or_else(|| {
        spotcore::Error::Backend(
            "The Web playback device is not visible yet. Retry the queue change.".into(),
        )
    })?;
    if local.next().is_some() || device.id.is_empty() {
        return Err(spotcore::Error::Backend(
            "The Web playback device could not be identified uniquely.".into(),
        ));
    }
    Ok(&device.id)
}
fn selected_uris<'a>(
    uris: &'a [String],
    index: Option<u32>,
    uri: Option<&str>,
) -> Result<&'a [String], spotcore::Error> {
    let index = if let Some(index) = index {
        index as usize
    } else if let Some(uri) = uri {
        uris.iter()
            .position(|item| item == uri)
            .ok_or(spotcore::Error::InvalidInput(
                "selected track is not in the list",
            ))?
    } else {
        0
    };
    uris.get(index..)
        .filter(|items| !items.is_empty())
        .ok_or(spotcore::Error::InvalidInput(
            "selected track index is out of range",
        ))
}

fn spoken_item<'a>(
    context: Option<&'a str>,
    uris: &'a [String],
    offset: Option<&'a str>,
    index: Option<u32>,
) -> Result<Option<&'a str>, spotcore::Error> {
    let spoken = |uri: &str| {
        uri.strip_prefix("spotify:episode:")
            .or_else(|| uri.strip_prefix("spotify:chapter:"))
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric()))
    };
    if !uris.is_empty() {
        let selected = selected_uris(uris, index, offset)?;
        return Ok((uris.len() == 1 && spoken(&selected[0])).then(|| selected[0].as_str()));
    }
    Ok(offset
        .filter(|uri| spoken(uri))
        .or_else(|| context.filter(|uri| spoken(uri))))
}

fn selected_item<'a>(
    context: Option<&'a str>,
    uris: &'a [String],
    offset: Option<&'a str>,
    index: Option<u32>,
) -> Result<Option<&'a str>, spotcore::Error> {
    if !uris.is_empty() {
        return Ok(selected_uris(uris, index, offset)?
            .first()
            .map(String::as_str));
    }
    Ok(offset.or_else(|| context.filter(|uri| uri.starts_with("spotify:audiobook:"))))
}

async fn audiobook_selection(
    client: &spotcore::Api,
    uri: Option<&str>,
) -> Result<Option<String>, spotcore::Error> {
    let Some(uri) =
        uri.filter(|uri| matches!(crate::util::uri_kind(uri), Some("show" | "audiobook")))
    else {
        return Ok(None);
    };
    let item = client.podcasts().show(uri).await?;
    Ok(item.metadata().audiobook.then_some(item.uri))
}

async fn play_spoken(
    client: &mut spotcore::SpotCore,
    device: Option<&str>,
    uri: &str,
    position: Duration,
) -> Result<(), spotcore::Error> {
    client.play_spoken(uri, position, device).await
}

async fn execute_on_player(
    sdk: &mut spotcore::SpotCore,
    command: spotcore::Command,
) -> Result<(), spotcore::Error> {
    if sdk.playback_mode() == spotcore::PlaybackMode::Native {
        // Native context replacement and playback modes must target the receiver, not the services browser.
        let device = sdk
            .local_device()
            .await?
            .ok_or(spotcore::Error::Disconnected)?;
        sdk.execute_on(&device.id, command).await
    } else {
        match command {
            spotcore::Command::SetShuffleMode(spotcore::ShuffleMode::Off) => {
                sdk.set_shuffle(false).await
            }
            spotcore::Command::SetShuffleMode(spotcore::ShuffleMode::On) => {
                sdk.set_shuffle(true).await
            }
            command => sdk.execute(command).await,
        }
    }
}

pub async fn dispatch_player_command(
    spotcore: &mut spotcore::SpotCore,
    command: &crate::player::PlayerCommand,
) -> Result<(), spotcore::Error> {
    match command {
        crate::player::PlayerCommand::Toggle => spotcore.toggle().await,
        crate::player::PlayerCommand::SetPlaying(true) => spotcore.resume().await,
        crate::player::PlayerCommand::SetPlaying(false) => spotcore.pause().await,
        crate::player::PlayerCommand::Next => spotcore.next().await,
        crate::player::PlayerCommand::PlayQueueItem { index, uri, device } => {
            let queue = spotcore.api.queues().snapshot().await?;
            if let Some(expected) = device
                && queue
                    .scope
                    .as_ref()
                    .is_none_or(|scope| &scope.receiver != expected)
            {
                return Err(spotcore::Error::InvalidInput(
                    "queue receiver changed; refresh before selecting an item",
                ));
            }
            let item = queue.item_at(*index, uri)?;
            spotcore.api.queues().skip_to(&queue, &item).await
        }
        crate::player::PlayerCommand::Previous => spotcore.previous().await,
        crate::player::PlayerCommand::Seek(pos) => {
            spotcore.seek(Duration::from_millis(*pos as u64)).await
        }
        crate::player::PlayerCommand::VolumePreview(_) => Ok(()),
        crate::player::PlayerCommand::Volume(vol) => {
            execute_on_player(
                spotcore,
                spotcore::Command::SetVolume(*vol as f64 / 65535.0),
            )
            .await
        }
        crate::player::PlayerCommand::SetShuffle { shuffle, smart, .. } => {
            let mode = if *smart {
                spotcore::ShuffleMode::Smart
            } else if *shuffle {
                spotcore::ShuffleMode::On
            } else {
                spotcore::ShuffleMode::Off
            };
            execute_on_player(spotcore, spotcore::Command::SetShuffleMode(mode)).await
        }
        crate::player::PlayerCommand::SetRepeat { mode, .. }
        | crate::player::PlayerCommand::Repeat(mode) => {
            let mode = match mode {
                crate::player::RepeatMode::Off => spotcore::RepeatMode::Off,
                crate::player::RepeatMode::Context => spotcore::RepeatMode::Context,
                crate::player::RepeatMode::Track => spotcore::RepeatMode::Track,
            };
            execute_on_player(spotcore, spotcore::Command::SetRepeat(mode)).await
        }
        crate::player::PlayerCommand::SmartShuffle => {
            execute_on_player(
                spotcore,
                spotcore::Command::SetShuffleMode(spotcore::ShuffleMode::Smart),
            )
            .await
        }
        crate::player::PlayerCommand::Shuffle(shuffle) => {
            let mode = if *shuffle {
                spotcore::ShuffleMode::On
            } else {
                spotcore::ShuffleMode::Off
            };
            execute_on_player(spotcore, spotcore::Command::SetShuffleMode(mode)).await
        }
        crate::player::PlayerCommand::Load(spec) => {
            if let Some(uri) = audiobook_selection(
                &spotcore.api,
                selected_item(
                    spec.context_uri.as_deref(),
                    &spec.uris,
                    spec.offset_uri.as_deref(),
                    spec.offset_index,
                )?,
            )
            .await?
            {
                return spotcore
                    .play_audiobook(&uri, None, Duration::ZERO, None)
                    .await;
            }

            if let Some(uri) = spoken_item(
                spec.context_uri.as_deref(),
                &spec.uris,
                spec.offset_uri.as_deref(),
                spec.offset_index,
            )? {
                return play_spoken(
                    spotcore,
                    None,
                    uri,
                    Duration::from_millis(u64::from(spec.position_ms)),
                )
                .await;
            }
            if !spec.uris.is_empty() {
                let uris =
                    selected_uris(&spec.uris, spec.offset_index, spec.offset_uri.as_deref())?;
                spotcore
                    .play_items(
                        spec.context_uri.as_deref(),
                        uris,
                        Duration::from_millis(u64::from(spec.position_ms)),
                    )
                    .await?;
            } else if let Some(ctx) = &spec.context_uri {
                let pos = if spec.position_ms > 0 {
                    Some(Duration::from_millis(spec.position_ms as u64))
                } else {
                    None
                };
                execute_on_player(
                    spotcore,
                    spotcore::Command::PlayContext {
                        uri: ctx.clone(),
                        track: spec.offset_uri.clone(),
                        index: spec.offset_index,
                        position: pos,
                    },
                )
                .await?;
            } else {
                return Err(spotcore::Error::InvalidInput("empty playback request"));
            }
            let shuffle_result = match spec.shuffle {
                Some(shuffle) => {
                    execute_on_player(
                        spotcore,
                        spotcore::Command::SetShuffleMode(if shuffle {
                            spotcore::ShuffleMode::On
                        } else {
                            spotcore::ShuffleMode::Off
                        }),
                    )
                    .await
                }
                None => Ok(()),
            };
            let repeat_result = match spec.repeat {
                Some(repeat) => {
                    execute_on_player(
                        spotcore,
                        spotcore::Command::SetRepeat(match repeat {
                            crate::player::RepeatMode::Off => spotcore::RepeatMode::Off,
                            crate::player::RepeatMode::Context => spotcore::RepeatMode::Context,
                            crate::player::RepeatMode::Track => spotcore::RepeatMode::Track,
                        }),
                    )
                    .await
                }
                None => Ok(()),
            };
            shuffle_result.and(repeat_result).map_err(|error| {
                spotcore::Error::Backend(format!(
                    "Playback started, but a playback setting could not be applied: {error}"
                ))
            })
        }
        crate::player::PlayerCommand::Transfer => spotcore.devices().pull_here().await.map(|_| ()),
        crate::player::PlayerCommand::ReplaceQueue(uris) => {
            let id = if spotcore.playback_mode() == spotcore::PlaybackMode::Web
                && spotcore.api.browser().is_ok()
            {
                // Web pushes need not contain a device ID; resolve this receiver, not another active device.
                web_queue_device(&spotcore.devices().list().await?)?.to_owned()
            } else {
                spotcore
                    .player
                    .state()
                    .and_then(|state| state.device_id.clone())
                    .ok_or(spotcore::Error::Disconnected)?
            };
            spotcore.devices().replace_queued(&id, uris).await
        }
        crate::player::PlayerCommand::ClearQueue => spotcore.clear_queue().await,
        crate::player::PlayerCommand::AddToQueue(uri) => {
            spotcore.add_to_queue(vec![uri.clone()]).await
        }
    }
}
pub(super) async fn dispatch_play_request(
    client: &mut spotcore::SpotCore,
    device: Option<&str>,
    play: &crate::api::PlayRequest,
) -> Result<(), spotcore::Error> {
    if let Some(uri) = audiobook_selection(
        &client.api,
        selected_item(
            play.context_uri.as_deref(),
            &play.uris,
            play.offset_uri.as_deref(),
            play.offset_position,
        )?,
    )
    .await?
    {
        return client
            .play_audiobook(&uri, None, Duration::ZERO, device)
            .await;
    }
    if let Some(uri) = spoken_item(
        play.context_uri.as_deref(),
        &play.uris,
        play.offset_uri.as_deref(),
        play.offset_position,
    )? {
        return play_spoken(
            client,
            device,
            uri,
            Duration::from_millis(u64::from(play.position_ms)),
        )
        .await;
    }
    if !play.uris.is_empty() {
        let uris = selected_uris(&play.uris, play.offset_position, play.offset_uri.as_deref())?;
        let position = Duration::from_millis(u64::from(play.position_ms));
        return match device {
            Some(device) => {
                client
                    .api
                    .devices()
                    .play_items(Some(device), play.context_uri.as_deref(), uris, position)
                    .await
            }
            None => {
                client
                    .play_items(play.context_uri.as_deref(), uris, position)
                    .await
            }
        };
    }
    let uri = play
        .context_uri
        .as_ref()
        .ok_or(spotcore::Error::InvalidInput("empty playback request"))?;
    let command = spotcore::Command::PlayContext {
        uri: uri.clone(),
        track: play.offset_uri.clone(),
        index: play.offset_position,
        position: Some(Duration::from_millis(u64::from(play.position_ms))),
    };
    match device {
        Some(id) => client.execute_on(id, command).await,
        None => execute_on_player(client, command).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn book_selection_does_not_add_metadata_reads_to_podcast_context_playback() {
        assert_eq!(
            selected_item(Some("spotify:show:podcast"), &[], None, None).unwrap(),
            None
        );
        assert_eq!(
            selected_item(
                Some("spotify:show:book"),
                &[],
                Some("spotify:show:book"),
                None
            )
            .unwrap(),
            Some("spotify:show:book")
        );
    }
    #[test]
    fn spoken_selection_uses_the_episode_instead_of_its_parent_context() {
        for context in ["spotify:show:show", "spotify:audiobook:book"] {
            assert_eq!(
                spoken_item(Some(context), &[], Some("spotify:episode:chosen"), None).unwrap(),
                Some("spotify:episode:chosen")
            );
        }
        assert_eq!(
            spoken_item(Some("spotify:chapter:chosen"), &[], None, None).unwrap(),
            Some("spotify:chapter:chosen")
        );
        let items = vec!["spotify:episode:chosen".into()];
        assert_eq!(
            spoken_item(None, &items, None, Some(0)).unwrap(),
            Some("spotify:episode:chosen")
        );
    }

    #[test]
    fn music_and_multi_item_lists_keep_their_context_playback_path() {
        assert!(
            spoken_item(
                Some("spotify:playlist:music"),
                &[],
                Some("spotify:track:chosen"),
                None
            )
            .unwrap()
            .is_none()
        );
        let items = vec![
            "spotify:episode:first".into(),
            "spotify:episode:second".into(),
        ];
        assert!(spoken_item(None, &items, None, Some(0)).unwrap().is_none());
        assert!(spoken_item(None, &items, None, Some(1)).unwrap().is_none());
        assert!(spoken_item(None, &items, None, Some(3)).is_err());
        for invalid in ["spotify:episode:", "spotify:chapter:bad/uri"] {
            assert!(
                spoken_item(Some(invalid), &[], None, None)
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    fn web_queue_uses_its_receiver_without_a_cached_player_device_id() {
        let device = |id: &str, local, active| spotcore::web::Device {
            id: id.into(),
            name: "SpotDesk".into(),
            kind: "computer".into(),
            local,
            active,
            volume: None,
            lossless_supported: false,
            lossless_eligible: false,
            restricted: false,
            supports_volume: true,
            raw: Default::default(),
        };
        let local = device("web", true, false);
        let remote = device("phone", false, true);
        assert_eq!(
            web_queue_device(&[remote.clone(), local.clone()]).unwrap(),
            "web"
        );
        assert!(web_queue_device(&[remote]).is_err());
        assert!(web_queue_device(&[local, device("other-web", true, true)]).is_err());
        assert!(web_queue_device(&[device("", true, true)]).is_err());
    }
    #[test]
    fn plain_lists_start_at_selected_occurrence_and_preserve_the_tail() {
        let uris = vec![
            "first".into(),
            "same".into(),
            "middle".into(),
            "same".into(),
            "last".into(),
        ];
        assert_eq!(
            selected_uris(&uris, Some(3), Some("same")).unwrap(),
            &uris[3..]
        );
        assert_eq!(
            selected_uris(&uris, None, Some("middle")).unwrap(),
            &uris[2..]
        );
        assert!(selected_uris(&uris, Some(5), None).is_err());
        assert!(selected_uris(&uris, None, Some("absent")).is_err());
    }
}

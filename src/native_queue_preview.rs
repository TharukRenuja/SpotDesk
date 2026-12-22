//! A display-only lookahead from the locally owned Soloist receiver.

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::{
    net::{IpAddr, SocketAddr},
    path::Path,
    time::Duration,
};
use tokio_tungstenite::{
    connect_async_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    pub account: String,
    pub receiver: String,
    pub track: String,
    pub track_sequence: u64,
    pub generation: u64,
}

#[derive(Debug)]
pub struct Row {
    pub name: String,
    pub manual: bool,
}

#[derive(Debug)]
pub struct Preview {
    pub rows: Vec<Row>,
}

const LIMIT: usize = 10;

async fn endpoint(data: &Path) -> Option<SocketAddr> {
    let ip: IpAddr = tokio::fs::read_to_string(data.join("ws.addr"))
        .await
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let port: u16 = tokio::fs::read_to_string(data.join("ws.port"))
        .await
        .ok()?
        .trim()
        .parse()
        .ok()?;
    (ip.is_loopback() && port != 0).then(|| SocketAddr::new(ip, port))
}

fn rows(event: &Value) -> Option<Preview> {
    let rows = event["upcoming"]
        .as_array()?
        .iter()
        .take(LIMIT)
        .filter_map(|row| {
            let item = &row["item"];
            let uri = item["uri"].as_str()?;
            if !matches!(
                crate::util::uri_kind(uri),
                Some("track" | "episode" | "chapter")
            ) {
                return None;
            }
            let name = item
                .pointer("/decorations/identity/name")
                .and_then(Value::as_str)
                .filter(|name| !name.trim().is_empty())
                .unwrap_or(uri);
            Some(Row {
                name: name.to_owned(),
                manual: row["source"] == "queue",
            })
        })
        .collect();
    Some(Preview { rows })
}

pub async fn read(data: &Path, track: &str) -> Option<Preview> {
    tokio::time::timeout(Duration::from_secs(2), read_socket(data, track))
        .await
        .ok()
        .flatten()
}

async fn read_socket(data: &Path, track: &str) -> Option<Preview> {
    let address = endpoint(data).await?;
    let limits = WebSocketConfig::default().max_message_size(Some(1024 * 1024));
    let (mut socket, _) = connect_async_with_config(format!("ws://{address}"), Some(limits), false)
        .await
        .ok()?;
    let mut active = false;
    let mut requested = false;
    let mut preview = None;
    while let Some(Ok(message)) = socket.next().await {
        let Message::Text(text) = message else {
            continue;
        };
        let event: Value = serde_json::from_str(text.as_str()).ok()?;
        match event["type"].as_str()? {
            "auth_state" => {
                active = event["logged_in"] == true && event["is_active"] == true;
                if !active {
                    return None;
                }
            }
            "playback_state" => {
                if !active
                    || event["is_active"] == false
                    || event["item"]["uri"].as_str() != Some(track)
                {
                    return None;
                }
                if preview.is_some() {
                    return preview;
                }
                if !requested {
                    socket
                        .send(Message::Text(
                            json!({"type":"command","command":"get_queue","limit":LIMIT})
                                .to_string()
                                .into(),
                        ))
                        .await
                        .ok()?;
                    requested = true;
                }
            }
            "queue_changed" if requested && preview.is_none() => {
                preview = Some(rows(&event)?);
                socket
                    .send(Message::Text(
                        json!({"type":"command","command":"get_state"})
                            .to_string()
                            .into(),
                    ))
                    .await
                    .ok()?;
            }
            "track_changed" if event["item"]["uri"].as_str() != Some(track) => return None,
            "device_changed" if event["is_active"] == false => return None,
            "error" => return None,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn local_preview_requires_the_same_track_after_the_queue_read() {
        for changes_track in [false, true] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let folder = std::env::temp_dir().join(format!(
                "spotdesk-native-queue-{}-{changes_track}",
                std::process::id()
            ));
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("ws.addr"), "127.0.0.1").unwrap();
            std::fs::write(
                folder.join("ws.port"),
                listener.local_addr().unwrap().port().to_string(),
            )
            .unwrap();
            let server = tokio::spawn(async move {
                let (stream, _) = listener.accept().await.unwrap();
                let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
                let signed_in = json!({"type":"auth_state","logged_in":true,"is_active":true});
                let playing =
                    |uri| json!({"type":"playback_state","is_active":true,"item":{"uri":uri}});
                for event in [signed_in, playing("spotify:track:current")] {
                    socket
                        .send(Message::Text(event.to_string().into()))
                        .await
                        .unwrap();
                }
                let request = socket.next().await.unwrap().unwrap().into_text().unwrap();
                assert_eq!(
                    serde_json::from_str::<Value>(&request).unwrap()["command"],
                    "get_queue"
                );
                socket.send(Message::Text(json!({
                    "type":"queue_changed",
                    "upcoming":[
                        {"source":"queue","item":{"uri":"spotify:track:same","decorations":{"identity":{"name":"First"}}}},
                        {"source":"context","item":{"uri":"spotify:track:same","decorations":{"identity":{"name":"First"}}}}
                    ]
                }).to_string().into())).await.unwrap();
                let request = socket.next().await.unwrap().unwrap().into_text().unwrap();
                assert_eq!(
                    serde_json::from_str::<Value>(&request).unwrap()["command"],
                    "get_state"
                );
                let track = if changes_track {
                    "spotify:track:other"
                } else {
                    "spotify:track:current"
                };
                socket
                    .send(Message::Text(playing(track).to_string().into()))
                    .await
                    .unwrap();
            });
            let preview = read(&folder, "spotify:track:current").await;
            server.await.unwrap();
            std::fs::remove_dir_all(folder).unwrap();
            if changes_track {
                assert!(preview.is_none());
            } else {
                let preview = preview.unwrap();
                assert_eq!(preview.rows.len(), 2, "preserve repeated tracks");
                assert!(preview.rows[0].manual);
                assert!(!preview.rows[1].manual);
            }
        }
    }
}

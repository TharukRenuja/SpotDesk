//! Sleeves' published wall, decoded away from the UI and Spotify playback.
use std::path::{Path, PathBuf};
mod decoder;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use zvidlib_core::codec::CancellationToken;

const POSTER_URL: &str = "https://tharukrenuja.github.io/sleeves/wall.jpg";
pub(crate) const VIDEO_URL: &str = "https://tharukrenuja.github.io/sleeves/720p/vp9/wall.webm";
pub(crate) const SIZE: [usize; 2] = [1280, 720];
const FRAME_BYTES: usize = SIZE[0] * SIZE[1] * 4;
const MAX_DOWNLOAD: usize = 64 * 1024 * 1024;
const MAX_POSTER: usize = 4 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct Update {
    pub(crate) poster: Option<Vec<u8>>,
    pub(crate) video: Option<Vec<u8>>,
}

fn day(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86_400
}

struct State {
    started: bool,
    stopped: bool,
    active_until: Instant,
    animate: bool,
    poster: Option<Vec<u8>>,
    frame: Option<Vec<u8>>,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    cancellation: CancellationToken,
}

pub(crate) struct Wall {
    shared: Arc<Shared>,
    http: crate::http::Http,
    runtime: tokio::runtime::Handle,
    cache: PathBuf,
    waker: crate::backend::Waker,
}

impl Wall {
    pub(crate) fn new(
        http: crate::http::Http,
        runtime: tokio::runtime::Handle,
        cache: PathBuf,
        waker: crate::backend::Waker,
    ) -> Self {
        Self {
            shared: Arc::new(Shared {
                state: Mutex::new(State {
                    started: false,
                    stopped: false,
                    active_until: Instant::now(),
                    animate: false,
                    poster: None,
                    frame: None,
                }),
                wake: Condvar::new(),
                cancellation: CancellationToken::new(),
            }),
            http,
            runtime,
            cache,
            waker,
        }
    }

    /// Called only while onboarding is visible; reduced motion still loads the poster.
    pub(crate) fn frame(&self, animate: bool) -> Update {
        let mut state = self.shared.state.lock().unwrap_or_else(|p| p.into_inner());
        if state.stopped {
            return Update::default();
        }
        state.active_until = Instant::now() + Duration::from_millis(300);
        state.animate = animate;
        if !state.started {
            state.started = true;
            let shared = self.shared.clone();
            let http = self.http.clone();
            let cache = self.cache.clone();
            let waker = self.waker.clone();
            self.runtime.spawn(run(http, cache, shared, waker));
        }
        self.shared.wake.notify_one();
        Update {
            poster: state.poster.take(),
            video: state.frame.take(),
        }
    }

    pub(crate) fn stop(&self) {
        let mut state = self.shared.state.lock().unwrap_or_else(|p| p.into_inner());
        state.stopped = true;
        state.frame = None;
        self.shared.cancellation.cancel();
        self.shared.wake.notify_all();
    }
}

impl Drop for Wall {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn publish_poster(path: PathBuf, shared: &Shared, waker: &crate::backend::Waker) {
    if let Ok(Ok(bytes)) = tokio::task::spawn_blocking(move || {
        let length = std::fs::metadata(&path)?.len();
        if length == 0 || length > MAX_POSTER as u64 {
            return Err(std::io::Error::other("invalid poster size"));
        }
        std::fs::read(path)
    })
    .await
        && bytes.starts_with(&[0xff, 0xd8])
    {
        shared
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .poster = Some(bytes);
        waker.wake();
    }
}

async fn run(
    http: crate::http::Http,
    cache: PathBuf,
    shared: Arc<Shared>,
    waker: crate::backend::Waker,
) {
    let poster = cache.with_file_name("wall.jpg");
    publish_poster(poster.clone(), &shared, &waker).await;
    loop {
        if shared
            .state
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .stopped
        {
            return;
        }
        let today = day(SystemTime::now());
        match cached_asset(&http, poster.clone(), POSTER_URL, MAX_POSTER, &[0xff, 0xd8]).await {
            Ok(path) => publish_poster(path, &shared, &waker).await,
            Err(error) => log::debug!("Sleeves poster unavailable: {error}"),
        }
        let video = cached_asset(
            &http,
            cache.clone(),
            VIDEO_URL,
            MAX_DOWNLOAD,
            &[0x1a, 0x45, 0xdf, 0xa3],
        )
        .await;
        let worker = shared.clone();
        let wake = waker.clone();
        let result = tokio::task::spawn_blocking(move || {
            let result = video.and_then(|path| {
                loop {
                    decode(&path, worker.clone(), wake.clone(), today)?;
                    let state = worker.state.lock().unwrap_or_else(|p| p.into_inner());
                    if state.stopped || day(SystemTime::now()) != today {
                        break Ok(());
                    }
                    // decode released its resources on pause; wait for visibility before reopening.
                }
            });
            if let Err(error) = result
                && !worker
                    .state
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .stopped
            {
                log::warn!("Sleeves video unavailable: {error}");
            }
            // Do not spin on failed downloads or invalid media.
            wait_until_refresh(&worker, today);
        })
        .await;
        if let Err(error) = result {
            log::warn!("Sleeves video worker failed: {error}");
            return;
        }
    }
}

fn wait_until_refresh(shared: &Shared, today: u64) {
    let mut state = shared.state.lock().unwrap_or_else(|p| p.into_inner());
    while !state.stopped && day(SystemTime::now()) == today {
        state = shared.wake.wait(state).unwrap_or_else(|p| p.into_inner());
    }
}

async fn cached_asset(
    http: &crate::http::Http,
    cache: PathBuf,
    url: &str,
    limit: usize,
    signature: &[u8],
) -> Result<PathBuf, String> {
    let existing = cache.clone();
    let metadata = tokio::task::spawn_blocking(move || std::fs::metadata(existing).ok())
        .await
        .map_err(|e| e.to_string())?;
    let usable = metadata
        .as_ref()
        .is_some_and(|m| m.is_file() && m.len() > 0 && m.len() <= limit as u64);
    if usable
        && metadata
            .and_then(|m| m.modified().ok())
            .is_some_and(|modified| day(modified) == day(SystemTime::now()))
    {
        return Ok(cache);
    }
    let downloaded = async {
        let mut response = http
            .client()?
            .get(url)
            .header(reqwest::header::CACHE_CONTROL, "no-cache")
            .timeout(Duration::from_secs(90))
            .send()
            .await
            .map_err(|e| e.without_url().to_string())?
            .error_for_status()
            .map_err(|e| e.without_url().to_string())?;
        if response
            .content_length()
            .is_some_and(|length| length > limit as u64)
        {
            return Err("wall asset exceeds download limit".into());
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| e.without_url().to_string())?
        {
            if bytes.len().saturating_add(chunk.len()) > limit {
                return Err("wall asset exceeds download limit".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        if !bytes.starts_with(signature) {
            return Err("wall asset has an unexpected format".into());
        }
        let target = cache.clone();
        tokio::task::spawn_blocking(move || {
            let parent = target.parent().ok_or("wall cache has no directory")?;
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            fastframe_file::write(&target, bytes).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }
    .await;
    match downloaded {
        Ok(()) => Ok(cache),
        Err(_) if usable => Ok(cache),
        Err(error) => Err(error),
    }
}

fn wait_for_animation(shared: &Shared, today: u64) -> bool {
    let mut state = shared.state.lock().unwrap_or_else(|p| p.into_inner());
    while !state.stopped
        && day(SystemTime::now()) == today
        && (!state.animate || Instant::now() > state.active_until)
    {
        state = shared.wake.wait(state).unwrap_or_else(|p| p.into_inner());
    }
    !state.stopped && day(SystemTime::now()) == today
}

fn decode(
    path: &Path,
    shared: Arc<Shared>,
    waker: crate::backend::Waker,
    today: u64,
) -> Result<(), String> {
    if !wait_for_animation(&shared, today) {
        return Ok(());
    }
    let mut decoder = decoder::Decoder::open(path)?;
    loop {
        let state = shared.state.lock().unwrap_or_else(|p| p.into_inner());
        if state.stopped
            || !state.animate
            || Instant::now() > state.active_until
            || day(SystemTime::now()) != today
        {
            break;
        }
        drop(state);
        let started = Instant::now();
        let (frame, duration) = match decoder.next(&shared.cancellation) {
            Ok(frame) => frame,
            Err(_) if shared.cancellation.is_canceled() => break,
            Err(error) => return Err(error),
        };
        let mut state = shared.state.lock().unwrap_or_else(|p| p.into_inner());
        if state.stopped || day(SystemTime::now()) != today {
            break;
        }
        if !state.animate || Instant::now() > state.active_until {
            continue;
        }
        state.frame = Some(frame);
        drop(state);
        waker.wake();
        // Notifications may wake the worker early; the media timestamp still owns pacing.
        let deadline = started + duration;
        let mut state = shared.state.lock().unwrap_or_else(|p| p.into_inner());
        while !state.stopped && state.animate && Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            state = shared
                .wake
                .wait_timeout(state, remaining)
                .unwrap_or_else(|p| p.into_inner())
                .0;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[tokio::test]
    async fn daily_cache_refreshes_but_preserves_the_last_asset_offline() {
        let directory =
            std::env::temp_dir().join(format!("spotdesk-sleeves-test-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let cache = directory.join("wall.webm");
        std::fs::write(&cache, b"old wall").unwrap();
        let yesterday = SystemTime::now() - Duration::from_secs(86_400);
        std::fs::File::options()
            .write(true)
            .open(&cache)
            .unwrap()
            .set_modified(yesterday)
            .unwrap();
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/wall.webm", server.local_addr().unwrap());
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = server.accept().unwrap();
            let mut request = [0; 4096];
            assert!(stream.read(&mut request).unwrap() > 0);
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nnew wall",
                )
                .unwrap();
        });
        let http = crate::http::Http::new(reqwest::Client::new());
        cached_asset(&http, cache.clone(), &url, 64, b"new")
            .await
            .unwrap();
        worker.join().unwrap();
        assert_eq!(std::fs::read(&cache).unwrap(), b"new wall");
        // The server has gone; today's cache must not need a connection.
        cached_asset(&http, cache.clone(), &url, 64, b"new")
            .await
            .unwrap();
        std::fs::File::options()
            .write(true)
            .open(&cache)
            .unwrap()
            .set_modified(yesterday)
            .unwrap();
        cached_asset(&http, cache.clone(), &url, 64, b"new")
            .await
            .unwrap();
        assert_eq!(std::fs::read(&cache).unwrap(), b"new wall");
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn hidden_onboarding_releases_the_decoder_without_waiting_for_app_exit() {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                started: true,
                stopped: false,
                active_until: Instant::now() + Duration::from_secs(30),
                animate: true,
                poster: None,
                frame: None,
            }),
            wake: Condvar::new(),
            cancellation: CancellationToken::new(),
        });
        let (done, result) = std::sync::mpsc::channel();
        let worker_shared = shared.clone();
        let worker = std::thread::spawn(move || {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wall-vp9.webm");
            let _ = done.send(decode(
                &path,
                worker_shared,
                crate::backend::Waker::default(),
                day(SystemTime::now()),
            ));
        });
        // Hide only after a decoded frame proves the worker owns a live decoder.
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut rendered = false;
        let mut finished = None;
        while Instant::now() < deadline {
            {
                let mut state = shared.state.lock().unwrap();
                if state.frame.is_some() {
                    state.active_until = Instant::now() - Duration::from_secs(1);
                    rendered = true;
                    shared.wake.notify_all();
                    break;
                }
                state.active_until = Instant::now() + Duration::from_secs(30);
                shared.wake.notify_one();
            }
            match result.recv_timeout(Duration::from_millis(10)) {
                Ok(result) => {
                    finished = Some(result);
                    break;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(error) => panic!("decoder worker disconnected: {error}"),
            }
        }
        if rendered {
            // Includes one in-flight native frame and VideoToolbox teardown on
            // a shared runner; the visibility lease itself is already expired.
            finished = result.recv_timeout(Duration::from_secs(30)).ok();
        }
        // Release a waiting worker even if an assertion below fails.
        shared.state.lock().unwrap().stopped = true;
        shared.cancellation.cancel();
        shared.wake.notify_all();
        assert!(rendered, "decoder produced no frame: {finished:?}");
        assert!(
            finished
                .expect("decoder remained alive after visibility expired")
                .is_ok()
        );
        worker.join().unwrap();
    }

    #[test]
    fn stopping_releases_a_paused_decoder_without_launching_it() {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                started: true,
                stopped: false,
                active_until: Instant::now(),
                animate: false,
                poster: None,
                frame: None,
            }),
            wake: Condvar::new(),
            cancellation: CancellationToken::new(),
        });
        let worker = shared.clone();
        let today = day(SystemTime::now());
        let worker = std::thread::spawn(move || {
            decode(
                Path::new("unused.webm"),
                worker,
                crate::backend::Waker::default(),
                today,
            )
        });
        shared.state.lock().unwrap().stopped = true;
        shared.wake.notify_all();
        assert!(worker.join().unwrap().is_ok());
        assert!(shared.state.lock().unwrap().frame.is_none());
    }
}

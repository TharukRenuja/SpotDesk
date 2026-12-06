#[cfg(target_os = "macos")]
#[path = "decoder/macos.rs"]
mod macos;
use std::{path::Path, time::Duration};
use zvidlib_container::track::Track;
use zvidlib_container::{
    track::TrackSampleProvider,
    webm_demux::{WebmDemuxer, WebmDemuxerOptions},
};
use zvidlib_core::{
    api::Limits,
    codec::{
        CancellationToken, CodecProfile, ExactFrameReader, HardwarePreference, TrackKind,
        VideoDecoderConfig,
    },
    io::FileSource,
    media::{Codec, ColorRange, PixelFormat},
    timeline::FrameIndex,
};

/// Owns a native/platform decoder or the integrated VP9 software fallback.
/// Compressed samples are read on demand; only one converted frame is cached.
pub(super) struct Decoder {
    reader: ExactFrameReader,
    durations: Vec<Duration>,
    next: usize,
    track: Track,
    source: FileSource,
    limits: Limits,
    retried_in_software: bool,
}

impl Decoder {
    pub(super) fn open(path: &Path) -> Result<Self, String> {
        Self::open_with_software(path, false)
    }

    fn open_with_software(path: &Path, software_only: bool) -> Result<Self, String> {
        let size = std::fs::metadata(path)
            .map_err(|error| error.to_string())?
            .len();
        if size == 0 || size > super::MAX_DOWNLOAD as u64 {
            return Err("wall video exceeds the size limit".into());
        }
        let limits = Limits {
            max_width: super::SIZE[0] as u32,
            max_height: super::SIZE[1] as u32,
            max_tracks: 4,
            max_allocation_bytes: super::MAX_DOWNLOAD as u64,
            max_cached_frames: 1,
            ..Limits::default()
        };
        let source = FileSource::open(path).map_err(|error| error.to_string())?;
        let movie = pollster::block_on(WebmDemuxer::open(
            &source,
            WebmDemuxerOptions {
                limits,
                max_element_bytes: super::MAX_DOWNLOAD as u64,
                max_elements: 1_000_000,
                max_samples_per_track: 9_000,
            },
        ))
        .map_err(|error| error.to_string())?;
        let track = movie
            .tracks
            .into_iter()
            .find(|track| track.kind == TrackKind::Video && track.codec == Codec::Vp9)
            .ok_or("wall video has no VP9 track")?;
        let dimensions = track.dimensions.ok_or("wall video has no dimensions")?;
        if dimensions.width as usize != super::SIZE[0]
            || dimensions.height as usize != super::SIZE[1]
        {
            return Err("wall video is not the expected 1280×720 size".into());
        }
        if track.timescale == 0 || track.presentation_order.is_empty() {
            return Err("wall video has no valid timing".into());
        }
        let durations = track
            .presentation_order
            .iter()
            .map(|&index| {
                let seconds = f64::from(
                    track
                        .samples
                        .get(index)
                        .ok_or("wall video has an invalid frame index")?
                        .duration,
                ) / f64::from(track.timescale);
                if !(0.001..=1.0).contains(&seconds) {
                    return Err("wall frame duration is outside limits");
                }
                Ok(Duration::from_secs_f64(seconds))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let reader = Self::reader(&track, source.clone(), limits, software_only)?;
        Ok(Self {
            reader,
            durations,
            next: 0,
            track,
            source,
            limits,
            retried_in_software: software_only || !cfg!(any(windows, target_os = "macos")),
        })
    }

    fn reader(
        track: &Track,
        source: FileSource,
        limits: Limits,
        software_only: bool,
    ) -> Result<ExactFrameReader, String> {
        let config = VideoDecoderConfig {
            codec: Codec::Vp9,
            profile: CodecProfile::Vp9Profile0,
            coded_dimensions: track.dimensions.ok_or("wall video has no dimensions")?,
            output_format: PixelFormat::Rgba8,
            color_range: ColorRange::Limited,
            hardware: if !software_only && cfg!(any(windows, target_os = "macos")) {
                HardwarePreference::Prefer
            } else {
                HardwarePreference::Avoid
            },
            configuration: track.decoder_config.clone(),
        };
        let provider =
            TrackSampleProvider::new(track.clone(), source).map_err(|error| error.to_string())?;
        #[cfg(any(windows, target_os = "macos"))]
        let factory = NativeOrSoftware;
        #[cfg(not(any(windows, target_os = "macos")))]
        let factory = zvidlib_vp9_decoder::native_vp9_video_decoder_factory();
        ExactFrameReader::from_provider(&factory, config, Box::new(provider), limits)
            .map_err(|error| error.to_string())
    }

    pub(super) fn next(
        &mut self,
        cancellation: &CancellationToken,
    ) -> Result<(Vec<u8>, Duration), String> {
        let frame = match self.reader.get(FrameIndex(self.next as u64), cancellation) {
            Ok(frame) => frame,
            Err(error) if !self.retried_in_software && !cancellation.is_canceled() => {
                let message = format!(
                    "Wall decoder failed at frame {}; retrying that frame with software only: {error}",
                    self.next,
                );
                log::warn!("{message}");
                #[cfg(test)]
                eprintln!("{message}");
                self.reader = Self::reader(&self.track, self.source.clone(), self.limits, true)?;
                self.retried_in_software = true;
                self.reader
                    .get(FrameIndex(self.next as u64), cancellation)
                    .map_err(|error| error.to_string())?
            }
            Err(error) => return Err(error.to_string()),
        };
        if frame.pixel_format != PixelFormat::Rgba8
            || frame.dimensions.width as usize != super::SIZE[0]
            || frame.dimensions.height as usize != super::SIZE[1]
        {
            return Err("wall decoder returned an unexpected frame format".into());
        }
        let plane = frame
            .planes
            .into_iter()
            .next()
            .ok_or("wall decoder returned no image plane")?;
        let row_bytes = super::SIZE[0] * 4;
        if plane.stride < row_bytes {
            return Err("wall decoder returned a short row".into());
        }
        if plane.stride == row_bytes && plane.data.len() == super::FRAME_BYTES {
            let duration = self.durations[self.next];
            self.next = (self.next + 1) % self.durations.len();
            return Ok((plane.data, duration));
        }
        let mut rgba = Vec::with_capacity(super::FRAME_BYTES);
        for row in 0..super::SIZE[1] {
            let start = row
                .checked_mul(plane.stride)
                .ok_or("wall frame stride overflow")?;
            rgba.extend_from_slice(
                plane
                    .data
                    .get(
                        start
                            ..start
                                .checked_add(row_bytes)
                                .ok_or("wall frame row overflow")?,
                    )
                    .ok_or("wall decoder returned a short frame")?,
            );
        }
        let duration = self.durations[self.next];
        self.next = (self.next + 1) % self.durations.len();
        Ok((rgba, duration))
    }
}

// The pinned library exposes Media Foundation separately from its generic factory.
// Avoid NVDEC: its path failed the real-wall and loop regressions on the test host.
#[cfg(any(windows, target_os = "macos"))]
struct NativeOrSoftware;

#[cfg(any(windows, target_os = "macos"))]
impl zvidlib_core::codec::VideoDecoderFactory for NativeOrSoftware {
    fn capability(&self, config: &VideoDecoderConfig) -> zvidlib_core::codec::CodecSupport {
        let mut software = config.clone();
        software.hardware = HardwarePreference::Avoid;
        zvidlib_vp9_decoder::native_vp9_video_decoder_factory().capability(&software)
    }

    fn create(
        &self,
        config: &VideoDecoderConfig,
        limits: &Limits,
    ) -> zvidlib_core::api::Result<Box<dyn zvidlib_core::codec::VideoDecoder>> {
        if config.hardware != HardwarePreference::Avoid {
            #[cfg(windows)]
            let native = zvidlib_hardware::windows_mf::create_vp9(config, limits);
            #[cfg(target_os = "macos")]
            let native = macos::create(config, limits);
            match native {
                Ok(decoder) => return Ok(decoder),
                Err(error) => {
                    log::debug!("Platform wall decoder unavailable; using software: {error}")
                }
            }
        }
        let mut software = config.clone();
        software.hardware = HardwarePreference::Avoid;
        zvidlib_vp9_decoder::native_vp9_video_decoder_factory().create(&software, limits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn software_frames(path: &Path) -> Vec<Vec<u8>> {
        let mut decoder = Decoder::open_with_software(path, true).unwrap();
        let token = CancellationToken::new();
        (0..decoder.durations.len())
            .map(|_| decoder.next(&token).unwrap().0)
            .collect()
    }

    #[test]
    fn integrated_decoder_reads_webm_loops_and_obeys_cancellation() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wall-vp9.webm");
        let mut decoder = Decoder::open(&path).unwrap();
        let reference = software_frames(&path);
        let token = CancellationToken::new();
        let (first, duration) = decoder.next(&token).unwrap();
        let first_software = decoder.retried_in_software;
        assert_eq!(first.len(), super::super::FRAME_BYTES);
        assert!((duration.as_secs_f64() - 1.0 / 15.0).abs() < 0.002);
        let (second, _) = decoder.next(&token).unwrap();
        assert_ne!(first, second, "successive VP9 pictures must be decoded");
        let (third, _) = decoder.next(&token).unwrap();
        let (looped, _) = decoder.next(&token).unwrap();
        // Native RGB conversion (or a switch to the software fallback) need
        // not be bit-identical across sessions. The loop must return the first
        // picture, rather than retain either later picture's reference state.
        fn distance(a: &[u8], b: &[u8]) -> u64 {
            assert_eq!(a.len(), b.len());
            a.iter()
                .zip(b)
                .map(|(a, b)| u64::from(a.abs_diff(*b)))
                .sum()
        }
        let first_distance = distance(&first, &looped);
        let second_distance = distance(&second, &looped);
        let third_distance = distance(&third, &looped);
        if decoder.retried_in_software {
            assert!(
                looped == reference[0],
                "software fallback must return exactly the first software picture"
            );
            if first_software {
                assert!(
                    first == looped,
                    "software looping must preserve exact pixels"
                );
            }
        } else {
            assert!(
                first_distance <= first.len() as u64 * 2
                    && first_distance < second_distance
                    && first_distance < third_distance,
                "native loop must return the first picture: distances first={first_distance}, second={second_distance}, third={third_distance}",
            );
        }
        token.cancel();
        decoder.retried_in_software = false;
        assert!(decoder.next(&token).is_err());
        assert!(
            !decoder.retried_in_software,
            "cancellation must not start another decoder"
        );
    }

    #[test]
    fn software_loop_restores_the_exact_first_picture() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wall-vp9.webm");
        let mut decoder = Decoder::open_with_software(&path, true).unwrap();
        let token = CancellationToken::new();
        let (first, _) = decoder.next(&token).unwrap();
        decoder.next(&token).unwrap();
        decoder.next(&token).unwrap();
        let (looped, _) = decoder.next(&token).unwrap();
        assert!(
            first == looped,
            "software loop must restore identical pixels"
        );
    }

    #[test]
    fn decoder_failure_retries_each_frame_and_loop_boundary_in_software() {
        use zvidlib_core::{
            api::{Error, ErrorKind},
            codec::{
                CodecSupport, DecodedVideoFrame, EncodedVideoSample, VideoDecoder,
                VideoDecoderFactory,
            },
        };
        struct Factory {
            fail_at: usize,
        }
        struct DifferentRgb {
            inner: Box<dyn VideoDecoder>,
            submissions: usize,
            fail_at: usize,
        }
        impl VideoDecoderFactory for Factory {
            fn capability(&self, config: &VideoDecoderConfig) -> CodecSupport {
                zvidlib_vp9_decoder::native_vp9_video_decoder_factory().capability(config)
            }
            fn create(
                &self,
                config: &VideoDecoderConfig,
                limits: &Limits,
            ) -> zvidlib_core::api::Result<Box<dyn VideoDecoder>> {
                let mut config = config.clone();
                config.hardware = HardwarePreference::Avoid;
                Ok(Box::new(DifferentRgb {
                    inner: zvidlib_vp9_decoder::native_vp9_video_decoder_factory()
                        .create(&config, limits)?,
                    submissions: 0,
                    fail_at: self.fail_at,
                }))
            }
        }
        impl VideoDecoder for DifferentRgb {
            fn submit(
                &mut self,
                sample: &EncodedVideoSample,
                token: &CancellationToken,
            ) -> zvidlib_core::api::Result<Vec<DecodedVideoFrame>> {
                let submission = self.submissions;
                self.submissions += 1;
                if submission == self.fail_at {
                    return Err(Error::new(
                        ErrorKind::Codec,
                        "simulated platform decode failure",
                    ));
                }
                let mut frames = self.inner.submit(sample, token)?;
                // Model a different native RGB conversion without changing frame identity.
                for frame in &mut frames {
                    for pixel in frame.frame.planes[0].data.as_chunks_mut::<4>().0 {
                        for channel in &mut pixel[..3] {
                            *channel /= 2;
                        }
                    }
                }
                Ok(frames)
            }
            fn drain(
                &mut self,
                token: &CancellationToken,
            ) -> zvidlib_core::api::Result<Vec<DecodedVideoFrame>> {
                self.inner.drain(token)
            }
            fn reset(&mut self) -> zvidlib_core::api::Result<()> {
                self.inner.reset()
            }
        }
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wall-vp9.webm");
        let reference = software_frames(&path);
        let token = CancellationToken::new();
        // Fail on every position in the initial pass and the following loop.
        for fail_at in 0..reference.len() * 2 {
            let mut decoder = Decoder::open_with_software(&path, true).unwrap();
            let config = VideoDecoderConfig {
                codec: Codec::Vp9,
                profile: CodecProfile::Vp9Profile0,
                coded_dimensions: decoder.track.dimensions.unwrap(),
                output_format: PixelFormat::Rgba8,
                color_range: ColorRange::Limited,
                hardware: HardwarePreference::Prefer,
                configuration: decoder.track.decoder_config.clone(),
            };
            decoder.reader = ExactFrameReader::from_provider(
                &Factory { fail_at },
                config,
                Box::new(
                    TrackSampleProvider::new(decoder.track.clone(), decoder.source.clone())
                        .unwrap(),
                ),
                decoder.limits,
            )
            .unwrap();
            decoder.retried_in_software = false;
            for step in 0..reference.len() * 3 {
                let frame = decoder.next(&token).unwrap().0;
                let expected = &reference[step % reference.len()];
                assert_eq!(decoder.retried_in_software, step >= fail_at);
                if step >= fail_at {
                    assert!(
                        frame == *expected,
                        "fallback at {fail_at}, step {step}: wrong software picture"
                    );
                } else {
                    assert!(
                        frame != *expected,
                        "the simulated native conversion must differ"
                    );
                }
                assert_eq!(decoder.next, (step + 1) % reference.len());
            }
        }
    }

    #[test]
    fn invalid_webm_is_rejected_before_decoding() {
        let path =
            std::env::temp_dir().join(format!("spotdesk-invalid-webm-{}", std::process::id()));
        std::fs::write(&path, b"not a WebM file").unwrap();
        assert!(Decoder::open(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    #[ignore = "explicit local wall asset required; never downloads or reads credentials"]
    fn published_wall_decodes_without_an_external_player() {
        let path = std::env::var_os("SPOTDESK_TEST_WALL")
            .expect("set SPOTDESK_TEST_WALL to the cached WebM");
        let mut decoder = Decoder::open(Path::new(&path)).unwrap();
        let token = CancellationToken::new();
        let started = std::time::Instant::now();
        let frames = decoder.durations.len() + 1;
        for _ in 0..frames {
            let (pixels, _) = decoder.next(&token).unwrap();
            assert_eq!(pixels.len(), super::super::FRAME_BYTES);
        }
        eprintln!(
            "Decoded {frames} wall frames, including a loop, in {:?}",
            started.elapsed()
        );
    }
}

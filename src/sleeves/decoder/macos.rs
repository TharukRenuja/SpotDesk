//! Direct CoreMedia/VideoToolbox integration; no Swift bridge or external player.
use std::{
    ffi::{c_char, c_void},
    ptr,
    sync::{Arc, Mutex},
};
use zvidlib_core::{
    api::{Error, ErrorKind, Limits, Result},
    codec::{
        CancellationToken, DecodedVideoFrame, EncodedVideoSample, VideoDecoder, VideoDecoderConfig,
    },
    media::{ColorRange, PixelFormat, Plane, VideoDimensions, VideoFrame},
};

use zvidlib_vp9_syntax::{ChunkInspector, chunk_frames};

type Ref = *const c_void;
const VP9: u32 = u32::from_be_bytes(*b"vp09");
const BGRA: u32 = u32::from_be_bytes(*b"BGRA");

#[repr(C)]
#[derive(Clone, Copy)]
struct Time {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}
#[repr(C)]
struct Timing {
    duration: Time,
    presentation: Time,
    decode: Time,
}
#[repr(C)]
struct Callback {
    output: unsafe extern "C" fn(*mut c_void, *mut c_void, i32, u32, Ref, Time, Time),
    context: *mut c_void,
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: Ref);
    fn CFStringCreateWithCString(allocator: Ref, string: *const c_char, encoding: u32) -> Ref;
    fn CFDataCreate(allocator: Ref, bytes: *const u8, length: isize) -> Ref;
    fn CFNumberCreate(allocator: Ref, kind: isize, value: *const c_void) -> Ref;
    fn CFDictionaryCreate(
        allocator: Ref,
        keys: *const Ref,
        values: *const Ref,
        count: isize,
        key_callbacks: Ref,
        value_callbacks: Ref,
    ) -> Ref;
    static kCFBooleanTrue: Ref;
    static kCFTypeDictionaryKeyCallBacks: [u8; 0];
    static kCFTypeDictionaryValueCallBacks: [u8; 0];
}
#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    static kCMFormatDescriptionExtension_SampleDescriptionExtensionAtoms: Ref;
    fn CMVideoFormatDescriptionCreate(
        allocator: Ref,
        codec: u32,
        width: i32,
        height: i32,
        extensions: Ref,
        output: *mut Ref,
    ) -> i32;
    fn CMBlockBufferCreateWithMemoryBlock(
        allocator: Ref,
        memory: *mut c_void,
        length: usize,
        block_allocator: Ref,
        custom_source: Ref,
        offset: usize,
        data_length: usize,
        flags: u32,
        output: *mut Ref,
    ) -> i32;
    fn CMBlockBufferReplaceDataBytes(
        source: *const c_void,
        block: Ref,
        offset: usize,
        length: usize,
    ) -> i32;
    fn CMSampleBufferCreateReady(
        allocator: Ref,
        block: Ref,
        format: Ref,
        samples: isize,
        timing_count: isize,
        timing: *const Timing,
        size_count: isize,
        sizes: *const usize,
        output: *mut Ref,
    ) -> i32;
}
#[link(name = "CoreVideo", kind = "framework")]
unsafe extern "C" {
    static kCVPixelBufferPixelFormatTypeKey: Ref;
    fn CVPixelBufferGetWidth(buffer: Ref) -> usize;
    fn CVPixelBufferGetHeight(buffer: Ref) -> usize;
    fn CVPixelBufferGetBytesPerRow(buffer: Ref) -> usize;
    fn CVPixelBufferGetDataSize(buffer: Ref) -> usize;
    fn CVPixelBufferGetPixelFormatType(buffer: Ref) -> u32;
    fn CVPixelBufferLockBaseAddress(buffer: Ref, flags: u64) -> i32;
    fn CVPixelBufferUnlockBaseAddress(buffer: Ref, flags: u64) -> i32;
    fn CVPixelBufferGetBaseAddress(buffer: Ref) -> *const u8;
}
#[link(name = "VideoToolbox", kind = "framework")]
unsafe extern "C" {
    static kVTVideoDecoderSpecification_EnableHardwareAcceleratedVideoDecoder: Ref;
    fn VTDecompressionSessionCreate(
        allocator: Ref,
        format: Ref,
        specification: Ref,
        attributes: Ref,
        callback: *const Callback,
        output: *mut Ref,
    ) -> i32;
    fn VTDecompressionSessionDecodeFrame(
        session: Ref,
        sample: Ref,
        flags: u32,
        context: *mut c_void,
        info: *mut u32,
    ) -> i32;
    fn VTDecompressionSessionWaitForAsynchronousFrames(session: Ref) -> i32;
    fn VTDecompressionSessionInvalidate(session: Ref);
}
#[link(name = "System")]
unsafe extern "C" {
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}

fn error(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Codec, message)
}
fn check(status: i32, operation: &str) -> Result<()> {
    if status == 0 {
        Ok(())
    } else {
        Err(error(format!("{operation} failed ({status})")))
    }
}
struct Owned(Ref);
impl Owned {
    fn new(value: Ref) -> Result<Self> {
        if value.is_null() {
            Err(error("Apple media API returned no object"))
        } else {
            Ok(Self(value))
        }
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            CFRelease(self.0);
        }
    }
}

fn dictionary(keys: &[Ref], values: &[Ref]) -> Result<Owned> {
    // All entries are retained by the dictionary; callback symbols are opaque here.
    Owned::new(unsafe {
        CFDictionaryCreate(
            ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            keys.len() as isize,
            (&raw const kCFTypeDictionaryKeyCallBacks).cast(),
            (&raw const kCFTypeDictionaryValueCallBacks).cast(),
        )
    })
}

struct Output {
    frame: Mutex<Option<Result<VideoFrame>>>,
    dimensions: VideoDimensions,
    limits: Limits,
}
unsafe extern "C" fn receive(
    context: *mut c_void,
    _: *mut c_void,
    status: i32,
    _: u32,
    image: Ref,
    _: Time,
    _: Time,
) {
    // The shared output outlives its session, including all asynchronous callbacks.
    let output = unsafe { &*context.cast::<Output>() };
    let result = check(status, "VideoToolbox decode").and_then(|_| read_image(image, output));
    *output.frame.lock().unwrap_or_else(|p| p.into_inner()) = Some(result);
}

struct PixelLock(Ref);
impl Drop for PixelLock {
    fn drop(&mut self) {
        unsafe {
            CVPixelBufferUnlockBaseAddress(self.0, 1);
        }
    }
}
fn read_image(image: Ref, output: &Output) -> Result<VideoFrame> {
    if image.is_null() {
        return Err(error("VideoToolbox produced no picture"));
    }
    let (width, height, stride, size, format) = unsafe {
        (
            CVPixelBufferGetWidth(image),
            CVPixelBufferGetHeight(image),
            CVPixelBufferGetBytesPerRow(image),
            CVPixelBufferGetDataSize(image),
            CVPixelBufferGetPixelFormatType(image),
        )
    };
    if width != output.dimensions.width as usize
        || height != output.dimensions.height as usize
        || format != BGRA
    {
        return Err(error("VideoToolbox returned an unexpected image format"));
    }
    let bytes = stride
        .checked_mul(height)
        .ok_or_else(|| error("CoreVideo image size overflow"))?;
    if stride < width * 4 || bytes > size || bytes as u64 > output.limits.max_allocation_bytes {
        return Err(error(
            "CoreVideo image exceeds its buffer or allocation limit",
        ));
    }
    check(
        unsafe { CVPixelBufferLockBaseAddress(image, 1) },
        "CoreVideo lock",
    )?;
    let _lock = PixelLock(image);
    let base = unsafe { CVPixelBufferGetBaseAddress(image) };
    if base.is_null() {
        return Err(error("CoreVideo image has no readable bytes"));
    }
    // CoreVideo owns these bytes and keeps them valid until PixelLock unlocks.
    let source = unsafe { std::slice::from_raw_parts(base, bytes) };
    let mut rgba = Vec::with_capacity(width * height * 4);
    for row in source.chunks_exact(stride).take(height) {
        for pixel in row[..width * 4].as_chunks::<4>().0 {
            rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    VideoFrame::new(
        output.dimensions,
        PixelFormat::Rgba8,
        ColorRange::Limited,
        vec![Plane {
            data: rgba,
            stride: width * 4,
        }],
        &output.limits,
    )
}

struct Decoder {
    session: Option<Owned>,
    format: Owned,
    output: Arc<Output>,
    inspector: ChunkInspector,
}
// Session access is owned and serialized by VideoDecoder's &mut methods. Closing
// waits for every callback before the shared output can be freed.
unsafe impl Send for Decoder {}
impl Decoder {
    fn session(&self) -> Result<Owned> {
        let pixel_format = BGRA as i32;
        let number = Owned::new(unsafe {
            CFNumberCreate(ptr::null(), 3, (&raw const pixel_format).cast())
        })?;
        let attributes = dictionary(&[unsafe { kCVPixelBufferPixelFormatTypeKey }], &[number.0])?;
        let specification = dictionary(
            &[unsafe { kVTVideoDecoderSpecification_EnableHardwareAcceleratedVideoDecoder }],
            &[unsafe { kCFBooleanTrue }],
        )?;
        let callback = Callback {
            output: receive,
            context: Arc::as_ptr(&self.output).cast_mut().cast(),
        };
        let mut session = ptr::null();
        check(
            unsafe {
                VTDecompressionSessionCreate(
                    ptr::null(),
                    self.format.0,
                    specification.0,
                    attributes.0,
                    &callback,
                    &mut session,
                )
            },
            "VideoToolbox session creation",
        )?;
        Owned::new(session)
    }
    fn close(&mut self) {
        if let Some(session) = self.session.take() {
            unsafe {
                VTDecompressionSessionWaitForAsynchronousFrames(session.0);
                VTDecompressionSessionInvalidate(session.0);
            }
        }
    }
}
impl Drop for Decoder {
    fn drop(&mut self) {
        self.close();
    }
}
impl VideoDecoder for Decoder {
    fn submit(
        &mut self,
        sample: &EncodedVideoSample,
        cancellation: &CancellationToken,
    ) -> Result<Vec<DecodedVideoFrame>> {
        cancellation.check()?;
        if sample.data.len() as u64 > self.output.limits.max_allocation_bytes {
            return Err(error("VP9 sample exceeds the allocation limit"));
        }
        // Validate every coded frame, including hidden superframe pictures, before
        // an OS decoder can allocate surfaces from untrusted bitstream dimensions.
        for frame in chunk_frames(&sample.data)? {
            let info = self.inspector.inspect_frame(frame)?;
            if info.shape.width != self.output.dimensions.width as usize
                || info.shape.height != self.output.dimensions.height as usize
                || info.shape.bit_depth != 8
            {
                return Err(error("VP9 coded frame exceeds the wall format limits"));
            }
        }
        *self.output.frame.lock().unwrap_or_else(|p| p.into_inner()) = None;
        let mut block = ptr::null();
        check(
            unsafe {
                CMBlockBufferCreateWithMemoryBlock(
                    ptr::null(),
                    ptr::null_mut(),
                    sample.data.len(),
                    ptr::null(),
                    ptr::null(),
                    0,
                    sample.data.len(),
                    0,
                    &mut block,
                )
            },
            "CoreMedia block creation",
        )?;
        let block = Owned::new(block)?;
        check(
            unsafe {
                CMBlockBufferReplaceDataBytes(
                    sample.data.as_ptr().cast(),
                    block.0,
                    0,
                    sample.data.len(),
                )
            },
            "CoreMedia block copy",
        )?;
        // These times identify samples; playback pacing uses the WebM durations.
        let time = Time {
            value: sample.presentation_index.0 as i64,
            scale: 1,
            flags: 1,
            epoch: 0,
        };
        let timing = Timing {
            duration: Time { value: 1, ..time },
            presentation: time,
            decode: Time { flags: 0, ..time },
        };
        let size = sample.data.len();
        let mut buffer = ptr::null();
        check(
            unsafe {
                CMSampleBufferCreateReady(
                    ptr::null(),
                    block.0,
                    self.format.0,
                    1,
                    1,
                    &timing,
                    1,
                    &size,
                    &mut buffer,
                )
            },
            "CoreMedia sample creation",
        )?;
        let buffer = Owned::new(buffer)?;
        let session = self
            .session
            .as_ref()
            .ok_or_else(|| error("VideoToolbox session is closed"))?;
        let mut info = 0;
        check(
            unsafe {
                VTDecompressionSessionDecodeFrame(
                    session.0,
                    buffer.0,
                    0,
                    ptr::null_mut(),
                    &mut info,
                )
            },
            "VideoToolbox submission",
        )?;
        check(
            unsafe { VTDecompressionSessionWaitForAsynchronousFrames(session.0) },
            "VideoToolbox completion",
        )?;
        cancellation.check()?;
        let frame = self
            .output
            .frame
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
            .ok_or_else(|| error("VideoToolbox completed without a picture"))??;
        Ok(vec![DecodedVideoFrame {
            presentation_index: sample.presentation_index,
            frame,
        }])
    }
    fn drain(&mut self, _: &CancellationToken) -> Result<Vec<DecodedVideoFrame>> {
        Ok(Vec::new())
    }
    fn reset(&mut self) -> Result<()> {
        self.close();
        self.inspector.reset();
        *self.output.frame.lock().unwrap_or_else(|p| p.into_inner()) = None;
        self.session = Some(self.session()?);
        Ok(())
    }
}

pub(super) fn create(
    config: &VideoDecoderConfig,
    limits: &Limits,
) -> Result<Box<dyn VideoDecoder>> {
    // Weak lookup preserves support for macOS releases without supplemental VP9.
    let register = unsafe {
        dlsym(
            (-2_isize) as *mut c_void,
            c"VTRegisterSupplementalVideoDecoderIfAvailable".as_ptr(),
        )
    };
    if register.is_null() {
        return Err(error("This macOS release has no supplemental VP9 decoder"));
    }
    let register: unsafe extern "C" fn(u32) = unsafe { std::mem::transmute(register) };
    unsafe {
        register(VP9);
    }
    let record = zvidlib_container::codec_config::Vp9CodecConfig::parse(&config.configuration)
        .map_err(|cause| error(cause.to_string()))?;
    let atom = if config.configuration.len() >= 8 && &config.configuration[4..8] == b"vpcC" {
        config.configuration[8..].to_vec()
    } else {
        vec![
            1,
            0,
            0,
            0,
            record.profile,
            record.level,
            (record.bit_depth << 4)
                | (record.chroma_subsampling << 1)
                | u8::from(record.video_full_range),
            record.color_primaries,
            record.transfer_characteristics,
            record.matrix_coefficients,
            0,
            0,
        ]
    };
    let name = Owned::new(unsafe {
        CFStringCreateWithCString(ptr::null(), c"vpcC".as_ptr(), 0x08000100)
    })?;
    let data =
        Owned::new(unsafe { CFDataCreate(ptr::null(), atom.as_ptr(), atom.len() as isize) })?;
    let atoms = dictionary(&[name.0], &[data.0])?;
    let extensions = dictionary(
        &[unsafe { kCMFormatDescriptionExtension_SampleDescriptionExtensionAtoms }],
        &[atoms.0],
    )?;
    let dimensions = config.coded_dimensions;
    let mut format = ptr::null();
    check(
        unsafe {
            CMVideoFormatDescriptionCreate(
                ptr::null(),
                VP9,
                dimensions.width as i32,
                dimensions.height as i32,
                extensions.0,
                &mut format,
            )
        },
        "CoreMedia VP9 format creation",
    )?;
    let mut decoder = Decoder {
        session: None,
        inspector: ChunkInspector::default(),
        format: Owned::new(format)?,
        output: Arc::new(Output {
            frame: Mutex::new(None),
            dimensions,
            limits: *limits,
        }),
    };
    decoder.session = Some(decoder.session()?);
    Ok(Box::new(decoder))
}

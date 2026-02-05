use ffmpeg_next as ffmpeg;
use ffmpeg_next::format::{input, Pixel};
use ffmpeg_next::media::Type;
use ffmpeg_next::software::scaling::{context::Context as ScalingContext, flag::Flags};
use ffmpeg_next::util::frame::video::Video;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use thiserror::Error;
use tracing::{info, warn};

// Thread-local cache for scalers to avoid recreating them (and spamming warnings)
thread_local! {
    static SCALER_CACHE: RefCell<HashMap<ScalerKey, ScalingContext>> = RefCell::new(HashMap::new());
}

#[derive(Hash, Eq, PartialEq, Clone)]
struct ScalerKey {
    // Store pixel format as i16 since Pixel is repr(i16)
    src_format: i16,
    src_width: u32,
    src_height: u32,
    dst_width: u32,
    dst_height: u32,
}

fn pixel_to_i16(p: Pixel) -> i16 {
    // Pixel is repr(i16), so we can safely transmute
    unsafe { std::mem::transmute(p) }
}

fn get_or_create_scaler(
    src_format: Pixel,
    src_width: u32,
    src_height: u32,
    dst_width: u32,
    dst_height: u32,
) -> Result<ScalingContext, ffmpeg::Error> {
    let key = ScalerKey {
        src_format: pixel_to_i16(src_format),
        src_width,
        src_height,
        dst_width,
        dst_height,
    };

    SCALER_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(scaler) = cache.remove(&key) {
            // Return existing scaler (we remove and re-insert after use)
            Ok(scaler)
        } else {
            // Create new scaler - warning will only appear once per unique config
            ScalingContext::get(
                src_format,
                src_width,
                src_height,
                Pixel::RGB24,
                dst_width,
                dst_height,
                Flags::BILINEAR,
            )
        }
    })
}

fn return_scaler(
    src_format: Pixel,
    src_width: u32,
    src_height: u32,
    dst_width: u32,
    dst_height: u32,
    scaler: ScalingContext,
) {
    let key = ScalerKey {
        src_format: pixel_to_i16(src_format),
        src_width,
        src_height,
        dst_width,
        dst_height,
    };

    SCALER_CACHE.with(|cache| {
        cache.borrow_mut().insert(key, scaler);
    });
}

#[derive(Debug, Error)]
pub enum DecoderError {
    #[error("FFmpeg error: {0}")]
    Ffmpeg(#[from] ffmpeg::Error),
    #[error("No video stream found")]
    NoVideoStream,
    #[error("No audio stream found")]
    NoAudioStream,
    #[error("Seek failed")]
    SeekFailed,
    #[error("Decode failed")]
    DecodeFailed,
    #[error("Invalid path")]
    InvalidPath,
}

/// RGB frame data
#[derive(Clone)]
pub struct RgbFrame {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub timestamp_ms: f64,
}

impl RgbFrame {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            data: vec![0; (width * height * 3) as usize],
            width,
            height,
            timestamp_ms: 0.0,
        }
    }
}

/// Video file decoder
pub struct VideoDecoder {
    path: String,
    width: u32,
    height: u32,
    frame_rate: f64,
    duration_ms: f64,
    video_stream_index: usize,
    audio_stream_index: Option<usize>,
    time_base: ffmpeg::Rational,
}

impl VideoDecoder {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, DecoderError> {
        ffmpeg::init()?;

        let path_str = path.as_ref().to_str().ok_or(DecoderError::InvalidPath)?;
        let input = input(&path)?;

        let video_stream = input
            .streams()
            .best(Type::Video)
            .ok_or(DecoderError::NoVideoStream)?;

        let audio_stream_index = input.streams().best(Type::Audio).map(|s| s.index());

        let video_stream_index = video_stream.index();
        let time_base = video_stream.time_base();

        let decoder = ffmpeg::codec::context::Context::from_parameters(video_stream.parameters())?;
        let video_decoder = decoder.decoder().video()?;

        let width = video_decoder.width();
        let height = video_decoder.height();
        let frame_rate = video_stream.avg_frame_rate();
        let frame_rate_f = frame_rate.numerator() as f64 / frame_rate.denominator() as f64;

        let duration = input.duration();
        let duration_ms = if duration > 0 {
            (duration as f64 / ffmpeg::ffi::AV_TIME_BASE as f64) * 1000.0
        } else {
            0.0
        };

        info!(
            "Opened video: {}x{} @ {:.2} fps, {:.1}s",
            width,
            height,
            frame_rate_f,
            duration_ms / 1000.0
        );

        Ok(Self {
            path: path_str.to_string(),
            width,
            height,
            frame_rate: frame_rate_f,
            duration_ms,
            video_stream_index,
            audio_stream_index,
            time_base,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn frame_rate(&self) -> f64 {
        self.frame_rate
    }

    pub fn duration_ms(&self) -> f64 {
        self.duration_ms
    }

    /// Extract frame at given timestamp
    pub fn get_frame_at(&self, timestamp_ms: f64) -> Result<RgbFrame, DecoderError> {
        let mut input = input(&self.path)?;

        let video_stream = input
            .streams()
            .best(Type::Video)
            .ok_or(DecoderError::NoVideoStream)?;

        let decoder_ctx = ffmpeg::codec::context::Context::from_parameters(video_stream.parameters())?;
        let mut video_decoder = decoder_ctx.decoder().video()?;

        // Get cached scaler (warning only appears once per unique config)
        let src_format = video_decoder.format();
        let mut scaler = get_or_create_scaler(
            src_format,
            video_decoder.width(),
            video_decoder.height(),
            self.width,
            self.height,
        )?;

        // Seek to timestamp
        let timestamp = (timestamp_ms / 1000.0 * ffmpeg::ffi::AV_TIME_BASE as f64) as i64;
        input.seek(timestamp, ..timestamp)?;

        // Decode frames until we reach the target
        let target_pts = (timestamp_ms / 1000.0 / f64::from(self.time_base)) as i64;

        let mut output_frame = RgbFrame::new(self.width, self.height);
        let mut found = false;

        let result = 'decode: {
            for (stream, packet) in input.packets() {
                if stream.index() == self.video_stream_index {
                    if video_decoder.send_packet(&packet).is_err() {
                        continue;
                    }

                    let mut decoded = Video::empty();
                    while video_decoder.receive_frame(&mut decoded).is_ok() {
                        let pts = decoded.pts().unwrap_or(0);
                        if pts >= target_pts || !found {
                            // Convert to RGB
                            let mut rgb_frame = Video::empty();
                            if scaler.run(&decoded, &mut rgb_frame).is_err() {
                                continue;
                            }

                            // Copy data
                            let data = rgb_frame.data(0);
                            let stride = rgb_frame.stride(0);
                            let width = self.width as usize;
                            let height = self.height as usize;

                            for y in 0..height {
                                let src_offset = y * stride;
                                let dst_offset = y * width * 3;
                                output_frame.data[dst_offset..dst_offset + width * 3]
                                    .copy_from_slice(&data[src_offset..src_offset + width * 3]);
                            }

                            output_frame.timestamp_ms = pts as f64 * f64::from(self.time_base) * 1000.0;
                            found = true;

                            if pts >= target_pts {
                                break 'decode Ok(output_frame);
                            }
                        }
                    }
                }
            }

            if found {
                Ok(output_frame)
            } else {
                Err(DecoderError::DecodeFailed)
            }
        };

        // Return scaler to cache for reuse
        return_scaler(
            src_format,
            video_decoder.width(),
            video_decoder.height(),
            self.width,
            self.height,
            scaler,
        );

        result
    }

    /// Extract audio track as mono f32 samples
    pub fn extract_audio(&self) -> Result<(Vec<f32>, u32), DecoderError> {
        let audio_stream_index = self
            .audio_stream_index
            .ok_or(DecoderError::NoAudioStream)?;

        let mut input = input(&self.path)?;

        let audio_stream = input
            .stream(audio_stream_index)
            .ok_or(DecoderError::NoAudioStream)?;

        let decoder_ctx = ffmpeg::codec::context::Context::from_parameters(audio_stream.parameters())?;
        let mut audio_decoder = decoder_ctx.decoder().audio()?;

        let sample_rate = audio_decoder.rate();
        let channels = audio_decoder.channels() as usize;

        info!(
            "Extracting audio: {} Hz, {} channels",
            sample_rate, channels
        );

        let mut samples = Vec::new();

        for (stream, packet) in input.packets() {
            if stream.index() == audio_stream_index {
                audio_decoder.send_packet(&packet)?;

                let mut decoded = ffmpeg::frame::Audio::empty();
                while audio_decoder.receive_frame(&mut decoded).is_ok() {
                    // Convert to f32 mono
                    let plane_count = decoded.planes();
                    let sample_count = decoded.samples();

                    // Handle different sample formats
                    match decoded.format() {
                        ffmpeg::format::Sample::F32(packed) => {
                            if packed == ffmpeg::format::sample::Type::Packed {
                                let data = decoded.data(0);
                                for i in 0..sample_count {
                                    let mut sum = 0.0f32;
                                    for ch in 0..channels {
                                        let idx = (i * channels + ch) * 4;
                                        if idx + 4 <= data.len() {
                                            let bytes: [u8; 4] =
                                                data[idx..idx + 4].try_into().unwrap();
                                            sum += f32::from_le_bytes(bytes);
                                        }
                                    }
                                    samples.push(sum / channels as f32);
                                }
                            } else {
                                // Planar
                                for i in 0..sample_count {
                                    let mut sum = 0.0f32;
                                    for ch in 0..plane_count {
                                        let data = decoded.data(ch);
                                        let idx = i * 4;
                                        if idx + 4 <= data.len() {
                                            let bytes: [u8; 4] =
                                                data[idx..idx + 4].try_into().unwrap();
                                            sum += f32::from_le_bytes(bytes);
                                        }
                                    }
                                    samples.push(sum / plane_count as f32);
                                }
                            }
                        }
                        ffmpeg::format::Sample::I16(packed) => {
                            if packed == ffmpeg::format::sample::Type::Packed {
                                let data = decoded.data(0);
                                for i in 0..sample_count {
                                    let mut sum = 0.0f32;
                                    for ch in 0..channels {
                                        let idx = (i * channels + ch) * 2;
                                        if idx + 2 <= data.len() {
                                            let bytes: [u8; 2] =
                                                data[idx..idx + 2].try_into().unwrap();
                                            let sample = i16::from_le_bytes(bytes);
                                            sum += sample as f32 / 32768.0;
                                        }
                                    }
                                    samples.push(sum / channels as f32);
                                }
                            } else {
                                // Planar
                                for i in 0..sample_count {
                                    let mut sum = 0.0f32;
                                    for ch in 0..plane_count {
                                        let data = decoded.data(ch);
                                        let idx = i * 2;
                                        if idx + 2 <= data.len() {
                                            let bytes: [u8; 2] =
                                                data[idx..idx + 2].try_into().unwrap();
                                            let sample = i16::from_le_bytes(bytes);
                                            sum += sample as f32 / 32768.0;
                                        }
                                    }
                                    samples.push(sum / plane_count as f32);
                                }
                            }
                        }
                        _ => {
                            warn!("Unsupported audio format: {:?}", decoded.format());
                        }
                    }
                }
            }
        }

        Ok((samples, sample_rate))
    }
}

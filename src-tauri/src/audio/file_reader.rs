use rtrb::Producer;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tracing::{info, warn};

/// Decode any audio file to mono f32 at `target_sample_rate`.
/// Uses ffmpeg_next (same approach as VideoDecoder::extract_audio).
pub fn decode_audio_file(path: &str, target_sample_rate: u32) -> Result<Vec<f32>, String> {
    use ffmpeg_next as ffmpeg;

    // Suppress noisy ffmpeg warnings (e.g. "[mjpeg] EOI missing" from embedded album art)
    unsafe {
        ffmpeg::ffi::av_log_set_level(ffmpeg::ffi::AV_LOG_ERROR as i32);
    }

    let mut input = ffmpeg::format::input(&path).map_err(|e| format!("Failed to open audio file: {}", e))?;

    let audio_stream_index = input
        .streams()
        .best(ffmpeg::media::Type::Audio)
        .ok_or("No audio stream found in file")?
        .index();

    let audio_stream = input
        .stream(audio_stream_index)
        .ok_or("Failed to get audio stream")?;

    let decoder_ctx =
        ffmpeg::codec::context::Context::from_parameters(audio_stream.parameters())
            .map_err(|e| format!("Failed to create decoder context: {}", e))?;
    let mut audio_decoder = decoder_ctx
        .decoder()
        .audio()
        .map_err(|e| format!("Failed to create audio decoder: {}", e))?;

    let file_sample_rate = audio_decoder.rate();
    let channels = audio_decoder.channels() as usize;
    let file_format = audio_decoder.format();
    let file_channel_layout = audio_decoder.channel_layout();

    info!(
        "Decoding audio file: {} Hz, {} channels, format {:?}",
        file_sample_rate, channels, file_format
    );

    // Set up resampler if needed (different rate, or non-f32, or stereo)
    let needs_resample = file_sample_rate != target_sample_rate
        || channels != 1
        || !matches!(file_format, ffmpeg::format::Sample::F32(..));

    let mut resampler = if needs_resample {
        let target_layout = ffmpeg::channel_layout::ChannelLayout::MONO;
        Some(
            ffmpeg::software::resampling::Context::get(
                file_format,
                file_channel_layout,
                file_sample_rate,
                ffmpeg::format::Sample::F32(ffmpeg::format::sample::Type::Packed),
                target_layout,
                target_sample_rate,
            )
            .map_err(|e| format!("Failed to create resampler: {}", e))?,
        )
    } else {
        None
    };

    let mut samples = Vec::new();

    for (stream, packet) in input.packets() {
        if stream.index() == audio_stream_index {
            if let Err(e) = audio_decoder.send_packet(&packet) {
                warn!("Skipping audio packet: {}", e);
                continue;
            }

            let mut decoded = ffmpeg::frame::Audio::empty();
            while audio_decoder.receive_frame(&mut decoded).is_ok() {
                if let Some(ref mut resampler) = resampler {
                    let mut resampled = ffmpeg::frame::Audio::empty();
                    resampler
                        .run(&decoded, &mut resampled)
                        .map_err(|e| format!("Resample error: {}", e))?;
                    append_f32_packed(&resampled, &mut samples);
                } else {
                    append_f32_packed(&decoded, &mut samples);
                }
            }
        }
    }

    // Flush decoder
    let _ = audio_decoder.send_eof();
    let mut decoded = ffmpeg::frame::Audio::empty();
    while audio_decoder.receive_frame(&mut decoded).is_ok() {
        if let Some(ref mut resampler) = resampler {
            let mut resampled = ffmpeg::frame::Audio::empty();
            resampler
                .run(&decoded, &mut resampled)
                .map_err(|e| format!("Resample error: {}", e))?;
            append_f32_packed(&resampled, &mut samples);
        } else {
            append_f32_packed(&decoded, &mut samples);
        }
    }

    // Flush resampler (may buffer internally)
    if let Some(ref mut resampler) = resampler {
        let mut resampled = ffmpeg::frame::Audio::empty();
        if let Ok(delay) = resampler.flush(&mut resampled) {
            if delay.is_some() {
                append_f32_packed(&resampled, &mut samples);
            }
        }
    }

    info!(
        "Decoded {} samples ({:.1}s at {} Hz)",
        samples.len(),
        samples.len() as f64 / target_sample_rate as f64,
        target_sample_rate
    );

    Ok(samples)
}

/// Simple linear-interpolation resampler for mono f32 audio.
/// Good enough for matching features — no fancy anti-aliasing needed.
pub fn resample_linear(input: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == to_rate || input.is_empty() {
        return input.to_vec();
    }
    let ratio = from_rate as f64 / to_rate as f64;
    let output_len = (input.len() as f64 / ratio) as usize;
    let mut output = Vec::with_capacity(output_len);
    for i in 0..output_len {
        let src_pos = i as f64 * ratio;
        let src_idx = src_pos as usize;
        let frac = (src_pos - src_idx as f64) as f32;
        let s0 = input[src_idx.min(input.len() - 1)];
        let s1 = input[(src_idx + 1).min(input.len() - 1)];
        output.push(s0 + (s1 - s0) * frac);
    }
    output
}

/// Extract f32 samples from a packed mono f32 frame.
fn append_f32_packed(frame: &ffmpeg_next::frame::Audio, out: &mut Vec<f32>) {
    let sample_count = frame.samples();
    if sample_count == 0 {
        return;
    }
    let data = frame.data(0);
    for i in 0..sample_count {
        let idx = i * 4;
        if idx + 4 <= data.len() {
            let bytes: [u8; 4] = data[idx..idx + 4].try_into().unwrap();
            out.push(f32::from_le_bytes(bytes));
        }
    }
}

/// Reads decoded audio samples and pushes them into a ring buffer at the correct rate.
/// Loops back to the start when it reaches the end of the file.
pub struct FileReaderThread {
    running: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl FileReaderThread {
    pub fn new(
        samples: Vec<f32>,
        sample_rate: u32,
        mut producer: Producer<f32>,
        running: Arc<AtomicBool>,
    ) -> Self {
        running.store(true, Ordering::SeqCst);
        let running_clone = running.clone();

        let handle = thread::spawn(move || {
            let chunk_size = 256usize;
            let sleep_duration =
                Duration::from_secs_f64(chunk_size as f64 / sample_rate as f64);
            let backpressure_sleep = Duration::from_micros(10);
            let mut pos = 0usize;

            info!(
                "FileReaderThread started: {} samples, {} Hz, chunk={}",
                samples.len(),
                sample_rate,
                chunk_size
            );

            while running_clone.load(Ordering::SeqCst) {
                // Push a chunk of samples
                let mut pushed = 0;
                while pushed < chunk_size && running_clone.load(Ordering::SeqCst) {
                    let sample = samples[pos % samples.len()];
                    match producer.push(sample) {
                        Ok(()) => {
                            pushed += 1;
                            pos += 1;
                            // Wrap position to avoid overflow on very long runs
                            if pos >= samples.len() {
                                pos = 0;
                                info!("FileReaderThread: looping audio file");
                            }
                        }
                        Err(_) => {
                            // Ring buffer full — backpressure
                            thread::sleep(backpressure_sleep);
                        }
                    }
                }

                // Pace ourselves to roughly real-time
                thread::sleep(sleep_duration);
            }

            info!("FileReaderThread stopped");
        });

        Self {
            running,
            handle: Some(handle),
        }
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for FileReaderThread {
    fn drop(&mut self) {
        self.stop();
    }
}

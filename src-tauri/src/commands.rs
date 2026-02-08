use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use tauri::{AppHandle, Emitter, Manager, State};
use tracing::{debug, error, info};

use crate::audio::{
    device::DeviceInfo, file_reader::FileReaderThread, stream::AudioManager, AudioRingBuffer,
    SplitRingBuffer,
};
use crate::corpus::{
    Corpus, CorpusGrain, CorpusIndex, IndexData, ProjectFile, ProjectionCoords,
};
use crate::dsp::{
    bpm::estimate_bpm,
    features::{rms, spectral_centroid, zero_crossing_rate},
    fft::FftProcessor,
    mfcc::MfccExtractor,
    onset::segment_audio,
    FeatureVector,
};
use crate::engine::{
    params::EngineParams, AtomicParams, AudioProcessor, Engine, GrainPlayer, RealtimeMatcher,
};
use crate::video::{
    decoder::VideoDecoder, frame_cache::FrameCache, thumbnail::frame_to_data_url,
    transcode::{proxy_path_for, transcode_to_proxy},
};

/// Audio and metadata extracted during the prepare phase, stored between phases
pub struct PreparedVideo {
    pub proxy_path: String,
    pub audio_samples: Vec<f32>,
    pub sample_rate: u32,
    pub video_width: u32,
    pub video_height: u32,
    pub duration_ms: f64,
    pub bpm: f32,
    pub bpm_confidence: f32,
}

/// Global application state
pub struct AppState {
    pub audio_manager: AudioManager,
    pub corpus: Mutex<Option<Corpus>>,
    pub index: Mutex<Option<Arc<CorpusIndex>>>,
    pub frame_cache: Mutex<Option<Arc<FrameCache>>>,
    pub engine: Mutex<Option<Arc<Engine>>>,
    pub params: Arc<AtomicParams>,
    pub analysis_progress: AtomicU32,
    pub projection: Mutex<Option<ProjectionCoords>>,
    // Processing thread state
    pub processor_handle: Mutex<Option<JoinHandle<()>>>,
    pub processor_running: Arc<AtomicBool>,
    // File reader for audio file input mode
    pub file_reader_handle: Mutex<Option<FileReaderThread>>,
    // Stored between prepare and analyze phases
    pub prepared_video: Mutex<Option<PreparedVideo>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            audio_manager: AudioManager::new(),
            corpus: Mutex::new(None),
            index: Mutex::new(None),
            frame_cache: Mutex::new(None),
            engine: Mutex::new(None),
            params: Arc::new(AtomicParams::new()),
            analysis_progress: AtomicU32::new(0),
            projection: Mutex::new(None),
            processor_handle: Mutex::new(None),
            processor_running: Arc::new(AtomicBool::new(false)),
            file_reader_handle: Mutex::new(None),
            prepared_video: Mutex::new(None),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AnalysisConfig {
    pub fft_size: usize,
    pub hop_size: usize,
    pub onset_threshold: f32,
    pub min_grain_ms: f32,
    pub max_grain_ms: f32,
}

impl Default for AnalysisConfig {
    fn default() -> Self {
        Self {
            fft_size: 1024,
            hop_size: 256,
            onset_threshold: 0.2,
            min_grain_ms: 50.0,
            max_grain_ms: 1000.0,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AnalysisResult {
    pub grain_count: usize,
    pub duration_ms: f64,
    pub video_width: u32,
    pub video_height: u32,
    pub grains: Vec<GrainInfoJson>,
    pub projection: Vec<[f32; 2]>,
}

#[derive(Debug, Serialize)]
pub struct GrainInfoJson {
    pub id: u32,
    pub timestamp_ms: f64,
    pub duration_ms: f64,
    pub rms: f32,
    pub centroid: f32,
    pub thumbnail: Option<String>,
}

// Audio device commands
#[tauri::command]
pub fn get_audio_devices() -> Result<Vec<DeviceInfo>, String> {
    crate::audio::enumerate_devices().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_audio_device(
    state: State<'_, AppState>,
    input_id: String,
    output_id: String,
) -> Result<(), String> {
    info!("Setting audio devices: input={}, output={}", input_id, output_id);
    // Store device IDs for later use
    Ok(())
}

#[tauri::command]
pub fn start_audio(
    state: State<'_, AppState>,
    input_id: String,
    output_id: String,
) -> Result<(), String> {
    let buffer_size = 8192;
    let input_buffer = AudioRingBuffer::new(buffer_size);
    let output_buffer = AudioRingBuffer::new(buffer_size);

    // For passthrough mode, connect input directly to output
    state
        .audio_manager
        .start(
            input_id,
            output_id,
            input_buffer.producer,
            output_buffer.consumer,
            44100, // passthrough doesn't need precise rate
        )
        .map_err(|e| e.to_string())?;

    info!("Audio started");
    Ok(())
}

#[tauri::command]
pub fn stop_audio(state: State<'_, AppState>) -> Result<(), String> {
    state.audio_manager.stop();
    info!("Audio stopped");
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct PrepareResult {
    pub bpm: f32,
    pub bpm_confidence: f32,
    pub duration_ms: f64,
    pub video_width: u32,
    pub video_height: u32,
}

// Video preparation command — phase 1: transcode + extract audio + BPM detection
#[tauri::command]
pub async fn prepare_video(
    app: AppHandle,
    state: State<'_, AppState>,
    video_path: String,
) -> Result<PrepareResult, String> {
    info!("Preparing video: {}", video_path);
    state.analysis_progress.store(0, Ordering::SeqCst);
    let _ = app.emit("analysis-progress", 0);

    // Transcode to keyframeless MJPEG proxy
    let proxy_path = transcode_to_proxy(&video_path).map_err(|e| e.to_string())?;
    info!("Using proxy: {}", proxy_path);

    state.analysis_progress.store(50, Ordering::SeqCst);
    let _ = app.emit("analysis-progress", 50);

    // Open proxy to get metadata and extract audio
    let decoder = VideoDecoder::open(&proxy_path).map_err(|e| e.to_string())?;
    let video_width = decoder.width();
    let video_height = decoder.height();
    let duration_ms = decoder.duration_ms();

    const ANALYSIS_RATE: u32 = 22050;
    let (raw_audio, native_rate) = decoder.extract_audio().map_err(|e| e.to_string())?;
    let audio_samples =
        crate::audio::file_reader::resample_linear(&raw_audio, native_rate, ANALYSIS_RATE);
    let sample_rate = ANALYSIS_RATE;
    info!(
        "Extracted {} samples at {} Hz (resampled from {} Hz)",
        audio_samples.len(),
        sample_rate,
        native_rate
    );

    state.analysis_progress.store(80, Ordering::SeqCst);
    let _ = app.emit("analysis-progress", 80);

    // BPM detection
    let bpm_result = estimate_bpm(&audio_samples, sample_rate, 1024, 256);
    info!(
        "Detected BPM: {:.1} (confidence: {:.2})",
        bpm_result.bpm, bpm_result.confidence
    );

    state.analysis_progress.store(100, Ordering::SeqCst);
    let _ = app.emit("analysis-progress", 100);

    let result = PrepareResult {
        bpm: bpm_result.bpm,
        bpm_confidence: bpm_result.confidence,
        duration_ms,
        video_width,
        video_height,
    };

    // Store for phase 2
    *state.prepared_video.lock() = Some(PreparedVideo {
        proxy_path,
        audio_samples,
        sample_rate,
        video_width,
        video_height,
        duration_ms,
        bpm: bpm_result.bpm,
        bpm_confidence: bpm_result.confidence,
    });

    Ok(result)
}

// Video analysis command — phase 2: segment + features + index
// Uses stored PreparedVideo when available (normal two-phase flow),
// falls back to full pipeline for load_project compatibility or direct calls.
#[tauri::command]
pub async fn analyze_video(
    app: AppHandle,
    state: State<'_, AppState>,
    video_path: Option<String>,
    config: Option<AnalysisConfig>,
) -> Result<AnalysisResult, String> {
    let config = config.unwrap_or_default();
    state.analysis_progress.store(0, Ordering::SeqCst);

    // Try to use stored prepared data from phase 1
    let prepared = state.prepared_video.lock().take();

    let (proxy_path, audio_samples, sample_rate, video_width, video_height, duration_ms, source_path) =
        if let Some(pv) = prepared {
            info!("Using prepared video data ({} audio samples)", pv.audio_samples.len());
            let source = video_path.unwrap_or_default();
            (
                pv.proxy_path,
                pv.audio_samples,
                pv.sample_rate,
                pv.video_width,
                pv.video_height,
                pv.duration_ms,
                source,
            )
        } else {
            // Fallback: full pipeline (e.g. direct call without prepare phase)
            let vp = video_path.ok_or("No video path provided and no prepared video available")?;
            info!("Analyzing video (full pipeline): {}", vp);

            let proxy = transcode_to_proxy(&vp).map_err(|e| e.to_string())?;
            info!("Using proxy: {}", proxy);

            state.analysis_progress.store(10, Ordering::SeqCst);
            let _ = app.emit("analysis-progress", 10);

            let decoder = VideoDecoder::open(&proxy).map_err(|e| e.to_string())?;
            let vw = decoder.width();
            let vh = decoder.height();
            let dur = decoder.duration_ms();

            const ANALYSIS_RATE: u32 = 22050;
            let (raw_audio, native_rate) = decoder.extract_audio().map_err(|e| e.to_string())?;
            let samples =
                crate::audio::file_reader::resample_linear(&raw_audio, native_rate, ANALYSIS_RATE);
            info!(
                "Extracted {} samples at {} Hz (resampled from {} Hz)",
                samples.len(),
                ANALYSIS_RATE,
                native_rate
            );

            state.analysis_progress.store(30, Ordering::SeqCst);
            let _ = app.emit("analysis-progress", 30);

            (proxy, samples, ANALYSIS_RATE, vw, vh, dur, vp)
        };

    // Segment audio into grains
    let raw_grains = segment_audio(
        &audio_samples,
        sample_rate,
        config.fft_size,
        config.hop_size,
        config.onset_threshold,
        config.min_grain_ms,
        config.max_grain_ms,
    );

    info!("Segmented into {} grains", raw_grains.len());

    state.analysis_progress.store(50, Ordering::SeqCst);
    let _ = app.emit("analysis-progress", 50);

    // Extract features for each grain
    let mut fft = FftProcessor::new(config.fft_size);
    let mfcc_extractor = MfccExtractor::new(sample_rate, config.fft_size, 26, 13);

    // Open proxy for thumbnail generation
    let decoder = VideoDecoder::open(&proxy_path).map_err(|e| e.to_string())?;

    let mut corpus = Corpus::new(source_path.clone(), sample_rate);
    corpus.video_width = video_width;
    corpus.video_height = video_height;
    corpus.video_duration_ms = duration_ms;

    let spectrum_size = fft.spectrum_size();

    for (i, grain) in raw_grains.iter().enumerate() {
        let mut corpus_grain =
            CorpusGrain::new(grain.id, grain.start_sample, grain.duration_samples, sample_rate);

        // Get audio segment
        let start = grain.start_sample;
        let end = (grain.start_sample + grain.duration_samples).min(audio_samples.len());
        let segment = &audio_samples[start..end];

        // Store audio data
        corpus_grain.audio_data = segment.to_vec();

        // Extract features
        if segment.len() >= config.fft_size {
            let mut features = FeatureVector::new();

            // Power spectrum
            let mut power_spectrum = vec![0.0; spectrum_size];
            fft.power_spectrum(&segment[..config.fft_size], &mut power_spectrum);

            // MFCCs
            mfcc_extractor.extract(&power_spectrum, &mut features.mfcc);

            // Magnitude spectrum
            let magnitude_spectrum: Vec<f32> = power_spectrum.iter().map(|x| x.sqrt()).collect();

            // Other features
            features.centroid = spectral_centroid(&magnitude_spectrum, sample_rate as f32, config.fft_size);
            // Use same window as real-time matcher (fft_size samples) for consistent comparison
            let fft_window = &segment[..config.fft_size];
            features.rms = rms(fft_window);
            features.zcr = zero_crossing_rate(fft_window);

            corpus_grain.features = features.to_array();
        }

        // Generate thumbnail
        if let Ok(thumb) = crate::video::thumbnail::generate_thumbnail(
            &decoder,
            corpus_grain.timestamp_ms,
            160,
            90,
        ) {
            corpus_grain.thumbnail_data = Some(frame_to_data_url(&thumb));
        }

        corpus.add_grain(corpus_grain);

        // Update progress
        let progress = 50 + ((i as f32 / raw_grains.len() as f32) * 40.0) as u32;
        state.analysis_progress.store(progress, Ordering::SeqCst);
        let _ = app.emit("analysis-progress", progress);
    }

    state.analysis_progress.store(90, Ordering::SeqCst);
    let _ = app.emit("analysis-progress", 90);

    // Build index
    let features: Vec<[f32; 16]> = corpus.grains.iter().map(|g| g.features).collect();
    let grain_ids: Vec<u32> = corpus.grains.iter().map(|g| g.id).collect();

    let mut index = CorpusIndex::new();
    index.build(&features, &grain_ids).map_err(|e| e.to_string())?;

    // Compute PCA projection
    let projection = crate::corpus::project::compute_pca_projection(&features, index.stats());

    // Create frame cache from proxy
    let frame_cache = FrameCache::new(
        VideoDecoder::open(&proxy_path).map_err(|e| e.to_string())?,
        100,
    );

    // Prepare result
    let grains_json: Vec<GrainInfoJson> = corpus
        .grains
        .iter()
        .map(|g| GrainInfoJson {
            id: g.id,
            timestamp_ms: g.timestamp_ms,
            duration_ms: g.duration_ms,
            rms: g.features[14],
            centroid: g.features[13],
            thumbnail: g.thumbnail_data.clone(),
        })
        .collect();

    let result = AnalysisResult {
        grain_count: corpus.grain_count(),
        duration_ms,
        video_width,
        video_height,
        grains: grains_json,
        projection: projection.coords.clone(),
    };

    // Store in state (corpus keeps original video_path for reference)
    *state.corpus.lock() = Some(corpus);
    *state.index.lock() = Some(Arc::new(index));
    *state.frame_cache.lock() = Some(Arc::new(frame_cache));
    *state.projection.lock() = Some(projection);

    state.analysis_progress.store(100, Ordering::SeqCst);
    let _ = app.emit("analysis-progress", 100);

    info!("Analysis complete: {} grains", result.grain_count);
    Ok(result)
}

#[tauri::command]
pub fn get_analysis_progress(state: State<'_, AppState>) -> u32 {
    state.analysis_progress.load(Ordering::SeqCst)
}

// Project commands
#[tauri::command]
pub async fn save_project(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let corpus = state.corpus.lock();
    let index = state.index.lock();
    let projection = state.projection.lock();

    let corpus = corpus.as_ref().ok_or("No corpus loaded")?;
    let index = index.as_ref().ok_or("No index built")?;

    let features: Vec<[f32; 16]> = corpus.grains.iter().map(|g| g.features).collect();
    let index_data = IndexData::from_index(index, &features);

    let project = ProjectFile::from_corpus(corpus, index_data, projection.clone());
    project.save(&path).map_err(|e| e.to_string())?;

    info!("Project saved to {}", path);
    Ok(())
}

#[tauri::command]
pub async fn load_project(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<AnalysisResult, String> {
    let project = ProjectFile::load(&path).map_err(|e| e.to_string())?;

    // Rebuild corpus
    let mut corpus = Corpus::new(project.video_path.clone(), project.sample_rate);
    corpus.video_width = project.video_width;
    corpus.video_height = project.video_height;
    corpus.video_duration_ms = project.video_duration_ms;

    for (i, grain_info) in project.grains.iter().enumerate() {
        let mut grain = CorpusGrain::new(
            grain_info.id,
            0, // We don't store start_sample in GrainInfo
            (grain_info.duration_ms * project.sample_rate as f64 / 1000.0) as usize,
            project.sample_rate,
        );
        grain.timestamp_ms = grain_info.timestamp_ms;
        grain.duration_ms = grain_info.duration_ms;
        grain.features = grain_info.features;
        grain.audio_data = project.audio_data.get(i).cloned().unwrap_or_default();
        grain.thumbnail_data = project.thumbnails.get(i).cloned().flatten();
        corpus.add_grain(grain);
    }

    // Rebuild index
    let index = project.index_data.build_index().map_err(|e| e.to_string())?;

    // Create frame cache — prefer proxy if it exists
    let proxy = proxy_path_for(&project.video_path);
    let cache_video_path = if proxy.exists() {
        proxy.to_string_lossy().into_owned()
    } else {
        project.video_path.clone()
    };
    let frame_cache = FrameCache::new(
        VideoDecoder::open(&cache_video_path).map_err(|e| e.to_string())?,
        100,
    );

    // Prepare result
    let grains_json: Vec<GrainInfoJson> = corpus
        .grains
        .iter()
        .map(|g| GrainInfoJson {
            id: g.id,
            timestamp_ms: g.timestamp_ms,
            duration_ms: g.duration_ms,
            rms: g.features[14],
            centroid: g.features[13],
            thumbnail: g.thumbnail_data.clone(),
        })
        .collect();

    let projection_coords = project
        .projection
        .as_ref()
        .map(|p| p.coords.clone())
        .unwrap_or_default();

    let result = AnalysisResult {
        grain_count: corpus.grain_count(),
        duration_ms: corpus.video_duration_ms,
        video_width: corpus.video_width,
        video_height: corpus.video_height,
        grains: grains_json,
        projection: projection_coords,
    };

    // Store in state
    *state.corpus.lock() = Some(corpus);
    *state.index.lock() = Some(Arc::new(index));
    *state.frame_cache.lock() = Some(Arc::new(frame_cache));
    *state.projection.lock() = project.projection;

    info!("Project loaded from {}", path);
    Ok(result)
}

// Engine commands
#[tauri::command]
pub fn start_engine(
    app: AppHandle,
    state: State<'_, AppState>,
    input_id: String,
    output_id: String,
    audio_file_path: Option<String>,
) -> Result<(), String> {
    // Check if corpus is loaded
    let corpus = state.corpus.lock();
    let corpus = corpus.as_ref().ok_or("No corpus loaded. Please analyze a video first.")?;

    // Check if index is built
    let index = state.index.lock();
    let index = index.as_ref().ok_or("No index built. Please analyze a video first.")?;

    // The matcher MUST use the same sample rate the corpus was analyzed at,
    // otherwise MFCC mel filterbanks and spectral centroid are on different
    // frequency scales and features won't match.
    // Grain audio data is also stored at this rate, so playback should match.
    let sample_rate = corpus.sample_rate;

    // Create engine and load grains
    let engine = Engine::new(sample_rate);
    let grain_audio: Vec<Vec<f32>> = corpus.grains.iter().map(|g| g.audio_data.clone()).collect();
    engine.player.load_grains(grain_audio);

    // Collect grain timestamps for event emission
    let grain_timestamps: Vec<f64> = corpus.grains.iter().map(|g| g.timestamp_ms).collect();

    // Create split ring buffers for audio pipeline
    let buffer_size = 8192;
    let buffers = SplitRingBuffer::new(buffer_size);

    // Create matcher with corpus index — MUST use same fft_size and sample rate
    // as corpus analysis so features (MFCCs, centroid) are on the same scale
    let fft_size = 1024;
    let matcher = RealtimeMatcher::new(
        Arc::clone(index),
        Arc::clone(&state.params),
        sample_rate,
        fft_size,
    );

    // Set up running flag
    let running = Arc::clone(&state.processor_running);
    running.store(true, Ordering::SeqCst);

    // Create processor
    let mut processor = AudioProcessor::new(
        buffers.input_to_engine.consumer,
        buffers.engine_to_output.producer,
        matcher,
        Arc::clone(&engine.player),
        app.clone(),
        grain_timestamps,
        Arc::clone(&running),
    );

    // Spawn processing thread
    let processor_handle = thread::spawn(move || {
        processor.run();
    });

    if let Some(ref path) = audio_file_path {
        // File input mode: decode audio file and feed via FileReaderThread
        info!("Starting engine with audio file input: {}", path);
        let samples = crate::audio::file_reader::decode_audio_file(path, sample_rate)?;

        let file_reader = FileReaderThread::new(
            samples,
            sample_rate,
            buffers.input_to_engine.producer,
            Arc::clone(&state.processor_running),
        );
        *state.file_reader_handle.lock() = Some(file_reader);

        // Output-only: no mic input needed
        state
            .audio_manager
            .start_output_only(output_id, buffers.engine_to_output.consumer, sample_rate)
            .map_err(|e| e.to_string())?;
    } else {
        // Mic input mode — decimate mic to corpus rate in the input callback
        state
            .audio_manager
            .start(
                input_id,
                output_id,
                buffers.input_to_engine.producer,
                buffers.engine_to_output.consumer,
                sample_rate,
            )
            .map_err(|e| e.to_string())?;
    }

    engine.start();
    *state.engine.lock() = Some(Arc::new(engine));
    *state.processor_handle.lock() = Some(processor_handle);

    info!("Engine started with audio pipeline");
    Ok(())
}

#[tauri::command]
pub fn stop_engine(state: State<'_, AppState>) -> Result<(), String> {
    // Signal processor to stop
    state.processor_running.store(false, Ordering::SeqCst);

    // Stop file reader thread if active (before stopping audio so buffer drains)
    if let Some(mut reader) = state.file_reader_handle.lock().take() {
        reader.stop();
    }

    // Stop audio streams
    state.audio_manager.stop();

    // Wait for processor thread to finish
    if let Some(handle) = state.processor_handle.lock().take() {
        if let Err(e) = handle.join() {
            error!("Processor thread panicked: {:?}", e);
        }
    }

    // Stop engine
    if let Some(engine) = state.engine.lock().as_ref() {
        engine.stop();
    }

    info!("Engine stopped");
    Ok(())
}

#[tauri::command]
pub fn set_engine_params(state: State<'_, AppState>, params: EngineParams) -> Result<(), String> {
    params.apply_to(&state.params);
    Ok(())
}

// Frame commands
#[tauri::command]
pub async fn get_frame(
    state: State<'_, AppState>,
    grain_id: u32,
    timestamp_ms: f64,
) -> Result<String, String> {
    // Clone the Arc immediately to release the outer lock — holding it during
    // decode + PNG encode blocks all other frame_cache access and starves tokio.
    let cache = {
        let guard = state.frame_cache.lock();
        Arc::clone(guard.as_ref().ok_or("No frame cache")?)
    };

    let frame = cache
        .get_frame(grain_id, timestamp_ms)
        .map_err(|e| e.to_string())?;

    Ok(frame_to_data_url(&frame))
}

#[tauri::command]
pub async fn get_video_frame(
    state: State<'_, AppState>,
    timestamp_ms: f64,
) -> Result<String, String> {
    let cache = {
        let guard = state.frame_cache.lock();
        Arc::clone(guard.as_ref().ok_or("No frame cache")?)
    };

    let frame = cache
        .decode_frame_at(timestamp_ms)
        .map_err(|e| e.to_string())?;

    Ok(frame_to_data_url(&frame))
}

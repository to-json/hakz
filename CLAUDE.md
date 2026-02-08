# HaKZ

Granular audio-visual sampler. Analyzes video files into time-stamped grains, then matches live audio input (mic or file) to corpus grains in real time via feature-space nearest-neighbor search. The matched grain's audio plays back while the corresponding video frame is displayed.

## Stack

- **Frontend**: SolidJS + TypeScript, Vite bundled
- **Backend**: Rust via Tauri v2
- **Audio**: cpal for device I/O, rtrb lock-free ring buffers
- **Video**: ffmpeg-next (Rust FFmpeg bindings) for decode/transcode
- **Index**: KD-tree for real-time feature matching

## Architecture

```
Mic/File → ring buffer → AudioProcessor (matcher + grain player) → ring buffer → Speaker
                              ↓ events
                          Frontend (grain-match → video frame display)
```

### Backend (`src-tauri/src/`)

| Module | Purpose |
|--------|---------|
| `commands.rs` | All Tauri IPC commands — the API surface |
| `audio/` | Device enumeration, cpal streams, ring buffers, file reader |
| `engine/` | `processor.rs` (real-time loop on dedicated thread), `matcher.rs` (feature extraction + KD-tree query), `player.rs` (grain playback with crossfade), `params.rs` (atomic engine params) |
| `dsp/` | FFT, MFCC extraction, spectral features, onset detection, BPM estimation |
| `corpus/` | Grain storage, KD-tree index, project save/load, PCA projection |
| `video/` | `decoder.rs` (FFmpeg frame extraction), `transcode.rs` (MJPEG proxy creation), `frame_cache.rs` (LRU frame cache), `thumbnail.rs` (PNG data URL encoding) |

### Frontend (`src/`)

| Path | Purpose |
|------|---------|
| `stores/engine.ts` | Engine lifecycle, frame request loop, grain-match event listener |
| `stores/corpus.ts` | Corpus/grain state from analysis results |
| `stores/project.ts` | Save/load project files |
| `components/perform/` | PerformTab, VideoPanel, Waveform, Sliders, Transport |
| `components/library/` | Library tab, DropZone, grain grid |
| `components/settings/` | Audio device selection |
| `lib/tauri.ts` | Typed invoke wrappers |

## Key Data Flow

1. **Import**: User drops video → `prepare_video` (transcode to MJPEG proxy, extract audio, detect BPM)
2. **Analyze**: `analyze_video` (segment audio into grains by onset detection, extract 16-dim feature vectors [13 MFCCs + centroid + RMS + ZCR], build KD-tree, generate thumbnails)
3. **Perform**: `start_engine` creates AudioProcessor on dedicated thread. Processor reads input from ring buffer, extracts features, queries KD-tree, plays matched grain audio, emits `grain-match` events. Frontend receives events and requests video frames via `get_video_frame`.

## Critical Invariants

- **Analysis sample rate is 22050 Hz** (`ANALYSIS_RATE` constant in `commands.rs`). The matcher MUST use the same rate as corpus analysis — MFCCs and spectral centroid depend on sample rate for correct frequency mapping.
- Feature vector: 16 dimensions — `[13 MFCCs, centroid, RMS, ZCR]` — array indices 0-12 = MFCCs, 13 = centroid, 14 = RMS, 15 = ZCR.
- MJPEG proxy videos have every frame as a keyframe, enabling fast arbitrary-timestamp seeking without keyframe dependencies.
- Video frames are sent to frontend as base64 PNG data URLs over Tauri IPC.
- The `state.frame_cache` mutex must be released immediately (clone the Arc) — holding it during decode blocks all frame access and starves tokio.
- Frame requests use a single-in-flight backpressure guard to avoid flooding the backend.

## Build & Run

```sh
cargo tauri dev          # Dev mode with hot reload
cargo tauri build        # Production build
cd src-tauri && cargo check  # Check Rust only
npx tsc --noEmit         # Check TypeScript only
```

## Gotchas

- ffmpeg logs `[mjpeg] EOI missing` from embedded album art — suppressed with `av_log_set_level(AV_LOG_ERROR)`
- `send_packet` can fail non-fatally on some audio packets — skip, don't abort
- Old saved projects keep their original `sample_rate`; new analyses always use 22050
- The passthrough `start_audio` command (non-engine) uses 44100 as a reasonable default
- `get_frame_at` in `decoder.rs` opens a fresh FFmpeg context per call (stateless seek) — the decoder struct stores metadata only

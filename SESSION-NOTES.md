# HaKZ Development Session Summary

## Project Overview

**HaKZ** is a real-time audiovisual concatenative synthesis application - a clone of the legendary **sCrAmBlEd?HaCkZ!** by Diemo Schwarz. The application analyzes video files to extract audio "grains" (short segments), builds a searchable feature index, and then uses live microphone input to query the corpus in real-time, playing back matching audio-visual grains.

**Core concept:** You beatbox or make sounds into your microphone, and the app finds the most similar sounds in a pre-analyzed music video, playing back both the audio and corresponding video frame in real-time.

---

## What Was Completed

### Project Scaffolding
- Tauri 2.x + SolidJS + TypeScript project structure
- Dark theme UI with tabbed interface (Library / Perform tabs)
- Settings panel accessible via Cmd+, shortcut
- Keyboard shortcut framework in place

### Rust Backend Modules (All Compiling)

| Module | Files | Purpose |
|--------|-------|---------|
| **audio** | `mod.rs`, `device.rs`, `stream.rs`, `ringbuf.rs` | Device enumeration, input/output streams via cpal, lock-free ring buffers |
| **dsp** | `mod.rs`, `fft.rs`, `mfcc.rs`, `features.rs`, `onset.rs` | FFT processing, manual MFCC extraction, spectral features, onset detection |
| **video** | `mod.rs`, `decoder.rs`, `frame_cache.rs`, `thumbnail.rs` | FFmpeg-based video decoding, frame extraction, LRU caching, thumbnail generation |
| **corpus** | `mod.rs`, `grain.rs`, `index.rs`, `stats.rs`, `project.rs` | Grain data structures, KD-tree indexing (kiddo), feature normalization, project save/load |
| **engine** | `mod.rs`, `matcher.rs`, `player.rs`, `params.rs` | Real-time matching engine, grain playback, atomic parameters |
| **commands** | `commands.rs` | All Tauri IPC command handlers |

### Frontend Components (All Implemented)

**Library Tab:**
- `DropZone.tsx` - Drag & drop video import
- `ImportProgress.tsx` - Analysis progress indicator
- `ScatterPlot.tsx` - 2D PCA projection visualization
- `TimelineStrip.tsx` - Horizontal timeline with thumbnails
- `GrainTable.tsx` - Sortable table view of grains
- `AnalysisConfig.tsx` - FFT size, hop size, onset threshold settings

**Perform Tab:**
- `VideoPanel.tsx` - Video frame display with pop-out support
- `Waveform.tsx` - Real-time input waveform visualization
- `CorpusIndicator.tsx` - Scatter plot with current position highlight
- `Sliders.tsx` - Input gain, continuity weight, match threshold
- `Transport.tsx` - Start/Stop controls

**Settings:**
- `SettingsPanel.tsx` - Modal settings panel
- `DevicePicker.tsx` - Audio input/output device selection

### Dependencies Configured

```toml
# Audio
cpal = "0.15"
rtrb = "0.3"              # lock-free SPSC ring buffer

# DSP
rustfft = "6.2"
realfft = "3"
apodize = "1"

# Spatial Search
kiddo = "4"               # KD-tree with new v4 generics

# Video
ffmpeg-next = "8"         # Updated for FFmpeg 8.x

# Serialization
bincode = "1"

# Math
ndarray = "0.16"
nalgebra = "0.33"

# Utilities
thiserror = "2"
tracing = "0.1"
parking_lot = "0.12"
base64 = "0.22"
lru = "0.12"
notify = "7"
```

### Build Status
The application compiles and launches successfully. The UI renders with the Library and Perform tabs, settings panel, and all placeholder states working correctly.

---

## Key Technical Decisions

### 1. Thread-Based AudioManager
**Problem:** `cpal::Stream` is not `Send`, so it cannot be stored in Tauri's managed state directly.

**Solution:** Created an `AudioManager` that spawns a dedicated audio thread. Commands are sent via `std::sync::mpsc::channel`, and streams are owned entirely within that thread. This keeps the streams alive and allows safe cross-thread communication.

```rust
pub struct AudioManager {
    cmd_tx: Sender<AudioCommand>,
    thread_handle: Option<JoinHandle<()>>,
    running: Arc<AtomicBool>,
    sample_rate: Arc<AtomicU32>,
}
```

### 2. FFmpeg-next v8 for FFmpeg 8.x Compatibility
Updated from `ffmpeg-next = "7"` to `ffmpeg-next = "8"` to support FFmpeg 8.x installed via Homebrew. The decoder handles YUV to RGB conversion and supports both packed and planar audio formats (F32 and I16).

### 3. Kiddo v4 with New Generic Parameters
Updated from kiddo v3 to v4, which introduced new const generic parameters:

```rust
// v4 syntax: ImmutableKdTree<FloatType, ItemType, K, BUCKET_SIZE>
type Tree = ImmutableKdTree<f32, u32, 16, 32>;
```

### 4. Manual MFCC Implementation (No External ML Dependencies)
Implemented MFCCs from scratch to avoid heavy dependencies like `tract` or `onnxruntime`:
- Mel filterbank generation with triangular filters
- DCT-II matrix for cepstral coefficients
- Full control over filterbank parameters (26 filters, 13 coefficients)

### 5. Base64 Frame Transport for IPC
Frames are encoded as base64 data URLs for transport from Rust to the frontend:

```rust
pub fn frame_to_data_url(frame: &RgbFrame) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(&frame.data);
    format!("data:image/raw;base64,{}", encoded)
}
```

A `FrameTransport` trait is defined for future shared memory implementation if base64 overhead becomes problematic at high resolutions.

### 6. Feature Vector Design
16-dimensional feature vectors for each grain:
- 13 MFCCs (indices 0-12)
- Spectral centroid (index 13)
- RMS energy (index 14)
- Zero crossing rate (index 15)

---

## What Remains To Do

### High Priority
1. **Wire up real-time audio matching loop** - Connect the DSP feature extraction to emit grain-match events to the frontend
2. **Connect audio input to matcher and grain player** - The input stream feeds into feature extraction, which queries the KD-tree and triggers grain playback
3. **Implement grain audio playback** - Load grain audio data into memory, crossfade between grains in the output stream

### Medium Priority
4. **Implement watch folder functionality** - Use the `notify` crate to auto-import videos from a watched directory
5. **Add keyboard shortcut handlers fully** - Space for start/stop, F for fullscreen/pop-out, 1/2/3 for view modes
6. **Implement video pop-out window** - `WebviewWindow::new()` with decorations disabled

### Polish
7. **End-to-end testing** - Full workflow: import video, analyze, perform with mic input
8. **Add proper app icons** - macOS/Windows/Linux icons in `src-tauri/icons/`
9. **Latency optimization** - Tune buffer sizes, measure end-to-end latency
10. **Error handling improvements** - User-facing error messages, recovery from audio device disconnection

---

## File Structure

```
hakz/
├── src-tauri/
│   ├── Cargo.toml
│   ├── src/
│   │   ├── main.rs
│   │   ├── lib.rs
│   │   ├── commands.rs           # Tauri IPC command handlers
│   │   ├── audio/
│   │   │   ├── mod.rs
│   │   │   ├── device.rs         # Device enumeration
│   │   │   ├── stream.rs         # AudioManager with thread-based streams
│   │   │   └── ringbuf.rs        # SPSC ring buffer wrapper
│   │   ├── dsp/
│   │   │   ├── mod.rs
│   │   │   ├── fft.rs            # FFT processor
│   │   │   ├── mfcc.rs           # Manual MFCC extraction
│   │   │   ├── features.rs       # Centroid, RMS, ZCR
│   │   │   └── onset.rs          # Onset detection & segmentation
│   │   ├── video/
│   │   │   ├── mod.rs
│   │   │   ├── decoder.rs        # FFmpeg video/audio decoder
│   │   │   ├── frame_cache.rs    # LRU frame cache
│   │   │   └── thumbnail.rs      # Thumbnail generation
│   │   ├── corpus/
│   │   │   ├── mod.rs
│   │   │   ├── grain.rs          # Grain data structure
│   │   │   ├── index.rs          # KD-tree wrapper (kiddo)
│   │   │   ├── stats.rs          # Feature normalization stats
│   │   │   └── project.rs        # Project file save/load
│   │   └── engine/
│   │       ├── mod.rs
│   │       ├── matcher.rs        # Real-time feature matching
│   │       ├── player.rs         # Grain audio playback
│   │       └── params.rs         # Atomic engine parameters
│   └── tauri.conf.json
├── src/
│   ├── index.tsx
│   ├── App.tsx
│   ├── App.module.css
│   ├── components/
│   │   ├── Tabs.tsx
│   │   ├── library/
│   │   │   ├── LibraryTab.tsx
│   │   │   ├── DropZone.tsx
│   │   │   ├── ImportProgress.tsx
│   │   │   ├── ScatterPlot.tsx
│   │   │   ├── TimelineStrip.tsx
│   │   │   ├── GrainTable.tsx
│   │   │   └── AnalysisConfig.tsx
│   │   ├── perform/
│   │   │   ├── PerformTab.tsx
│   │   │   ├── VideoPanel.tsx
│   │   │   ├── Waveform.tsx
│   │   │   ├── CorpusIndicator.tsx
│   │   │   ├── Sliders.tsx
│   │   │   └── Transport.tsx
│   │   └── settings/
│   │       ├── SettingsPanel.tsx
│   │       └── DevicePicker.tsx
│   ├── lib/
│   │   ├── tauri.ts              # IPC wrapper functions
│   │   ├── project.ts            # Project state management
│   │   └── keyboard.ts           # Keyboard shortcut handlers
│   └── stores/
│       ├── corpus.ts             # Corpus/grain state store
│       ├── engine.ts             # Engine/playback state store
│       └── ui.ts                 # UI layout state store
├── package.json
├── tsconfig.json
├── vite.config.ts
└── index.html
```

---

## How to Run

### Prerequisites

1. **Install FFmpeg 8.x** (required for video decoding):
   ```bash
   brew install ffmpeg
   ```

2. **Install pkgconf** (required for FFmpeg linking):
   ```bash
   brew install pkgconf
   ```

3. **Install pnpm** (or use npm/yarn):
   ```bash
   brew install pnpm
   ```

### Development

```bash
cd hakz
pnpm install
pnpm tauri dev
```

### Build for Production

```bash
pnpm tauri build
```

The built application will be in `src-tauri/target/release/bundle/`.

---

## Tauri Commands Reference

| Command | Parameters | Returns | Description |
|---------|------------|---------|-------------|
| `get_audio_devices` | - | `Vec<DeviceInfo>` | List available audio devices |
| `set_audio_device` | `input_id`, `output_id` | - | Select audio devices |
| `start_audio` | `input_id`, `output_id` | - | Start audio streams |
| `stop_audio` | - | - | Stop audio streams |
| `analyze_video` | `video_path`, `config?` | `AnalysisResult` | Analyze video file |
| `get_analysis_progress` | - | `u32` (0-100) | Get current analysis progress |
| `save_project` | `path` | - | Save project to .hakz file |
| `load_project` | `path` | `AnalysisResult` | Load project from .hakz file |
| `start_engine` | - | - | Start real-time matching engine |
| `stop_engine` | - | - | Stop engine |
| `set_engine_params` | `params` | - | Update engine parameters |
| `get_frame` | `grain_id`, `timestamp_ms` | `String` (data URL) | Get video frame |

---

## Notes for Future Development

1. **Performance Monitoring:** Add tracing spans around critical paths (feature extraction, KD-tree query, frame decode) to identify bottlenecks.

2. **Shared Memory IPC:** If base64 frame transport causes jank at 1080p/30fps, implement `SharedMemoryTransport` behind the existing `FrameTransport` trait.

3. **GPU Acceleration:** Consider WebGPU for scatter plot rendering if >10k grains causes performance issues.

4. **Project Format Evolution:** The `.hakz` format uses bincode serialization. Add version field for future compatibility.

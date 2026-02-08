# hakz

Real-time granular audiovisual sampler.  Drop in a video, get back a
playable instrument.  Audio input is matched against a corpus of
timestamped grains via nearest-neighbor search; the matched grain's
audio plays back while the corresponding video frame is displayed.

## Requirements

- Rust (stable)
- Node.js + pnpm
- FFmpeg libraries (linked via ffmpeg-next)

## Installation

    cargo tauri build

## Usage

    cargo tauri dev

1. Drop a video file onto the library.
2. Wait for analysis (transcode, segment, extract features, index).
3. Select an audio input device or drop in an audio file.
4. Hit play.

## How it works

Audio is segmented into grains by onset detection.  Each grain gets a
16-dimensional feature vector (13 MFCCs, spectral centroid, RMS, ZCR).
A KD-tree indexes the corpus.  At runtime, incoming audio is analyzed
with the same features and matched against the tree.  Video is served
from an MJPEG proxy (every frame is a keyframe) for fast seeking.

## License

frankly i don't really know; let's call it wtfpl now, with MIT liability

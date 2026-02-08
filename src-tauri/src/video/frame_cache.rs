use lru::LruCache;
use parking_lot::Mutex;
use std::num::NonZeroUsize;
use std::sync::Arc;

use super::decoder::{DecoderError, RgbFrame, VideoDecoder};

/// LRU cache for decoded video frames
pub struct FrameCache {
    cache: Mutex<LruCache<u32, RgbFrame>>,
    decoder: Arc<Mutex<VideoDecoder>>,
}

impl FrameCache {
    pub fn new(decoder: VideoDecoder, capacity: usize) -> Self {
        Self {
            cache: Mutex::new(LruCache::new(NonZeroUsize::new(capacity).unwrap())),
            decoder: Arc::new(Mutex::new(decoder)),
        }
    }

    /// Get frame for grain ID, using timestamp mapping
    pub fn get_frame(
        &self,
        grain_id: u32,
        timestamp_ms: f64,
    ) -> Result<RgbFrame, DecoderError> {
        // Check cache first
        {
            let mut cache = self.cache.lock();
            if let Some(frame) = cache.get(&grain_id) {
                return Ok(frame.clone());
            }
        }

        // Decode frame
        let frame = {
            let decoder = self.decoder.lock();
            decoder.get_frame_at(timestamp_ms)?
        };

        // Store in cache
        {
            let mut cache = self.cache.lock();
            cache.put(grain_id, frame.clone());
        }

        Ok(frame)
    }

    /// Decode frame at exact timestamp, bypassing the grain-id LRU cache.
    /// Used for live playback where we seek within a grain's duration.
    pub fn decode_frame_at(&self, timestamp_ms: f64) -> Result<RgbFrame, DecoderError> {
        let decoder = self.decoder.lock();
        decoder.get_frame_at(timestamp_ms)
    }

    /// Pre-fetch frames for upcoming grains
    pub fn prefetch(&self, grain_ids: &[(u32, f64)]) {
        for &(grain_id, timestamp_ms) in grain_ids {
            let _ = self.get_frame(grain_id, timestamp_ms);
        }
    }

    /// Clear cache
    pub fn clear(&self) {
        let mut cache = self.cache.lock();
        cache.clear();
    }

    /// Get cache statistics
    pub fn stats(&self) -> (usize, usize) {
        let cache = self.cache.lock();
        (cache.len(), cache.cap().get())
    }
}

/// Frame transport abstraction for sending frames to frontend
pub trait FrameTransport: Send + Sync {
    fn send_frame(&self, frame: &RgbFrame) -> Result<FrameHandle, TransportError>;
}

#[derive(Debug)]
pub struct FrameHandle {
    pub id: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    #[error("Encoding failed")]
    EncodingFailed,
    #[error("Send failed")]
    SendFailed,
}

/// Base64 transport - encodes frames as base64 for IPC
pub struct Base64Transport {
    frame_counter: Mutex<u64>,
}

impl Base64Transport {
    pub fn new() -> Self {
        Self {
            frame_counter: Mutex::new(0),
        }
    }

    pub fn encode_frame(&self, frame: &RgbFrame) -> String {
        use base64::{engine::general_purpose::STANDARD, Engine};
        STANDARD.encode(&frame.data)
    }
}

impl Default for Base64Transport {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameTransport for Base64Transport {
    fn send_frame(&self, _frame: &RgbFrame) -> Result<FrameHandle, TransportError> {
        let mut counter = self.frame_counter.lock();
        *counter += 1;
        Ok(FrameHandle { id: *counter })
    }
}

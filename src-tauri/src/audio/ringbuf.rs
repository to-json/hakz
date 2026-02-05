use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct AudioRingBuffer {
    pub producer: Producer<f32>,
    pub consumer: Consumer<f32>,
}

impl AudioRingBuffer {
    pub fn new(capacity: usize) -> Self {
        let (producer, consumer) = RingBuffer::new(capacity);
        Self { producer, consumer }
    }
}

pub struct SplitRingBuffer {
    pub input_to_engine: AudioRingBuffer,
    pub engine_to_output: AudioRingBuffer,
}

impl SplitRingBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            input_to_engine: AudioRingBuffer::new(capacity),
            engine_to_output: AudioRingBuffer::new(capacity),
        }
    }
}

/// Thread-safe running flag for audio streams
#[derive(Clone)]
pub struct RunningFlag(Arc<AtomicBool>);

impl RunningFlag {
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    pub fn start(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn stop(&self) {
        self.0.store(false, Ordering::SeqCst);
    }

    pub fn is_running(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

impl Default for RunningFlag {
    fn default() -> Self {
        Self::new()
    }
}

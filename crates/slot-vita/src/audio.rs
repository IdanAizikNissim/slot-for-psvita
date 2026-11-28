//! `AudioSink` over one SceAudioOut BGM port. A dedicated thread pulls fixed
//! grains from slot's ring (which the emulator thread fills, resampled to
//! 48 kHz) and blocks in sceAudioOutOutput, exactly like the ALSA writer.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use slot::audio::{ring_capacity, AudioError, AudioSink, Ring, OUTPUT_HZ};

use crate::ffi;

/// Frames per hardware grain: 512 @ 48 kHz ≈ 10.7 ms. Must be a multiple of 64.
const GRAIN: u32 = 512;

pub struct VitaAudioSink {
    ring: Arc<Ring>,
    running: Arc<AtomicBool>,
}

impl VitaAudioSink {
    pub fn new() -> Self {
        VitaAudioSink {
            ring: Arc::new(Ring::new(ring_capacity(OUTPUT_HZ))),
            running: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl AudioSink for VitaAudioSink {
    fn open(&mut self, sample_rate: u32) -> Result<(), AudioError> {
        self.ring.reopen(sample_rate);
        if self.running.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let port = unsafe { ffi::svs_audio_open(sample_rate, GRAIN) };
        if port < 0 {
            self.running.store(false, Ordering::SeqCst);
            return Err(AudioError::Device(format!(
                "sceAudioOutOpenPort: {port:#x}"
            )));
        }
        let ring = self.ring.clone();
        let running = self.running.clone();
        let spawned = std::thread::Builder::new()
            .name("slot-audio".into())
            .stack_size(64 * 1024)
            .spawn(move || {
                let mut grain = vec![0i16; GRAIN as usize * 2];
                while running.load(Ordering::Relaxed) {
                    ring.fill(&mut grain);
                    unsafe { ffi::svs_audio_output(port, grain.as_ptr()) };
                }
                unsafe { ffi::svs_audio_close(port) };
            });
        if let Err(e) = spawned {
            self.running.store(false, Ordering::SeqCst);
            unsafe { ffi::svs_audio_close(port) };
            return Err(AudioError::Device(e.to_string()));
        }
        Ok(())
    }

    fn ring(&self) -> Arc<Ring> {
        self.ring.clone()
    }

    fn close(&mut self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

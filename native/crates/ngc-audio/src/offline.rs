//! Rendering without a sound device, as an `OfflineAudioContext` does: the caller moves the clock in whole render
//! quanta, makes its calls at each time, and the renderer makes the samples in between. Used by the tests and by
//! `examples/ab.rs` (the renderer's side of tools/audio-ab.mjs).

use crate::{AudioCtx, Limits, QUANTUM, Renderer};

pub struct Offline {
    pub ctx: AudioCtx,
    pub r: Renderer,
    /// the rendered samples, left and right
    pub out: [Vec<f32>; 2],
}

impl Offline {
    pub fn new(sample_rate: f64) -> Offline {
        let (ctx, r) = AudioCtx::with_renderer(sample_rate, Limits::default(), false);
        Offline { ctx, r, out: [Vec::new(), Vec::new()] }
    }

    /// Render up to `frame` (a multiple of 128) and set the context's clock there: calls made next happen at
    /// `frame / sampleRate`, applied at the start of the quantum that begins there (an `OfflineAudioContext`
    /// suspended at that time and resumed after the calls does the same).
    pub fn to(&mut self, frame: u64) {
        assert!(frame.is_multiple_of(QUANTUM as u64), "frame {frame} is not on a render quantum");
        while self.r.frame() < frame {
            let q = self.r.quantum();
            self.out[0].extend_from_slice(&q[0]);
            self.out[1].extend_from_slice(&q[1]);
            self.ctx.poll();
        }
        self.ctx.set_frame(frame);
    }
}

//! `BiquadFilterNode`, as Chrome computes it: a transcription of Chromium's `Biquad` (coefficients and processing,
//! third_party/blink/renderer/platform/audio/biquad.cc) and `BiquadFilterHandler::Process` (when the coefficients
//! are recomputed, modules/webaudio/biquad_filter_handler.cc), read from chromium.googlesource.com at revision
//! 0bb8befa5fc4e66a0f4831dd7820f98fd068e9d7, 2026-11-13. The coefficient formulas are the specification's
//! (§ 1.13.5, the Audio EQ Cookbook), but Chrome evaluates them from the frequency normalised to Nyquist
//! (`f / nyquist * 2^(detune / 1200)`, then `pi * f`), with `10^x` as fdlibm's `expf` (a float), normalises by
//! multiplying with `1 / a0`, and rounds each output sample to a float before it enters the filter's memory: those
//! last bits are what a filter swept every frame integrates (the first pass's cookbook biquad in doubles was -108 to
//! -126 dB from Chrome; a one-shot's swept band-pass about -90 dB locally).
//!
//! When the coefficients change (Chrome's `BiquadFilterHandler::Process`): if any param has automation running or
//! an input this quantum, the four params' values per frame, and coefficients per frame unless all four are constant
//! over the quantum (then one set); otherwise the four final values, compared with the last ones (always recomputed
//! right after a reset: a new node, a new filter type). The filter's memory is reset by a change of type. The tail
//! time ([`crate::tail`]) is recomputed with the coefficients.
//!
//! ----
//! Transcribed from Chromium. biquad.cc: Copyright (C) 2010 Google Inc. All rights reserved.
//! biquad_filter_handler.cc: Copyright 2022 The Chromium Authors.
//!
//! Redistribution and use in source and binary forms, with or without modification, are permitted provided that the
//! following conditions are met:
//!
//! 1. Redistributions of source code must retain the above copyright notice, this list of conditions and the
//!    following disclaimer.
//! 2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the
//!    following disclaimer in the documentation and/or other materials provided with the distribution.
//! 3. Neither the name of Apple Inc. ("Apple") nor the names of its contributors may be used to endorse or promote
//!    products derived from this software without specific prior written permission.
//!
//! THIS SOFTWARE IS PROVIDED BY APPLE AND ITS CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING,
//! BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED.
//! IN NO EVENT SHALL APPLE OR ITS CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
//! CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
//! DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT,
//! STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE,
//! EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
//! (The Chromium Authors' files are under the BSD-3-Clause licence given in crate::automation.)

use crate::render::{FilterType, ParamState, QUANTUM};
use crate::tail::tail_frame;
use ngc_core::jsmath as m;

/// `kMaxTailTime` (s)
const MAX_TAIL_TIME: f64 = 30.0;

/// `BiquadFilterNode`'s state (one `Biquad` kernel per channel in Chrome, sharing their coefficients).
pub struct Biquad {
    pub ty: FilterType,
    /// per channel: x1, x2, y1, y2
    pub z: [[f64; 4]; 2],
    /// per frame: b0 b1 b2 a1 a2 (Chrome's coefficient arrays; index 0 when not sample-accurate)
    pub c: [[f64; 5]; QUANTUM],
    /// `Biquad::HasSampleAccurateValues`: the per-frame coefficients are in use
    pub sa: bool,
    /// the last final values (frequency, Q, gain, detune) the coefficients were computed for
    prev: [f32; 4],
    /// `has_just_reset_`
    just_reset: bool,
    /// Chrome's tail time for the current coefficients (s)
    pub tail: f64,
}

/// `pow10`: `fdlibm::expf(x * ln10)`, Chromium's fdlibm `expf` being `exp` of a float, as a float.
fn pow10(x: f64) -> f64 {
    m::exp((x * std::f64::consts::LN_10) as f32 as f64) as f32 as f64
}

/// `ClampTo(value, lo, hi)`
fn clamp_to(v: f64, lo: f64, hi: f64) -> f64 {
    if v >= hi {
        hi
    } else if v <= lo {
        lo
    } else {
        v
    }
}

/// `NormalizeFrequency`: `frequency / nyquist`, times `exp2(detune / 1200)` (the float overload) when detuned.
fn normalize_frequency(frequency: f32, nyquist: f64, detune: f32) -> f64 {
    let normalized = frequency as f64 / nyquist;
    if detune != 0.0 { normalized * (detune / 1200.0).exp2() as f64 } else { normalized }
}

/// `FlushDenormalFloatToZero` (the state is float-valued)
fn flush(v: f64) -> f64 {
    let f = v as f32;
    (if f.abs() < f32::MIN_POSITIVE { 0.0 } else { f }) as f64
}

impl Biquad {
    pub fn new() -> Biquad {
        let mut b = Biquad {
            ty: FilterType::Lowpass,
            z: [[0.0; 4]; 2],
            c: [[0.0; 5]; QUANTUM],
            sa: false,
            prev: [f32::NAN; 4],
            just_reset: true,
            tail: 0.0,
        };
        // initialised as a wire
        b.set_normalized_coefficients(0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        b
    }

    /// `BiquadFilterHandler::SetType`: a new type resets the filters' memory.
    pub fn set_type(&mut self, ty: FilterType) {
        if ty == self.ty {
            return;
        }
        self.ty = ty;
        self.z = [[0.0; 4]; 2];
        self.just_reset = true;
    }

    #[allow(clippy::too_many_arguments)]
    fn set_normalized_coefficients(&mut self, k: usize, b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) {
        let a0_inverse = 1.0 / a0;
        self.c[k] = [b0 * a0_inverse, b1 * a0_inverse, b2 * a0_inverse, a1 * a0_inverse, a2 * a0_inverse];
    }

    fn set_lowpass_params(&mut self, k: usize, cutoff: f64, resonance: f64) {
        let cutoff = clamp_to(cutoff, 0.0, 1.0);
        if cutoff == 1.0 {
            self.set_normalized_coefficients(k, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else if cutoff > 0.0 {
            let resonance = pow10(resonance / 20.0);
            let theta = std::f64::consts::PI * cutoff;
            let alpha = m::sin(theta) / (2.0 * resonance);
            let cosw = m::cos(theta);
            let beta = (1.0 - cosw) / 2.0;
            self.set_normalized_coefficients(k, beta, 2.0 * beta, beta, 1.0 + alpha, -2.0 * cosw, 1.0 - alpha);
        } else {
            self.set_normalized_coefficients(k, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        }
    }

    fn set_highpass_params(&mut self, k: usize, cutoff: f64, resonance: f64) {
        let cutoff = clamp_to(cutoff, 0.0, 1.0);
        if cutoff == 1.0 {
            self.set_normalized_coefficients(k, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else if cutoff > 0.0 {
            let resonance = pow10(resonance / 20.0);
            let theta = std::f64::consts::PI * cutoff;
            let alpha = m::sin(theta) / (2.0 * resonance);
            let cosw = m::cos(theta);
            let beta = (1.0 + cosw) / 2.0;
            self.set_normalized_coefficients(k, beta, -2.0 * beta, beta, 1.0 + alpha, -2.0 * cosw, 1.0 - alpha);
        } else {
            self.set_normalized_coefficients(k, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        }
    }

    fn set_low_shelf_params(&mut self, k: usize, frequency: f64, db_gain: f64) {
        let frequency = clamp_to(frequency, 0.0, 1.0);
        let a = pow10(db_gain / 40.0);
        if frequency == 1.0 {
            self.set_normalized_coefficients(k, a * a, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else if frequency > 0.0 {
            let w0 = std::f64::consts::PI * frequency;
            let s = 1.0;
            let alpha = 0.5 * m::sin(w0) * ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).sqrt();
            let kk = m::cos(w0);
            let k2 = 2.0 * a.sqrt() * alpha;
            let a_plus_one = a + 1.0;
            let a_minus_one = a - 1.0;
            let b0 = a * (a_plus_one - a_minus_one * kk + k2);
            let b1 = 2.0 * a * (a_minus_one - a_plus_one * kk);
            let b2 = a * (a_plus_one - a_minus_one * kk - k2);
            let a0 = a_plus_one + a_minus_one * kk + k2;
            let a1 = -2.0 * (a_minus_one + a_plus_one * kk);
            let a2 = a_plus_one + a_minus_one * kk - k2;
            self.set_normalized_coefficients(k, b0, b1, b2, a0, a1, a2);
        } else {
            self.set_normalized_coefficients(k, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        }
    }

    fn set_high_shelf_params(&mut self, k: usize, frequency: f64, db_gain: f64) {
        let frequency = clamp_to(frequency, 0.0, 1.0);
        let a = pow10(db_gain / 40.0);
        if frequency == 1.0 {
            self.set_normalized_coefficients(k, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        } else if frequency > 0.0 {
            let w0 = std::f64::consts::PI * frequency;
            let s = 1.0;
            let alpha = 0.5 * m::sin(w0) * ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).sqrt();
            let kk = m::cos(w0);
            let k2 = 2.0 * a.sqrt() * alpha;
            let a_plus_one = a + 1.0;
            let a_minus_one = a - 1.0;
            let b0 = a * (a_plus_one + a_minus_one * kk + k2);
            let b1 = -2.0 * a * (a_minus_one + a_plus_one * kk);
            let b2 = a * (a_plus_one + a_minus_one * kk - k2);
            let a0 = a_plus_one - a_minus_one * kk + k2;
            let a1 = 2.0 * (a_minus_one - a_plus_one * kk);
            let a2 = a_plus_one - a_minus_one * kk - k2;
            self.set_normalized_coefficients(k, b0, b1, b2, a0, a1, a2);
        } else {
            self.set_normalized_coefficients(k, a * a, 0.0, 0.0, 1.0, 0.0, 0.0);
        }
    }

    fn set_peaking_params(&mut self, k: usize, frequency: f64, q: f64, db_gain: f64) {
        let frequency = clamp_to(frequency, 0.0, 1.0);
        let q = q.max(0.0);
        let a = pow10(db_gain / 40.0);
        if frequency > 0.0 && frequency < 1.0 {
            if q > 0.0 {
                let w0 = std::f64::consts::PI * frequency;
                let alpha = m::sin(w0) / (2.0 * q);
                let kk = m::cos(w0);
                let (b0, b1, b2) = (1.0 + alpha * a, -2.0 * kk, 1.0 - alpha * a);
                let (a0, a1, a2) = (1.0 + alpha / a, -2.0 * kk, 1.0 - alpha / a);
                self.set_normalized_coefficients(k, b0, b1, b2, a0, a1, a2);
            } else {
                self.set_normalized_coefficients(k, a * a, 0.0, 0.0, 1.0, 0.0, 0.0);
            }
        } else {
            self.set_normalized_coefficients(k, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        }
    }

    fn set_allpass_params(&mut self, k: usize, frequency: f64, q: f64) {
        let frequency = clamp_to(frequency, 0.0, 1.0);
        let q = q.max(0.0);
        if frequency > 0.0 && frequency < 1.0 {
            if q > 0.0 {
                let w0 = std::f64::consts::PI * frequency;
                let alpha = m::sin(w0) / (2.0 * q);
                let kk = m::cos(w0);
                self.set_normalized_coefficients(
                    k,
                    1.0 - alpha,
                    -2.0 * kk,
                    1.0 + alpha,
                    1.0 + alpha,
                    -2.0 * kk,
                    1.0 - alpha,
                );
            } else {
                self.set_normalized_coefficients(k, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
            }
        } else {
            self.set_normalized_coefficients(k, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        }
    }

    fn set_notch_params(&mut self, k: usize, frequency: f64, q: f64) {
        let frequency = clamp_to(frequency, 0.0, 1.0);
        let q = q.max(0.0);
        if frequency > 0.0 && frequency < 1.0 {
            if q > 0.0 {
                let w0 = std::f64::consts::PI * frequency;
                let alpha = m::sin(w0) / (2.0 * q);
                let kk = m::cos(w0);
                self.set_normalized_coefficients(k, 1.0, -2.0 * kk, 1.0, 1.0 + alpha, -2.0 * kk, 1.0 - alpha);
            } else {
                self.set_normalized_coefficients(k, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0);
            }
        } else {
            self.set_normalized_coefficients(k, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        }
    }

    fn set_bandpass_params(&mut self, k: usize, frequency: f64, q: f64) {
        let frequency = frequency.max(0.0);
        let q = q.max(0.0);
        if frequency > 0.0 && frequency < 1.0 {
            let w0 = std::f64::consts::PI * frequency;
            if q > 0.0 {
                let alpha = m::sin(w0) / (2.0 * q);
                let kk = m::cos(w0);
                self.set_normalized_coefficients(k, alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * kk, 1.0 - alpha);
            } else {
                self.set_normalized_coefficients(k, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
            }
        } else {
            self.set_normalized_coefficients(k, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        }
    }

    /// `SetBiquadParams`
    fn set_params(&mut self, k: usize, frequency: f64, q: f64, gain: f64) {
        match self.ty {
            FilterType::Lowpass => self.set_lowpass_params(k, frequency, q),
            FilterType::Highpass => self.set_highpass_params(k, frequency, q),
            FilterType::Bandpass => self.set_bandpass_params(k, frequency, q),
            FilterType::Lowshelf => self.set_low_shelf_params(k, frequency, gain),
            FilterType::Highshelf => self.set_high_shelf_params(k, frequency, gain),
            FilterType::Peaking => self.set_peaking_params(k, frequency, q, gain),
            FilterType::Notch => self.set_notch_params(k, frequency, q),
            FilterType::Allpass => self.set_allpass_params(k, frequency, q),
        }
    }

    /// One quantum: `params` are frequency, detune, Q, gain (already computed for this quantum: per frame when
    /// sample-accurate).
    pub fn process(
        &mut self,
        x: &[[f32; QUANTUM]; 2],
        ch: usize,
        params: &[ParamState],
        sr: f64,
        out: &mut [[f32; QUANTUM]; 2],
    ) {
        let (f, det, q, g) = (&params[0], &params[1], &params[2], &params[3]);
        let nyquist = 0.5 * sr;
        let mut dirty = false;
        let sample_accurate = f.sa || q.sa || g.sa || det.sa;
        if sample_accurate {
            dirty = true;
        } else if self.just_reset {
            self.prev = [f32::NAN; 4];
            dirty = true;
            self.just_reset = false;
        } else {
            let fin = [f.vals[0], q.vals[0], g.vals[0], det.vals[0]];
            // NaN != NaN: a NaN previous value always differs
            #[allow(clippy::float_cmp)]
            let changed = (0..4).any(|i| self.prev[i] != fin[i]);
            if changed {
                dirty = true;
                self.prev = fin;
            }
        }
        if dirty {
            if sample_accurate {
                let constant = |v: &[f32; QUANTUM]| v.iter().all(|&x| x == v[0]);
                let is_constant = constant(&f.vals) && constant(&q.vals) && constant(&g.vals) && constant(&det.vals);
                let needed = if is_constant { 1 } else { QUANTUM };
                self.sa = needed > 1;
                for k in 0..needed {
                    let nf = normalize_frequency(f.vals[k], nyquist, det.vals[k]);
                    self.set_params(k, nf, q.vals[k] as f64, g.vals[k] as f64);
                }
                let tail = tail_frame(&self.c[needed - 1], MAX_TAIL_TIME * sr) / sr;
                self.tail = clamp_to(tail, 0.0, MAX_TAIL_TIME);
            } else {
                self.sa = false;
                let nf = normalize_frequency(f.vals[0], nyquist, det.vals[0]);
                self.set_params(0, nf, q.vals[0] as f64, g.vals[0] as f64);
                let tail = tail_frame(&self.c[0], MAX_TAIL_TIME * sr) / sr;
                self.tail = clamp_to(tail, 0.0, MAX_TAIL_TIME);
            }
        }
        for c in 0..ch {
            let [mut x1, mut x2, mut y1, mut y2] = self.z[c];
            for k in 0..QUANTUM {
                let [b0, b1, b2, a1, a2] = if self.sa { self.c[k] } else { self.c[0] };
                let xk = x[c][k];
                let y = (b0 * xk as f64 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2) as f32;
                out[c][k] = y;
                x2 = x1;
                x1 = xk as f64;
                y2 = y1;
                y1 = y as f64;
            }
            self.z[c] = [flush(x1), flush(x2), flush(y1), flush(y2)];
        }
    }
}

impl Default for Biquad {
    fn default() -> Biquad {
        Biquad::new()
    }
}

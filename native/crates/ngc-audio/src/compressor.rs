//! `DynamicsCompressorNode`, as Chrome computes it: a transcription of Chromium's `DynamicsCompressor`
//! (third_party/blink/renderer/platform/audio/dynamics_compressor.cc / .h) and `DynamicsCompressorHandler::Process`
//! (modules/webaudio/dynamics_compressor_handler.cc), read from chromium.googlesource.com at tag 156.0.8078.47
//! (the A/B's browser), 2026-11-13.
//!
//! What it does (the specification's § 1.19 algorithm, Chrome's numbers): a stereo-linked detector on the
//! undelayed input (the larger channel magnitude), put through the static curve (linear to `threshold`, an
//! exponential knee `KneeCurve` whose `k` is found by bisection `KAtSlope` so that its slope at `threshold + knee`
//! is `1 / ratio`, then constant ratio); a detector average with a fast attack and a release of `max(2 dB,
//! attenuation)` per 2.5 ms; every 32 frames a desired gain (pre-warped by `asin`), approached per frame at an
//! attack rate from the largest compression difference seen so far, or released at an adaptive rate (a fourth-order
//! polynomial through four release zones, scaled by `release`); the gain warped by `sin`, times the makeup gain
//! `(1 / curve(1))^0.6`, applied to the input delayed 288 frames at 48 kHz (`6 ms` of float frames, truncated, in a
//! 1024-frame ring; 256 before the first quantum). `reduction` is the metering gain in dB (instant down, released
//! with a 0.325 s time constant), published once per quantum.
//!
//! Chrome's arithmetic is followed type for type: `float` everywhere but where it calls double functions. The
//! functions are the ones it calls: `fdlibm::powf` / `fdlibm::asinf` (V8's fdlibm in double, rounded to float: here
//! `ngc_core::jsmath`, the libm crate's fdlibm-derived routines), and the C library's `powf` / `log10f` (through
//! `audio_utilities::DecibelsToLinear` / `LinearToDecibels`), `exp` and `sin` (here Rust's `f32::powf` /
//! `f32::log10` / `f64::exp` / `f64::sin`, which call the platform's libm: on Linux the same glibc Chrome calls).
//!
//! ----
//! Transcribed from Chromium. dynamics_compressor.cc: Copyright (C) 2011 Google Inc. All rights reserved.
//! dynamics_compressor_handler.cc: Copyright 2022 The Chromium Authors.
//!
//! Redistribution and use in source and binary forms, with or without modification, are permitted provided that the
//! following conditions are met:
//!
//! 1. Redistributions of source code must retain the above copyright notice, this list of conditions and the
//!    following disclaimer.
//! 2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the
//!    following disclaimer in the documentation and/or other materials provided with the distribution.
//! 3. Neither the name of Apple Computer, Inc. ("Apple") nor the names of its contributors may be used to endorse or
//!    promote products derived from this software without specific prior written permission.
//!
//! THIS SOFTWARE IS PROVIDED BY APPLE AND ITS CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING,
//! BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
//! DISCLAIMED. IN NO EVENT SHALL APPLE OR ITS CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
//! EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
//! LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER
//! IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF
//! THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
//!
//! (The Chromium Authors' files are under the same BSD-style licence, Chromium's LICENSE file.)

use ngc_core::jsmath as m;

/// Metering hits peaks instantly, but releases this fast (in seconds).
const METERING_RELEASE_TIME_CONSTANT: f32 = 0.325;
const PRE_DELAY: f32 = 0.006;
const RELEASE_ZONE1: f32 = 0.09;
const RELEASE_ZONE2: f32 = 0.16;
const RELEASE_ZONE3: f32 = 0.42;
const RELEASE_ZONE4: f32 = 0.98;
/// Detector release time.
const SAT_RELEASE_TIME: f32 = 0.0025;
const MAX_PRE_DELAY_FRAMES: usize = 1024;
const MAX_PRE_DELAY_FRAMES_MASK: usize = MAX_PRE_DELAY_FRAMES - 1;
const DEFAULT_PRE_DELAY_FRAMES: usize = 256;
const NUMBER_OF_DIVISION_FRAMES: usize = 32;
const UNINITIALIZED: f32 = -1.0;
/// `kPiOverTwoFloat`
const PI_OVER_TWO_FLOAT: f32 = std::f64::consts::FRAC_PI_2 as f32;

/// The adaptive release polynomial's bases (`kABase` .. `kEBase`, float constexprs).
fn bases() -> [f32; 5] {
    let (z1, z2, z3, z4) = (RELEASE_ZONE1, RELEASE_ZONE2, RELEASE_ZONE3, RELEASE_ZONE4);
    [
        0.9999999999999998f32 * z1 + 1.843_221_968_432_392_3e-16_f32 * z2 - 1.937_339_435_167_642_3e-16_f32 * z3
            + 8.824_516_011_816_245e-18_f32 * z4,
        -1.578_832_035_284_588_8_f32 * z1 + 2.330_583_703_207_428_6_f32 * z2 - 0.914_119_420_484_042_9_f32 * z3
            + 0.162_367_752_561_203_2_f32 * z4,
        0.533_414_286_910_642_4_f32 * z1 - 1.272_736_789_213_631_f32 * z2 + 0.925_885_604_220_751_2_f32 * z3
            - 0.186_563_101_917_762_26_f32 * z4,
        0.087_834_631_382_072_34_f32 * z1 - 0.169_416_296_792_562_2_f32 * z2 + 0.085_880_579_515_952_72_f32 * z3
            - 0.004_298_914_105_462_83_f32 * z4,
        -0.042_416_883_008_123_074_f32 * z1 + 0.111_569_382_798_760_2_f32 * z2 - 0.097_646_763_252_658_72_f32 * z3
            + 0.028_494_263_462_021_576_f32 * z4,
    ]
}

/// `audio_utilities::DecibelsToLinear`: the C library's `powf(10, 0.05f * dB)`
#[inline]
fn decibels_to_linear(db: f32) -> f32 {
    10f32.powf(0.05f32 * db)
}
/// `audio_utilities::LinearToDecibels`: `20 * log10f(linear)`
#[inline]
fn linear_to_decibels(linear: f32) -> f32 {
    20.0 * linear.log10()
}
/// `fdlibm::powf`: V8's fdlibm `pow` of the floats, as a float
#[inline]
fn fdlibm_powf(x: f32, y: f32) -> f32 {
    m::pow(x as f64, y as f64) as f32
}
/// `fdlibm::asinf`
#[inline]
fn fdlibm_asinf(x: f64) -> f32 {
    m::asin(x) as f32
}
/// `EnsureFinite(x, default_value)`
#[inline]
fn ensure_finite(x: f32, d: f32) -> f32 {
    if x.is_finite() { x } else { d }
}
/// `ClampTo(value, min, max)` (floats)
#[inline]
fn clamp_to(v: f32, lo: f32, hi: f32) -> f32 {
    if v >= hi {
        hi
    } else if v <= lo {
        lo
    } else {
        v
    }
}
/// `DenormalDisabler::FlushDenormalFloatToZero`
#[inline]
fn flush(x: f32) -> f32 {
    if x.abs() < f32::MIN_POSITIVE { 0.0 } else { x }
}

/// Chromium's `DynamicsCompressor` (two channels), with the handler's parameters.
pub struct DynamicsCompressor {
    sample_rate: f32,
    detector_average: f32,
    compressor_gain: f32,
    metering_release_k: f32,
    metering_gain: f32,
    last_pre_delay_frames: usize,
    pre_delay_buffers: [Box<[f32; MAX_PRE_DELAY_FRAMES]>; 2],
    pre_delay_read_index: usize,
    pre_delay_write_index: usize,
    db_max_attack_compression_diff: f32,
    ratio: f32,
    slope: f32,
    linear_threshold: f32,
    db_threshold: f32,
    db_knee: f32,
    knee_threshold: f32,
    db_knee_threshold: f32,
    db_yknee_threshold: f32,
    knee: f32,
    /// `kParamReduction`: the metering gain (dB) after the last quantum
    pub reduction: f32,
}

impl DynamicsCompressor {
    /// `DynamicsCompressor(sample_rate, 2)`: `Reset()`, the metering constant (built on the game thread).
    pub fn new(sample_rate: f64) -> DynamicsCompressor {
        let sr = sample_rate as f32;
        DynamicsCompressor {
            sample_rate: sr,
            detector_average: 0.0,
            compressor_gain: 1.0,
            metering_release_k: (1.0 - m::exp(-1.0 / (sr as f64 * METERING_RELEASE_TIME_CONSTANT as f64))) as f32,
            metering_gain: 1.0,
            last_pre_delay_frames: DEFAULT_PRE_DELAY_FRAMES,
            pre_delay_buffers: [Box::new([0.0; MAX_PRE_DELAY_FRAMES]), Box::new([0.0; MAX_PRE_DELAY_FRAMES])],
            pre_delay_read_index: 0,
            pre_delay_write_index: DEFAULT_PRE_DELAY_FRAMES,
            db_max_attack_compression_diff: -1.0,
            ratio: UNINITIALIZED,
            slope: UNINITIALIZED,
            linear_threshold: UNINITIALIZED,
            db_threshold: UNINITIALIZED,
            db_knee: UNINITIALIZED,
            knee_threshold: UNINITIALIZED,
            db_knee_threshold: UNINITIALIZED,
            db_yknee_threshold: UNINITIALIZED,
            knee: UNINITIALIZED,
            reduction: 0.0,
        }
    }

    /// `TailTime() + LatencyTime()` (s)
    pub fn tail_latency(&self) -> f64 {
        5.0 * METERING_RELEASE_TIME_CONSTANT as f64 + self.last_pre_delay_frames as f64 / self.sample_rate as f64
    }

    /// `KneeCurve(x, k)`: exponential, 1st-derivative matched at `linear_threshold`, approaching
    /// `linear_threshold + 1 / k`.
    fn knee_curve(&self, x: f32, k: f32) -> f32 {
        if x < self.linear_threshold {
            return x;
        }
        self.linear_threshold + (1.0 - ((-k * (x - self.linear_threshold)) as f64).exp() as f32) / k
    }

    /// `Saturate(x, k)`: the full curve, constant ratio after the knee.
    fn saturate(&self, x: f32, k: f32) -> f32 {
        if x < self.knee_threshold {
            return self.knee_curve(x, k);
        }
        let db_x = linear_to_decibels(x);
        let db_y = self.db_yknee_threshold + self.slope * (db_x - self.db_knee_threshold);
        decibels_to_linear(db_y)
    }

    /// `KAtSlope(desired_slope)`
    fn k_at_slope(&self, desired_slope: f32) -> f32 {
        let db_x = self.db_threshold + self.db_knee;
        let x = decibels_to_linear(db_x);
        let mut x2: f32 = 1.0;
        let mut db_x2: f32 = 0.0;
        // `!(x < linear_threshold_)` (true for a NaN)
        let not_below = x.partial_cmp(&self.linear_threshold) != Some(std::cmp::Ordering::Less);
        if not_below {
            x2 = (x as f64 * 1.001) as f32;
            db_x2 = linear_to_decibels(x2);
        }
        let (mut min_k, mut max_k, mut k): (f32, f32, f32) = (0.1, 10000.0, 5.0);
        let mut slope: f32 = 1.0;
        for _ in 0..15 {
            if not_below {
                let db_y = linear_to_decibels(self.knee_curve(x, k));
                let db_y2 = linear_to_decibels(self.knee_curve(x2, k));
                slope = (db_y2 - db_y) / (db_x2 - db_x);
            }
            if slope < desired_slope {
                max_k = k;
            } else {
                min_k = k;
            }
            k = (min_k * max_k).sqrt();
        }
        k
    }

    /// `UpdateStaticCurveParameters(db_threshold, db_knee, ratio)`
    fn update_static_curve_parameters(&mut self, db_threshold: f32, db_knee: f32, ratio: f32) -> f32 {
        if db_threshold != self.db_threshold || db_knee != self.db_knee || ratio != self.ratio {
            self.db_threshold = db_threshold;
            self.linear_threshold = decibels_to_linear(db_threshold);
            self.db_knee = db_knee;
            self.ratio = ratio;
            self.slope = 1.0 / self.ratio;
            let k = self.k_at_slope(1.0 / self.ratio);
            self.db_knee_threshold = db_threshold + db_knee;
            self.knee_threshold = decibels_to_linear(self.db_knee_threshold);
            self.db_yknee_threshold = linear_to_decibels(self.knee_curve(self.knee_threshold, k));
            self.knee = k;
        }
        self.knee
    }

    /// `SetPreDelayTime(pre_delay_time)`
    fn set_pre_delay_time(&mut self, pre_delay_time: f32) {
        let mut pre_delay_frames = (pre_delay_time * self.sample_rate) as usize;
        if pre_delay_frames > MAX_PRE_DELAY_FRAMES - 1 {
            pre_delay_frames = MAX_PRE_DELAY_FRAMES - 1;
        }
        if self.last_pre_delay_frames != pre_delay_frames {
            self.last_pre_delay_frames = pre_delay_frames;
            for b in &mut self.pre_delay_buffers {
                b.fill(0.0);
            }
            self.pre_delay_read_index = 0;
            self.pre_delay_write_index = pre_delay_frames;
        }
    }

    /// `DynamicsCompressorHandler::Process` then `DynamicsCompressor::Process`: `params` the five final values
    /// (threshold, knee, ratio, attack, release), `src` the input bus (`src_ch` channels, a mono one duplicated),
    /// `dst` the two output channels.
    pub fn process(&mut self, params: [f32; 5], src: &[[f32; 128]; 2], src_ch: usize, dst: &mut [[f32; 128]; 2]) {
        let frames_to_process = 128;
        let [db_threshold, db_knee, ratio, attack_time, release_time] = params;
        let sample_rate = self.sample_rate;
        let k = self.update_static_curve_parameters(db_threshold, db_knee, ratio);
        // makeup gain with empirical / perceptual tuning
        let linear_post_gain = fdlibm_powf(1.0 / self.saturate(1.0, k), 0.6);
        let attack_frames = 0.001f32.max(attack_time) * sample_rate;
        let release_frames = sample_rate * release_time;
        let sat_release_frames = SAT_RELEASE_TIME * sample_rate;
        let [ab, bb, cb, db, eb] = bases();
        let (a, b, c, d, e) =
            (release_frames * ab, release_frames * bb, release_frames * cb, release_frames * db, release_frames * eb);
        self.set_pre_delay_time(PRE_DELAY);

        let mut frame_index = 0;
        while frame_index < frames_to_process {
            self.detector_average = ensure_finite(self.detector_average, 1.0);
            let desired_gain = self.detector_average;
            // pre-warp so we get desired_gain after the sin() warp below
            let scaled_desired_gain = fdlibm_asinf(desired_gain as f64) / PI_OVER_TWO_FLOAT;
            let is_releasing = scaled_desired_gain > self.compressor_gain;
            let mut db_compression_diff: f32 = if scaled_desired_gain == 0.0 {
                if is_releasing { -1.0 } else { 1.0 }
            } else {
                linear_to_decibels(self.compressor_gain / scaled_desired_gain)
            };
            let envelope_rate = if is_releasing {
                // release mode: db_compression_diff should be negative dB
                self.db_max_attack_compression_diff = -1.0;
                db_compression_diff = ensure_finite(db_compression_diff, -1.0);
                // adaptive release: higher compression releases faster
                let mut x = db_compression_diff;
                x = clamp_to(x, -12.0, 0.0);
                x = 0.25 * (x + 12.0);
                let x2 = x * x;
                let x3 = x2 * x;
                let x4 = x2 * x2;
                let calc_release_frames = a + b * x + c * x2 + d * x3 + e * x4;
                const DB_SPACING: f32 = 5.0;
                let db_per_frame = DB_SPACING / calc_release_frames;
                decibels_to_linear(db_per_frame)
            } else {
                // attack mode: db_compression_diff should be positive dB
                db_compression_diff = ensure_finite(db_compression_diff, 1.0);
                if self.db_max_attack_compression_diff == -1.0
                    || self.db_max_attack_compression_diff < db_compression_diff
                {
                    self.db_max_attack_compression_diff = db_compression_diff;
                }
                let db_eff_atten_diff = 0.5f32.max(self.db_max_attack_compression_diff);
                let x = 0.25f32 / db_eff_atten_diff;
                1.0 - fdlibm_powf(x, 1.0 / attack_frames)
            };

            // inner loop: shaped power average, compression applied
            let mut pre_delay_read_index = self.pre_delay_read_index;
            let mut pre_delay_write_index = self.pre_delay_write_index;
            let mut detector_average = self.detector_average;
            let mut compressor_gain = self.compressor_gain;
            let loop_frames = NUMBER_OF_DIVISION_FRAMES.min(frames_to_process - frame_index);
            for _ in 0..loop_frames {
                let mut compressor_input: f32 = 0.0;
                for j in 0..2 {
                    let undelayed_source = src[if src_ch > j { j } else { 0 }][frame_index];
                    self.pre_delay_buffers[j][pre_delay_write_index] = undelayed_source;
                    let abs_undelayed_source =
                        if undelayed_source > 0.0 { undelayed_source } else { -undelayed_source };
                    if compressor_input < abs_undelayed_source {
                        compressor_input = abs_undelayed_source;
                    }
                }
                let scaled_input = compressor_input;
                let abs_input = if scaled_input > 0.0 { scaled_input } else { -scaled_input };
                let shaped_input = self.saturate(abs_input, k);
                let attenuation = if abs_input <= 0.0001 { 1.0 } else { shaped_input / abs_input };
                let db_attenuation = 2.0f32.max(-linear_to_decibels(attenuation));
                let db_per_frame = db_attenuation / sat_release_frames;
                let sat_release_rate = decibels_to_linear(db_per_frame) - 1.0;
                let is_release = attenuation > detector_average;
                let rate = if is_release { sat_release_rate } else { 1.0 };
                detector_average += (attenuation - detector_average) * rate;
                detector_average = 1.0f32.min(detector_average);
                detector_average = ensure_finite(detector_average, 1.0);
                // exponential approach to desired gain
                if envelope_rate < 1.0 {
                    compressor_gain += (scaled_desired_gain - compressor_gain) * envelope_rate;
                } else {
                    compressor_gain *= envelope_rate;
                    compressor_gain = 1.0f32.min(compressor_gain);
                }
                // warp pre-compression gain to smooth out sharp exponential transition points
                let post_warp_compressor_gain = ((PI_OVER_TWO_FLOAT * compressor_gain) as f64).sin() as f32;
                let total_gain = linear_post_gain * post_warp_compressor_gain;
                // metering
                let db_real_gain = linear_to_decibels(post_warp_compressor_gain);
                if db_real_gain < self.metering_gain {
                    self.metering_gain = db_real_gain;
                } else {
                    self.metering_gain += (db_real_gain - self.metering_gain) * self.metering_release_k;
                }
                for j in 0..2 {
                    dst[j][frame_index] = self.pre_delay_buffers[j][pre_delay_read_index] * total_gain;
                }
                frame_index += 1;
                pre_delay_read_index = (pre_delay_read_index + 1) & MAX_PRE_DELAY_FRAMES_MASK;
                pre_delay_write_index = (pre_delay_write_index + 1) & MAX_PRE_DELAY_FRAMES_MASK;
            }
            self.pre_delay_read_index = pre_delay_read_index;
            self.pre_delay_write_index = pre_delay_write_index;
            self.detector_average = flush(detector_average);
            self.compressor_gain = flush(compressor_gain);
        }
        self.reduction = self.metering_gain;
    }
}

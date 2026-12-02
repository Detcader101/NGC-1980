//! A biquad's tail time, as Chrome computes it: a transcription of Chromium's `Biquad::TailFrame` with
//! `RepeatedRootResponse` and `RootFinder` (third_party/blink/renderer/platform/audio/biquad.cc, read from
//! chromium.googlesource.com at revision 0bb8befa5fc4e66a0f4831dd7820f98fd068e9d7, 2026-11-13). Chrome keeps
//! a filter running for this long after its input falls silent, then silences its output (and, the JS having dropped
//! it, lets it go): the renderer does the same ([`crate::render`]), so a one-shot's filter rings on exactly as long.
//!
//! The impulse response's tail is where `|h(n)|` falls below 1/32768 (one bit of 16-bit PCM), from the poles of
//! `H(z) = (b0 + b1/z + b2/z^2) / (1 + a1/z + a2/z^2)`: real and distinct, complex, or repeated.
//!
//! ----
//! Transcribed from Chromium. Copyright (C) 2010 Google Inc. All rights reserved.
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

use ngc_core::jsmath as m;

#[derive(Clone, Copy)]
struct C(f64, f64);
impl C {
    fn add(self, o: C) -> C {
        C(self.0 + o.0, self.1 + o.1)
    }
    fn sub(self, o: C) -> C {
        C(self.0 - o.0, self.1 - o.1)
    }
    fn mul(self, o: C) -> C {
        C(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    fn scale(self, k: f64) -> C {
        C(self.0 * k, self.1 * k)
    }
    fn div(self, o: C) -> C {
        let d = o.0 * o.0 + o.1 * o.1;
        C((self.0 * o.0 + self.1 * o.1) / d, (self.1 * o.0 - self.0 * o.1) / d)
    }
    fn abs(self) -> f64 {
        self.0.hypot(self.1)
    }
}

/// `RepeatedRootResponse`
fn repeated_root_response(n: f64, c1: f64, c2: f64, r: f64, log_eps: f64) -> f64 {
    (n - 2.0) * m::log(r.abs()) + m::log((c1 * (n + 1.0) * r * r + c2).abs()) - log_eps
}

/// `RootFinder` (regula falsi, Illinois variant)
#[allow(clippy::too_many_arguments)]
fn root_finder(
    mut low: f64,
    mut high: f64,
    mut f_low: f64,
    mut f_high: f64,
    log_eps: f64,
    c1: f64,
    c2: f64,
    r: f64,
) -> f64 {
    const ACCURACY_THRESHOLD: f64 = 0.5;
    const MAX_ITERATIONS: i32 = 10;
    let mut side = 0;
    let mut root = 0.0;
    for _ in 0..MAX_ITERATIONS {
        root = (f_low * high - f_high * low) / (f_low - f_high);
        if (high - low).abs() < ACCURACY_THRESHOLD * (high + low).abs() {
            break;
        }
        let fr = repeated_root_response(root, c1, c2, r, log_eps);
        if fr * f_high > 0.0 {
            high = root;
            f_high = fr;
            side = -1;
        } else if f_low * fr > 0.0 {
            low = root;
            f_low = fr;
            if side == 1 {
                f_high /= 2.0;
            }
            side = 1;
        } else {
            break;
        }
    }
    root
}

/// `Biquad::TailFrame` for the normalised coefficients `[b0, b1, b2, a1, a2]`.
pub fn tail_frame(c: &[f64; 5], max_frame: f64) -> f64 {
    const MAX_TAIL_AMPLITUDE: f64 = 1.0 / 32768.0;
    let [b0, b1, b2, a1, a2] = *c;
    if !a1.is_finite() || !a2.is_finite() || !b0.is_finite() || !b1.is_finite() || !b2.is_finite() {
        return 0.0;
    }
    let tail_frame;
    let discrim = a1 * a1 - 4.0 * a2;
    if discrim > 0.0 {
        let rplus = (-a1 + discrim.sqrt()) / 2.0;
        let rminus = (-a1 - discrim.sqrt()) / 2.0;
        let r1 = if rplus.abs() >= rminus.abs() { rplus } else { rminus };
        let r2 = a2 / r1;
        let c1 = (b0 * r1 * r1 + b1 * r1 + b2) / (r2 - r1);
        let c2 = (b0 * r2 * r2 + b1 * r2 + b2) / (r2 - r1);
        tail_frame = (1.0 + m::log(MAX_TAIL_AMPLITUDE / (c1.abs() + c2.abs())) / m::log(r1.abs())).max(0.0);
    } else if discrim < 0.0 {
        let x = -a1 / 2.0;
        let y = (-discrim).sqrt() / 2.0;
        let r1 = C(x, y);
        let r2 = C(x, -y);
        let r = x.hypot(y);
        if r == 1.0 {
            tail_frame = max_frame;
        } else {
            let num = |z: C| z.mul(z).scale(b0).add(z.scale(b1)).add(C(b2, 0.0));
            let c1 = num(r1).div(r2.sub(r1)).abs();
            let c2 = num(r2).div(r2.sub(r1)).abs();
            tail_frame =
                if c1 == 0.0 && c2 == 0.0 { 0.0 } else { 1.0 + m::log(MAX_TAIL_AMPLITUDE / (c1 + c2)) / m::log(r) };
        }
    } else {
        let r = -a1 / 2.0;
        if r == 0.0 {
            tail_frame = 2.0;
        } else if r.abs() >= 1.0 {
            tail_frame = f64::INFINITY;
        } else {
            let c1 = (b0 * r * r + b1 * r + b2) / (r * r);
            let c2 = b1 * r + 2.0 * b2;
            if c1 == 0.0 && c2 == 0.0 {
                tail_frame = 0.0;
            } else {
                let log_r = m::log(r.abs());
                let low = (-(1.0 + log_r) / log_r).clamp(1.0, max_frame - 1.0);
                let high = max_frame;
                let log_eps = m::log(MAX_TAIL_AMPLITUDE);
                let f_low = repeated_root_response(low, c1, c2, r, log_eps);
                let f_high = repeated_root_response(high, c1, c2, r, log_eps);
                tail_frame = if f_low <= 0.0 {
                    0.0
                } else if f_high >= 0.0 {
                    high
                } else {
                    root_finder(low, high, f_low, f_high, log_eps, c1, c2, r)
                };
            }
        }
    }
    tail_frame
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_one_pole_like_lowpass_rings_for_its_decay() {
        // a resonant pair at radius 0.99: the tail is where 0.99^n falls below 1/32768 / C
        let r: f64 = 0.99;
        let th: f64 = 0.3;
        let c = [0.01, 0.0, 0.0, -2.0 * r * th.cos(), r * r];
        let n = tail_frame(&c, 30.0 * 48000.0);
        assert!(n > 500.0 && n < 1000.0, "{n}");
        // a wire: no tail
        assert_eq!(tail_frame(&[1.0, 0.0, 0.0, 0.0, 0.0], 1e6), 2.0);
    }
}

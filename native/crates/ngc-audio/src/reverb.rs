//! `ConvolverNode`, as Chrome computes it: a transcription of Chromium's convolution reverb, read from
//! chromium.googlesource.com at tag 156.0.8078.47 (the A/B's browser), 2026-11-14:
//! third_party/blink/renderer/platform/audio/reverb.cc (`Reverb`, `CalculateNormalizationScale`),
//! reverb_convolver.cc (`ReverbConvolver`), reverb_convolver_stage.cc (`ReverbConvolverStage`),
//! reverb_accumulation_buffer.cc, fft_convolver.cc (`FFTConvolver`), direct_convolver.cc (`DirectConvolver`),
//! fft_frame.cc (`FFTFrame`: `DoFFT`, `DoInverseFFT`, `DoPaddedFFT`, `ScaleFFT`, `Multiply`), rustfft_ffi.rs (the real
//! FFT Chrome's `FFTFrame` calls: a half-size complex FFT from the `rustfft` crate, packed and unpacked), the x86
//! paths of vector_math (cpu/x86/vector_math_x86.h, vector_math_impl.h: `Vsvesq`, `Conv`, `Zvmul`, `Vadd`, `Vsmul`, on
//! a CPU with AVX), and modules/webaudio/convolver_handler.cc (`kMaxFftSize = 8192`, the output's channel count).
//!
//! What it does: each response channel is convolved by its own `ReverbConvolver` (at least two: a mono response is
//! used twice), each a chain of stages over consecutive pieces of the response: a direct convolution of the first 64
//! frames (summed in float, newest frame last, as the AVX `Conv` sums), then FFT stages of 128, 256, ... frames up to
//! 8192, each delayed (a pre-delay ring and a post-delay into the accumulation buffer) so that the sum of all stages
//! is the exact convolution with no latency; the stages of the second convolver are staggered one quantum later
//! (`convolver_render_phase`). Input matrixing as `Reverb::Process`: stereo in, left with the first, right with the
//! second; mono in with a stereo response, the mono input through both; mono in with a mono response, mono out.
//! The normalisation is `CalculateNormalizationScale` in float (the sum of squares as the AVX `Vsvesq` sums it: eight
//! lanes, then the lanes in order; the response's memory assumed 32-byte aligned), `fdlibm::powf(10, -58 * 0.05f)`.
//! The complex FFTs are [`crate::rustfft`]'s.
//!
//! Everything is allocated by [`Reverb::new`] (on the game thread); [`Reverb::process`] does not allocate.
//!
//! ----
//! Transcribed from Chromium. reverb.cc, reverb_convolver.cc, reverb_convolver_stage.cc,
//! reverb_accumulation_buffer.cc, fft_convolver.cc: Copyright (C) 2010 Google Inc. All rights reserved.
//! direct_convolver.cc: Copyright (C) 2012 Intel Inc. All rights reserved. fft_frame.cc: Copyright (C) 2010 Google
//! Inc. All rights reserved. vector_math: Copyright (C) 2010, Google Inc. All rights reserved. rustfft_ffi.rs,
//! convolver_handler.cc: Copyright The Chromium Authors.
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
//! LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
//! CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
//! SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

use crate::render::QUANTUM;
use crate::rustfft::{C32, ComplexFft};
use ngc_core::jsmath as m;

type Block = [f32; QUANTUM];

/// `ReverbConvolver::kMinFFTSize`
const MIN_FFT_SIZE: usize = 128;
/// convolver_handler.cc `kMaxFftSize`
pub const MAX_FFT_SIZE: usize = 8192;

// ------------------------------------------------------------------------------------------------ vector_math (x86)

/// `vector_math::Vsvesq` on x86 with AVX, for data starting on a 32-byte boundary: `SplitFramesToProcess` gives no
/// alignment frames, the AVX part (multiples of 8: eight lane sums, then the lanes summed in order), then SSE (4),
/// then scalar; the parts' sums added to a float from 0.
fn vsvesq(x: &[f32]) -> f32 {
    let n = x.len();
    let lanes = |part: &[f32], w: usize| -> f32 {
        let mut acc = [0f32; 8];
        for chunk in part.chunks_exact(w) {
            for (a, v) in acc.iter_mut().zip(chunk) {
                *a += *v * *v;
            }
        }
        let mut s = 0f32;
        for a in &acc[..w] {
            s += *a;
        }
        s
    };
    let (avx, rest) = if n >= 8 { (n & !7, n - (n & !7)) } else { (0, n) };
    let sse = rest & !3;
    let mut sum = 0f32;
    if avx > 0 {
        sum += lanes(&x[..avx], 8);
    }
    if sse > 0 {
        sum += lanes(&x[avx..avx + sse], 4);
    }
    if avx + sse < n {
        let mut s = 0f32;
        for v in &x[avx + sse..] {
            s += *v * *v;
        }
        sum += s;
    }
    sum
}

/// `fdlibm::powf`: V8's fdlibm `pow` of the floats, as a float.
fn fdlibm_powf(x: f32, y: f32) -> f32 {
    m::pow(x as f64, y as f64) as f32
}

/// reverb.cc `CalculateNormalizationScale`, in float as there.
fn normalization_scale(channels: &[&[f32]], length: usize, sample_rate: f32) -> f32 {
    const GAIN_CALIBRATION: f32 = -58.0;
    const GAIN_CALIBRATION_SAMPLE_RATE: f32 = 44100.0;
    const MIN_POWER: f32 = 0.000125;
    let mut power = 0f32;
    for c in channels {
        power += vsvesq(&c[..length]);
    }
    // `sqrt(power / (number_of_channels * length))`: an unsigned product converted to float, the float overload
    power = (power / (channels.len() as u32 * length as u32) as f32).sqrt();
    if !power.is_finite() || power < MIN_POWER {
        power = MIN_POWER;
    }
    let mut scale = 1.0 / power;
    scale *= fdlibm_powf(10.0, GAIN_CALIBRATION * 0.05);
    if sample_rate != 0.0 {
        scale *= GAIN_CALIBRATION_SAMPLE_RATE / sample_rate;
    }
    if channels.len() == 4 {
        scale *= 0.5;
    }
    scale
}

// ------------------------------------------------------------------------------------------------ FFTFrame

/// rustfft_ffi.rs `RustFft` (the even strategy: every size here is a power of two) and fft_frame.cc `FFTFrame`: the
/// packed spectrum (`real[0]` the DC, `imag[0]` the Nyquist), its buffers.
pub(crate) struct FftFrame {
    size: usize,
    half: usize,
    fwd: ComplexFft,
    inv: ComplexFft,
    /// `0.5 * e^(-2 pi i k / size)` (computed in double, rounded)
    twiddles: Vec<C32>,
    limit: usize,
    middle: Option<usize>,
    complex: Vec<C32>,
    scratch: Vec<C32>,
    /// `1 / half` in float
    scale: f32,
    pub(crate) real: Vec<f32>,
    pub(crate) imag: Vec<f32>,
}

impl FftFrame {
    pub(crate) fn new(size: usize) -> FftFrame {
        assert!(size.is_multiple_of(2), "odd FFT sizes are not used by the convolver");
        let half = size / 2;
        let (fwd, inv) = (ComplexFft::new(half, false), ComplexFft::new(half, true));
        let twiddles = (0..half)
            .map(|k| {
                let angle = -2.0 * std::f64::consts::PI * (k as f64) / (size as f64);
                let (sin, cos) = angle.sin_cos();
                C32::new((0.5 * cos) as f32, (0.5 * sin) as f32)
            })
            .collect();
        let limit = (half - 1) / 2;
        let middle = if half.is_multiple_of(2) { Some(half / 2) } else { None };
        let scratch = vec![C32::default(); fwd.scratch_len().max(inv.scratch_len())];
        FftFrame {
            size,
            half,
            fwd,
            inv,
            twiddles,
            limit,
            middle,
            complex: vec![C32::default(); half],
            scratch,
            scale: 1.0 / (half as f32),
            real: vec![0.0; size.div_ceil(2)],
            imag: vec![0.0; size.div_ceil(2)],
        }
    }

    /// `FFTFrame::DoFFT` -> `do_fft_even`
    fn do_fft(&mut self, data: &[f32]) {
        for (k, c) in self.complex.iter_mut().enumerate() {
            *c = C32::new(data[2 * k], data[2 * k + 1]);
        }
        self.fwd.process(&mut self.complex, &mut self.scratch);
        // `reconstruct_real_fft_even`
        let (z, tw, half) = (&self.complex, &self.twiddles, self.half);
        let (re, im) = (&mut self.real, &mut self.imag);
        re[0] = z[0].re + z[0].im;
        im[0] = z[0].re - z[0].im;
        for k in 1..=self.limit {
            let (z_k, z_mk) = (z[k], z[half - k]);
            let f_even = C32::new(0.5 * (z_k.re + z_mk.re), 0.5 * (z_k.im - z_mk.im));
            let f_odd_unscaled = C32::new(z_k.im + z_mk.im, -(z_k.re - z_mk.re));
            let w_f_odd = tw[k] * f_odd_unscaled;
            let x_k = f_even + w_f_odd;
            let x_mk_conj = f_even - w_f_odd;
            re[k] = x_k.re;
            im[k] = x_k.im;
            re[half - k] = x_mk_conj.re;
            im[half - k] = -x_mk_conj.im;
        }
        if let Some(k) = self.middle {
            re[k] = z[k].re;
            im[k] = -z[k].im;
        }
    }

    /// `FFTFrame::DoInverseFFT` -> `do_inverse_fft_even`
    pub(crate) fn do_inverse_fft(&mut self, data: &mut [f32]) {
        let (re, im, tw, half) = (&self.real, &self.imag, &self.twiddles, self.half);
        let z = &mut self.complex;
        // `prepare_inverse_fft_even`
        z[0] = C32::new(0.5 * (re[0] + im[0]), 0.5 * (re[0] - im[0]));
        for k in 1..=self.limit {
            let x_k = C32::new(re[k], im[k]);
            let x_mk_conj = C32::new(re[half - k], -im[half - k]);
            let f_even = (x_k + x_mk_conj).scale(0.5);
            let x_diff = x_k - x_mk_conj;
            let f_odd = tw[k].conj() * x_diff;
            let i_f_odd = C32::new(-f_odd.im, f_odd.re);
            z[k] = f_even + i_f_odd;
            z[half - k] = (f_even - i_f_odd).conj();
        }
        if let Some(k) = self.middle {
            z[k] = C32::new(re[k], -im[k]);
        }
        self.inv.process(z, &mut self.scratch);
        for (k, c) in z.iter().enumerate() {
            data[2 * k] = c.re * self.scale;
            data[2 * k + 1] = c.im * self.scale;
        }
    }

    /// `FFTFrame::DoPaddedFFT`
    fn do_padded_fft(&mut self, data: &[f32]) {
        let mut padded = vec![0f32; self.size];
        padded[..data.len()].copy_from_slice(data);
        self.do_fft(&padded);
    }

    /// `FFTFrame::ScaleFFT` (`Vsmul`)
    fn scale_fft(&mut self, factor: f32) {
        for v in self.real.iter_mut().chain(self.imag.iter_mut()) {
            *v *= factor;
        }
    }

    /// `FFTFrame::Multiply` (`Zvmul`, then the packed DC and Nyquist)
    fn multiply(&mut self, kr: &[f32], ki: &[f32]) {
        let (real0, imag0) = (self.real[0], self.imag[0]);
        for i in 0..self.real.len() {
            let (r1, i1, r2, i2) = (self.real[i], self.imag[i], kr[i], ki[i]);
            self.real[i] = r1 * r2 - i1 * i2;
            self.imag[i] = r1 * i2 + i1 * r2;
        }
        self.real[0] = real0 * kr[0];
        self.imag[0] = imag0 * ki[0];
    }
}

// ------------------------------------------------------------------------------------------------ convolvers

/// fft_convolver.cc `FFTConvolver`
struct FftConvolver {
    frame: FftFrame,
    read_write_index: usize,
    /// the second half is always zero
    input: Vec<f32>,
    output: Vec<f32>,
    last_overlap: Vec<f32>,
}

impl FftConvolver {
    fn new(fft_size: usize) -> FftConvolver {
        FftConvolver {
            frame: FftFrame::new(fft_size),
            read_write_index: 0,
            input: vec![0.0; fft_size],
            output: vec![0.0; fft_size],
            last_overlap: vec![0.0; fft_size / 2],
        }
    }

    fn process(&mut self, kr: &[f32], ki: &[f32], mut source: &[f32], dest: &mut [f32]) {
        let half = self.frame.size / 2;
        let mut d = 0;
        while !source.is_empty() {
            let n = source.len().min(half - self.read_write_index);
            let rw = self.read_write_index;
            self.input[rw..rw + n].copy_from_slice(&source[..n]);
            source = &source[n..];
            dest[d..d + n].copy_from_slice(&self.output[rw..rw + n]);
            d += n;
            self.read_write_index += n;
            if self.read_write_index == half {
                self.frame.do_fft(&self.input);
                self.frame.multiply(kr, ki);
                self.frame.do_inverse_fft(&mut self.output);
                // `Vadd(output, last_overlap, output)`
                for i in 0..half {
                    self.output[i] += self.last_overlap[i];
                }
                self.last_overlap.copy_from_slice(&self.output[half..]);
                self.read_write_index = 0;
            }
        }
    }
}

/// direct_convolver.cc `DirectConvolver` with the AVX `vector_math::Conv` (a kernel of 64: a multiple of 8)
struct DirectConvolver {
    kernel: Vec<f32>,
    buffer: Vec<f32>,
}

impl DirectConvolver {
    fn new(kernel: Vec<f32>) -> DirectConvolver {
        let n = kernel.len();
        DirectConvolver { kernel, buffer: vec![0.0; n - 1 + QUANTUM] }
    }

    fn process(&mut self, source: &[f32], dest: &mut [f32]) {
        let ks = self.kernel.len();
        let history = ks - 1;
        let frames = dest.len();
        self.buffer[history..history + frames].copy_from_slice(&source[..frames]);
        // `Conv`: per frame, a float sum from 0 of `filter[-k] * source[i + k]`, k from 0 up (the kernel reversed:
        // its last tap first, each product rounded, then added)
        for (i, out) in dest.iter_mut().enumerate() {
            let mut sum = 0f32;
            for k in 0..ks {
                sum += self.kernel[ks - 1 - k] * self.buffer[i + k];
            }
            *out = sum;
        }
        self.buffer.copy_within(frames..frames + history, 0);
    }
}

/// reverb_accumulation_buffer.cc `ReverbAccumulationBuffer`
struct AccumulationBuffer {
    buffer: Vec<f32>,
    read_index: usize,
}

impl AccumulationBuffer {
    fn read_and_clear(&mut self, dest: &mut [f32]) {
        let len = self.buffer.len();
        let n = dest.len();
        let n1 = n.min(len - self.read_index);
        let n2 = n - n1;
        let ri = self.read_index;
        dest[..n1].copy_from_slice(&self.buffer[ri..ri + n1]);
        self.buffer[ri..ri + n1].fill(0.0);
        if n2 > 0 {
            dest[n1..].copy_from_slice(&self.buffer[..n2]);
            self.buffer[..n2].fill(0.0);
        }
        self.read_index = (self.read_index + n) % len;
    }

    fn update_read_index(&self, read_index: &mut usize, n: usize) {
        *read_index = (*read_index + n) % self.buffer.len();
    }

    fn accumulate(&mut self, source: &[f32], read_index: &mut usize, delay: usize) {
        let n = source.len();
        let len = self.buffer.len();
        let wi = (*read_index + delay) % len;
        *read_index = (*read_index + n) % len;
        let n1 = n.min(len - wi);
        let n2 = n - n1;
        for i in 0..n1 {
            self.buffer[wi + i] += source[i];
        }
        for i in 0..n2 {
            self.buffer[i] += source[n1 + i];
        }
    }
}

enum StageKind {
    Direct(DirectConvolver),
    Fft { kr: Vec<f32>, ki: Vec<f32>, conv: Box<FftConvolver> },
}

/// reverb_convolver_stage.cc `ReverbConvolverStage`
struct Stage {
    kind: StageKind,
    accumulation_read_index: usize,
    pre_delay_length: usize,
    post_delay_length: usize,
    pre_read_write_index: usize,
    frames_processed: usize,
    pre_delay: Vec<f32>,
    temporary: Vec<f32>,
}

impl Stage {
    #[allow(clippy::too_many_arguments)]
    fn new(
        response: &[f32],
        stage_offset: usize,
        stage_length: usize,
        fft_size: usize,
        render_phase: usize,
        scale: f32,
        direct: bool,
    ) -> Stage {
        let reverb_total_latency = 0;
        let kind = if !direct {
            let mut k = FftFrame::new(fft_size);
            k.do_padded_fft(&response[stage_offset..stage_offset + stage_length]);
            if scale != 1.0 {
                k.scale_fft(scale);
            }
            StageKind::Fft { kr: k.real, ki: k.imag, conv: Box::new(FftConvolver::new(fft_size)) }
        } else {
            let mut kernel = vec![0f32; fft_size / 2];
            kernel[..stage_length].copy_from_slice(&response[..stage_length]);
            if scale != 1.0 {
                for v in &mut kernel[..stage_length] {
                    *v *= scale;
                }
            }
            StageKind::Direct(DirectConvolver::new(kernel))
        };
        let mut total_delay = stage_offset + reverb_total_latency;
        let half = fft_size / 2;
        if !direct && total_delay >= half {
            total_delay -= half;
        }
        let max_pre_delay_length = half.min(total_delay);
        let mut pre = if total_delay > 0 { render_phase % max_pre_delay_length } else { 0 };
        pre = (pre / QUANTUM) * QUANTUM;
        if pre > total_delay {
            pre = 0;
        }
        let post = total_delay - pre;
        let size = if pre < fft_size { fft_size } else { pre };
        let size = size.max(QUANTUM);
        Stage {
            kind,
            accumulation_read_index: 0,
            pre_delay_length: pre,
            post_delay_length: post,
            pre_read_write_index: 0,
            frames_processed: 0,
            pre_delay: vec![0.0; size],
            temporary: vec![0.0; QUANTUM],
        }
    }

    fn process(&mut self, source: &[f32], acc: &mut AccumulationBuffer) {
        let n = source.len();
        let pre = self.pre_delay_length;
        if self.frames_processed < pre {
            acc.update_read_index(&mut self.accumulation_read_index, n);
        } else {
            // the source: the pre-delay ring at its index (before this quantum is written into it), or the input; the
            // output into the temporary buffer, or (no pre-delay) into the pre-delay buffer used as one
            let (src, tmp): (&[f32], &mut [f32]) = if pre > 0 {
                let rw = self.pre_read_write_index;
                (&self.pre_delay[rw..rw + n], &mut self.temporary[..n])
            } else {
                (source, &mut self.pre_delay[..n])
            };
            match &mut self.kind {
                StageKind::Direct(d) => d.process(src, tmp),
                StageKind::Fft { kr, ki, conv } => conv.process(kr, ki, src, tmp),
            }
            acc.accumulate(tmp, &mut self.accumulation_read_index, self.post_delay_length);
        }
        if pre > 0 {
            let rw = self.pre_read_write_index;
            self.pre_delay[rw..rw + n].copy_from_slice(source);
            self.pre_read_write_index += n;
            if self.pre_read_write_index >= pre {
                self.pre_read_write_index = 0;
            }
        }
        self.frames_processed += n;
    }
}

/// reverb_convolver.cc `ReverbConvolver`: one response channel.
struct ReverbConvolver {
    stages: Vec<Stage>,
    acc: AccumulationBuffer,
}

impl ReverbConvolver {
    fn new(response: &[f32], phase: usize, scale: f32) -> ReverbConvolver {
        let total = response.len();
        let acc = AccumulationBuffer { buffer: vec![0.0; total + QUANTUM], read_index: 0 };
        let mut stages = Vec::new();
        let (mut stage_offset, mut i, mut fft_size) = (0usize, 0usize, MIN_FFT_SIZE);
        while stage_offset < total {
            let mut stage_size = fft_size / 2;
            if stage_size + stage_offset > total {
                stage_size = total - stage_offset;
            }
            let render_phase = phase + i * QUANTUM;
            let direct = stage_offset == 0;
            stages.push(Stage::new(response, stage_offset, stage_size, fft_size, render_phase, scale, direct));
            stage_offset += stage_size;
            i += 1;
            if !direct {
                fft_size *= 2;
            }
            if fft_size > MAX_FFT_SIZE {
                fft_size = MAX_FFT_SIZE;
            }
        }
        ReverbConvolver { stages, acc }
    }

    fn process(&mut self, source: &[f32], dest: &mut [f32]) {
        for s in &mut self.stages {
            s.process(source, &mut self.acc);
        }
        self.acc.read_and_clear(dest);
    }
}

/// reverb.cc `Reverb`: the response's convolvers and the input / output matrixing.
pub struct Reverb {
    /// the response's length in frames (`ImpulseResponseLength`)
    pub length: usize,
    response_channels: usize,
    convolvers: Vec<ReverbConvolver>,
    temp: [Block; 2],
}

impl Reverb {
    /// `Reverb::TryCreate(response, 128, kMaxFftSize, normalize)`: 1, 2 or 4 channels of `length` frames.
    pub fn new(channels: &[&[f32]], length: usize, sample_rate: f32, normalize: bool) -> Reverb {
        let scale = if normalize { normalization_scale(channels, length, sample_rate) } else { 1.0 };
        let n = channels.len().max(2);
        let mut phase = 0;
        let convolvers = (0..n)
            .map(|i| {
                let c = ReverbConvolver::new(&channels[i.min(channels.len() - 1)][..length], phase, scale);
                phase += QUANTUM;
                c
            })
            .collect();
        Reverb { length, response_channels: channels.len(), convolvers, temp: [[0.0; QUANTUM]; 2] }
    }

    /// `ConvolverHandler::ComputeNumberOfOutputChannels(input, response)`: the output bus's channels.
    pub fn output_channels(&self, in_ch: usize) -> usize {
        in_ch.max(self.response_channels).clamp(1, 2)
    }

    /// `Reverb::Process` on one quantum; returns the output's channel count.
    pub fn process(&mut self, x: &[Block; 2], in_ch: usize, out: &mut [Block; 2]) -> usize {
        let out_ch = self.output_channels(in_ch);
        let rc = self.response_channels;
        let [o0, o1] = out;
        match (in_ch, rc, out_ch) {
            (2, 1 | 2, 2) => {
                self.convolvers[0].process(&x[0], o0);
                self.convolvers[1].process(&x[1], o1);
            }
            (1, 2, 2) => {
                self.convolvers[0].process(&x[0], o0);
                self.convolvers[1].process(&x[0], o1);
            }
            (1, 1, _) => self.convolvers[0].process(&x[0], o0),
            (2, 4, 2) | (1, 4, 2) => {
                let r = if in_ch == 2 { 1 } else { 0 };
                self.convolvers[0].process(&x[0], o0);
                self.convolvers[1].process(&x[0], o1);
                let [t0, t1] = &mut self.temp;
                self.convolvers[2].process(&x[r], t0);
                self.convolvers[3].process(&x[r], t1);
                // `destination_bus->SumFrom(*temp_buffer_)`
                for i in 0..QUANTUM {
                    o0[i] += t0[i];
                    o1[i] += t1[i];
                }
            }
            _ => {
                *o0 = [0.0; QUANTUM];
                *o1 = [0.0; QUANTUM];
            }
        }
        out_ch
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stages add up to the exact convolution (to float rounding), with no latency.
    #[test]
    fn reverb_is_the_convolution() {
        let len = 20000;
        let mut r = ngc_core::rng::Mulberry32::new(7);
        let ir: Vec<f32> =
            (0..len).map(|i| ((r.next_f64() * 2.0 - 1.0) * (-(i as f64) / 4000.0).exp()) as f32).collect();
        let x: Vec<f32> = (0..QUANTUM * 200).map(|_| (r.next_f64() * 2.0 - 1.0) as f32).collect();
        let mut rv = Reverb::new(&[&ir], len, 48000.0, false);
        let mut got = Vec::new();
        for q in 0..200 {
            let mut b = [[0f32; QUANTUM]; 2];
            b[0].copy_from_slice(&x[q * QUANTUM..(q + 1) * QUANTUM]);
            let mut o = [[0f32; QUANTUM]; 2];
            assert_eq!(rv.process(&b, 1, &mut o), 1);
            got.extend_from_slice(&o[0]);
        }
        let mut worst = 0f64;
        for n in (0..got.len()).step_by(97) {
            let mut want = 0f64;
            for k in 0..len.min(n + 1) {
                want += ir[k] as f64 * x[n - k] as f64;
            }
            worst = worst.max((got[n] as f64 - want).abs());
        }
        assert!(worst < 1e-3, "worst {worst}");
    }
}

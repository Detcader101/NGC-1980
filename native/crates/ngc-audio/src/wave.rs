//! Oscillator waveforms: `PeriodicWave` and the four basic types, band-limited.
//!
//! The specification (§ 1.28.4 Waveform Generation, § 1.28.5 Waveform Normalization, § 1.26.5 Basic Waveform Phase,
//! § 1.28.6 Oscillator Coefficients) defines the waveform `x(t) = sum_{k=1}^{L-1} a[k] cos 2 pi k t + b[k] sin 2 pi k t`,
//! normalised (unless `disableNormalization`) by its largest magnitude over `N` points, `N` a power of two; the basic
//! types are such waves with `b[n]` = sine: `1` at `n = 1`; square: `2 / (n pi) (1 - (-1)^n)`; sawtooth:
//! `(-1)^(n+1) 2 / (n pi)`; triangle: `8 sin(n pi / 2) / (pi n)^2`. It leaves how to avoid aliasing to the browser.
//!
//! This does what Chrome does (measured with tools/audio-ab.mjs; the structure follows Chromium's PeriodicWave, which
//! the specification does not describe): a table of 4096 points per wave at 44.1 / 48 kHz (2048 at or below 24 kHz,
//! 16384 above 88.2 kHz), 3 tables per octave (36 at 4096 points) with fewer partials each, the partials kept in table
//! `r` being `floor(2^(-r / 3) * N / 2)`; the table for a frequency is chosen so the highest partial stays below
//! Nyquist, and two neighbouring tables are mixed linearly by the fractional table index; within a table, linear
//! interpolation between points. The normalisation factor is taken from the table with every partial and applied
//! to all of them. Built on the thread that creates the wave (the game's), never on the audio thread.
//!
//! The tables are built as Chromium builds them (`PeriodicWaveHandler::CreateBandLimitedTables` and
//! `GenerateBasicWaveform`, tag 156.0.8078.47: the coefficients in float, Chrome's inverse real FFT, which is rustfft's
//! [`crate::rustfft`], the normalisation in float): every oscillator tape of the A/B is then bit-identical with Chrome.
//! (Until the third pass they came from a double-precision FFT: -140 dB, and -124 dB under frequency modulation.)

use std::sync::Arc;

/// The table length Chrome uses at this sample rate.
pub fn table_size(sample_rate: f64) -> usize {
    if sample_rate <= 24000.0 {
        2048
    } else if sample_rate <= 88200.0 {
        4096
    } else {
        16384
    }
}

const BANDS_PER_OCTAVE: f64 = 3.0;
const CENTS_PER_RANGE: f64 = 1200.0 / BANDS_PER_OCTAVE;

/// A wave's band-limited tables.
#[derive(Debug)]
pub struct WaveTables {
    pub size: usize,
    /// table `r` keeps the partials up to `partials(r)`; table 0 has them all
    pub tables: Vec<Vec<f32>>,
    /// Nyquist / (size / 2): the frequency whose table-0 partials reach Nyquist
    pub lowest_fundamental: f64,
    /// table points per second of phase at 1 Hz: size / sample rate
    pub rate_scale: f64,
}

/// The basic oscillator types (`custom` is a [`WaveTables`] of its own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basic {
    Sine,
    Square,
    Sawtooth,
    Triangle,
}

impl Basic {
    pub fn parse(s: &str) -> Option<Basic> {
        Some(match s {
            "sine" => Basic::Sine,
            "square" => Basic::Square,
            "sawtooth" => Basic::Sawtooth,
            "triangle" => Basic::Triangle,
            _ => return None,
        })
    }
}

impl WaveTables {
    /// `createPeriodicWave(real, imag, { disableNormalization })`: Chromium's
    /// `PeriodicWaveHandler::CreateBandLimitedTables` (modules/webaudio/periodic_wave_handler.cc, tag 156.0.8078.47;
    /// BSD-3-Clause, Copyright (C) 2012 Google Inc.): per range, the coefficients times the table size in float (the
    /// imaginary parts negated), the partials above `NumberOfPartialsForRange` and the DC zeroed, Chrome's inverse
    /// real FFT (`FFTFrame`: rustfft, [`crate::rustfft`]), the normalisation `1 / max |x|` of the first table in
    /// float (0.5 when disabled) applied to every table in float.
    pub fn new(real: &[f32], imag: &[f32], disable_normalization: bool, sample_rate: f64) -> WaveTables {
        let n = table_size(sample_rate);
        let half = n / 2;
        let comps = real.len().min(half);
        // `number_of_ranges_ = 0.5 + kNumberOfOctaveBands * log2f(PeriodicWaveSize())`
        let ranges = (0.5f32 + 3.0 * (n as f32).log2()) as usize;
        let mut frame = crate::reverb::FftFrame::new(n);
        let mut normalization_scale = 0.5f32;
        let mut tables = Vec::with_capacity(ranges);
        for r in 0..ranges {
            let scale = n as f32;
            for i in 0..comps {
                frame.real[i] = real[i] * scale;
                frame.imag[i] = imag[i] * -scale;
            }
            // `NumberOfPartialsForRange`: `pow(2, -cents / 1200)` (double) into a float, times the most partials
            let cents_to_cull = r as f32 * CENTS_PER_RANGE as f32;
            let culling_scale = 2f64.powf((-cents_to_cull / 1200.0) as f64) as f32;
            let partials = (culling_scale * half as f32) as usize;
            for i in comps.min(partials + 1)..half {
                frame.real[i] = 0.0;
                frame.imag[i] = 0.0;
            }
            frame.real[0] = 0.0;
            frame.imag[0] = 0.0;
            let mut table = vec![0f32; n];
            frame.do_inverse_fft(&mut table);
            if !disable_normalization && r == 0 {
                let max_value = table.iter().fold(0f32, |p, v| p.max(v.abs()));
                if max_value != 0.0 {
                    normalization_scale = 1.0 / max_value;
                }
            }
            for v in &mut table {
                *v *= normalization_scale;
            }
            tables.push(table);
        }
        WaveTables {
            size: n,
            tables,
            lowest_fundamental: sample_rate / 2.0 / half as f64,
            rate_scale: n as f64 / sample_rate,
        }
    }

    /// A basic type's tables: Chromium's `GenerateBasicWaveform` (the coefficients in float, `2 / (n * kPiFloat)`).
    pub fn basic(ty: Basic, sample_rate: f64) -> WaveTables {
        let half = table_size(sample_rate) / 2;
        let real = vec![0.0f32; half];
        let mut imag = vec![0.0f32; half];
        const PI_FLOAT: f32 = std::f32::consts::PI;
        for (n, b) in imag.iter_mut().enumerate().skip(1) {
            let pi_factor = 2.0 / (n as f32 * PI_FLOAT);
            *b = match ty {
                Basic::Sine => {
                    if n == 1 {
                        1.0
                    } else {
                        0.0
                    }
                }
                Basic::Square => {
                    if n & 1 == 1 {
                        2.0 * pi_factor
                    } else {
                        0.0
                    }
                }
                Basic::Sawtooth => pi_factor * if n & 1 == 1 { 1.0 } else { -1.0 },
                Basic::Triangle => {
                    if n & 1 == 1 {
                        2.0 * (pi_factor * pi_factor) * if ((n - 1) >> 1) & 1 == 1 { -1.0 } else { 1.0 }
                    } else {
                        0.0
                    }
                }
            };
        }
        WaveTables::new(&real, &imag, false, sample_rate)
    }

    /// The two tables for a frequency and the mix between them: (fewer partials, more partials, factor), the sample
    /// being `(1 - factor) * more + factor * fewer`.
    #[inline]
    pub fn pick(&self, frequency: f64) -> (usize, usize, f32) {
        let f = frequency.abs() as f32;
        let ratio = if f > 0.0 { f / self.lowest_fundamental as f32 } else { 0.5 };
        let cents = ratio.log2() * 1200.0;
        let last = (self.tables.len() - 1) as f32;
        let range = (1.0 + cents / CENTS_PER_RANGE as f32).max(0.0).min(last);
        let r1 = range as usize;
        let r2 = if r1 < self.tables.len() - 1 { r1 + 1 } else { r1 };
        (r2, r1, range - r1 as f32)
    }
}

/// The basic types' tables at one sample rate, built once and shared.
#[derive(Clone, Debug)]
pub struct BasicTables {
    pub sine: Arc<WaveTables>,
    pub square: Arc<WaveTables>,
    pub sawtooth: Arc<WaveTables>,
    pub triangle: Arc<WaveTables>,
}

impl BasicTables {
    pub fn new(sample_rate: f64) -> BasicTables {
        BasicTables {
            sine: Arc::new(WaveTables::basic(Basic::Sine, sample_rate)),
            square: Arc::new(WaveTables::basic(Basic::Square, sample_rate)),
            sawtooth: Arc::new(WaveTables::basic(Basic::Sawtooth, sample_rate)),
            triangle: Arc::new(WaveTables::basic(Basic::Triangle, sample_rate)),
        }
    }
    pub fn get(&self, ty: Basic) -> &Arc<WaveTables> {
        match ty {
            Basic::Sine => &self.sine,
            Basic::Square => &self.square,
            Basic::Sawtooth => &self.sawtooth,
            Basic::Triangle => &self.triangle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn sine_table_is_a_sine() {
        let w = WaveTables::basic(Basic::Sine, 48000.0);
        assert_eq!((w.size, w.tables.len()), (4096, 36));
        for (i, v) in w.tables[0].iter().enumerate().step_by(97) {
            assert!((*v as f64 - (2.0 * PI * i as f64 / 4096.0).sin()).abs() < 1e-6);
        }
    }
}

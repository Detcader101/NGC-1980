//! The complex FFTs Chrome's `FFTFrame` runs (through rustfft_ffi.rs): the `rustfft` crate's, version 6.4.1 (as
//! vendored by Chromium 156: third_party/rust/rustfft/v6, features `avx`, `sse`, `neon`), as `FftPlanner::new()`
//! plans them on an x86-64 CPU with AVX and FMA (`FftPlannerAvx`, `f32`), for the lengths Chrome's `FFTFrame` asks
//! of it here (64 to 8192, powers of two: the convolver's stages, the oscillators' tables): `Butterfly64Avx`,
//! `Butterfly128Avx`, `Butterfly256Avx`, `Butterfly512Avx`, and `MixedRadix4xnAvx` / `MixedRadix8xnAvx` over them
//! (the planner's choices: 1024 = 4 x 256, 2048 = 8 x 256, 4096 = 8 x 512, 8192 = 4 x (8 x 256)). Read from the
//! crate's source (crates.io, rustfft-6.4.1: src/avx/avx_planner.rs, avx_vector.rs, avx32_butterflies.rs,
//! avx32_utils.rs, avx_mixed_radix.rs, twiddles.rs), 2026-11-14.
//!
//! The AVX code is transcribed lane for lane on plain floats: a vector `V` is four complex numbers (eight lanes, the
//! even lanes the real parts); `_mm256_add_ps` / `sub` / `mul` are the lanes' float operations, the fused
//! `_mm256_fmadd_ps` / `fnmadd` / `fmaddsub` / `fmsubadd` are [`f32::mul_add`] (one rounding, as the instruction),
//! the shuffles, permutes and transposes move numbers without touching them, `xor` with a sign mask is a negation.
//! The results are the instructions' bit for bit, on any CPU (where FMA is not compiled in, `mul_add` is the C
//! library's `fmaf`: slower, the same numbers). Other lengths (not asked for) fall back to a plain radix-2 transform,
//! not rustfft's.
//!
//! ----
//! rustfft: Copyright (c) 2015 The RustFFT Developers. Licensed under the MIT license (or the Apache License,
//! Version 2.0, at your option):
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
//! documentation files (the "Software"), to deal in the Software without restriction, including without limitation
//! the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and
//! to permit persons to whom the Software is furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all copies or substantial portions of
//! the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO
//! THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF
//! CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS
//! IN THE SOFTWARE.

/// `num_complex::Complex<f32>` with its operators as num-complex writes them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct C32 {
    pub re: f32,
    pub im: f32,
}

impl C32 {
    #[inline]
    pub const fn new(re: f32, im: f32) -> C32 {
        C32 { re, im }
    }
    /// `a * t`
    #[inline]
    pub fn scale(self, t: f32) -> C32 {
        C32::new(self.re * t, self.im * t)
    }
    /// `a.conj()`
    #[inline]
    pub fn conj(self) -> C32 {
        C32::new(self.re, -self.im)
    }
}

impl std::ops::Add for C32 {
    type Output = C32;
    #[inline]
    fn add(self, o: C32) -> C32 {
        C32::new(self.re + o.re, self.im + o.im)
    }
}
impl std::ops::Sub for C32 {
    type Output = C32;
    #[inline]
    fn sub(self, o: C32) -> C32 {
        C32::new(self.re - o.re, self.im - o.im)
    }
}
/// `a * b`: `(a.re * b.re - a.im * b.im, a.re * b.im + a.im * b.re)`
impl std::ops::Mul for C32 {
    type Output = C32;
    #[inline]
    fn mul(self, o: C32) -> C32 {
        C32::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}

// ------------------------------------------------------------------------------------------------ the AVX vector

/// An `__m256` of four complex `f32`.
#[derive(Clone, Copy, Debug, Default)]
struct V([C32; 4]);

/// `Rotation90<__m256>`: the sign mask `rotate90` xors with (forward: the reals negated, inverse: the imaginaries).
#[derive(Clone, Copy, Debug)]
struct Rot {
    inverse: bool,
}

#[inline]
fn lanes(f: impl Fn(usize) -> C32) -> V {
    V([f(0), f(1), f(2), f(3)])
}

impl V {
    #[inline]
    fn add(a: V, b: V) -> V {
        lanes(|i| a.0[i] + b.0[i])
    }
    #[inline]
    fn sub(a: V, b: V) -> V {
        lanes(|i| a.0[i] - b.0[i])
    }
    /// `_mm256_mul_ps`: lane by lane
    #[inline]
    fn mul(a: V, b: V) -> V {
        lanes(|i| C32::new(a.0[i].re * b.0[i].re, a.0[i].im * b.0[i].im))
    }
    /// `_mm256_fmaddsub_ps`: even lanes `a * b - c`, odd lanes `a * b + c`, fused
    #[inline]
    fn fmaddsub(a: V, b: V, c: V) -> V {
        lanes(|i| C32::new(a.0[i].re.mul_add(b.0[i].re, -c.0[i].re), a.0[i].im.mul_add(b.0[i].im, c.0[i].im)))
    }
    /// `xor` with `-0.0` everywhere
    #[inline]
    fn neg(self) -> V {
        lanes(|i| C32::new(-self.0[i].re, -self.0[i].im))
    }
    /// `_mm256_permute_ps(x, 0xB1)`
    #[inline]
    fn swap_complex_components(self) -> V {
        lanes(|i| C32::new(self.0[i].im, self.0[i].re))
    }
    /// `(_mm256_moveldup_ps(x), _mm256_movehdup_ps(x))`
    #[inline]
    fn duplicate_complex_components(self) -> (V, V) {
        (lanes(|i| C32::new(self.0[i].re, self.0[i].re)), lanes(|i| C32::new(self.0[i].im, self.0[i].im)))
    }
    /// `AvxVector::half_root2`: `0.5f32.sqrt()` in every lane
    #[inline]
    fn half_root2() -> V {
        let h = 0.5f32.sqrt();
        lanes(|_| C32::new(h, h))
    }
    #[inline]
    fn broadcast(c: C32) -> V {
        V([c; 4])
    }

    /// `AvxVector::mul_complex(left, right)`
    #[inline]
    fn mul_complex(left: V, right: V) -> V {
        let (left_real, left_imag) = left.duplicate_complex_components();
        let right_shuffled = right.swap_complex_components();
        let output_right = V::mul(left_imag, right_shuffled);
        V::fmaddsub(left_real, right, output_right)
    }
    /// `rotate90`: the xor (a negation of the reals going forward, of the imaginaries going back), then the swap
    #[inline]
    fn rotate90(self, r: Rot) -> V {
        let negated = if r.inverse {
            lanes(|i| C32::new(self.0[i].re, -self.0[i].im))
        } else {
            lanes(|i| C32::new(-self.0[i].re, self.0[i].im))
        };
        negated.swap_complex_components()
    }

    #[inline]
    fn column_butterfly2(rows: [V; 2]) -> [V; 2] {
        [V::add(rows[0], rows[1]), V::sub(rows[0], rows[1])]
    }
    #[inline]
    fn column_butterfly4(rows: [V; 4], rot: Rot) -> [V; 4] {
        let [mid0, mid2] = V::column_butterfly2([rows[0], rows[2]]);
        let [mid1, mid3] = V::column_butterfly2([rows[1], rows[3]]);
        let mid3_rotated = mid3.rotate90(rot);
        let [output0, output1] = V::column_butterfly2([mid0, mid1]);
        let [output2, output3] = V::column_butterfly2([mid2, mid3_rotated]);
        [output0, output2, output1, output3]
    }
    #[inline]
    fn column_butterfly8(rows: [V; 8], rot: Rot) -> [V; 8] {
        let mid0 = V::column_butterfly4([rows[0], rows[2], rows[4], rows[6]], rot);
        let mut mid1 = V::column_butterfly4([rows[1], rows[3], rows[5], rows[7]], rot);
        mid1[1] = apply_butterfly8_twiddle1(mid1[1], rot);
        mid1[2] = mid1[2].rotate90(rot);
        mid1[3] = apply_butterfly8_twiddle3(mid1[3], rot);
        let [output0, output1] = V::column_butterfly2([mid0[0], mid1[0]]);
        let [output2, output3] = V::column_butterfly2([mid0[1], mid1[1]]);
        let [output4, output5] = V::column_butterfly2([mid0[2], mid1[2]]);
        let [output6, output7] = V::column_butterfly2([mid0[3], mid1[3]]);
        [output0, output2, output4, output6, output1, output3, output5, output7]
    }

    /// `transpose4_packed` (= avx32_utils `transpose_4x4_f32`): `out[j][i] = rows[i][j]`
    #[inline]
    fn transpose4(rows: [V; 4]) -> [V; 4] {
        let t = |j: usize| V([rows[0].0[j], rows[1].0[j], rows[2].0[j], rows[3].0[j]]);
        [t(0), t(1), t(2), t(3)]
    }
    /// `transpose8_packed`
    #[inline]
    fn transpose8(rows: [V; 8]) -> [V; 8] {
        let o0 = V::transpose4([rows[0], rows[1], rows[2], rows[3]]);
        let o1 = V::transpose4([rows[4], rows[5], rows[6], rows[7]]);
        [o0[0], o1[0], o0[1], o1[1], o0[2], o1[2], o0[3], o1[3]]
    }
}

#[inline]
fn apply_butterfly8_twiddle1(input: V, rot: Rot) -> V {
    let rotated = input.rotate90(rot);
    let combined = V::add(rotated, input);
    V::mul(V::half_root2(), combined)
}
#[inline]
fn apply_butterfly8_twiddle3(input: V, rot: Rot) -> V {
    let rotated = input.rotate90(rot);
    let combined = V::sub(rotated, input);
    V::mul(V::half_root2(), combined)
}

/// avx32_utils `transpose_8x8_f32`
fn transpose_8x8(rows0: [V; 8], rows1: [V; 8]) -> ([V; 8], [V; 8]) {
    let t00 = V::transpose4([rows0[0], rows0[1], rows0[2], rows0[3]]);
    let t01 = V::transpose4([rows1[0], rows1[1], rows1[2], rows1[3]]);
    let t10 = V::transpose4([rows0[4], rows0[5], rows0[6], rows0[7]]);
    let t11 = V::transpose4([rows1[4], rows1[5], rows1[6], rows1[7]]);
    (
        [t00[0], t00[1], t00[2], t00[3], t01[0], t01[1], t01[2], t01[3]],
        [t10[0], t10[1], t10[2], t10[3], t11[0], t11[1], t11[2], t11[3]],
    )
}

#[inline]
fn load(b: &[C32], i: usize) -> V {
    V([b[i], b[i + 1], b[i + 2], b[i + 3]])
}
#[inline]
fn store(b: &mut [C32], v: V, i: usize) {
    b[i..i + 4].copy_from_slice(&v.0);
}

/// `column_butterfly16_loadfn!` (its loads all come before its first store: here an array in, an array out, indexed
/// as the macro's load and store expressions index)
fn column_butterfly16(x: [V; 16], tw: [V; 2], rot: Rot) -> [V; 16] {
    let ld = |i: usize| x[i];
    let mut out = [V::default(); 16];
    let mut st = |v: V, i: usize| out[i] = v;
    let input1 = [ld(1), ld(5), ld(9), ld(13)];
    let mut mid1 = V::column_butterfly4(input1, rot);
    mid1[1] = V::mul_complex(mid1[1], tw[0]);
    mid1[2] = apply_butterfly8_twiddle1(mid1[2], rot);
    mid1[3] = V::mul_complex(mid1[3], tw[1]);
    let input2 = [ld(2), ld(6), ld(10), ld(14)];
    let mut mid2 = V::column_butterfly4(input2, rot);
    mid2[1] = apply_butterfly8_twiddle1(mid2[1], rot);
    mid2[2] = mid2[2].rotate90(rot);
    mid2[3] = apply_butterfly8_twiddle3(mid2[3], rot);
    let input3 = [ld(3), ld(7), ld(11), ld(15)];
    let mut mid3 = V::column_butterfly4(input3, rot);
    mid3[1] = V::mul_complex(mid3[1], tw[1]);
    mid3[2] = apply_butterfly8_twiddle3(mid3[2], rot);
    mid3[3] = V::mul_complex(mid3[3], tw[0].neg());
    let input0 = [ld(0), ld(4), ld(8), ld(12)];
    let mid0 = V::column_butterfly4(input0, rot);
    for i in 0..4 {
        let output = V::column_butterfly4([mid0[i], mid1[i], mid2[i], mid3[i]], rot);
        st(output[0], i);
        st(output[1], i + 4);
        st(output[2], i + 8);
        st(output[3], i + 12);
    }
    out
}

/// `column_butterfly32_loadfn!` (as [`column_butterfly16`])
fn column_butterfly32(x: [V; 32], tw: [V; 6], rot: Rot) -> [V; 32] {
    let ld = |i: usize| x[i];
    let mut out = [V::default(); 32];
    let mut st = |v: V, i: usize| out[i] = v;
    let input1 = [ld(1), ld(9), ld(17), ld(25)];
    let mut mid1 = V::column_butterfly4(input1, rot);
    mid1[1] = V::mul_complex(mid1[1], tw[0]);
    mid1[2] = V::mul_complex(mid1[2], tw[1]);
    mid1[3] = V::mul_complex(mid1[3], tw[2]);
    let input2 = [ld(2), ld(10), ld(18), ld(26)];
    let mut mid2 = V::column_butterfly4(input2, rot);
    mid2[1] = V::mul_complex(mid2[1], tw[1]);
    mid2[2] = apply_butterfly8_twiddle1(mid2[2], rot);
    mid2[3] = V::mul_complex(mid2[3], tw[4]);
    let input3 = [ld(3), ld(11), ld(19), ld(27)];
    let mut mid3 = V::column_butterfly4(input3, rot);
    mid3[1] = V::mul_complex(mid3[1], tw[2]);
    mid3[2] = V::mul_complex(mid3[2], tw[4]);
    mid3[3] = V::mul_complex(mid3[3], tw[0].rotate90(rot));
    let input4 = [ld(4), ld(12), ld(20), ld(28)];
    let mut mid4 = V::column_butterfly4(input4, rot);
    mid4[1] = apply_butterfly8_twiddle1(mid4[1], rot);
    mid4[2] = mid4[2].rotate90(rot);
    mid4[3] = apply_butterfly8_twiddle3(mid4[3], rot);
    let input5 = [ld(5), ld(13), ld(21), ld(29)];
    let mut mid5 = V::column_butterfly4(input5, rot);
    mid5[1] = V::mul_complex(mid5[1], tw[3]);
    mid5[2] = V::mul_complex(mid5[2], tw[1].rotate90(rot));
    mid5[3] = V::mul_complex(mid5[3], tw[5].rotate90(rot));
    let input6 = [ld(6), ld(14), ld(22), ld(30)];
    let mut mid6 = V::column_butterfly4(input6, rot);
    mid6[1] = V::mul_complex(mid6[1], tw[4]);
    mid6[2] = apply_butterfly8_twiddle3(mid6[2], rot);
    mid6[3] = V::mul_complex(mid6[3], tw[1].neg());
    let input7 = [ld(7), ld(15), ld(23), ld(31)];
    let mut mid7 = V::column_butterfly4(input7, rot);
    mid7[1] = V::mul_complex(mid7[1], tw[5]);
    mid7[2] = V::mul_complex(mid7[2], tw[4].rotate90(rot));
    mid7[3] = V::mul_complex(mid7[3], tw[3].neg());
    let input0 = [ld(0), ld(8), ld(16), ld(24)];
    let mid0 = V::column_butterfly4(input0, rot);
    for i in 0..4 {
        let output =
            V::column_butterfly8([mid0[i], mid1[i], mid2[i], mid3[i], mid4[i], mid5[i], mid6[i], mid7[i]], rot);
        for (k, o) in output.into_iter().enumerate() {
            st(o, i + 4 * k);
        }
    }
    out
}

// ------------------------------------------------------------------------------------------------ twiddles

/// twiddles.rs `compute_twiddle`: the angle `(-2 pi / len) * index` in double, its cosine and sine rounded to float,
/// conjugated going back.
fn compute_twiddle(index: usize, len: usize, inverse: bool) -> C32 {
    let constant = -2f64 * std::f64::consts::PI / len as f64;
    let angle = constant * index as f64;
    let c = C32::new(angle.cos() as f32, angle.sin() as f32);
    if inverse { c.conj() } else { c }
}
/// `make_mixedradix_twiddle_chunk(x, y, len, direction)`
fn twiddle_chunk(x: usize, y: usize, len: usize, inverse: bool) -> V {
    lanes(|i| compute_twiddle(y * (x + i), len, inverse))
}
/// `broadcast_twiddle(index, len, direction)`
fn broadcast_twiddle(index: usize, len: usize, inverse: bool) -> V {
    V::broadcast(compute_twiddle(index, len, inverse))
}
/// `gen_butterfly_twiddles_separated_columns!(rows, cols, 0, direction)`
fn separated_columns(rows: usize, cols: usize, inverse: bool) -> Vec<V> {
    let (tr, tvc) = (rows - 1, cols / 4);
    (0..tvc * tr).map(|index| twiddle_chunk((index / tr) * 4, index % tr + 1, rows * cols, inverse)).collect()
}

// ------------------------------------------------------------------------------------------------ the algorithms

enum Algo {
    /// `Butterfly64Avx`
    B64 { tw: Vec<V> },
    /// `Butterfly128Avx`
    B128 { tw: Vec<V>, tw16: [V; 2] },
    /// `Butterfly256Avx`
    B256 { tw: Vec<V>, tw32: [V; 6] },
    /// `Butterfly512Avx`
    B512 { tw: Vec<V>, tw32: [V; 6], tw16: [V; 2] },
    /// `MixedRadix4xnAvx` / `MixedRadix8xnAvx` (`rows` 4 or 8) over an inner FFT
    Mixed { rows: usize, tw: Vec<V>, inner: Box<Plan> },
    /// not rustfft's: a plain radix-2 transform for lengths the convolver does not use
    Radix2 { tw: Vec<C32> },
}

struct Plan {
    len: usize,
    rot: Rot,
    algo: Algo,
}

impl Plan {
    fn new(len: usize, inverse: bool) -> Plan {
        let rot = Rot { inverse };
        let tw32 = || [1, 2, 3, 5, 6, 7].map(|i| broadcast_twiddle(i, 32, inverse));
        let tw16 = || [1, 3].map(|i| broadcast_twiddle(i, 16, inverse));
        let mixed = |rows: usize, inner_len: usize| {
            let inner = Box::new(Plan::new(inner_len, inverse));
            let len = rows * inner_len;
            let mut tw = Vec::new();
            for x in 0..inner_len / 4 {
                for y in 1..rows {
                    tw.push(twiddle_chunk(x * 4, y, len, inverse));
                }
            }
            Algo::Mixed { rows, tw, inner }
        };
        let algo = match len {
            64 => Algo::B64 { tw: separated_columns(8, 8, inverse) },
            128 => Algo::B128 { tw: separated_columns(8, 16, inverse), tw16: tw16() },
            256 => Algo::B256 { tw: separated_columns(8, 32, inverse), tw32: tw32() },
            512 => Algo::B512 { tw: separated_columns(16, 32, inverse), tw32: tw32(), tw16: tw16() },
            // `FftPlannerAvx` (f32): a power of two of 2^p, p >= 5, not a butterfly: base 512 when p % 3 == 0, else
            // 256; the rest one radix when it is in [2, 3, 4, 5, 6, 7, 8, 9, 12, 16]
            1024 => mixed(4, 256),
            2048 => mixed(8, 256),
            4096 => mixed(8, 512),
            // 2^13: base 256, then the radixes [8, 4] (8 for 2^3, then a 4 for the 2^2 left: `plan_mixed_radix`)
            8192 => {
                let inner = Box::new(Plan { len: 2048, rot, algo: mixed(8, 256) });
                let mut tw = Vec::new();
                for x in 0..2048 / 4 {
                    for y in 1..4 {
                        tw.push(twiddle_chunk(x * 4, y, 8192, inverse));
                    }
                }
                Algo::Mixed { rows: 4, tw, inner }
            }
            _ => {
                assert!(len.is_power_of_two());
                let tw = (0..len / 2).map(|k| compute_twiddle(k, len, inverse)).collect();
                Algo::Radix2 { tw }
            }
        };
        Plan { len, rot, algo }
    }

    /// The butterflies' first phase (`perform_fft_f32`'s or `column_butterflies_and_transpose`'s), `input` to
    /// `output`, and the second phase (`row_butterflies`) in place on `output`: an FFT from `input` to `output`.
    fn butterfly(&self, input: &[C32], output: &mut [C32]) {
        let rot = self.rot;
        match &self.algo {
            Algo::B64 { tw } => {
                let mut rows0 = [V::default(); 8];
                for (r, v) in rows0.iter_mut().enumerate() {
                    *v = load(input, 8 * r);
                }
                let mut mid0 = V::column_butterfly8(rows0, rot);
                for r in 1..8 {
                    mid0[r] = V::mul_complex(mid0[r], tw[r - 1]);
                }
                let mut rows1 = [V::default(); 8];
                for (r, v) in rows1.iter_mut().enumerate() {
                    *v = load(input, 8 * r + 4);
                }
                let mut mid1 = V::column_butterfly8(rows1, rot);
                for r in 1..8 {
                    mid1[r] = V::mul_complex(mid1[r], tw[r - 1 + 7]);
                }
                let (t0, t1) = transpose_8x8(mid0, mid1);
                let output0 = V::column_butterfly8(t0, rot);
                for (r, v) in output0.into_iter().enumerate() {
                    store(output, v, 8 * r);
                }
                let output1 = V::column_butterfly8(t1, rot);
                for (r, v) in output1.into_iter().enumerate() {
                    store(output, v, 8 * r + 4);
                }
            }
            Algo::B128 { tw, tw16 } => {
                for columnset in 0..4 {
                    let mut rows = [V::default(); 8];
                    for (r, v) in rows.iter_mut().enumerate() {
                        *v = load(input, columnset * 4 + 16 * r);
                    }
                    let mut mid = V::column_butterfly8(rows, rot);
                    for r in 1..8 {
                        mid[r] = V::mul_complex(mid[r], tw[r - 1 + 7 * columnset]);
                    }
                    let transposed = V::transpose8(mid);
                    for i in 0..4 {
                        store(output, transposed[i * 2], columnset * 32 + i * 8);
                        store(output, transposed[i * 2 + 1], columnset * 32 + i * 8 + 4);
                    }
                }
                for columnset in 0..2 {
                    let x = std::array::from_fn(|index| load(output, columnset * 4 + index * 8));
                    let y = column_butterfly16(x, *tw16, rot);
                    for (index, v) in y.into_iter().enumerate() {
                        store(output, v, columnset * 4 + index * 8);
                    }
                }
            }
            Algo::B256 { tw, tw32 } => {
                for columnset in 0..8 {
                    let mut rows = [V::default(); 8];
                    for (r, v) in rows.iter_mut().enumerate() {
                        *v = load(input, columnset * 4 + 32 * r);
                    }
                    let mut mid = V::column_butterfly8(rows, rot);
                    for r in 1..8 {
                        mid[r] = V::mul_complex(mid[r], tw[r - 1 + 7 * columnset]);
                    }
                    let transposed = V::transpose8(mid);
                    for i in 0..4 {
                        store(output, transposed[i * 2], columnset * 32 + i * 8);
                        store(output, transposed[i * 2 + 1], columnset * 32 + i * 8 + 4);
                    }
                }
                for columnset in 0..2 {
                    let x = std::array::from_fn(|index| load(output, columnset * 4 + index * 8));
                    let y = column_butterfly32(x, *tw32, rot);
                    for (index, v) in y.into_iter().enumerate() {
                        store(output, v, columnset * 4 + index * 8);
                    }
                }
            }
            Algo::B512 { tw, tw32, tw16 } => {
                const TWIDDLES_PER_COLUMN: usize = 15;
                for (columnset, tc) in tw.as_chunks::<TWIDDLES_PER_COLUMN>().0.iter().enumerate() {
                    let x = std::array::from_fn(|index| load(input, columnset * 4 + 32 * index));
                    let mid = column_butterfly16(x, *tw16, rot);
                    for chunk in 0..4 {
                        let twiddled = [
                            if chunk > 0 { V::mul_complex(mid[4 * chunk], tc[4 * chunk - 1]) } else { mid[4 * chunk] },
                            V::mul_complex(mid[4 * chunk + 1], tc[4 * chunk]),
                            V::mul_complex(mid[4 * chunk + 2], tc[4 * chunk + 1]),
                            V::mul_complex(mid[4 * chunk + 3], tc[4 * chunk + 2]),
                        ];
                        let transposed = V::transpose4(twiddled);
                        for (k, v) in transposed.into_iter().enumerate() {
                            store(output, v, columnset * 64 + k * 16 + 4 * chunk);
                        }
                    }
                }
                for columnset in 0..4 {
                    let x = std::array::from_fn(|index| load(output, columnset * 4 + index * 16));
                    let y = column_butterfly32(x, *tw32, rot);
                    for (index, v) in y.into_iter().enumerate() {
                        store(output, v, columnset * 4 + index * 16);
                    }
                }
            }
            Algo::Mixed { .. } | Algo::Radix2 { .. } => unreachable!("not a butterfly"),
        }
    }

    /// `Fft::process_with_scratch` on one transform of `len` (the scratch at least `len`).
    fn process(&self, buf: &mut [C32], scratch: &mut [C32]) {
        let n = self.len;
        match &self.algo {
            Algo::B64 { .. } => {
                // `perform_fft_f32` in place: every load comes before the first store
                let input: [C32; 64] = std::array::from_fn(|i| buf[i]);
                self.butterfly(&input, buf);
            }
            Algo::B128 { .. } | Algo::B256 { .. } | Algo::B512 { .. } => {
                // `perform_fft_inplace`: columns and transpose into the scratch, rows from the scratch to the buffer
                // (the same numbers as rows in place on the scratch, then a copy)
                let s = &mut scratch[..n];
                self.butterfly(buf, s);
                buf[..n].copy_from_slice(s);
            }
            Algo::Mixed { rows, tw, inner } => {
                // `perform_fft_inplace`: the column butterflies in place, the inner FFT out of place row by row into
                // the scratch, the transpose back
                let lpr = n / *rows;
                self.column_butterflies(buf, *rows, tw);
                for r in 0..*rows {
                    let (row, out) = (&mut buf[r * lpr..(r + 1) * lpr], &mut scratch[r * lpr..(r + 1) * lpr]);
                    inner.oop(row, out);
                }
                transpose(&scratch[..n], buf, *rows, lpr);
            }
            Algo::Radix2 { tw } => radix2(buf, tw),
        }
    }

    /// `process_outofplace_with_scratch` on one transform: a butterfly reads `input` and writes `output`; a mixed
    /// radix (`perform_fft_out_of_place`) runs its columns in place on `input`, its inner FFT in place on the rows
    /// of `input` (with `output` as the scratch, as rustfft does when it is given none), then transposes into
    /// `output`.
    fn oop(&self, input: &mut [C32], output: &mut [C32]) {
        let n = self.len;
        match &self.algo {
            Algo::Mixed { rows, tw, inner } => {
                let lpr = n / *rows;
                self.column_butterflies(input, *rows, tw);
                for r in 0..*rows {
                    inner.process(&mut input[r * lpr..(r + 1) * lpr], &mut output[r * lpr..(r + 1) * lpr]);
                }
                transpose(input, output, *rows, lpr);
            }
            Algo::Radix2 { .. } => {
                output[..n].copy_from_slice(&input[..n]);
                self.process(output, input);
            }
            _ => self.butterfly(input, output),
        }
    }

    /// `perform_column_butterflies` (rows of `len / rows`, a multiple of 4: no partial columns), in place
    fn column_butterflies(&self, buf: &mut [C32], rows: usize, tw: &[V]) {
        let rot = self.rot;
        let lpr = self.len / rows;
        for c in 0..lpr / 4 {
            let tc = &tw[c * (rows - 1)..(c + 1) * (rows - 1)];
            let base = c * 4;
            if rows == 4 {
                let columns: [V; 4] = std::array::from_fn(|i| load(buf, base + lpr * i));
                let output = V::column_butterfly4(columns, rot);
                store(buf, output[0], base);
                for i in 1..4 {
                    store(buf, V::mul_complex(tc[i - 1], output[i]), base + lpr * i);
                }
            } else {
                let columns: [V; 8] = std::array::from_fn(|i| load(buf, base + lpr * i));
                let output = V::column_butterfly8(columns, rot);
                store(buf, output[0], base);
                for i in 1..8 {
                    store(buf, V::mul_complex(tc[i - 1], output[i]), base + lpr * i);
                }
            }
        }
    }
}

/// The mixed radix's `transpose`: `output[col * rows + row] = input[row * lpr + col]` (moves only)
fn transpose(input: &[C32], output: &mut [C32], rows: usize, lpr: usize) {
    for row in 0..rows {
        for col in 0..lpr {
            output[col * rows + row] = input[row * lpr + col];
        }
    }
}

/// A plain iterative radix-2 transform (not rustfft's): only for lengths Chrome's convolver does not use.
fn radix2(buf: &mut [C32], tw: &[C32]) {
    let n = buf.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            buf.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        let step = n / size;
        for start in (0..n).step_by(size) {
            for k in 0..size / 2 {
                let a = buf[start + k];
                let b = buf[start + k + size / 2] * tw[k * step];
                buf[start + k] = a + b;
                buf[start + k + size / 2] = a - b;
            }
        }
        size *= 2;
    }
}

/// A planned complex FFT of one length and direction (unnormalised, as rustfft's).
pub struct ComplexFft {
    plan: Plan,
}

impl ComplexFft {
    /// `FftPlanner::new().plan_fft_forward(len)` / `plan_fft_inverse(len)` (a power of two)
    pub fn new(len: usize, inverse: bool) -> ComplexFft {
        ComplexFft { plan: Plan::new(len, inverse) }
    }

    /// `get_inplace_scratch_len`
    pub fn scratch_len(&self) -> usize {
        self.plan.len
    }

    /// `Fft::process_with_scratch`: in place on `buf` (one transform of the planned length).
    pub fn process(&self, buf: &mut [C32], scratch: &mut [C32]) {
        self.plan.process(buf, scratch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every planned length and direction against a direct DFT in double.
    #[test]
    fn transforms_are_dfts() {
        for &n in &[64usize, 128, 256, 512, 1024, 2048, 4096, 8192, 32] {
            for inverse in [false, true] {
                let f = ComplexFft::new(n, inverse);
                let mut r = ngc_core::rng::Mulberry32::new(n as u32);
                let x: Vec<C32> =
                    (0..n).map(|_| C32::new(r.next_f64() as f32 - 0.5, r.next_f64() as f32 - 0.5)).collect();
                let mut y = x.clone();
                let mut s = vec![C32::default(); f.scratch_len()];
                f.process(&mut y, &mut s);
                let sign = if inverse { 1.0 } else { -1.0 };
                let mut worst = 0f64;
                for k in (0..n).step_by(7) {
                    let (mut re, mut im) = (0f64, 0f64);
                    for (j, v) in x.iter().enumerate() {
                        let a = sign * 2.0 * std::f64::consts::PI * ((j * k) % n) as f64 / n as f64;
                        re += v.re as f64 * a.cos() - v.im as f64 * a.sin();
                        im += v.re as f64 * a.sin() + v.im as f64 * a.cos();
                    }
                    worst = worst.max((y[k].re as f64 - re).abs()).max((y[k].im as f64 - im).abs());
                }
                assert!(worst < 1e-3, "n {n} inverse {inverse}: worst {worst}");
            }
        }
    }
}

//! game/js/units/infantry/headcodec.js. The binary layout, UTF-16 hash and explicit f32 stores are part of parity.
use ngc_core::jsmath as m;
const R: f64 = 0.4;
const Q: f64 = 32767.0 / R;
const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[derive(Clone, Debug, Default)]
pub struct Surface {
    pub pos: Vec<f64>,
    pub nor: Vec<f64>,
    pub col: Vec<f64>,
    pub fig: Vec<f64>,
    pub rm: Vec<f64>,
    pub pt: Vec<f64>,
    /// Entry order is JS Object.entries order; ties in the stable top-four sort retain it.
    pub skin_acc: Vec<Vec<(String, f64)>>,
    pub index: Vec<usize>,
    pub verts: usize,
    pub tris: usize,
    pub cell: f64,
}
#[derive(Clone, Debug)]
pub struct PackedSurface {
    pub v: usize,
    pub t: usize,
    pub c: [f64; 3],
    pub d: String,
}
fn to_b64(bytes: &[u8]) -> String {
    let mut s = String::new();
    for i in (0..bytes.len()).step_by(3) {
        let a = bytes[i] as u32;
        let b = bytes.get(i + 1).copied().unwrap_or(0) as u32;
        let c = bytes.get(i + 2).copied().unwrap_or(0) as u32;
        let n = (a << 16) | (b << 8) | c;
        s.push(B64[((n >> 18) & 63) as usize] as char);
        s.push(B64[((n >> 12) & 63) as usize] as char);
        s.push(if i + 1 < bytes.len() { B64[((n >> 6) & 63) as usize] as char } else { '=' });
        s.push(if i + 2 < bytes.len() { B64[(n & 63) as usize] as char } else { '=' });
    }
    s
}
fn from_b64(s: &str) -> Vec<u8> {
    let mut lookup = [0u32; 128];
    for (i, c) in B64.iter().enumerate() {
        lookup[*c as usize] = i as u32;
    }
    let pad = if s.ends_with("==") {
        2
    } else if s.ends_with('=') {
        1
    } else {
        0
    };
    let size = s.len() / 4 * 3 - pad;
    let mut out = Vec::with_capacity(size);
    for chars in s.as_bytes().as_chunks::<4>().0 {
        let at = |i: usize| lookup.get(chars[i] as usize).copied().unwrap_or(0);
        let n = (at(0) << 18) | (at(1) << 12) | (at(2) << 6) | at(3);
        for shift in [16, 8, 0] {
            if out.len() < size {
                out.push(((n >> shift) & 255) as u8);
            }
        }
    }
    out
}
fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
    m::max(lo, m::min(hi, x))
}
pub fn pack_surface(s: &Surface, c: [f64; 3], bones: &[String]) -> PackedSurface {
    let mut bytes = Vec::with_capacity(s.verts * 29 + s.index.len() * 2);
    for i in 0..s.verts {
        for k in 0..3 {
            let n = m::to_int32(m::round((s.pos[i * 3 + k] - c[k]) * Q)) as i16;
            bytes.extend_from_slice(&n.to_le_bytes());
        }
    }
    for i in 0..s.verts * 3 {
        bytes.push(m::to_int32(m::round(clamp(s.nor[i], -1.0, 1.0) * 127.0)) as u8);
    }
    for i in 0..s.verts * 3 {
        let n = m::to_int32(m::round(clamp(s.col[i], 0.0, 1.0) * 65535.0)) as u16;
        bytes.extend_from_slice(&n.to_le_bytes());
    }
    for i in 0..s.verts * 4 {
        bytes.push(m::to_int32(m::round(clamp(s.fig[i], 0.0, 1.0) * 255.0)) as u8);
    }
    for i in 0..s.verts * 2 {
        bytes.push(m::to_int32(m::round(clamp(s.rm[i], 0.0, 1.0) * 255.0)) as u8);
    }
    for i in 0..s.verts {
        let acc = &s.skin_acc[i];
        let mut e = acc.clone();
        e.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        e.truncate(4);
        let mut total = 0.0;
        for (_, w) in &e {
            total += w;
        }
        for k in 0..4 {
            if let Some((name, weight)) = e.get(k) {
                bytes.push(bones.iter().position(|b| b == name).unwrap_or(0) as u8);
                bytes.push(m::to_int32(m::round(weight / if total != 0.0 { total } else { 1.0 } * 255.0)) as u8);
            } else {
                bytes.extend_from_slice(&[255, 0]);
            }
        }
    }
    for j in &s.index {
        bytes.extend_from_slice(&(*j as u16).to_le_bytes());
    }
    PackedSurface { v: s.verts, t: s.index.len() / 3, c, d: to_b64(&bytes) }
}
pub fn unpack_surface(p: &PackedSurface, bones: &[String], cell: f64) -> Surface {
    let bytes = from_b64(&p.d);
    let mut o = 0;
    let mut s = Surface { verts: p.v, tris: p.t, cell, pt: vec![0.0; p.v], ..Surface::default() };
    for _ in 0..p.v {
        for k in 0..3 {
            let n = i16::from_le_bytes([bytes[o], bytes[o + 1]]);
            o += 2;
            s.pos.push((n as f64 / Q + p.c[k]) as f32 as f64);
        }
    }
    for _ in 0..p.v {
        let x = bytes[o] as i8 as f64;
        let y = bytes[o + 1] as i8 as f64;
        let z = bytes[o + 2] as i8 as f64;
        let length = m::hypot3(x, y, z);
        let length = if length != 0.0 { length } else { 1.0 };
        s.nor.extend([x / length, y / length, z / length].map(|v| v as f32 as f64));
        o += 3;
    }
    for _ in 0..p.v * 3 {
        let n = u16::from_le_bytes([bytes[o], bytes[o + 1]]);
        o += 2;
        s.col.push((n as f64 / 65535.0) as f32 as f64);
    }
    for _ in 0..p.v * 4 {
        s.fig.push((bytes[o] as f64 / 255.0) as f32 as f64);
        o += 1;
    }
    for _ in 0..p.v * 2 {
        s.rm.push((bytes[o] as f64 / 255.0) as f32 as f64);
        o += 1;
    }
    for _ in 0..p.v {
        let mut acc: Vec<(String, f64)> = Vec::new();
        for _ in 0..4 {
            let b = bytes[o];
            let w = bytes[o + 1];
            o += 2;
            if b != 255 && w != 0 {
                let name = bones.get(b as usize).map(String::as_str).unwrap_or("undefined");
                if let Some(entry) = acc.iter_mut().find(|entry| entry.0 == name) {
                    entry.1 = w as f64 / 255.0;
                } else {
                    acc.push((name.to_string(), w as f64 / 255.0));
                }
            }
        }
        s.skin_acc.push(acc);
    }
    for _ in 0..p.t * 3 {
        s.index.push(u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize);
        o += 2;
    }
    s
}
fn base36(mut n: u32) -> String {
    if n == 0 {
        return "0".into();
    }
    let mut digits = Vec::new();
    while n > 0 {
        digits.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize] as char);
        n /= 36;
    }
    digits.into_iter().rev().collect()
}
pub fn source_key(parts: &[String]) -> String {
    let mut h1 = 0x811c9dc5u32;
    let mut h2 = 0x01000193u32;
    for part in parts {
        for c in part.encode_utf16() {
            h1 = (h1 ^ c as u32).wrapping_mul(16777619);
            h2 = h2.wrapping_add(c as u32).wrapping_mul(2246822507) ^ (h2 >> 13);
        }
    }
    base36(h1) + &base36(h2)
}

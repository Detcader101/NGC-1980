//! Shared by the ngc-models-world golden tests: a world item from its exported properties
//! (tools/golden/models/_support/worldgeo.mjs `itemIn`), and a Geo build against its hashes (`geoOut`).
#![allow(dead_code)]

use ngc_geo::worldkit::GeoBuild;
use ngc_golden::{Value, sha256_hex};
use ngc_world::layout::{Item, P};

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

/// An item from `{ t, x, z, props: [[k, v]...] }`.
pub fn item(v: &Value) -> Item {
    let t = v["t"].as_str().unwrap_or("");
    let mut it = Item::new(leak(t), v["x"].as_f64().unwrap_or(f64::NAN), v["z"].as_f64().unwrap_or(f64::NAN));
    for p in v["props"].as_array().unwrap() {
        let k = leak(p[0].as_str().unwrap());
        let pv = match &p[1] {
            Value::Bool(b) => P::B(*b),
            Value::String(s) => P::S(leak(s)),
            Value::Number(n) => P::N(n.as_f64().unwrap()),
            other => panic!("item property {k}: {other}"),
        };
        it.set(k, pv);
    }
    it
}

fn bytes_f32(a: &[f32]) -> Vec<u8> {
    a.iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn bytes_i8(a: &[i8]) -> Vec<u8> {
    a.iter().map(|&v| v as u8).collect()
}

/// What differs between a build and its golden digest (empty: the same).
pub fn geo_diff(label: &str, b: &GeoBuild, want: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if want.is_null() {
        out.push(format!("{label}: no golden digest"));
        return out;
    }
    let verts = b.pos.len() / 3;
    if verts as u64 != want["verts"].as_u64().unwrap() || b.tris as u64 != want["tris"].as_u64().unwrap() {
        out.push(format!(
            "{label}: {verts} vertices / {} triangles, want {} / {}",
            b.tris, want["verts"], want["tris"]
        ));
        return out;
    }
    let pos = bytes_f32(&b.pos);
    for (name, bytes) in
        [("pos", pos.clone()), ("nrm", bytes_i8(&b.nrm)), ("col", b.col.clone()), ("srf", b.srf.clone())]
    {
        if want[name].is_null() {
            continue;
        }
        if sha256_hex(&bytes) != want[name]["sha"].as_str().unwrap() {
            let mut msg = format!("{label}: {name} differs");
            if name == "pos" {
                let blocks = want["blocks"].as_array().unwrap();
                for (k, blk) in pos.chunks(3072 * 4).enumerate() {
                    if &sha256_hex(blk)[..16] != blocks[k].as_str().unwrap() {
                        msg += &format!(" (first in block {k}: vertices {}..)", k * 1024);
                        break;
                    }
                }
            }
            out.push(msg);
        }
    }
    out
}

/// Tallies of a golden run: cases, buffers compared, buffers equal.
#[derive(Default, Debug)]
pub struct Tally {
    pub cases: usize,
    pub geos: usize,
    pub equal: usize,
    pub fails: Vec<String>,
}

impl Tally {
    pub fn geo(&mut self, label: &str, b: &GeoBuild, want: &Value) {
        self.geos += 1;
        let d = geo_diff(label, b, want);
        if d.is_empty() {
            self.equal += 1;
        } else {
            self.fails.extend(d);
        }
    }
    pub fn check(&mut self, ok: bool, msg: impl FnOnce() -> String) {
        if !ok {
            self.fails.push(msg());
        }
    }
    pub fn finish(&self, what: &str) {
        println!(
            "{what}: {} cases, {} / {} Geo builds hash-equal (positions, normals, colours, surface bytes)",
            self.cases, self.equal, self.geos
        );
        for f in self.fails.iter().take(40) {
            println!("  FAIL {f}");
        }
        assert!(self.fails.is_empty(), "{what}: {} failures", self.fails.len());
    }
}

/// A BufferGeometry against tools/golden/models/_support/digest.mjs `geoDigest` (attributes in order with their
/// types and hashes, the index, the groups): what differs.
pub fn buffer_geo_diff(label: &str, g: &ngc_geo::BufferGeometry, want: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let attrs: Vec<(&str, &ngc_geo::BufferAttribute)> = g.attributes().collect();
    let wa = want["attributes"].as_array().unwrap();
    if attrs.len() != wa.len() {
        out.push(format!("{label}: {} attributes, want {}", attrs.len(), wa.len()));
        return out;
    }
    for ((name, a), w) in attrs.iter().zip(wa) {
        if *name != w["name"].as_str().unwrap()
            || a.item_size as u64 != w["itemSize"].as_u64().unwrap()
            || a.normalized != w["normalized"].as_bool().unwrap()
            || a.array.type_name() != w["type"].as_str().unwrap()
        {
            out.push(format!(
                "{label}: attribute {name} ({}, {}, {}) differs from {w}",
                a.item_size,
                a.normalized,
                a.array.type_name()
            ));
            continue;
        }
        if sha256_hex(&a.array.le_bytes()) != w["sha"].as_str().unwrap() {
            out.push(format!("{label}: attribute {name} differs"));
        }
    }
    match (&g.index, want["index"].is_null()) {
        (None, true) => {}
        (Some(ix), false) => {
            let u: Vec<u8> = ix.array.to_f64().iter().flat_map(|&v| (v as u32).to_le_bytes()).collect();
            if sha256_hex(&u) != want["index"]["sha"].as_str().unwrap() {
                out.push(format!("{label}: index differs"));
            }
        }
        _ => out.push(format!("{label}: index presence differs")),
    }
    let wg = want["groups"].as_array().unwrap();
    if g.groups.len() != wg.len() {
        out.push(format!("{label}: {} groups, want {}", g.groups.len(), wg.len()));
    }
    out
}

/// Standard base64 (as Node's `Buffer.toString('base64')`) to `f32`s.
pub fn b64_f32(s: &str) -> Vec<f32> {
    let val = |c: u8| -> u32 {
        match c {
            b'A'..=b'Z' => (c - b'A') as u32,
            b'a'..=b'z' => (c - b'a' + 26) as u32,
            b'0'..=b'9' => (c - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => panic!("bad base64 character {c}"),
        }
    };
    let bytes: Vec<u8> = s.bytes().filter(|&c| c != b'=').collect();
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut acc = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            acc |= val(c) << (18 - 6 * i);
        }
        for i in 0..chunk.len() - 1 {
            out.push((acc >> (16 - 8 * i)) as u8);
        }
    }
    out.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()
}

//! Shared by the ngc-geo golden tests: rebuild a geometry from a golden digest, and check a geometry against one
//! (tools/golden/geo/_support/digest.mjs writes them).
#![allow(dead_code)]

pub mod shapes;

use ngc_core::three::Vector3;
use ngc_geo::{Array, Box3, BufferAttribute, BufferGeometry, Sphere};
use ngc_golden::{Tol, Value, compare, f64s, sha256_hex};

/// Standard base64 (RFC 4648, with padding), as Node's `Buffer.toString('base64')` writes it.
pub fn b64(s: &str) -> Vec<u8> {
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
        let n = chunk.len() - 1;
        for i in 0..n {
            out.push((acc >> (16 - 8 * i)) as u8);
        }
    }
    out
}

/// A typed array from its little-endian bytes.
pub fn array_from_bytes(ty: &str, b: &[u8]) -> Array {
    macro_rules! chunks {
        ($t:ty, $n:expr) => {
            b.chunks_exact($n).map(|c| <$t>::from_le_bytes(c.try_into().unwrap())).collect()
        };
    }
    match ty {
        "Float32Array" => Array::F32(chunks!(f32, 4)),
        "Float64Array" => Array::F64(chunks!(f64, 8)),
        "Uint8Array" => Array::U8(b.to_vec()),
        "Int8Array" => Array::I8(chunks!(i8, 1)),
        "Uint16Array" => Array::U16(chunks!(u16, 2)),
        "Int16Array" => Array::I16(chunks!(i16, 2)),
        "Uint32Array" => Array::U32(chunks!(u32, 4)),
        "Int32Array" => Array::I32(chunks!(i32, 4)),
        _ => panic!("unknown array type {ty}"),
    }
}

/// A typed array of type `ty` holding the given JS numbers.
pub fn array_from_values(ty: &str, v: &[f64]) -> Array {
    let mut a = array_from_bytes(ty, &[]).zeros_like(v.len());
    for (i, &x) in v.iter().enumerate() {
        a.set(i, x);
    }
    a
}

/// The geometry a digest describes (the JS state before a step).
pub fn rebuild(d: &Value) -> BufferGeometry {
    let mut g = BufferGeometry::new();
    for a in d["attributes"].as_array().unwrap() {
        let arr = array_from_bytes(a["type"].as_str().unwrap(), &b64(a["b64"].as_str().unwrap()));
        g.set_attribute(
            a["name"].as_str().unwrap(),
            BufferAttribute::new(arr, a["itemSize"].as_u64().unwrap() as usize, a["normalized"].as_bool().unwrap()),
        );
    }
    if !d["index"].is_null() {
        let u = array_from_bytes("Uint32Array", &b64(d["index"]["b64"].as_str().unwrap())).to_f64();
        g.set_index_attribute(Some(BufferAttribute::new(
            array_from_values(d["index"]["type"].as_str().unwrap(), &u),
            1,
            false,
        )));
    }
    for gr in d["groups"].as_array().unwrap() {
        let v = f64s(gr);
        g.add_group(v[0] as usize, v[1] as usize, v[2] as usize);
    }
    let dr = f64s(&d["drawRange"]);
    g.set_draw_range(dr[0], if dr[1] < 0.0 { f64::INFINITY } else { dr[1] });
    if let Some(b) = d.get("boundingBox") {
        let v = f64s(b);
        g.bounding_box = Some(Box3::new(Vector3::new(v[0], v[1], v[2]), Vector3::new(v[3], v[4], v[5])));
    }
    if let Some(s) = d.get("boundingSphere") {
        let v = f64s(s);
        g.bounding_sphere = Some(Sphere::new(Vector3::new(v[0], v[1], v[2]), v[3]));
    }
    g
}

/// What one or more geometry checks found.
#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub geometries: usize,
    pub buffers: usize,
    pub buffers_hash_equal: usize,
    pub values: usize,
    pub values_identical: usize,
    pub worst_rel: f64,
}

impl Tally {
    pub fn add(&mut self, o: Tally) {
        self.geometries += o.geometries;
        self.buffers += o.buffers;
        self.buffers_hash_equal += o.buffers_hash_equal;
        self.values += o.values;
        self.values_identical += o.values_identical;
        self.worst_rel = self.worst_rel.max(o.worst_rel);
    }
    pub fn summary(&self, label: &str) -> String {
        format!(
            "{label}: {} geometries, {} buffers ({} hash-equal), {} attribute values, {} bit-identical ({:.3} %), worst rel err {:.3e}",
            self.geometries,
            self.buffers,
            self.buffers_hash_equal,
            self.values,
            self.values_identical,
            if self.values == 0 { 100.0 } else { 100.0 * self.values_identical as f64 / self.values as f64 },
            self.worst_rel
        )
    }
}

/// Check `g` against the digest `want`. Index, groups, types and counts must always be identical; attribute bytes
/// must hash equal when `exact`, else they are compared value by value at `Tol::F32` (bit-identical share counted).
pub fn check_geometry(label: &str, g: &BufferGeometry, want: &Value, exact: bool) -> Tally {
    let mut t = Tally { geometries: 1, ..Default::default() };
    if let Some(ty) = want.get("type").and_then(|v| v.as_str()) {
        assert_eq!(g.kind, ty, "{label}: type");
    }
    // index: always identical
    match (&g.index, want["index"].is_null()) {
        (None, true) => {}
        (Some(ix), false) => {
            let w = &want["index"];
            assert_eq!(ix.array.type_name(), w["type"].as_str().unwrap(), "{label}: index array type");
            assert_eq!(ix.count() as u64, w["count"].as_u64().unwrap(), "{label}: index count");
            let u: Vec<u32> = g.index_u32().unwrap();
            let bytes: Vec<u8> = u.iter().flat_map(|v| v.to_le_bytes()).collect();
            if sha256_hex(&bytes) != w["sha"].as_str().unwrap() {
                let wu = array_from_bytes("Uint32Array", &b64(w["b64"].as_str().unwrap())).to_f64();
                let k = u.iter().zip(&wu).position(|(a, b)| *a as f64 != *b).unwrap_or(u.len().min(wu.len()));
                panic!("{label}: index differs first at [{k}] (got {:?}, want {:?})", u.get(k), wu.get(k));
            }
            t.buffers += 1;
            t.buffers_hash_equal += 1;
        }
        (got, _) => panic!("{label}: index presence differs (got {})", got.is_some()),
    }
    // groups: identical
    let groups: Vec<[usize; 3]> = g.groups.iter().map(|x| [x.start, x.count, x.material_index]).collect();
    let wgroups: Vec<[usize; 3]> = want["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let a = f64s(v);
            [a[0] as usize, a[1] as usize, a[2] as usize]
        })
        .collect();
    assert_eq!(groups, wgroups, "{label}: groups");
    if let Some(dr) = want.get("drawRange") {
        let dr = f64s(dr);
        let c = if g.draw_range.1.is_finite() { g.draw_range.1 } else { -1.0 };
        assert_eq!([g.draw_range.0, c], [dr[0], dr[1]], "{label}: draw range");
    }
    // attributes, in order
    let names: Vec<&str> = g.attributes().map(|(k, _)| k).collect();
    let wattrs = want["attributes"].as_array().unwrap();
    let wnames: Vec<&str> = wattrs.iter().map(|a| a["name"].as_str().unwrap()).collect();
    assert_eq!(names, wnames, "{label}: attribute names / order");
    for wa in wattrs {
        let name = wa["name"].as_str().unwrap();
        let a = g.attribute(name).unwrap();
        let l = format!("{label}.{name}");
        assert_eq!(a.item_size as u64, wa["itemSize"].as_u64().unwrap(), "{l}: itemSize");
        assert_eq!(a.normalized, wa["normalized"].as_bool().unwrap(), "{l}: normalized");
        assert_eq!(a.array.type_name(), wa["type"].as_str().unwrap(), "{l}: array type");
        assert_eq!(a.count() as u64, wa["count"].as_u64().unwrap(), "{l}: count");
        t.buffers += 1;
        let n = a.array.len();
        t.values += n;
        if sha256_hex(&a.array.le_bytes()) == wa["sha"].as_str().unwrap() {
            t.buffers_hash_equal += 1;
            t.values_identical += n;
            continue;
        }
        let want_arr = array_from_bytes(wa["type"].as_str().unwrap(), &b64(wa["b64"].as_str().unwrap()));
        let got = a.array.to_f64();
        let wv = want_arr.to_f64();
        // a hash can differ by the sign of a zero alone (the JSON-free comparison here sees it): count those as differences
        let bits_equal = |x: f64, y: f64, ga: &Array, wa2: &Array, i: usize| match (ga, wa2) {
            (Array::F32(p), Array::F32(q)) => p[i].to_bits() == q[i].to_bits(),
            _ => x.to_bits() == y.to_bits(),
        };
        let mut ident = 0;
        for i in 0..n {
            if bits_equal(got[i], wv[i], &a.array, &want_arr, i) {
                ident += 1;
            }
        }
        if exact {
            let k = (0..n).find(|&i| !bits_equal(got[i], wv[i], &a.array, &want_arr, i)).unwrap();
            panic!(
                "{l}: bytes differ ({ident} of {n} values identical); first at [{k}] (vertex {}, component {}): got {:?} want {:?}",
                k / a.item_size,
                k % a.item_size,
                got[k],
                wv[k]
            );
        }
        let st = compare(&l, &got, &wv, Tol::F32);
        t.values_identical += ident;
        t.worst_rel = t.worst_rel.max(st.worst_rel);
        assert!(st.bad == 0, "{}", st.summary());
    }
    let tol = if exact { Tol::EXACT } else { Tol::F32 };
    match (g.bounding_box, want.get("boundingBox")) {
        (Some(b), Some(w)) if !b.is_empty() => {
            let got = [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z];
            compare(&format!("{label}.boundingBox"), &got, &f64s(w), tol).assert_ok_quiet();
        }
        (Some(b), None) => assert!(b.is_empty(), "{label}: bounding box computed, none in the golden"),
        (None, Some(_)) => panic!("{label}: bounding box missing"),
        _ => {}
    }
    match (g.bounding_sphere, want.get("boundingSphere")) {
        (Some(s), Some(w)) if s.radius >= 0.0 => {
            let got = [s.center.x, s.center.y, s.center.z, s.radius];
            compare(&format!("{label}.boundingSphere"), &got, &f64s(w), tol).assert_ok_quiet();
        }
        (Some(s), None) => assert!(s.radius < 0.0, "{label}: bounding sphere computed, none in the golden"),
        (None, Some(_)) => panic!("{label}: bounding sphere missing"),
        _ => {}
    }
    t
}

/// `Stats::assert_ok` without the print (bounds are checked once per geometry; the tallies carry the summary).
pub trait QuietOk {
    fn assert_ok_quiet(&self);
}

impl QuietOk for ngc_golden::Stats {
    fn assert_ok_quiet(&self) {
        assert!(self.bad == 0, "{}", self.summary());
    }
}

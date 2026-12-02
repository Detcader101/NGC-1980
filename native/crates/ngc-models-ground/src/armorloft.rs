//! `game/js/units/armor/armorloft.js`: the smooth-surface kit of the armour models: lofted superellipse bodies on
//! `ngc_geo::loftkit` (`loftGeo`, with flat end caps and the centre line pinned to x = 0), turned profiles with creases
//! (`lathe`), rounded boxes (`rbox`), smooth cylinders between two points (`tube`), per-vertex paint (`paintVerts`) and
//! the indexed merge (`mergeIndexed`). Every builder returns an indexed geometry with smooth normals and uv.

use ngc_core::jsmath as m;
use ngc_core::three::{Color, Matrix4, Quaternion, Vector3};
use ngc_geo::BufferGeometry;
use ngc_geo::attribute::BufferAttribute;
use ngc_geo::loftkit::{BodySurface, GridOpts, GridUv, StationParams, TAU, body_surface, grid_arrays, station_keys};
use ngc_geo::primitives::{BoxParams, CylinderParams, box_geometry_with, cylinder_geometry_with};

/// `ringPhis(n)`: n + 1 angles round the section, 0 to TAU.
pub fn ring_phis(n: usize) -> Vec<f64> {
    (0..=n).map(|j| TAU * j as f64 / n as f64).collect()
}

/// `geoOf(pos, nor, uv, idx)`: Float32 position / normal / uv and the index (Uint16 or Uint32 by its values).
fn geo_of(pos: &[f64], nor: &[f64], uv: &[f64], idx: Vec<u32>) -> BufferGeometry {
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(pos, 3));
    g.set_attribute("normal", BufferAttribute::from_f64(nor, 3));
    g.set_attribute("uv", BufferAttribute::from_f64(uv, 2));
    g.set_index(idx);
    g
}

/// `loftGeo(at, zs, { n, caps, keep })`: the geometry and its surface (`userData.surface`, for laying parts and
/// decals on it).
pub fn loft_geo(
    at: impl Fn(f64) -> StationParams,
    zs: &[f64],
    n: usize,
    caps: bool,
    keep: Option<&dyn Fn(usize, usize) -> bool>,
) -> (BufferGeometry, BodySurface) {
    let phis = ring_phis(n);
    let s = body_surface(&station_keys(zs, at));
    let a = grid_arrays(&s, zs, &phis, &GridOpts { keep, uv: GridUv::Arc, ..GridOpts::default() });
    let mut pos: Vec<f64> = a.position.iter().map(|&v| v as f64).collect();
    let mut nor: Vec<f64> = a.normal.iter().map(|&v| v as f64).collect();
    let mut uv: Vec<f64> = a.uv.iter().map(|&v| v as f64).collect();
    let mut idx = a.index.clone();
    let np = phis.len();
    // the centre-line columns (phi 0, PI, 2 PI) exactly on x = 0
    for (j, &p) in phis.iter().enumerate() {
        if m::sin(p).abs() < 1e-9 {
            for i in 0..zs.len() {
                let k = (i * np + j) * 3;
                pos[k] = 0.0;
                nor[k] = 0.0;
            }
        }
    }
    if caps {
        for (i, sg) in [(0usize, -1.0), (zs.len() - 1, 1.0)] {
            let p = s.params(zs[i]);
            if p[2] < 2e-3 || p[0] - p[1] < 2e-3 {
                continue;
            }
            let c = (pos.len() / 3) as u32;
            pos.extend([0.0, p[3], zs[i]]);
            nor.extend([0.0, 0.0, sg]);
            uv.extend([0.0, p[3]]);
            for j in 0..np {
                let k = (i * np + j) * 3;
                let (x, y, z) = (a.position[k] as f64, a.position[k + 1] as f64, a.position[k + 2] as f64);
                pos.extend([x, y, z]);
                nor.extend([0.0, 0.0, sg]);
                uv.extend([x, y]);
            }
            for j in 0..np as u32 - 1 {
                if sg < 0.0 {
                    idx.extend([c, c + 1 + j, c + 2 + j]);
                } else {
                    idx.extend([c, c + 2 + j, c + 1 + j]);
                }
            }
        }
    }
    (geo_of(&pos, &nor, &uv, idx), s)
}

/// One point of a lathe profile: radius, height, crease (the normal breaks there).
pub type Prof = (f64, f64, bool);

/// `[r, y]`
pub const fn p(r: f64, y: f64) -> Prof {
    (r, y, false)
}

/// `[r, y, 1]`: a crease
pub const fn pc(r: f64, y: f64) -> Prof {
    (r, y, true)
}

/// `lathe(prof, segs = 24, { phi0 = 0, phiLen = TAU })`: turned about +y; smooth normals along the profile except at
/// creases.
pub fn lathe(prof: &[Prof], segs: usize, phi0: f64, phi_len: f64) -> BufferGeometry {
    let mut sn: Vec<[f64; 2]> = Vec::new();
    for i in 0..prof.len() - 1 {
        let (dr, dy) = (prof[i + 1].0 - prof[i].0, prof[i + 1].1 - prof[i].1);
        let l = m::hypot(&[dr, dy]);
        let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
        sn.push([dy / l, -dr / l]);
    }
    struct Row {
        r: f64,
        y: f64,
        n: [f64; 2],
        brk: bool,
    }
    let mut rows: Vec<Row> = Vec::new();
    for i in 0..prof.len() {
        let (r, y, c) = prof[i];
        let a = if i > 0 { sn.get(i - 1).copied() } else { None };
        let b = sn.get(i).copied();
        if let (true, Some(a), Some(b)) = (c, a, b) {
            rows.push(Row { r, y, n: a, brk: true });
            rows.push(Row { r, y, n: b, brk: false });
        } else {
            let n = match (a, b) {
                (Some(a), Some(b)) => [a[0] + b[0], a[1] + b[1]],
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (None, None) => unreachable!(),
            };
            let l = m::hypot(&[n[0], n[1]]);
            let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
            rows.push(Row { r, y, n: [n[0] / l, n[1] / l], brk: false });
        }
    }
    let (mut pos, mut nor, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let w = segs + 1;
    let mut v = 0.0;
    for (k, rr) in rows.iter().enumerate() {
        if k > 0 {
            v += m::hypot(&[rr.r - rows[k - 1].r, rr.y - rows[k - 1].y]);
        }
        for j in 0..=segs {
            let t = phi0 + phi_len * j as f64 / segs as f64;
            let (s, c) = (m::sin(t), m::cos(t));
            pos.extend([rr.r * s, rr.y, rr.r * c]);
            nor.extend([rr.n[0] * s, rr.n[1], rr.n[0] * c]);
            uv.extend([j as f64 / segs as f64 * TAU * m::max(rr.r, 0.01), v]);
        }
    }
    for k in 0..rows.len() - 1 {
        if rows[k].brk {
            continue;
        }
        for j in 0..segs {
            let a = (k * w + j) as u32;
            let b = a + 1;
            let d = a + w as u32;
            let c = d + 1;
            idx.extend([a, b, d, b, c, d]);
        }
    }
    geo_of(&pos, &nor, &uv, idx)
}

/// `lathe(prof, segs)` with the full turn.
pub fn lathe_full(prof: &[Prof], segs: usize) -> BufferGeometry {
    lathe(prof, segs, 0.0, TAU)
}

/// `rbox(w, h, d, r = 0.02, seg = r < 0.02 ? 1 : 2)`: a box with every edge rounded to r, centred at the origin.
pub fn rbox(w: f64, h: f64, d: f64, r: f64) -> BufferGeometry {
    rbox_seg(w, h, d, r, if r < 0.02 { 1 } else { 2 })
}

/// `rbox(w, h, d, r, seg)`
pub fn rbox_seg(w: f64, h: f64, d: f64, r: f64, seg: usize) -> BufferGeometry {
    let hh = [w / 2.0, h / 2.0, d / 2.0];
    let r = m::max(1e-4, m::min(m::min(m::min(r, hh[0] * 0.98), hh[1] * 0.98), hh[2] * 0.98));
    let mm = (2 * seg + 1) as f64;
    let mut g = box_geometry_with(BoxParams {
        width: 2.0,
        height: 2.0,
        depth: 2.0,
        width_segments: mm,
        height_segments: mm,
        depth_segments: mm,
    });
    let segf = seg as f64;
    let map = |c: f64, hx: f64| {
        let k = m::round((c + 1.0) / 2.0 * mm);
        if k <= segf { -hx + r * k / segf } else { hx - r + r * (k - segf - 1.0) / segf }
    };
    let n = g.position().count();
    for i in 0..n {
        let pa = g.position();
        let mut v = Vector3::new(map(pa.get_x(i), hh[0]), map(pa.get_y(i), hh[1]), map(pa.get_z(i), hh[2]));
        let q = Vector3::new(
            m::max(-hh[0] + r, m::min(hh[0] - r, v.x)),
            m::max(-hh[1] + r, m::min(hh[1] - r, v.y)),
            m::max(-hh[2] + r, m::min(hh[2] - r, v.z)),
        );
        let mut dd = v.sub(q);
        let l = dd.length();
        if l > 1e-7 {
            dd = dd.multiply_scalar(1.0 / l);
            v = q.add_scaled_vector(dd, r);
            g.attribute_mut("normal").unwrap().set_xyz(i, dd.x, dd.y, dd.z);
        }
        g.attribute_mut("position").unwrap().set_xyz(i, v.x, v.y, v.z);
    }
    g
}

/// `tube(a, b, r0 = 0.02, r1 = r0, segs = 10, caps = true)`: a smooth cylinder from a to b.
pub fn tube(a: [f64; 3], b: [f64; 3], r0: f64, r1: f64, segs: usize, caps: bool) -> BufferGeometry {
    let (aa, bb) = (Vector3::new(a[0], a[1], a[2]), Vector3::new(b[0], b[1], b[2]));
    let d = bb.sub(aa);
    let l = d.length();
    let mut g = cylinder_geometry_with(CylinderParams {
        radius_top: r1,
        radius_bottom: r0,
        height: l,
        radial_segments: segs as f64,
        height_segments: 1.0,
        open_ended: !caps,
        ..Default::default()
    });
    g.apply_matrix4(&Matrix4::compose(
        aa.add(bb).multiply_scalar(0.5),
        Quaternion::from_unit_vectors(Vector3::new(0.0, 1.0, 0.0), d.normalize()),
        Vector3::new(1.0, 1.0, 1.0),
    ));
    g
}

/// `tube(a, b, r)` with the defaults.
pub fn tube_r(a: [f64; 3], b: [f64; 3], r: f64) -> BufferGeometry {
    tube(a, b, r, r, 10, true)
}

/// `paintVerts(geo, fn)`: a Float32 colour per vertex from `fn(position, normal)` (the attributes' f32 values).
pub fn paint_verts(mut geo: BufferGeometry, mut f: impl FnMut(Vector3, Vector3) -> Color) -> BufferGeometry {
    let n = geo.position().count();
    let mut col = vec![0f32; n * 3];
    {
        let (pa, na) = (geo.position(), geo.attribute("normal").unwrap());
        for i in 0..n {
            let k = f(pa.vec3(i), na.vec3(i));
            col[i * 3] = k.r as f32;
            col[i * 3 + 1] = k.g as f32;
            col[i * 3 + 2] = k.b as f32;
        }
    }
    geo.set_attribute("color", BufferAttribute::from_f32(col, 3));
    geo
}

/// `mergeIndexed(geos)`: the attributes all of them have (position, normal, uv, color), indices offset; a
/// non-indexed input gets the identity index.
pub fn merge_indexed(geos: Vec<BufferGeometry>) -> BufferGeometry {
    let keys: Vec<&str> =
        ["position", "normal", "uv", "color"].into_iter().filter(|k| geos.iter().all(|g| g.has_attribute(k))).collect();
    let mut out: Vec<Vec<f64>> = vec![Vec::new(); keys.len()];
    let mut idx: Vec<u32> = Vec::new();
    let mut base = 0u32;
    for g in &geos {
        for (o, k) in out.iter_mut().zip(&keys) {
            o.extend(g.attribute(k).unwrap().array.to_f64());
        }
        let n = g.position().count() as u32;
        match g.index_u32() {
            Some(ix) => idx.extend(ix.into_iter().map(|i| i + base)),
            None => idx.extend((0..n).map(|i| i + base)),
        }
        base += n;
    }
    let mut g = BufferGeometry::new();
    for (o, k) in out.iter().zip(&keys) {
        g.set_attribute(k, BufferAttribute::from_f64(o, if *k == "uv" { 2 } else { 3 }));
    }
    g.set_index(idx);
    g
}

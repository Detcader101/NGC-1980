//! `game/js/units/air/tomcatgeo.js`: the F-14A airframe geometry from the drawings (NASA TP-2769 / TM-83250 /
//! CR-163098, public domain), in the model frame (+x right, +y up, z aft, origin at the sim's CG = the drawings' moment
//! reference): the dimensioned stations ([`G`]), the traced profiles, the fuselage, canopy and nacelle lofts, the
//! NACA-section airfoil slabs, `outward`, the reference wing's edges and the glove planform.
//!
//! The JS builds its three trace samplers at module load; here they are [`TomcatGeo`] (built once per model build).

use crate::f14trace;
use crate::loftsurf::{FnSurface, Surface, Wrapped, grid_arrays};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use ngc_geo::loftkit::{
    BodySurface, GridUv, Sampler, StationParams, TAU, body_surface, pl, sampler, station_keys, station_list,
};
use ngc_geo::{BufferAttribute, BufferGeometry};
use std::f64::consts::PI;

pub const D2R: f64 = PI / 180.0;
/// model cm (1/12) -> frame
pub const fn fs(cm: f64) -> f64 {
    cm * 0.12 - 11.152
}
pub const fn wl(cm: f64) -> f64 {
    cm * 0.12 - 4.246
}
pub const fn bl(cm: f64) -> f64 {
    cm * 0.12
}

/// `G.WING`
#[derive(Clone, Copy, Debug)]
pub struct Wing {
    pub le0: f64,
    pub root: f64,
    pub semi: f64,
    pub tip_c: f64,
    pub kink_x: f64,
    pub glove_te: f64,
    pub sweep: f64,
}
/// `G.VTAIL`
#[derive(Clone, Copy, Debug)]
pub struct VTail {
    pub x: f64,
    pub y: f64,
    pub cant: f64,
    pub root_le: f64,
    pub root_c: f64,
    pub tip_te: f64,
    pub tip_c: f64,
    pub h: f64,
    pub root_tex: f64,
    pub tc: f64,
}
/// `G.HTAIL`
#[derive(Clone, Copy, Debug)]
pub struct HTail {
    pub x: f64,
    pub y: f64,
    pub anh: f64,
    pub root_le: f64,
    pub root_c: f64,
    pub span: f64,
    pub tip_lez: f64,
    pub tip_tez: f64,
    pub axis_z: f64,
    pub axis_sweep: f64,
    pub tc: f64,
}
/// `G.VENTRAL`
#[derive(Clone, Copy, Debug)]
pub struct Ventral {
    pub y: f64,
    pub z0: f64,
    pub z1: f64,
    pub depth: f64,
    pub x: f64,
    pub cant: f64,
}
/// `G.HOOK`
#[derive(Clone, Copy, Debug)]
pub struct Hook {
    pub pivot: [f64; 3],
    pub len: f64,
    pub up: f64,
}
/// `G.NOZZLE`
#[derive(Clone, Copy, Debug)]
pub struct Nozzle {
    pub z0: f64,
    pub len: f64,
    pub shroud_r: f64,
    pub exit_r: [f64; 2],
    pub x: f64,
    pub y: f64,
}

/// `G`: the dimensioned geometry (NASA TM-83250 fig. 2-3, TP-2769 fig. 2 and 4; m in the frame above).
pub struct GeoTable {
    pub nose: f64,
    pub tail: f64,
    pub length: f64,
    pub pivot: [f64; 3],
    pub wing: Wing,
    pub glove_le0: [f64; 2],
    pub vtail: VTail,
    pub htail: HTail,
    pub ventral: Ventral,
    pub hook: Hook,
    pub nozzle: Nozzle,
    pub ground: f64,
}

pub const G: GeoTable = GeoTable {
    nose: fs(0.0),
    tail: fs(156.845),
    length: 18.821,
    pivot: [bl(22.648), -0.19, fs(91.271)],
    wing: Wing {
        le0: fs(76.949),
        root: 35.373 * 0.12,
        semi: bl(81.443),
        tip_c: 9.364 * 0.12,
        kink_x: bl(21.635),
        glove_te: 13.25 * D2R,
        sweep: 20.0 * D2R,
    },
    glove_le0: [1.61, fs(49.741)],
    vtail: VTail {
        x: bl(11.644) + 0.11,
        y: wl(34.713),
        cant: 5.0 * D2R,
        root_le: fs(124.421),
        root_c: 32.387 * 0.12,
        tip_te: fs(156.808),
        tip_c: 9.312 * 0.12,
        h: 21.591 * 0.12,
        root_tex: 26.033 * 0.12,
        tc: 0.045,
    },
    htail: HTail {
        x: bl(19.051),
        y: wl(29.845),
        anh: 3.5 * D2R,
        root_le: fs(122.02),
        root_c: 31.456 * 0.12,
        span: 22.488 * 0.12,
        tip_lez: (36.257 - 6.709) * 0.12,
        tip_tez: 36.257 * 0.12,
        axis_z: 16.487 * 0.12,
        axis_sweep: 9.49 * D2R,
        tc: 0.04,
    },
    ventral: Ventral {
        y: wl(24.100),
        z0: fs(137.269) - 28.448 * 0.12,
        z1: fs(137.269),
        depth: 6.129 * 0.12,
        x: 1.41,
        cant: 15.0 * D2R,
    },
    hook: Hook { pivot: [0.0, wl(29.209), fs(126.893)], len: 28.701 * 0.12, up: -8.87 * D2R },
    nozzle: Nozzle {
        z0: fs(141.499),
        len: 10.792 * 0.12,
        shroud_r: 10.686 * 0.06,
        exit_r: [5.385 * 0.06, 5.664 * 0.06],
        x: bl(13.547),
        y: -0.70,
    },
    ground: -2.37,
};

/// windscreen base (traced side view); the canopy's aft fairing meets the spine
pub const Z_WS: f64 = -8.40;
pub const Z_CANOPY_END: f64 = -2.35;
/// windscreen arch (fixed); the canopy's glass ends at the aft frame over the RIO
pub const Z_BOW: f64 = -7.62;
pub const Z_GLASS_END: f64 = -4.05;
pub const COCKPIT_OPEN: [f64; 2] = [-8.05, -4.15];

const SILL: [[f64; 2]; 6] =
    [[Z_WS, 0.05], [-7.6, 0.06], [-6.2, 0.10], [-4.6, 0.16], [-3.2, 0.26], [Z_CANOPY_END, 0.40]];
const SPINE: [[f64; 2]; 9] = [
    [Z_CANOPY_END, 0.42],
    [-1.6, 0.30],
    [0.0, 0.26],
    [2.0, 0.16],
    [3.0, 0.03],
    [4.5, -0.03],
    [6.0, -0.12],
    [7.0, -0.22],
    [7.62, -0.34],
];
const FUSE_NT: [[f64; 2]; 8] =
    [[-11.2, 2.0], [-9.0, 2.1], [-8.4, 2.4], [-8.0, 5.5], [-4.3, 5.5], [-2.0, 3.6], [1.0, 5.0], [7.6, 6.0]];
const FUSE_NB: [[f64; 2]; 6] = [[-11.2, 2.0], [-9.0, 2.3], [-7.0, 2.8], [-5.0, 3.2], [-1.0, 4.0], [7.6, 4.0]];
const CANOPY_W: [[f64; 2]; 7] =
    [[Z_WS, 0.43], [-7.65, 0.50], [-6.6, 0.53], [-5.0, 0.53], [-4.2, 0.51], [-3.2, 0.41], [Z_CANOPY_END, 0.28]];

/// `sill(z)`: the canopy sill
pub fn sill(z: f64) -> f64 {
    pl(&SILL, z)
}
/// `canopyW(z)`: canopy half widths from the CR-163098 front view
pub fn canopy_w(z: f64) -> f64 {
    pl(&CANOPY_W, z)
}

/// The traced profiles (module-level samplers in the JS).
pub struct TomcatGeo {
    side_top: Sampler,
    side_bot: Sampler,
    top_hw: Sampler,
}

impl Default for TomcatGeo {
    fn default() -> Self {
        TomcatGeo::new()
    }
}

/// `ring(n)`: n + 1 angles 0..2 pi.
pub fn ring(n: usize) -> Vec<f64> {
    (0..=n).map(|j| TAU * j as f64 / n as f64).collect()
}

/// `gridGeo(S, zs, phis, matOf, opts)`: geometry from loftkit arrays (arc-length UVs), with material groups chosen
/// per quad (`mat_of(i, j)` -> index, or -1 to drop the quad).
pub fn grid_geo<S: Surface + ?Sized>(
    s: &S,
    zs: &[f64],
    phis: &[f64],
    mat_of: Option<&dyn Fn(usize, usize) -> i32>,
    off: f64,
    flip: bool,
) -> BufferGeometry {
    let a = grid_arrays(s, zs, phis, off, None, GridUv::Arc, flip, true);
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f32(a.position, 3));
    g.set_attribute("normal", BufferAttribute::from_f32(a.normal, 3));
    g.set_attribute("uv", BufferAttribute::from_f32(a.uv, 2));
    let Some(mat_of) = mat_of else {
        g.set_index(a.index);
        return g;
    };
    let np = phis.len() as u32;
    let mut buckets: Vec<Option<Vec<u32>>> = Vec::new();
    let mut q = 0;
    while q < a.index.len() {
        let v = a.index[q];
        let (i, j) = ((v / np) as usize, (v % np) as usize);
        let mi = mat_of(i, j);
        if mi >= 0 {
            let mi = mi as usize;
            if buckets.len() <= mi {
                buckets.resize(mi + 1, None);
            }
            buckets[mi].get_or_insert_with(Vec::new).extend_from_slice(&a.index[q..q + 6]);
        }
        q += 6;
    }
    let mut idx: Vec<u32> = Vec::new();
    for (mi, b) in buckets.iter().enumerate() {
        if let Some(b) = b {
            g.add_group(idx.len(), b.len(), mi);
            idx.extend_from_slice(b);
        }
    }
    g.set_index(idx);
    g
}

// ---- intakes and nacelles
const NAC_CX: [[f64; 2]; 6] =
    [[-5.25, 1.24], [-3.0, 1.30], [-1.0, 1.42], [2.0, 1.60], [4.5, G.nozzle.x], [6.0, G.nozzle.x]];
const NAC_A: [[f64; 2]; 6] = [[-5.25, 0.37], [-3.0, 0.42], [-1.0, 0.46], [2.0, 0.52], [4.5, 0.56], [5.83, 0.60]];
const NAC_TOP: [[f64; 2]; 6] =
    [[-5.25, -0.27], [-3.0, -0.10], [-1.0, 0.0], [2.0, 0.02], [4.5, -0.04], [5.83, G.nozzle.y + 0.62]];
const NAC_BOT: [[f64; 2]; 6] =
    [[-5.25, -1.40], [-2.3, -1.44], [0.0, -1.55], [2.1, -1.60], [4.0, -1.50], [5.83, G.nozzle.y - 0.64]];
const NAC_N: [[f64; 2]; 6] = [[-5.25, 8.0], [-3.0, 7.0], [-1.0, 5.5], [2.0, 4.0], [4.5, 3.0], [5.83, 2.2]];
/// the intake's top lip (y, z)
pub const LIP_TOP: [f64; 2] = [-0.27, fs(49.741)];
/// the lower lip (y, z): the short vertical step at z -2.57
pub const LIP_LOW: [f64; 2] = [-1.10, -2.57];

/// `zLip(y)`: the intake mouth's z at height y (side view)
pub fn z_lip(y: f64) -> f64 {
    if y >= LIP_LOW[0] {
        LIP_TOP[1] + (LIP_TOP[0] - y) * (LIP_LOW[1] - LIP_TOP[1]) / (LIP_TOP[0] - LIP_LOW[0])
    } else {
        LIP_LOW[1]
    }
}

/// `nacelleAt(z)`
#[derive(Clone, Copy, Debug)]
pub struct NacAt {
    pub cx: f64,
    pub a: f64,
    pub top: f64,
    pub bot: f64,
}
pub fn nacelle_at(z: f64) -> NacAt {
    NacAt { cx: pl(&NAC_CX, z), a: pl(&NAC_A, z), top: pl(&NAC_TOP, z), bot: pl(&NAC_BOT, z) }
}

/// `nacelleGeo(s, lod)`: the raked 2D intake rounding into the TF30 nacelle (superellipse sections); normals
/// recomputed from the facets.
pub fn nacelle_geo(s: f64, lod: usize) -> BufferGeometry {
    let k = [1.0, 2.5, 5.0][lod];
    let zs = station_list(&[[-5.25, -2.4, 0.08 * k], [-2.4, 5.83, 0.2 * k]], &[]);
    let np = [40, 20, 12][lod];
    let p = |z: f64, ph: f64| -> [f64; 3] {
        let cx = pl(&NAC_CX, z);
        let a = pl(&NAC_A, z);
        let tp = pl(&NAC_TOP, z);
        let bt = pl(&NAC_BOT, z);
        let cy = (tp + bt) / 2.0;
        let b = (tp - bt) / 2.0;
        let e = 2.0 / pl(&NAC_N, z);
        let sn = m::sin(ph);
        let cs = m::cos(ph);
        let x = s * (cx + a * m::sign(sn) * m::pow(sn.abs(), e));
        let y = cy + b * m::sign(cs) * m::pow(cs.abs(), e);
        [x, y, m::max(z, z_lip(y))]
    };
    let surf = FnSurface { at: p, normal: |_, _| [0.0, 1.0, 0.0], z0: -5.25, z1: 5.83 };
    let phis = ring(np);
    let mat_of = |_i: usize, j: usize| -> i32 { if (phis[j] - PI).abs() < 1.2 { 1 } else { 0 } };
    let mut g = grid_geo(&surf, &zs, &phis, Some(&mat_of), 0.0, s < 0.0);
    g.compute_vertex_normals();
    g
}

// ---- airfoil slabs
/// `naca(x)`: the NACA 4-digit unit thickness (max 1 at 30 % chord)
pub fn naca(x: f64) -> f64 {
    5.0 * (0.2969 * x.sqrt() - 0.126 * x - 0.3516 * x * x + 0.2843 * m::pow(x, 3.0) - 0.1036 * m::pow(x, 4.0))
}

/// `airfoilGeo`'s options (`nu = 24, nc = 18, cap0 = true, cap1 = false, chordPts = null, split = false`).
pub struct Airfoil<'a> {
    pub u0: f64,
    pub u1: f64,
    pub nu: usize,
    pub nc: usize,
    pub le: &'a dyn Fn(f64) -> f64,
    pub te: &'a dyn Fn(f64) -> f64,
    pub tc: &'a dyn Fn(f64) -> f64,
    pub map: &'a dyn Fn(f64, f64, f64) -> [f64; 3],
    pub cap0: bool,
    pub cap1: bool,
    pub chord_pts: Option<Vec<f64>>,
    /// hornetgeo.js `chordFn(u)`: chord fractions per span station (strips whose edges move along the span)
    pub chord_fn: Option<&'a dyn Fn(f64) -> Vec<f64>>,
    pub split: bool,
}

impl<'a> Airfoil<'a> {
    /// the JS defaults for everything but the span, the edges, the thickness and the map
    pub fn new(
        u0: f64,
        u1: f64,
        le: &'a dyn Fn(f64) -> f64,
        te: &'a dyn Fn(f64) -> f64,
        tc: &'a dyn Fn(f64) -> f64,
        map: &'a dyn Fn(f64, f64, f64) -> [f64; 3],
    ) -> Self {
        Airfoil {
            u0,
            u1,
            nu: 24,
            nc: 18,
            le,
            te,
            tc,
            map,
            cap0: true,
            cap1: false,
            chord_pts: None,
            chord_fn: None,
            split: false,
        }
    }
}

/// `airfoilGeo(opts)` (tomcatgeo.js, and hornetgeo.js with `chordFn`): a closed smooth slab of a symmetric NACA section over a planform, the root (and tip) capped.
pub fn airfoil_geo(o: &Airfoil) -> BufferGeometry {
    let (nu, nc) = (o.nu, o.nc);
    let cs: Vec<f64> = match &o.chord_pts {
        Some(c) => c.clone(),
        None => (0..=nc).map(|i| (1.0 - m::cos(PI * i as f64 / nc as f64)) / 2.0).collect(),
    };
    let mut pos: Vec<f64> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut uv: Vec<f64> = Vec::new();
    let mut ring2: Vec<Vec<[f64; 3]>> = Vec::new();
    let n = match o.chord_fn {
        Some(f) => f(o.u0).len(),
        None => cs.len(),
    };
    let full = o.chord_fn.is_none() && cs[0] == 0.0 && cs[n - 1] == 1.0;
    for i in 0..=nu {
        let u = o.u0 + (o.u1 - o.u0) * i as f64 / nu as f64;
        let zl = (o.le)(u);
        let zt = (o.te)(u);
        let c = zt - zl;
        let t = (o.tc)(u) * c / 2.0;
        let mut st = Vec::new();
        let cs: Vec<f64> = match o.chord_fn {
            Some(f) => f(u),
            None => cs.clone(),
        };
        for &x in cs.iter() {
            st.push((o.map)(u, zl + c * x, t * naca(x)));
        }
        let (hi, lo) = if full { (n - 2, 1) } else { (n - 1, 0) };
        let mut k = hi as i64;
        while k >= lo as i64 {
            let x = cs[k as usize];
            st.push((o.map)(u, zl + c * x, -t * naca(x)));
            k -= 1;
        }
        ring2.push(st);
    }
    let mm = ring2[0].len();
    for (i, st) in ring2.iter().enumerate() {
        for (k, p) in st.iter().enumerate() {
            pos.extend_from_slice(p);
            uv.push(i as f64 / nu as f64);
            uv.push(k as f64 / mm as f64);
        }
    }
    let mut lower: Vec<u32> = Vec::new();
    for i in 0..nu {
        for k in 0..mm {
            let a = (i * mm + k) as u32;
            let b = (i * mm + (k + 1) % mm) as u32;
            let c = ((i + 1) * mm + (k + 1) % mm) as u32;
            let d = ((i + 1) * mm + k) as u32;
            let dst = if o.split && k + 1 >= n { &mut lower } else { &mut idx };
            dst.extend_from_slice(&[a, b, d, b, c, d]);
        }
    }
    let n_up = idx.len();
    idx.extend_from_slice(&lower);
    let cap_at = |i: usize, flip: bool, pos: &mut Vec<f64>, uv: &mut Vec<f64>, idx: &mut Vec<u32>| {
        let base = (pos.len() / 3) as u32;
        let st = &ring2[i];
        let (mut cx, mut cy, mut cz) = (0.0, 0.0, 0.0);
        for p in st {
            cx += p[0];
            cy += p[1];
            cz += p[2];
            pos.extend_from_slice(p);
            uv.push(0.0);
            uv.push(0.0);
        }
        let mf = mm as f64;
        pos.extend_from_slice(&[cx / mf, cy / mf, cz / mf]);
        uv.push(0.0);
        uv.push(0.0);
        let mu = mm as u32;
        for k in 0..mu {
            if flip {
                idx.extend_from_slice(&[base + mu, base + (k + 1) % mu, base + k]);
            } else {
                idx.extend_from_slice(&[base + mu, base + k, base + (k + 1) % mu]);
            }
        }
    };
    if o.cap0 {
        cap_at(0, false, &mut pos, &mut uv, &mut idx);
    }
    if o.cap1 {
        cap_at(nu, true, &mut pos, &mut uv, &mut idx);
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
    g.set_attribute("uv", BufferAttribute::from_f64(&uv, 2));
    let total = idx.len();
    g.set_index(idx);
    if o.split {
        g.add_group(0, n_up, 0);
        g.add_group(n_up, lower.len(), 1);
        g.add_group(n_up + lower.len(), total - n_up - lower.len(), 0);
    }
    g.compute_vertex_normals();
    g
}

/// `outward(g)`: make a closed mesh face outward (flip the winding when its signed volume is negative).
pub fn outward(mut g: BufferGeometry) -> BufferGeometry {
    let p = g.position().array.to_f64();
    let ix = g.index_u32().expect("outward: indexed");
    let mut vol = 0.0;
    let mut q = 0;
    while q < ix.len() {
        let (a, b, c) = (ix[q] as usize * 3, ix[q + 1] as usize * 3, ix[q + 2] as usize * 3);
        vol += p[a] * (p[b + 1] * p[c + 2] - p[b + 2] * p[c + 1]) - p[a + 1] * (p[b] * p[c + 2] - p[b + 2] * p[c])
            + p[a + 2] * (p[b] * p[c + 1] - p[b + 1] * p[c]);
        q += 3;
    }
    if vol < 0.0 {
        let mut a = ix;
        let mut q = 0;
        while q < a.len() {
            a.swap(q + 1, q + 2);
            q += 3;
        }
        let gr = g.groups.clone();
        g.set_index(a);
        g.clear_groups();
        for x in gr {
            g.add_group(x.start, x.count, x.material_index);
        }
        g.compute_vertex_normals();
    }
    g
}

// ---- the reference wing (TM-83250 fig. 3a) at 20 deg, absolute frame (x = BL >= 0, z aft)
/// `wingLE(x)`: the 20 deg leading edge
pub fn wing_le(x: f64) -> f64 {
    G.wing.le0 + x * m::tan(G.wing.sweep)
}
/// `wingTEout(x)`: the outer trailing edge, kink -> tip
pub fn wing_te_out(x: f64) -> f64 {
    let w = &G.wing;
    w.le0
        + w.root
        + (x - w.kink_x) * ((w.le0 + w.semi * m::tan(w.sweep) + w.tip_c) - (w.le0 + w.root)) / (w.semi - w.kink_x)
}

/// `GLOVE`: the glove planform (top view, traced at 68 deg sweep)
pub struct Glove;
impl Glove {
    pub const X0: f64 = 0.62;
    pub const X1: f64 = 3.21;
    pub const Y: f64 = -0.17;
    const TE: [[f64; 2]; 6] = [[0.55, 2.55], [1.6, 2.42], [2.22, 2.28], [2.31, 1.22], [2.75, 0.45], [3.21, -0.37]];
    const T: [[f64; 2]; 4] = [[0.55, 0.50], [1.6, 0.48], [2.7, 0.42], [3.21, 0.34]];
    /// `GLOVE.LE(x)`
    pub fn le(x: f64) -> f64 {
        let g0 = G.glove_le0;
        if x <= g0[0] {
            g0[1] + (g0[0] - x) / (g0[0] - 0.62) * (-3.0 - g0[1])
        } else {
            g0[1] + (x - g0[0]) * (-0.66 - g0[1]) / (3.21 - g0[0])
        }
    }
    /// `GLOVE.TE(x)`
    pub fn te(x: f64) -> f64 {
        pl(&Self::TE, x)
    }
    /// `GLOVE.t(x)`: thickness (m)
    pub fn t(x: f64) -> f64 {
        pl(&Self::T, x)
    }
}

impl TomcatGeo {
    pub fn new() -> TomcatGeo {
        let over: Box<dyn Fn(f64) -> Option<f64>> = Box::new(|z: f64| {
            // the NASA model's under-nose "gun pods" are a tunnel fixture: bridged
            if z > -7.5 && z < -6.7 { Some(pl(&[[-7.5, -1.256], [-6.7, -1.228]], z)) } else { None }
        });
        TomcatGeo {
            side_top: sampler(&f14trace::side_cols(true), 0.12, None),
            side_bot: sampler(&f14trace::side_cols(false), 0.12, Some(over)),
            top_hw: sampler(&f14trace::top_cols(), 0.1, None),
        }
    }

    fn side_top(&self, z: f64) -> f64 {
        self.side_top.at(z).expect("trace")
    }
    fn side_bot(&self, z: f64) -> f64 {
        self.side_bot.at(z).expect("trace")
    }
    fn top_hw(&self, z: f64) -> f64 {
        self.top_hw.at(z).expect("trace")
    }

    /// `fuseT(z)`: the fuselage top (aft of the canopy the traced spine)
    pub fn fuse_t(&self, z: f64) -> f64 {
        if z <= Z_WS {
            return self.side_top(z);
        }
        if z <= Z_CANOPY_END {
            return sill(z) - 0.02;
        }
        if z < 2.4 {
            return m::min(self.side_top(z), pl(&[[Z_CANOPY_END, sill(Z_CANOPY_END) + 0.04], [-1.9, 9.0]], z));
        }
        pl(&SPINE, z)
    }

    /// `fuseB(z)`
    pub fn fuse_b(&self, z: f64) -> f64 {
        if z <= -5.25 {
            return self.side_bot(z);
        }
        pl(
            &[
                [-5.25, self.side_bot(-5.25)],
                [-3.5, -1.12],
                [-1.0, -1.0],
                [1.5, -0.86],
                [4.0, -0.62],
                [6.0, -0.50],
                [7.62, -0.44],
            ],
            z,
        )
    }

    /// `fuseW(z)`
    pub fn fuse_w(&self, z: f64) -> f64 {
        if z <= -5.30 {
            return self.top_hw(z);
        }
        pl(
            &[
                [-5.30, self.top_hw(-5.30)],
                [-3.5, 0.72],
                [-1.0, 0.66],
                [1.0, 0.62],
                [5.4, 0.62],
                [6.4, 0.52],
                [7.62, 0.22],
            ],
            z,
        )
    }

    fn fuse_ym(&self, z: f64) -> f64 {
        let t = self.fuse_t(z);
        let b = self.fuse_b(z);
        if z < -5.0 {
            b + (t - b) * pl(&[[-11.2, 0.5], [-9.5, 0.42], [-7.5, 0.36], [-5.0, 0.42]], z)
        } else {
            b + (t - b) * 0.55
        }
    }

    /// `fuselageGeo(lod)`: nose to the beaver tail, one loft; groups 0 grey (upper), 1 white (belly), 2 radome,
    /// 3 anti-glare; the cockpit opening cut out.
    pub fn fuselage_geo(&self, lod: usize) -> BufferGeometry {
        let k = [1.0, 2.5, 5.0][lod];
        let extra: &[f64] = if lod > 0 { &[] } else { &[Z_WS, -9.3, -5.25, -3.5] };
        let mut zs = station_list(
            &[
                [G.nose, -10.2, 0.03 * k],
                [-10.2, -8.6, 0.06 * k],
                [-8.6, -7.2, 0.05 * k],
                [-7.2, -5.4, 0.1 * k],
                [-5.4, 7.62, 0.15 * k],
            ],
            extra,
        );
        zs[0] += 0.002;
        let keys = station_keys(&zs, |z| StationParams {
            t: self.fuse_t(z),
            b: self.fuse_b(z),
            w: self.fuse_w(z),
            ym: self.fuse_ym(z),
            n_t: pl(&FUSE_NT, z),
            n_b: pl(&FUSE_NB, z),
            lean: if z < -6.0 { 0.06 } else { 0.02 },
            crown: 0.0,
        });
        let s = body_surface(&keys);
        let phis = ring([48, 24, 12][lod]);
        let z_radome = -9.30;
        let mat_of = |i: usize, j: usize| -> i32 {
            let z = zs[i];
            let ph = phis[j];
            let belly = (ph - PI).abs() < 0.95;
            if z > COCKPIT_OPEN[0] && z < COCKPIT_OPEN[1] && (ph < 0.75 || ph > TAU - 0.75) {
                return -1;
            }
            if z < z_radome {
                return 2;
            }
            if z < Z_WS && (ph < 0.55 || ph > TAU - 0.55) {
                return 3;
            }
            if belly { 1 } else { 0 }
        };
        grid_geo(&s, &zs, &phis, Some(&mat_of), 0.0, false)
    }

    fn canopy_t(&self, z: f64) -> f64 {
        if z <= -2.9 {
            self.side_top(z)
        } else {
            pl(&[[-2.9, self.side_top(-2.9)], [Z_CANOPY_END, sill(Z_CANOPY_END) + 0.02]], z)
        }
    }

    /// `canopySurface()`: one loft over the sill from the windscreen base to the aft fairing.
    pub fn canopy_surface(&self) -> (BodySurface, Vec<f64>) {
        let zs = station_list(&[[Z_WS, Z_CANOPY_END, 0.08]], &[Z_BOW, Z_GLASS_END]);
        let keys = station_keys(&zs, |z| StationParams {
            t: self.canopy_t(z),
            b: sill(z) - 0.06,
            w: canopy_w(z),
            ym: sill(z) - 0.03,
            n_t: pl(&[[Z_WS, 2.0], [-7.6, 2.3], [-5.0, 2.6], [Z_CANOPY_END, 2.2]], z),
            n_b: 4.0,
            lean: 0.0,
            crown: 0.0,
        });
        (body_surface(&keys), zs)
    }

    /// `canopyGeo(z0, z1, { off = 0, n = 28, lod = 0 })`: a canopy piece (upper half), offset outward by off.
    pub fn canopy_geo(&self, z0: f64, z1: f64, off: f64, n: usize, lod: usize) -> BufferGeometry {
        let (s, _) = self.canopy_surface();
        let zs = station_list(&[[z0, z1, if lod > 0 { 0.25 } else { 0.06 }]], &[]);
        let ph: Vec<f64> = (0..=n).map(|j| -PI / 2.0 + PI * j as f64 / n as f64).collect();
        grid_geo(&Wrapped(&s), &zs, &ph, None, off, false)
    }

    /// `canopyHoop(z, off = 0.02, n = 16)`: a frame hoop at station z, points on the canopy surface offset out.
    pub fn canopy_hoop(&self, z: f64, off: f64, n: usize) -> Vec<Vector3> {
        let (s, _) = self.canopy_surface();
        (0..=n)
            .map(|j| {
                let p = (-PI / 2.0 + PI * j as f64 / n as f64 + TAU) % TAU;
                let o = s.at(z, p);
                let nn = s.normal(z, p);
                Vector3::new(o[0] + nn[0] * off, o[1] + nn[1] * off, o[2] + nn[2] * off)
            })
            .collect()
    }
}

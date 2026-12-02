//! `game/js/units/air/hornetgeo.js`: the F/A-18A airframe geometry from the drawings (the NASA Dryden three-view at
//! 111.42 px/m, NATOPS dimensions), in the jet model frame (origin at the CG, main wheel centres at z 0.6, wheel
//! contact at y -2.05): the dimension table ([`HG`]), the traced profiles, the fuselage / canopy / intake-duct lofts,
//! the LEX outline, the wing / stabilator / fin planforms, the FSD chine stripe. `gridGeo`, `airfoilGeo` and `outward`
//! are the same functions as tomcatgeo.js's (crate::tomcatgeo; `chordFn` is the Hornet's addition, carried there).
//!
//! Module state kept: the JS caches the canopy surface (`_cs`, a pure function of nothing: cannot change a result);
//! the three samplers it builds at module load are [`HornetGeo`] (built once per model build).

use crate::fa18trace;
use crate::loftsurf::{FnSurface, Wrapped};
use crate::tomcatgeo::grid_geo;
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use ngc_geo::loftkit::{
    BodySurface, Sampler, StationParams, TAU, body_surface, pl, sampler, station_keys, station_list,
};
use ngc_geo::{BufferAttribute, BufferGeometry};
use std::f64::consts::PI;

pub use crate::tomcatgeo::{Airfoil, airfoil_geo, naca, outward, ring};

pub const D2R: f64 = PI / 180.0;
const S: f64 = 111.42;
/// side-view pixel -> frame
pub const fn z_s(px: f64) -> f64 {
    (px - 959.0) / S - 10.475
}
pub const fn y_s(py: f64) -> f64 {
    (1685.0 - py) / S - 2.05
}

/// `G.WING`
#[derive(Clone, Copy, Debug)]
pub struct Wing {
    pub y0: f64,
    pub x0: f64,
    pub tip_x: f64,
    pub rail_x: f64,
    pub dihedral: f64,
    pub le: [f64; 2],
    pub le_slope: f64,
    pub te: [f64; 2],
    pub te_slope: f64,
    pub tc: [f64; 2],
}
/// `G.RAIL`
#[derive(Clone, Copy, Debug)]
pub struct Rail {
    pub z0: f64,
    pub z1: f64,
    pub x: f64,
    pub y: f64,
}
/// `G.STAB`
#[derive(Clone, Copy, Debug)]
pub struct Stab {
    pub x0: f64,
    pub tip: f64,
    pub y0: f64,
    pub anh: f64,
    pub pivot_z: f64,
    pub tc: f64,
}
/// `G.FIN`
#[derive(Clone, Copy, Debug)]
pub struct Fin {
    pub cant: f64,
    pub x_root: f64,
    pub y_root: f64,
    pub y_tip: f64,
    pub tc: f64,
}
/// `G.NOZ`
#[derive(Clone, Copy, Debug)]
pub struct Noz {
    pub x: f64,
    pub y: f64,
    pub z0: f64,
    pub r_base: f64,
    pub r_exit: f64,
}
/// `G.ACT`: the stabilator actuator fairings outboard of the nozzles
#[derive(Clone, Copy, Debug)]
pub struct Act {
    pub z0: f64,
    pub z1: f64,
    pub xo: [[f64; 2]; 3],
    pub h: f64,
}
/// `G.HOOK`
#[derive(Clone, Copy, Debug)]
pub struct Hook {
    pub pivot: [f64; 3],
    pub len: f64,
    pub up: f64,
}

/// `G`: the dimension table (m, the jet frame).
pub struct HornetTable {
    pub nose: f64,
    pub nozzle_exit: f64,
    pub length: f64,
    pub span_rails: f64,
    pub height: f64,
    pub z_ws: f64,
    pub z_bow: f64,
    pub z_canopy_end: f64,
    pub z_intake: f64,
    pub nose_wheel: [f64; 2],
    pub main_wheel: [f64; 2],
    pub r_nose: f64,
    pub r_main: f64,
    pub wing: Wing,
    pub rail: Rail,
    pub stab: Stab,
    pub fin: Fin,
    pub noz: Noz,
    pub act: Act,
    pub hook: Hook,
    pub eye: [f64; 3],
}

pub const HG: HornetTable = HornetTable {
    nose: -10.475,
    nozzle_exit: z_s(2801.0),
    length: 17.07,
    span_rails: 11.58,
    height: 4.65,
    z_ws: z_s(1345.0),
    z_bow: z_s(1468.0),
    z_canopy_end: z_s(1710.0),
    z_intake: z_s(1914.0),
    nose_wheel: [0.23, z_s(1579.0)],
    main_wheel: [1.544, 0.6],
    r_nose: 0.26,
    r_main: 0.37,
    wing: Wing {
        y0: 0.165,
        x0: 0.85,
        tip_x: 5.67,
        rail_x: 5.73,
        dihedral: -3.2 * D2R,
        le: [1.93, -1.455],
        le_slope: 0.4775,
        te: [1.64, 2.27],
        te_slope: -0.0137,
        tc: [0.05, 0.03],
    },
    rail: Rail { z0: -0.62, z1: 2.35, x: 5.76, y: -0.05 },
    stab: Stab { x0: 0.70, tip: 3.18, y0: -0.10, anh: 2.0 * D2R, pivot_z: 4.85, tc: 0.045 },
    fin: Fin { cant: 20.0 * D2R, x_root: 1.04, y_root: 0.445, y_tip: y_s(1161.0), tc: 0.05 },
    noz: Noz { x: 0.38, y: -0.12, z0: 5.32, r_base: 0.47, r_exit: 0.31 },
    act: Act { z0: 5.0, z1: 6.04, xo: [[5.0, 0.90], [5.6, 0.88], [6.04, 0.74]], h: 0.26 },
    hook: Hook { pivot: [0.0, -0.66, 3.22], len: 2.97, up: 0.11 },
    eye: [0.0, 0.88, -5.05],
};

const SILL: [[f64; 2]; 4] = [[HG.z_ws, 0.59], [-6.0, 0.62], [-5.0, 0.66], [HG.z_canopy_end, 0.72]];
const SPINE: [[f64; 2]; 5] = [[1.0, 0.86], [2.4, 0.74], [3.9, 0.50], [4.6, 0.42], [5.32, 0.34]];
const Z_FAIR: f64 = HG.z_canopy_end - 0.3;
const Z_LEX: f64 = -7.95;
const FW_W: [[f64; 2]; 12] = [
    [Z_LEX, 0.55],
    [-6.8, 0.61],
    [-5.6, 0.64],
    [-2.0, 0.66],
    [-1.6, 0.74],
    [-1.0, 0.86],
    [0.6, 0.98],
    [1.6, 0.98],
    [2.4, 0.92],
    [3.8, 0.92],
    [4.6, 0.97],
    [5.32, 0.94],
];
const FUSE_YM: [[f64; 2]; 8] =
    [[HG.nose, 0.42], [-9.0, 0.45], [-7.95, 0.62], [-6.5, 0.70], [-3.5, 0.66], [-1.0, 0.58], [2.0, 0.50], [5.32, 0.55]];
const FUSE_NT: [[f64; 2]; 8] = [
    [HG.nose, 2.0],
    [-9.0, 2.0],
    [-7.6, 2.3],
    [-7.0, 3.5],
    [HG.z_canopy_end, 3.5],
    [-2.5, 2.4],
    [1.0, 2.6],
    [5.32, 3.0],
];
const FUSE_NB: [[f64; 2]; 6] = [[HG.nose, 2.0], [-9.0, 2.3], [-7.0, 3.0], [-4.0, 3.6], [-1.0, 4.2], [5.32, 3.6]];
const FUSE_LEAN: [[f64; 2]; 9] = [
    [HG.nose, 0.0],
    [-8.0, 0.05],
    [-6.0, 0.10],
    [-2.5, 0.25],
    [-1.7, 0.36],
    [-1.0, 0.46],
    [1.0, 0.50],
    [3.0, 0.55],
    [5.32, 0.40],
];
const FUSE_CROWN: [[f64; 2]; 4] = [[-2.5, 0.0], [0.5, 0.18], [3.0, 0.30], [5.32, 0.22]];
const CANOPY_W: [[f64; 2]; 6] =
    [[HG.z_ws, 0.45], [-6.4, 0.44], [-5.4, 0.43], [-4.6, 0.40], [-4.1, 0.35], [HG.z_canopy_end, 0.24]];
/// `COCKPIT_OPEN`
pub const COCKPIT_OPEN: [f64; 2] = [HG.z_ws + 0.05, HG.z_canopy_end - 0.32];

/// `sill(z)`: the canopy rail
pub fn sill(z: f64) -> f64 {
    pl(&SILL, z)
}
/// `canopyW(z)`
pub fn canopy_w(z: f64) -> f64 {
    pl(&CANOPY_W, z)
}

// ---- intake ducts
const DUCT_XO: [[f64; 2]; 4] = [[HG.z_intake, 1.21], [-0.4, 1.21], [0.6, 1.06], [1.6, 0.98]];
const DUCT_XI: [[f64; 2]; 4] = [[HG.z_intake, 0.72], [-0.4, 0.70], [0.6, 0.62], [1.6, 0.62]];
const DUCT_TOP: [[f64; 2]; 3] = [[HG.z_intake, 0.24], [0.0, 0.20], [1.6, 0.10]];
const DUCT_BOT: [[f64; 2]; 3] = [[HG.z_intake, -0.82], [-0.4, -0.84], [1.6, -0.80]];

/// `ductAt(z)`
#[derive(Clone, Copy, Debug)]
pub struct DuctAt {
    pub xo: f64,
    pub xi: f64,
    pub top: f64,
    pub bot: f64,
}
pub fn duct_at(z: f64) -> DuctAt {
    DuctAt { xo: pl(&DUCT_XO, z), xi: pl(&DUCT_XI, z), top: pl(&DUCT_TOP, z), bot: pl(&DUCT_BOT, z) }
}

/// `ductGeo(s, lod)`: the D-section intake duct under the LEX; normals from the facets.
pub fn duct_geo(s: f64, lod: usize) -> BufferGeometry {
    let k = [1.0, 2.5, 5.0][lod];
    let zs = station_list(&[[HG.z_intake, 1.6, 0.12 * k]], &[]);
    let np = [32, 16, 10][lod];
    let phis = ring(np);
    let p = |z: f64, ph: f64| -> [f64; 3] {
        let xo = pl(&DUCT_XO, z);
        let xi = pl(&DUCT_XI, z);
        let tp = pl(&DUCT_TOP, z);
        let bt = pl(&DUCT_BOT, z);
        let cx = (xo + xi) / 2.0;
        let a = (xo - xi) / 2.0;
        let cy = (tp + bt) / 2.0;
        let b = (tp - bt) / 2.0;
        let sn = m::sin(ph);
        let cs = m::cos(ph);
        let ex = 2.0 / if sn > 0.0 { 4.2 } else { 6.0 };
        let ey = 2.0 / if cs > 0.0 { 6.0 } else { 5.0 };
        [s * (cx + a * m::sign(sn) * m::pow(sn.abs(), ex)), cy + b * m::sign(cs) * m::pow(cs.abs(), ey), z]
    };
    let surf = FnSurface { at: p, normal: |_, _| [0.0, 1.0, 0.0], z0: HG.z_intake, z1: 1.6 };
    let mat_of = |_i: usize, j: usize| -> i32 { if (phis[j] - PI).abs() < 1.2 { 1 } else { 0 } };
    let mut g = grid_geo(&surf, &zs, &phis, Some(&mat_of), 0.0, s < 0.0);
    g.compute_vertex_normals();
    g
}

/// `LEX`
pub struct Lex;
impl Lex {
    pub const Z0: f64 = Z_LEX;
    pub const Z1: f64 = -1.45;
    pub const Y_IN: f64 = 0.40;
    pub const Y_OUT: f64 = 0.26;
}

// ---- wing, stabilator, fin planforms
const W: Wing = HG.wing;
/// `wingLE(x)`
pub fn wing_le(x: f64) -> f64 {
    W.le[1] + (x - W.le[0]) * W.le_slope
}
/// `wingTE(x)`
pub fn wing_te(x: f64) -> f64 {
    W.te[1] + (x - W.te[0]) * W.te_slope
}
/// `wingY(x)`: the chord plane (3.2 deg anhedral)
pub fn wing_y(x: f64) -> f64 {
    W.y0 + (x - W.x0) * m::tan(W.dihedral)
}
/// `wingTC(x)`
pub fn wing_tc(x: f64) -> f64 {
    W.tc[0] + (W.tc[1] - W.tc[0]) * m::min(1.0, m::max(0.0, (x - W.x0) / (W.tip_x - W.x0)))
}
/// `WSPLIT`: the control surface split (LEF 17 % chord full span; TEF inboard to x 3.65, aileron to x 5.45)
pub struct WSplit;
impl WSplit {
    pub const LEF: f64 = 0.17;
    pub const TE: f64 = 0.74;
    pub const FLAP_X: [f64; 2] = [1.25, 3.65];
    pub const AIL_X: [f64; 2] = [3.65, 5.45];
    pub const LEF_X: [f64; 2] = [1.45, W.tip_x];
}
/// `hingeZ(x, f)`
pub fn hinge_z(x: f64, f: f64) -> f64 {
    wing_le(x) + f * (wing_te(x) - wing_le(x))
}
const ST: Stab = HG.stab;
/// `stabLE(x)`
pub fn stab_le(x: f64) -> f64 {
    4.08 + (x - 2.0) * 1.25
}
const STAB_TE: [[f64; 2]; 11] = [
    [ST.x0, 5.52],
    [0.88, 5.58],
    [1.17, 5.70],
    [1.44, 5.88],
    [1.70, 6.03],
    [2.0, 6.20],
    [2.36, 6.41],
    [2.9, 6.62],
    [3.06, 6.62],
    [3.14, 6.55],
    [ST.tip, 6.36],
];
/// `stabTE(x)`
pub fn stab_te(x: f64) -> f64 {
    pl(&STAB_TE, x)
}
/// `stabLEr(x)`: the leading edge with the rounded tip
pub fn stab_le_r(x: f64) -> f64 {
    if x < 3.14 { stab_le(x) } else { stab_le(3.14) + (x - 3.14) / (ST.tip - 3.14) * 0.5 }
}
/// `stabY(x)`
pub fn stab_y(x: f64) -> f64 {
    ST.y0 - (x - ST.x0) * m::tan(ST.anh)
}
const F: Fin = HG.fin;
/// `FIN_H`: the fin's projected height
pub const FIN_H: f64 = F.y_tip - F.y_root;
/// `finLE(v)`, `finTE(v)`
pub fn fin_le(v: f64) -> f64 {
    1.13 + v * 1.0
}
pub fn fin_te(v: f64) -> f64 {
    3.90 + v * 0.279
}
/// `finRudder`
pub struct FinRudder;
impl FinRudder {
    pub const V0: f64 = 0.06;
    pub const V1: f64 = y_s(1250.0) - F.y_root;
    pub fn hinge(v: f64) -> f64 {
        3.37 + (v - 0.063) * (3.93 - 3.37) / (1.409 - 0.063)
    }
}
/// `finPt(s, v, z, w = 0)`: a fin point (side s, projected height v, station z, offset w normal to the fin plane)
pub fn fin_pt(s: f64, v: f64, z: f64, w: f64) -> [f64; 3] {
    [s * (F.x_root + v * m::tan(F.cant) + w * m::cos(F.cant)), F.y_root + v - w * m::sin(F.cant), z]
}

/// The traced profiles (module-level samplers in the JS) and the functions over them.
pub struct HornetGeo {
    side_top: Sampler,
    side_bot: Sampler,
    top_hw: Sampler,
}

impl Default for HornetGeo {
    fn default() -> Self {
        HornetGeo::new()
    }
}

impl HornetGeo {
    pub fn new() -> HornetGeo {
        HornetGeo {
            side_top: sampler(&fa18trace::side_cols(true), 0.1, None),
            side_bot: sampler(&fa18trace::side_cols(false), 0.12, None),
            top_hw: sampler(&fa18trace::top_cols(), 0.08, None),
        }
    }
    pub fn side_top(&self, z: f64) -> f64 {
        self.side_top.at(z).expect("trace")
    }
    pub fn side_bot(&self, z: f64) -> f64 {
        self.side_bot.at(z).expect("trace")
    }
    pub fn top_hw(&self, z: f64) -> f64 {
        self.top_hw.at(z).expect("trace")
    }

    /// `fuseT(z)`
    pub fn fuse_t(&self, z: f64) -> f64 {
        if z <= HG.z_ws {
            return self.side_top(z);
        }
        if z <= Z_FAIR {
            return sill(z) - 0.03;
        }
        if z <= HG.z_canopy_end {
            let t = (z - Z_FAIR) / 0.3;
            return sill(z) - 0.03 + (self.side_top(HG.z_canopy_end) - 0.02 - sill(z) + 0.03) * t * t * (3.0 - 2.0 * t);
        }
        if z <= 1.0 {
            return self.side_top(z);
        }
        pl(&SPINE, z)
    }
    /// `fuseB(z)`
    pub fn fuse_b(&self, z: f64) -> f64 {
        self.side_bot(z)
    }
    /// `fuseW(z)`
    pub fn fuse_w(&self, z: f64) -> f64 {
        if z <= Z_LEX { self.top_hw(z) } else { pl(&FW_W, z) }
    }
    fn fuse_ym(&self, z: f64) -> f64 {
        let t = self.fuse_t(z);
        let b = self.fuse_b(z);
        pl(&FUSE_YM, z) * (t - b) + b
    }

    /// `fuselageSurface(lod)`: the surface and its stations.
    pub fn fuselage_surface(&self, lod: usize) -> (BodySurface, Vec<f64>) {
        let k = [1.3, 2.5, 5.0][lod];
        let extra: Vec<f64> =
            if lod > 0 { vec![] } else { vec![HG.z_ws, HG.z_canopy_end - 0.3, HG.z_canopy_end, -9.33] };
        let mut zs = station_list(
            &[[HG.nose, -9.6, 0.03 * k], [-9.6, -7.2, 0.08 * k], [-7.2, -3.5, 0.08 * k], [-3.5, HG.noz.z0, 0.14 * k]],
            &extra,
        );
        zs[0] += 0.002;
        let keys = station_keys(&zs, |z| StationParams {
            t: self.fuse_t(z),
            b: self.fuse_b(z),
            w: self.fuse_w(z),
            ym: self.fuse_ym(z),
            n_t: pl(&FUSE_NT, z),
            n_b: pl(&FUSE_NB, z),
            lean: pl(&FUSE_LEAN, z),
            crown: pl(&FUSE_CROWN, z),
        });
        (body_surface(&keys), zs)
    }

    /// `fuselageGeo(lod)`: groups 0 upper, 1 belly, 2 radome, 3 anti-glare; the cockpit opening cut out.
    pub fn fuselage_geo(&self, lod: usize) -> BufferGeometry {
        let (sf, zs) = self.fuselage_surface(lod);
        let phis = ring([36, 20, 12][lod]);
        let z_radome = -9.95;
        let mat_of = |i: usize, j: usize| -> i32 {
            let z = zs[i];
            let ph = phis[j];
            let belly = (ph - PI).abs() < 1.05;
            if z > COCKPIT_OPEN[0] && z < COCKPIT_OPEN[1] && (ph < 1.2 || ph > TAU - 1.2) {
                let o = sf.at(z, ph);
                if o[0].abs() < canopy_w(z) - 0.02 {
                    return -1;
                }
            }
            if z < z_radome {
                return 2;
            }
            if z < HG.z_ws && z > -8.6 && (ph < 0.5 || ph > TAU - 0.5) {
                return 3;
            }
            if belly { 1 } else { 0 }
        };
        grid_geo(&sf, &zs, &phis, Some(&mat_of), 0.0, false)
    }

    fn canopy_t(&self, z: f64) -> f64 {
        m::max(sill(z) + 0.02, self.side_top(z))
    }

    /// `canopySurface()`
    pub fn canopy_surface(&self) -> (BodySurface, Vec<f64>) {
        let zs = station_list(&[[HG.z_ws, HG.z_canopy_end, 0.06]], &[HG.z_bow]);
        let keys = station_keys(&zs, |z| StationParams {
            t: self.canopy_t(z),
            b: sill(z) - 0.06,
            w: canopy_w(z),
            ym: sill(z) - 0.03,
            n_t: pl(&[[HG.z_ws, 2.3], [-6.2, 2.9], [-5.0, 3.2], [HG.z_canopy_end, 2.6]], z),
            n_b: 4.0,
            lean: 0.0,
            crown: 0.0,
        });
        (body_surface(&keys), zs)
    }

    /// `canopyGeo(z0, z1, { off = 0, n = 28, lod = 0 })`
    pub fn canopy_geo(&self, z0: f64, z1: f64, off: f64, n: usize, lod: usize) -> BufferGeometry {
        let (sc, _) = self.canopy_surface();
        let zs = station_list(&[[z0, z1, if lod > 0 { 0.25 } else { 0.05 }]], &[]);
        let ph: Vec<f64> = (0..=n).map(|j| -PI / 2.0 + PI * j as f64 / n as f64).collect();
        grid_geo(&Wrapped(&sc), &zs, &ph, None, off, false)
    }

    /// `canopyHoop(z, off = 0.02, n = 16)`
    pub fn canopy_hoop(&self, z: f64, off: f64, n: usize) -> Vec<Vector3> {
        let (sc, _) = self.canopy_surface();
        (0..=n)
            .map(|j| {
                let p = (-PI / 2.0 + PI * j as f64 / n as f64 + TAU) % TAU;
                let o = sc.at(z, p);
                let nn = sc.normal(z, p);
                Vector3::new(o[0] + nn[0] * off, o[1] + nn[1] * off, o[2] + nn[2] * off)
            })
            .collect()
    }

    /// `canopySillPts(side, z0, z1, n = 12, off = 0.012)`: points along the canopy's side at its widest line
    pub fn canopy_sill_pts(&self, side: f64, z0: f64, z1: f64, n: usize, off: f64) -> Vec<Vector3> {
        let (sc, _) = self.canopy_surface();
        (0..=n)
            .map(|i| {
                let z = z0 + (z1 - z0) * i as f64 / n as f64;
                let p = if side > 0.0 { PI / 2.0 } else { 3.0 * PI / 2.0 };
                let o = sc.at(z, p);
                let nn = sc.normal(z, p);
                Vector3::new(o[0] + nn[0] * off, o[1] + nn[1] * off, o[2])
            })
            .collect()
    }

    /// `lexOutline(n = 40)`: [[x, z]...] the LEX's outer edge, apex to wing root
    pub fn lex_outline(&self, n: usize) -> Vec<[f64; 2]> {
        (0..=n)
            .map(|i| {
                let z = Lex::Z0 + (Lex::Z1 - Lex::Z0) * i as f64 / n as f64;
                let x_le = m::max(1.3, W.le[0] + (z - W.le[1]) / W.le_slope + 0.12);
                [m::max(self.fuse_w(z) + 0.01, m::min(x_le, self.top_hw(z))), z]
            })
            .collect()
    }

    /// `chineStripeGeo(s, n = 40)`: the FSD scheme's blue chine stripe laid on the skin
    pub fn chine_stripe_geo(&self, s: f64, n: usize) -> BufferGeometry {
        let (sf, _) = self.fuselage_surface(0);
        let mut pos: Vec<f64> = Vec::new();
        let mut idx: Vec<u32> = Vec::new();
        let (z0, z1) = (-9.25, Z_LEX + 0.12);
        for i in 0..=n {
            let z = z0 + (z1 - z0) * i as f64 / n as f64;
            let t = i as f64 / n as f64;
            let yc = -0.08 + 0.46 * t;
            let hw = 0.005 + 0.055 * t.sqrt();
            for y in [yc - hw, yc + hw] {
                let ph = sf.y_to_phi(z, y, s);
                let o = sf.at(z, ph);
                let nn = sf.normal(z, ph);
                pos.extend_from_slice(&[o[0] + nn[0] * 0.005, o[1] + nn[1] * 0.005, o[2] + nn[2] * 0.005]);
            }
            if i > 0 {
                let a = ((i - 1) * 2) as u32;
                if s < 0.0 {
                    idx.extend_from_slice(&[a, a + 2, a + 1, a + 1, a + 2, a + 3]);
                } else {
                    idx.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
                }
            }
        }
        let mut g = BufferGeometry::new();
        g.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
        g.set_index(idx);
        g.compute_vertex_normals();
        g
    }
}

//! `game/js/hueyhifi.js`: the UH-1H "Huey" the game shows (RenderKit surface on), as data.
//!
//! [`build_huey_hifi`] returns a [`HueyHiFi`]: the [`Model`] (the object tree, the meshes, the materials, one per JS
//! material object, keys `name@lod`), the handles the JS returns (`parts`, `shell`), the per-LOD statistics, the
//! textures the materials name, and the animation state. [`HueyHiFi::animate`] is the JS `animate(S, dt, time,
//! inside)` (rotor, swashplate, stabilizer bar, tail rotor, elevator, cargo doors, door gun, rockets, lights, LOD bands,
//! cockpit shell); [`HueyHiFi::probe`] is what the JS's invisible `lodProbe` mesh does when it is drawn (it learns the
//! camera distance for the LOD bands): the renderer calls it once per camera per frame, before `animate`.
//!
//! Local frame: +x right, +y up, nose along -z, origin at the CG, ground under the skids at y = -1.84.
//!
//! The baked skin textures (`buildTextures`: paint, panel lines, rivets, wear, soot, oil, markings, the window
//! cut-outs as an alpha-tested signed-distance field; sizes in [`TEXTURES`]) are `crate::hueytex`, carried on the
//! model (`Model::textures`, byte-identical to the JS's). Not here (the renderer's): the LOD screen-door dissolve and
//! the glass Fresnel (shader patches `hylod:<band>`, `hyfres:<sky>` on the materials, with the band
//! uniforms in [`HueyHiFi::lod_u`]). The crew figures (crewfig.js, another agent's) are empty objects at their seats
//! ([`HueyParts::crew`]).

use crate::hueycabin::{CABIN, SeatKind, troop_seats};
use crate::hueygeo::{
    self as h, AirfoilOpts, Axis, BodySurface, GridOpts, Station, TAU, clamp, mix, rod, rod_v, sstep, steps, v3,
};
use crate::hueymodel::Huey;
use crate::stationtable::{Sampler, StationParams, pl, sampler, smooth01, station_keys, station_list};
use crate::uh1trace;
use ngc_core::jsmath as m;
use ngc_core::jsutil::to_fixed;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Vector2, Vector3};
use ngc_geo::extrude::{ExtrudeOptions, extrude_geometry, shape_geometry};
use ngc_geo::gamemats::{self as gm, Detail, DetailSpec, GlassOpts, Opts, Rk};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{
    CylinderParams, SphereParams, box_geometry, circle_geometry, cylinder_geometry, cylinder_geometry_with,
    plane_geometry, ring_geometry, sphere_geometry, sphere_geometry_with, torus_geometry,
};
use ngc_geo::{Blending, BufferAttribute, BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

const D2R: f64 = PI / 180.0;

/// `HUEY_LOD`: LOD hand-over distances (m, camera to the model origin): near -> mid, mid -> far, the dissolve bands.
pub const HUEY_LOD_NM: [f64; 2] = [55.0, 75.0];
pub const HUEY_LOD_MF: [f64; 2] = [200.0, 260.0];
/// main rotor blade droop at rest (rad)
const DROOP: f64 = -0.045;

// ------------------------------------------------------------------------------------------------ reference tables

/// `GEO`
struct Geo;
impl Geo {
    const HUB: [f64; 3] = [0.0, 2.00, -0.12];
    const TR_HUB: [f64; 3] = [0.39, 1.39, 8.66];
    const TR_SIDE: f64 = 1.0;
    const PODS: [[f64; 3]; 2] = [[-1.8, -1.13, -0.55], [1.8, -1.13, -0.55]];
    const POD_R: f64 = 0.135;
    const POD_L: f64 = 1.68;
    const SKID_X: f64 = 1.30;
    const SKID_Z0: f64 = -2.62;
    const SKID_Z1: f64 = 1.08;
    const SKID_CROSS: [f64; 2] = [-1.71, 0.60];
    const ELEV_Z: f64 = 5.42;
    const ELEV_Y: f64 = -0.22;
    const ELEV_CHORD: f64 = 0.775;
    const ELEV_SPAN: f64 = 2.85;
}

const ROOF: f64 = 0.545;
const KEEL_YM: f64 = -0.65;
const CAB_NT: f64 = 8.0;
const CAB_NB: f64 = 4.0;
const CAB_LEAN: f64 = 0.06;
const CAB_CROWN: f64 = 0.07;
const NOSE_BOT: [[f64; 2]; 8] = [
    [-3.72, -0.80],
    [-3.66, -0.82],
    [-3.6, -0.9],
    [-3.5, -0.99],
    [-3.35, -1.08],
    [-3.2, -1.145],
    [-3.05, -1.195],
    [-2.94, -1.235],
];
const BOOM_TOP: [[f64; 2]; 5] = [[2.6, 0.04], [3.0, 0.03], [7.7, 0.1], [7.95, 0.095], [8.02, 0.06]];
const BOOM_HW: [[f64; 2]; 7] =
    [[2.6, 0.36], [3.0, 0.30], [5.0, 0.26], [7.0, 0.215], [7.7, 0.19], [7.9, 0.13], [8.02, 0.0]];
const DOG_TOP: [[f64; 2]; 12] = [
    [-0.92, 0.47],
    [-0.8, 0.56],
    [-0.7, 0.613],
    [-0.6, 0.663],
    [-0.5, 0.693],
    [0.0, 0.74],
    [0.5, 0.765],
    [2.1, 0.765],
    [2.2, 0.715],
    [2.32, 0.64],
    [2.42, 0.56],
    [2.47, 0.5],
];
const DOG_HW: [[f64; 2]; 8] =
    [[-0.95, 0.0], [-0.85, 0.32], [-0.7, 0.44], [-0.5, 0.5], [2.1, 0.5], [2.3, 0.42], [2.45, 0.3], [2.5, 0.2]];
/// crew door windows and the crew door (side projection [z, y]; hueycockpit.js uses the same outlines)
pub const PD_UP: [[f64; 2]; 5] = [[-2.74, -0.44], [-1.97, -0.44], [-1.97, 0.27], [-2.36, 0.27], [-2.74, -0.38]];
pub const PD_LO: [[f64; 2]; 4] = [[-2.74, -0.92], [-2.30, -0.92], [-2.30, -0.56], [-2.74, -0.56]];
pub const PDOOR: [[f64; 2]; 5] = [[-2.86, -1.02], [-1.90, -1.02], [-1.90, 0.335], [-2.40, 0.335], [-2.86, -0.47]];
/// `DOORWAY`: the sliding cargo door opening
pub const DOORWAY_Z: f64 = -0.18;
pub const DOORWAY_HZ: f64 = 0.98;
pub const DOORWAY_Y: f64 = -0.41;
pub const DOORWAY_HY: f64 = 0.73;
/// hinged panel forward of the sliding door, its window
pub const HP_WIN: [[f64; 2]; 4] = [[-1.56, -0.42], [-1.24, -0.42], [-1.24, 0.12], [-1.56, 0.12]];

/// `pillarZ(y)`: the A-pillar line (front edge of the crew door), side view.
pub fn pillar_z(y: f64) -> f64 {
    -2.86 + (y + 0.47) * (0.46 / 0.80)
}

/// `NOSE_HW(z)`
fn nose_hw(z: f64) -> f64 {
    0.99 * m::pow(m::max(0.0, 1.0 - m::pow(m::max(0.0, (-3.0 - z) / 0.725), 2.3)), 1.0 / 2.3)
}

/// The traced profiles (`TR_SIDE`, `TR_BOT`, `TR_HW`: module-level samplers in the JS).
pub struct Trace {
    pub side: Sampler,
    pub bot: Sampler,
    pub hw: Sampler,
}

impl Trace {
    pub fn new() -> Trace {
        Trace {
            side: sampler(&uh1trace::side_cols(true), 0.12, None),
            bot: sampler(&uh1trace::side_cols(false), 0.2, None),
            hw: sampler(&uh1trace::top_cols(), 0.12, None),
        }
    }
    fn side(&self, z: f64) -> f64 {
        self.side.at(z).expect("trace")
    }
    fn bot(&self, z: f64) -> f64 {
        self.bot.at(z).expect("trace")
    }
    fn hw(&self, z: f64) -> f64 {
        self.hw.at(z).expect("trace")
    }
}

impl Default for Trace {
    fn default() -> Self {
        Trace::new()
    }
}

/// `fusAt(z)`: the fuselage section at z (upper / lower profile, half width, widest line, exponents, tumblehome, crown).
pub fn fus_at(tr: &Trace, z: f64) -> StationParams {
    let mut t = if z < -2.45 {
        m::min(ROOF, tr.side(z))
    } else if z < 0.84 {
        ROOF
    } else if z < 2.6 {
        ROOF + (pl(&BOOM_TOP, 2.6) - ROOF) * m::pow(smooth01(0.84, 2.6, z), 1.1)
    } else {
        pl(&BOOM_TOP, z)
    };
    if z < -3.7 {
        t = -0.62;
    }
    let mut b = if z < -2.94 { pl(&NOSE_BOT, z) } else { tr.bot(z) };
    if z > 7.95 {
        b = -0.1 - (8.02 - z) * 1.5;
    }
    let cock = smooth01(-1.95, -1.75, z);
    let mut w = if z < -3.0 {
        nose_hw(z)
    } else if z < 0.8 {
        m::min(1.26, tr.hw(z)) * cock + m::min(1.14, tr.hw(z)) * (1.0 - cock)
    } else if z < 2.55 {
        m::min(1.26, tr.hw(z))
    } else {
        pl(&BOOM_HW, z)
    };
    if z >= 0.8 && z < 0.95 {
        w = 1.26 + (tr.hw(0.95) - 1.26) * smooth01(0.8, 0.95, z);
    }
    let kn = smooth01(-3.72, -2.95, z);
    let kb = smooth01(0.9, 2.6, z);
    let ym_boom = (t + b) / 2.0;
    let ym = if z < 0.9 { KEEL_YM } else { KEEL_YM + (ym_boom - KEEL_YM) * kb };
    let n_t = 2.4 + (CAB_NT - 2.4) * kn - (CAB_NT - 2.9) * kb;
    let n_b = 2.4 + (CAB_NB - 2.4) * kn - (CAB_NB - 2.7) * kb;
    let lean = CAB_LEAN * kn * (1.0 - kb);
    let crown = CAB_CROWN * kn * (1.0 - kb);
    if z < -3.725 {
        w = 0.0;
    }
    StationParams {
        t,
        b: m::min(b, t - 0.02),
        w: m::max(0.0, w),
        ym: m::min(t - 0.01, m::max(b + 0.01, ym)),
        n_t,
        n_b,
        lean,
        crown,
    }
}

/// `FUS_Z`: the fuselage key stations.
pub fn fus_z() -> Vec<f64> {
    station_list(
        &[
            [-3.735, -3.72, 0.015],
            [-3.72, -3.6, 0.02],
            [-3.6, -2.9, 0.035],
            [-2.9, -1.9, 0.1],
            [-1.9, 0.8, 0.27],
            [0.8, 1.0, 0.05],
            [1.0, 2.7, 0.1],
            [2.7, 7.7, 0.5],
            [7.7, 8.02, 0.04],
        ],
        &[-1.85, -1.62, -1.16, 0.8],
    )
}

/// `FUS`: the fuselage keys.
pub fn fus_keys(tr: &Trace) -> Vec<Vec<f64>> {
    station_keys(&fus_z(), |z| fus_at(tr, z))
}

/// `DOG`: the transmission and engine cowling ("doghouse") keys.
pub fn dog_keys(tr: &Trace) -> Vec<Vec<f64>> {
    let zs = station_list(&[[-0.95, -0.5, 0.05], [-0.5, 2.0, 0.25], [2.0, 2.5, 0.05]], &[]);
    station_keys(&zs, |z| {
        let t = pl(&DOG_TOP, z);
        let b = m::min(0.4, fus_at(tr, z).t - 0.08);
        StationParams {
            t,
            b,
            w: pl(&DOG_HW, z),
            ym: m::min(t - 0.02, m::max(b + 0.02, 0.56)),
            n_t: 5.0,
            n_b: 10.0,
            lean: 0.04,
            crown: 0.0,
        }
    })
}

/// `HUEY_SKIN.surface()`: the fuselage surface (hueycockpit.js fits its glare shield and panel to it).
pub fn huey_skin_surface() -> BodySurface {
    h::body_surface(&fus_keys(&Trace::new()))
}

/// `HUEY_SKIN.frontAt(y, inset)(x)`: the z of the inner skin ahead of a point at height y and |x| (the first station
/// whose section contains it, `inset` inside).
pub fn huey_skin_front_at(s: &BodySurface, y: f64, inset: f64) -> impl Fn(f64) -> f64 {
    let mut zs = Vec::new();
    let mut ws = Vec::new();
    let mut z = s.z0;
    while z < -1.5 {
        let p = s.params(z);
        if y > p[0] - inset || y < p[1] + inset {
            zs.push(z);
            ws.push(-1.0);
        } else {
            let pp = s.at(z, s.y_to_phi(z, y, 1.0));
            zs.push(z);
            ws.push(pp.x - inset);
        }
        z += 0.005;
    }
    move |x: f64| {
        let ax = x.abs();
        for i in 0..zs.len() {
            if ws[i] >= ax {
                return zs[i];
            }
        }
        -1.5
    }
}

/// `holeSDF(z, x, y, c, door = true)`: the signed distance (m, negative inside) of the cut-outs at a surface point,
/// c = cos(phi).
pub fn hole_sdf(z: f64, x: f64, y: f64, c: f64, door: bool) -> f64 {
    let ax = x.abs();
    let mut d = 1.0;
    if z < -2.3 && y > -0.62 && c > -0.4 {
        let q = ax / 0.85;
        let lo = -0.30 - 0.30 * (q * q); // (ax / 0.85) ** 2: pow with exponent 2 is the product (fdlibm's special case)
        d = m::max(
            m::max(m::max(lo - y, (z - pillar_z(m::min(y, 0.33))) * 0.6 + 0.03), 0.035 - ax),
            z - (-2.47 + 0.04 * ax),
        );
    }
    if c > 0.3 {
        d = m::min(d, h::sd_box(ax - 0.6, z + 2.06, 0.33, 0.30, 0.07));
    }
    if c.abs() < 0.92 && z > -2.85 && z < -1.85 {
        d = m::min(m::min(d, h::sd_poly(z, y, &PD_UP, 0.0)), h::sd_poly(z, y, &PD_LO, 0.0));
    }
    if c.abs() < 0.92 && z > -1.6 && z < -1.2 {
        d = m::min(d, h::sd_poly(z, y, &HP_WIN, 0.0));
    }
    if c < -0.1 && z < -2.8 {
        d = m::min(d, h::sd_box(ax - 0.53, z + 3.24, 0.3, 0.3, 0.1));
    }
    if door && c.abs() < 0.95 && z > DOORWAY_Z - DOORWAY_HZ - 0.1 && z < DOORWAY_Z + DOORWAY_HZ + 0.1 {
        d = m::min(d, h::sd_box(z - DOORWAY_Z, y - DOORWAY_Y, DOORWAY_HZ, DOORWAY_HY, 0.04));
    }
    d
}

// ------------------------------------------------------------------------------------------------ textures

/// A texture the materials name (baked per texel in the JS by `buildTextures`; the renderer port makes them).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureSpec {
    pub name: &'static str,
    pub width: u32,
    pub height: u32,
    /// colour (sRGB) or data (bump in R, roughness multiplier in G)
    pub srgb: bool,
}

/// The skin textures with their sizes at the desktop resolution (`R = 1.5`); the XR build bakes them at `R = 1`.
pub const TEXTURES: [TextureSpec; 9] = [
    TextureSpec { name: "huey.skin.map", width: 1536, height: 768, srgb: true },
    TextureSpec { name: "huey.skin.aux", width: 1536, height: 768, srgb: false },
    TextureSpec { name: "huey.dog.map", width: 768, height: 384, srgb: true },
    TextureSpec { name: "huey.dog.aux", width: 768, height: 384, srgb: false },
    TextureSpec { name: "huey.fin.map", width: 384, height: 384, srgb: true },
    TextureSpec { name: "huey.fin.aux", width: 384, height: 384, srgb: false },
    TextureSpec { name: "huey.door.map", width: 384, height: 384, srgb: true },
    TextureSpec { name: "huey.door.aux", width: 384, height: 384, srgb: false },
    TextureSpec { name: "huey.glassMask.aux", width: 768, height: 384, srgb: false },
];

// ------------------------------------------------------------------------------------------------ the model's handles

/// The LOD bands (`n` near, `m` mid, `f` far, `mf` mid + far, `nm` near + mid).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lod {
    N = 0,
    M = 1,
    F = 2,
    MF = 3,
    NM = 4,
}

impl Lod {
    pub fn tag(self) -> &'static str {
        match self {
            Lod::N => "n",
            Lod::M => "m",
            Lod::F => "f",
            Lod::MF => "mf",
            Lod::NM => "nm",
        }
    }
}

/// One main rotor blade's objects.
#[derive(Clone, Copy, Debug)]
pub struct BladeParts {
    pub flap: ObjId,
    pub pitch: ObjId,
    pub body: ObjId,
    pub tip: ObjId,
}

/// A crew figure's place (the figure itself is crewfig.js's: `crewGeometry(role, pose, { arms, seed })`).
#[derive(Clone, Debug, PartialEq)]
pub struct CrewSlot {
    pub obj: ObjId,
    pub role: &'static str,
    pub pose: &'static str,
    pub arms: &'static str,
    pub seed: u32,
}

/// `parts` (and `shell`) as the JS returns them, plus the crew places.
#[derive(Clone, Debug)]
pub struct HueyParts {
    pub mast: ObjId,
    pub spin: ObjId,
    pub teeter: ObjId,
    pub stab: ObjId,
    pub blades: [BladeParts; 2],
    pub disc: ObjId,
    pub swash: ObjId,
    pub tail_rotor: ObjId,
    pub elevator: ObjId,
    pub gun: ObjId,
    pub gunner: ObjId,
    pub pods: [[ObjId; 7]; 2],
    pub beam: ObjId,
    pub doors: Vec<ObjId>,
    /// near, mid, far
    pub lod: [ObjId; 3],
    pub shell: Vec<ObjId>,
    pub crew: Vec<CrewSlot>,
}

/// Triangles and draw calls one LOD band draws.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LodStats {
    pub tris: f64,
    pub draws: usize,
}

/// `stats` (`g.userData.hyStats`): per LOD band, without the crew figures (another agent's geometry).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HueyStats {
    pub n: LodStats,
    pub m: LodStats,
    pub f: LodStats,
}

/// What `animate` reads (`S`, main.js `heliLook()`). `None` / 0 / false = the key is absent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HueyLook {
    /// rotor speed, fraction of 100 %
    pub nr: f64,
    /// tip-path plane tilt (rad): fore-aft, lateral
    pub tx: f64,
    pub ty: f64,
    pub coll: f64,
    /// coning angle (rad), default 0.05
    pub cone: Option<f64>,
    /// main rotor hit points (default 1; <= 0 broken)
    pub rotor_hp: Option<f64>,
    pub tail_lost: bool,
    pub ped: f64,
    /// 1 open (default), 0 shut
    pub cargo_door: Option<f64>,
    /// door gun aim, a world direction
    pub aim: Option<Vector3>,
    pub firing: bool,
    /// rockets left (default 16)
    pub rockets: Option<f64>,
    pub light: bool,
    pub run: bool,
    pub n1: f64,
}

/// `x || 0` for a number.
fn or0(v: f64) -> f64 {
    if v.is_nan() { 0.0 } else { v }
}

struct Anim {
    psi: f64,
    tpsi: f64,
    g_yaw: f64,
    g_pitch: f64,
    door_t: f64,
    lod_d: f64,
    min_d: f64,
}

/// Handles `animate` uses that the JS keeps in its closure.
struct Inner {
    sw_spin: ObjId,
    gun_pitch: ObjId,
    gun_body: ObjId,
    flash: ObjId,
    tr_spin: ObjId,
    tr_blades: [ObjId; 2],
    tr_stub: ObjId,
    beacons: [ObjId; 2],
    /// nav lights with their "on" material
    navs: Vec<(ObjId, String)>,
    reg: [Vec<ObjId>; 5],
    root: ObjId,
}

/// Material keys `animate` changes or switches.
struct Keys {
    disc: String,
    tip_ring: String,
    tr_disc: String,
    beam: String,
    lens: String,
    heat: String,
    beacon_on: String,
    beacon_off: String,
    nav_off: String,
}

/// The built model and its animation state (`buildHueyHiFi`'s return value).
pub struct HueyHiFi {
    pub model: Model,
    pub parts: HueyParts,
    pub stats: HueyStats,
    /// the LOD dissolve uniforms `hyLod` per band (`[lo, hi]`: a fragment is kept when lo <= its dither < hi)
    pub lod_u: [[f64; 2]; 5],
    huey: Huey,
    anim: Anim,
    inner: Inner,
    keys: Keys,
}

// ------------------------------------------------------------------------------------------------ the build

/// A merge bucket: static parts per (material, parent) become one mesh each at `flush()`.
struct Bucket {
    mat: String,
    parent: ObjId,
    lod: Lod,
    geos: Vec<BufferGeometry>,
}

struct Ctx {
    m: Model,
    reg: [Vec<ObjId>; 5],
    lods: [ObjId; 3],
    shell_g: ObjId,
    buckets: Vec<Bucket>,
    army: Detail,
}

/// `role(color, r, o, detail)`: a gamemats PBR material for a role (`base` = the role).
fn role_mat(color: u32, r: &'static str, o: Opts<'static>, detail: Option<Detail>) -> Material {
    let o = Opts { rk: Rk::Spec { role: Some(r), detail: detail.map_or(DetailSpec::None, DetailSpec::Preset) }, ..o };
    gm::pbr(|| unreachable!("RenderKit surface is on"), Some(color), &o, r, None)
}

fn tex(name: &str) -> Option<String> {
    Some(name.to_string())
}

/// `B(c, o)`: a MeshBasicMaterial.
fn basic(color: u32) -> Material {
    Material { kind: MaterialKind::Basic, color: Color::from_hex(color as f64), ..Material::default() }
}

/// `B(c, { transparent: true, opacity, depthWrite: false, side: DoubleSide, fog: false })` (+ blending).
fn basic_fx(color: u32, opacity: f64, additive: bool) -> Material {
    Material {
        transparent: true,
        opacity,
        depth_write: false,
        side: Side::Double,
        fog: false,
        blending: if additive { Blending::Additive } else { Blending::Normal },
        ..basic(color)
    }
}

impl Ctx {
    fn in_lod(&self, p: ObjId) -> bool {
        let mut q = Some(p);
        while let Some(o) = q {
            if self.lods.contains(&o) {
                return true;
            }
            q = self.m.graph[o].parent();
        }
        false
    }

    /// `PM(key, lod, make)`: one material per (key, lod), with the LOD dissolve patch.
    fn pm(&mut self, key: &str, lod: Lod, make: impl FnOnce(&Ctx) -> Material) -> String {
        let k = format!("{key}@{}", lod.tag());
        if self.m.material(&k).is_none() {
            let mut mat = make(self);
            mat.patches.push(format!("hylod:{}", lod.tag()));
            mat.key = k.clone();
            self.m.add_material(mat);
        }
        k
    }

    /// The shared role materials (`mats(lod)`), by name.
    fn mat(&mut self, name: &str, lod: Lod) -> String {
        let army = self.army;
        let skin_like = |m: &str, bump: Option<f64>, alpha: bool| {
            let base = format!("huey.{m}");
            Opts {
                map: tex(&format!("{base}.map")),
                bump_map: bump.and(tex(&format!("{base}.aux"))),
                bump_scale: bump,
                roughness_map: tex(&format!("{base}.aux")),
                alpha_test: if alpha { Some(0.5) } else { None },
                ..Opts::default()
            }
        };
        let (color, r, o, d): (u32, &'static str, Opts<'static>, Option<Detail>) = match name {
            "skin" => (0xffffff, "flat", skin_like("skin", Some(1.2), lod == Lod::N), Some(army)),
            "dog" => (0xffffff, "flat", skin_like("dog", Some(1.2), false), Some(army)),
            "fin" => (0xffffff, "flat", skin_like("fin", Some(1.0), false), Some(army)),
            "od" => (0x4d5230, "flat", Opts::default(), Some(army)),
            "od2" => (0x464b2b, "flat", Opts::default(), Some(army)),
            "dark" => (0x25271f, "dark", Opts::default(), None),
            "black" => (0x141512, "dark", Opts::default(), None),
            "rubber" => (0x1a1a18, "rubber", Opts::default(), None),
            "metal" => (0x6c7072, "metal", Opts::default(), None),
            "steel" => (0x3c3f41, "grimy", Opts::default(), None),
            "alum" => (0x9a9c98, "grimy", Opts::default(), None),
            "blade" => {
                (0x2c2e2b, "paint", Opts::default(), Some(gm::DETAIL_AIR.panel(0.0).dust(0.05).wear(0.05).streak(0.0)))
            }
            "tip" => (0xd8b21c, "paint", Opts::default(), None),
            "red" => (0xa81c14, "paint", Opts::default(), None),
            "white" => (0xe2e2dc, "paint", Opts::default(), None),
            _ => panic!("no Huey material {name}"),
        };
        self.pm(name, lod, |_| role_mat(color, r, o, d))
    }

    /// `mesh(geo, mat, parent, name, lod = 'n')`.
    fn mesh(&mut self, geo: BufferGeometry, mat: &str, parent: ObjId, name: &str, lod: Lod) -> ObjId {
        let o = self.m.add_mesh(parent, name, geo, mat);
        if !self.in_lod(parent) {
            self.reg[lod as usize].push(o);
        }
        o
    }

    /// `group(parent, name, x, y, z)`.
    fn group(&mut self, parent: ObjId, name: &str, x: f64, y: f64, z: f64) -> ObjId {
        let o = self.m.add_group(parent, name);
        self.m.graph[o].position = Vector3::new(x, y, z);
        o
    }

    /// `put(geo, mat, parent = lod0, lod = 'n')`.
    fn put_in(&mut self, geo: BufferGeometry, mat: &str, parent: ObjId, lod: Lod) {
        if let Some(b) = self.buckets.iter_mut().find(|b| b.mat == mat && b.parent == parent) {
            b.geos.push(geo);
        } else {
            self.buckets.push(Bucket { mat: mat.to_string(), parent, lod, geos: vec![geo] });
        }
    }

    fn put(&mut self, geo: BufferGeometry, mat: &str) {
        let p = self.lods[0];
        self.put_in(geo, mat, p, Lod::N);
    }

    /// `flush()`: one merged mesh per bucket, in the order the buckets were opened.
    fn flush(&mut self) {
        for b in std::mem::take(&mut self.buckets) {
            let name = if b.parent == self.shell_g { "cockpitExterior" } else { "airframe" };
            self.mesh(h::merge(b.geos), &b.mat, b.parent, name, b.lod);
        }
    }

    fn set_rot(&mut self, o: ObjId, f: impl FnOnce(&mut Euler)) {
        let mut e = self.m.graph[o].rotation();
        f(&mut e);
        self.m.graph[o].set_rotation(e);
    }
}

fn shape(pts: &[[f64; 2]]) -> Shape {
    Shape::from_points(&pts.iter().map(|&[x, y]| Vector2::new(x, y)).collect::<Vec<_>>())
}

/// `benchSeat(x0, x1, y, z0, z1, sag, rows = 6, cols = 14)`: a sagging canvas pan.
fn bench_seat(x0: f64, x1: f64, y: f64, z0: f64, z1: f64, sag: f64, rows: usize, cols: usize) -> BufferGeometry {
    let mut pos = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    for j in 0..=rows {
        for i in 0..=cols {
            let u = i as f64 / cols as f64;
            let v = j as f64 / rows as f64;
            let s = m::sin(PI * u) * m::sin(PI * v) * sag;
            pos.extend_from_slice(&[mix(x0, x1, u), y - s, mix(z0, z1, v)]);
        }
    }
    for j in 0..rows {
        for i in 0..cols {
            let a = (j * (cols + 1) + i) as u32;
            let b = a + 1;
            let c = a + cols as u32 + 1;
            let d = c + 1;
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let mut q = BufferGeometry::new();
    q.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
    q.set_index(idx);
    q.compute_vertex_normals();
    q
}

/// `ringGeo(r0, r1, n = 64)`: the rotor disc's shallow cone (vertex height = radius, scaled by the coning angle).
fn ring_geo(r0: f64, r1: f64, n: usize) -> BufferGeometry {
    let mut pos = Vec::new();
    let p = |r: f64, a: f64| [r * m::cos(a), r, r * m::sin(a)];
    for i in 0..n {
        let a0 = i as f64 / n as f64 * TAU;
        let a1 = (i + 1) as f64 / n as f64 * TAU;
        for q in [p(r0, a0), p(r1, a1), p(r1, a0), p(r0, a0), p(r0, a1), p(r1, a1)] {
            pos.extend_from_slice(&q);
        }
    }
    let mut q = BufferGeometry::new();
    q.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
    q.compute_vertex_normals();
    q
}

fn xyz(mut g: BufferGeometry, x: f64, y: f64, z: f64) -> BufferGeometry {
    g.translate(x, y, z);
    g
}

fn rx(mut g: BufferGeometry, a: f64) -> BufferGeometry {
    g.rotate_x(a);
    g
}

fn ry(mut g: BufferGeometry, a: f64) -> BufferGeometry {
    g.rotate_y(a);
    g
}

fn rz(mut g: BufferGeometry, a: f64) -> BufferGeometry {
    g.rotate_z(a);
    g
}

fn sc(mut g: BufferGeometry, x: f64, y: f64, z: f64) -> BufferGeometry {
    g.scale(x, y, z);
    g
}

fn mat4(mut g: BufferGeometry, mm: &Matrix4) -> BufferGeometry {
    g.apply_matrix4(mm);
    g
}

fn airfoil(
    st: &[Station],
    span: Axis,
    chord: Axis,
    thick: Axis,
    n: usize,
    camber: f64,
    cap_a: bool,
    cap_b: bool,
) -> BufferGeometry {
    h::airfoil_loft(st, &AirfoilOpts { span, chord, thick, n, camber, cap_a, cap_b, flip: false })
}

fn st4(s: f64, le: f64, chord: f64, t: f64) -> Station {
    Station { s, le, chord, t, ..Station::default() }
}

/// `buildHueyHiFi(HUEY)`: the desktop build ([`build_huey_hifi_xr`] with `xr` false).
pub fn build_huey_hifi(huey: &Huey) -> HueyHiFi {
    build_huey_hifi_xr(huey, false)
}

/// `buildHueyHiFi(HUEY, { xr })`. The model is the same for `xr`; only the texture resolution changes, and only for
/// the first build in the process (the bake is cached, as the JS's `TEX`: `crate::hueytex::huey_textures`).
pub fn build_huey_hifi_xr(huey: &Huey, xr: bool) -> HueyHiFi {
    let tr = Trace::new();
    let mut m = Model::new();
    let g = m.root;
    m.graph[g].name = "huey".to_string();
    let s = h::body_surface(&fus_keys(&tr));
    let dg_s = h::body_surface(&dog_keys(&tr));
    let as_ = h::arc_space(&s);
    // const T = buildTextures(S, Dg, xr, AS): the materials name these (all but the unused glassMask.map)
    m.textures = crate::hueytex::huey_textures(&s, &dg_s, xr)
        .1
        .iter()
        .filter(|t| crate::hueytex::used_by_model(&t.name))
        .cloned()
        .collect();
    let skin_uv = |z: f64, p: f64| as_.uv(z, p);
    let phk = |n: usize| steps(PI, PI + TAU, n, &[]);
    let army = gm::DETAIL_ARMY.dust(0.08).streak(0.08);

    let lod0 = m.add_group(g, "lodNear");
    let shell_g = m.add_group(lod0, "shell");
    let nose_g = m.add_group(lod0, "noseShell");
    let lod1 = m.add_group(g, "lodMid");
    let lod2 = m.add_group(g, "lodFar");
    let mut c = Ctx { m, reg: Default::default(), lods: [lod0, lod1, lod2], shell_g, buckets: Vec::new(), army };
    c.reg[Lod::N as usize].push(lod0);
    c.reg[Lod::M as usize].push(lod1);
    c.reg[Lod::F as usize].push(lod2);
    use Lod::*;

    // the materials built outside mats(lod)
    let army_d = |dust: f64, wear: Option<f64>, streak: Option<f64>| {
        let mut d = gm::DETAIL_ARMY.dust(dust);
        if let Some(w) = wear {
            d = d.wear(w);
        }
        if let Some(s) = streak {
            d = d.streak(s);
        }
        d
    };
    let fres = |sky: [f64; 3]| format!("hyfres:{}", sky.iter().map(|v| to_fixed(*v, 3)).collect::<Vec<_>>().join(", "));
    let glass_n = c.pm("glass", N, |_| {
        let mut g = gm::glass(&GlassOpts {
            color: 0x7a968c,
            opacity: 0.38,
            side: Side::Double,
            rest: Opts { alpha_map: tex("huey.glassMask.aux"), alpha_test: Some(0.5), ..Opts::default() },
            ..GlassOpts::default()
        });
        g.patches.push(fres([0.6, 0.68, 0.74]));
        g
    });
    let roof_glass_n = c.pm("roofglass", N, |_| {
        let mut g = gm::glass(&GlassOpts {
            color: 0x2f7a46,
            opacity: 0.66,
            side: Side::Double,
            rest: Opts { alpha_map: tex("huey.glassMask.aux"), alpha_test: Some(0.5), ..Opts::default() },
            ..GlassOpts::default()
        });
        g.patches.push(fres([0.3, 0.5, 0.38]));
        g
    });
    let door_skin_n = c.pm("door", N, |cx| {
        role_mat(
            0xffffff,
            "flat",
            Opts {
                map: tex("huey.door.map"),
                bump_map: tex("huey.door.aux"),
                bump_scale: Some(1.2),
                roughness_map: tex("huey.door.aux"),
                alpha_test: Some(0.5),
                side: Some(Side::Double),
                ..Opts::default()
            },
            Some(cx.army),
        )
    });
    let door_skin_m = c.pm("door", M, |cx| {
        role_mat(
            0xffffff,
            "flat",
            Opts { map: tex("huey.door.map"), roughness_map: tex("huey.door.aux"), ..Opts::default() },
            Some(cx.army),
        )
    });
    let door_glass_n = c.pm("doorglass", N, |_| {
        let mut g = gm::glass(&GlassOpts { color: 0x7a968c, opacity: 0.38, ..GlassOpts::default() });
        g.patches.push(fres([0.6, 0.68, 0.74]));
        g
    });
    let nose_lining_n = c.pm("noseLining", N, |_| {
        role_mat(
            0x5a5e50,
            "flat",
            Opts { map: tex("huey.skin.map"), alpha_test: Some(0.5), side: Some(Side::Back), ..Opts::default() },
            Some(army_d(0.1, Some(0.0), Some(0.0))),
        )
    });
    let lining_n = c.pm("lining", N, |_| {
        role_mat(
            0x50563f,
            "flat",
            Opts { side: Some(Side::Back), ..Opts::default() },
            Some(army_d(0.15, Some(0.0), Some(0.0))),
        )
    });
    let floor_n =
        c.pm("floor", N, |_| role_mat(0x3a3d33, "rubber", Opts::default(), Some(army_d(0.3, Some(0.0), None))));
    let canvas_n =
        c.pm("canvas", N, |_| role_mat(0x7a2a1c, "fabric", Opts { side: Some(Side::Double), ..Opts::default() }, None));

    // ======================================================================== fuselage skin (near / mid / far)
    let ph = |n: usize| steps(0.0, TAU, n, &[]);
    const ZSPLIT: f64 = -1.62;
    let d0 = DOORWAY_Z - DOORWAY_HZ;
    let d1 = DOORWAY_Z + DOORWAY_HZ;
    let z_near = h::stations(
        &[
            [-3.69, -3.4, 0.015],
            [-3.4, -2.2, 0.04],
            [-2.2, 0.7, 0.16],
            [0.7, 2.9, 0.08],
            [2.9, 7.7, 0.25],
            [7.7, 8.0, 0.04],
        ],
        &[ZSPLIT, d0 - 0.02, d0, d1, d1 + 0.02, 7.98, 7.995],
    );
    let z_n0: Vec<f64> = z_near.iter().copied().filter(|&z| z <= ZSPLIT).collect();
    let z_n1: Vec<f64> = z_near.iter().copied().filter(|&z| z >= ZSPLIT).collect();
    let ph_k = phk(72);
    let skin_n = c.mat("skin", N);
    let uv_opts = GridOpts { uv: Some(&skin_uv), ..Default::default() };
    c.mesh(h::grid_geo(&s, &z_n0, &ph_k, &uv_opts), &skin_n, nose_g, "noseSkin", N);
    c.mesh(
        h::grid_geo(&s, &z_n0, &ph_k, &GridOpts { off: -0.03, uv: Some(&skin_uv), ..Default::default() }),
        &nose_lining_n,
        nose_g,
        "noseLining",
        N,
    );
    c.mesh(h::grid_geo(&s, &z_n1, &ph_k, &uv_opts), &skin_n, lod0, "fuselage", N);
    let z_mid = h::stations(
        &[
            [-3.69, -3.4, 0.05],
            [-3.4, -2.2, 0.15],
            [-2.2, 0.7, 1.45],
            [0.7, 2.9, 0.3],
            [2.9, 7.7, 1.2],
            [7.7, 8.0, 0.1],
        ],
        &[],
    );
    let skin_m = c.mat("skin", M);
    c.mesh(h::grid_geo(&s, &z_mid, &phk(40), &uv_opts), &skin_m, lod1, "fuselageMid", M);
    let z_far = h::stations(
        &[[-3.69, -3.4, 0.14], [-3.4, -2.2, 0.4], [-2.2, 0.7, 2.9], [0.7, 2.9, 0.7], [2.9, 7.7, 4.8], [7.7, 8.0, 0.3]],
        &[],
    );
    let skin_f = c.mat("skin", F);
    c.mesh(h::grid_geo(&s, &z_far, &phk(16), &uv_opts), &skin_f, lod2, "fuselageFar", F);
    // glass (near): the same surface 6 mm inside, masked to the window shapes; green greenhouse over the pilots
    {
        let zg = h::stations(&[[-3.6, -1.15, 0.045]], &[]);
        let ph80 = ph(80);
        let guv = |z: f64, p: f64| [(z + 3.7) / 2.7, p / TAU];
        let mut gg = h::grid_geo(&s, &zg, &ph80, &GridOpts { off: -0.006, uv: Some(&guv), ..Default::default() });
        let idx = gg.index_u32().unwrap();
        let pos = gg.attribute("position").unwrap().f32s().to_vec();
        let (mut clear, mut green) = (Vec::new(), Vec::new());
        for t in (0..idx.len()).step_by(3) {
            let a = idx[t] as usize * 3;
            let dst = if (pos[a + 2] as f64) > -2.42 && (pos[a + 1] as f64) > 0.38 { &mut green } else { &mut clear };
            dst.extend_from_slice(&[idx[t], idx[t + 1], idx[t + 2]]);
        }
        let (nc, ng) = (clear.len(), green.len());
        let mut all = clear;
        all.extend(green);
        gg.set_index(all);
        gg.clear_groups();
        gg.add_group(0, nc, 0);
        gg.add_group(nc, ng, 1);
        let gmesh = c.m.add_mesh_multi(nose_g, "canopyGlass", gg, &[&glass_n, &roof_glass_n]);
        c.m.scene.meshes.get_mut(&gmesh).unwrap().render_order = 3.0;
    }
    // frames around every cut-out (swept along the zero contour of the same field), thick round-edged seals
    {
        let f = |z: f64, ph: f64| {
            let p = s.at(z, ph);
            hole_sdf(z, p.x, p.y, m::cos(ph), true)
        };
        let lines = h::contours(&f, -3.7, 1.0, 0.0, TAU, 235, 720);
        let prof = h::strip_profile(0.05, 0.016, 0.03, 6);
        let prof_door = h::strip_profile(0.07, 0.02, 0.06, 6);
        let od2 = c.mat("od2", N);
        let dark = c.mat("dark", N);
        for l in &lines {
            let mut sum = 0.0;
            for p in &l.pts {
                sum += p[0];
            }
            let zc = sum / l.pts.len() as f64;
            let is_doorway = zc > -1.2;
            let geo = h::surf_strip(&s, l, if is_doorway { &prof_door } else { &prof }, 0.04, 0.0);
            c.put_in(geo, if is_doorway { &od2 } else { &dark }, if is_doorway { lod0 } else { nose_g }, N);
        }
    }
    // interior lining of the cabin, the transmission support structure, floor, troop seating (hueycabin.js)
    let (rear, aft, wx) = (CABIN.rear, CABIN.aft, CABIN.well_x);
    {
        let p_t = s.y_to_phi(0.0, DOORWAY_Y + DOORWAY_HY, 1.0);
        let p_b = s.y_to_phi(0.0, DOORWAY_Y - DOORWAY_HY, 1.0);
        let phl = steps(0.0, TAU, 80, &[p_t, p_b, TAU - p_t, TAU - p_b]);
        let zl = steps(ZSPLIT, aft, 26, &[d0, d1, -1.56, -1.24]);
        let p_w0 = s.y_to_phi(-1.4, 0.12, 1.0);
        let p_w1 = s.y_to_phi(-1.4, -0.42, 1.0);
        let in_door = |z: f64, p: f64| {
            (z > d0 && z < d1 && ((p > p_t && p < p_b) || (p > TAU - p_b && p < TAU - p_t)))
                || (z > -1.56 && z < -1.24 && ((p > p_w0 && p < p_w1) || (p > TAU - p_w1 && p < TAU - p_w0)))
        };
        let keep = |i: usize, j: usize| !in_door((zl[i] + zl[i + 1]) / 2.0, (phl[j] + phl[j + 1]) / 2.0);
        let geo = h::grid_geo(&s, &zl, &phl, &GridOpts { off: -0.04, keep: Some(&keep), ..Default::default() });
        c.mesh(geo, &lining_n, lod0, "cabinLining", N);
        let wall_m = c.pm("wall", N, |_| {
            role_mat(
                0x50563f,
                "flat",
                Opts { side: Some(Side::Double), ..Opts::default() },
                Some(army_d(0.12, Some(0.0), Some(0.0))),
            )
        });
        let mut rw = Vec::new();
        for k in 0..=64 {
            let p = s.at(aft, TAU * k as f64 / 64.0);
            rw.push(Vector2::new(p.x * 0.965, p.y * 0.98 - 0.006));
        }
        c.put(xyz(shape_geometry(&Shape::from_points(&rw), 1), 0.0, 0.0, aft), &wall_m);
        let roof_y = s.params(rear)[0] - 0.09;
        c.put(
            xyz(h::rbox(2.0 * wx, roof_y + 1.05, aft - rear, 0.04, 2), 0.0, (roof_y - 1.05) / 2.0, (rear + aft) / 2.0),
            &wall_m,
        );
        c.put(xyz(h::rbox(2.34, 0.05, aft - ZSPLIT, 0.01, 2), 0.0, -1.075, (aft + ZSPLIT) / 2.0), &floor_n);
        let metal = c.mat("metal", N);
        for i in 0..4 {
            for k in 0..3 {
                let t = rx(torus_geometry(0.022, 0.005, 5.0, 10.0, TAU), PI / 2.0);
                c.put(xyz(t, -0.75 + i as f64 * 0.5, -1.045, -1.5 + k as f64 * 0.42), &metal);
            }
        }
        let belt = c.pm("belt", N, |_| role_mat(0x6a684c, "fabric", Opts::default(), None));
        let sy = CABIN.seat_y;
        let alum = c.mat("alum", N);
        let b0 = rear - 0.43;
        let b1 = rear - 0.03;
        for (x0, x1, backed) in [(-1.06, -0.21, true), (-0.2, 0.2, false), (0.21, 1.06, true)] {
            c.put(bench_seat(x0, x1, sy, b0, b1, 0.03, 6, 14), &canvas_n);
            c.put(rod([x0, sy, b0], [x1, sy, b0], 0.016, 8), &alum);
            c.put(rod([x0, sy, b1], [x1, sy, b1], 0.016, 8), &alum);
            for x in [x0 + 0.03, x1 - 0.03] {
                c.put(rod([x, -1.05, b0 + 0.02], [x, sy, b0 + 0.02], 0.014, 8), &alum);
            }
            if backed {
                let bk =
                    xyz(rx(bench_seat(x0, x1, 0.0, 0.0, 1.0, 0.02, 6, 14), -PI / 2.0), 0.0, sy + 0.05, rear - 0.02);
                c.put(bk, &canvas_n);
                c.put(rod([x0, 0.05, rear - 0.015], [x1, 0.05, rear - 0.015], 0.016, 8), &alum);
            }
        }
        let seats = troop_seats();
        for t in seats.iter().filter(|t| t.kind == SeatKind::Bench) {
            c.put(
                h::tube(
                    &[[t.x - 0.12, sy, b1], [t.x - 0.1, sy - 0.08, b1 - 0.1], [t.x - 0.1, -0.9, b0 + 0.06]],
                    0.012,
                    8,
                    4,
                ),
                &belt,
            );
        }
        for sd in [-1.0, 1.0] {
            let x0 = sd * (wx + 0.02);
            let x1 = sd * (wx + 0.4);
            let z0 = rear + 0.06;
            let z1 = aft - 0.06;
            c.put(bench_seat(m::min(x0, x1), m::max(x0, x1), sy, z0, z1, 0.025, 6, 8), &canvas_n);
            for x in [x0, x1] {
                c.put(rod([x, sy, z0], [x, sy, z1], 0.016, 8), &alum);
            }
            for z in [z0 + 0.03, z1 - 0.03] {
                c.put(rod([x1, -1.05, z], [x1, sy, z], 0.014, 8), &alum);
            }
            let quilt = c.pm("quilt", N, |_| role_mat(0x5d6248, "fabric", Opts::default(), None));
            c.put(xyz(h::rbox(0.05, 0.4, z1 - z0, 0.02, 2), sd * (wx + 0.025), sy + 0.28, (z0 + z1) / 2.0), &quilt);
        }
        for t in seats.iter().filter(|t| t.kind == SeatKind::Fold) {
            let z0 = t.z - 0.2;
            let z1 = t.z + 0.2;
            c.put(bench_seat(t.x - 0.22, t.x + 0.22, sy, z0, z1, 0.025, 5, 8), &canvas_n);
            let mut bk = bench_seat(t.x - 0.22, t.x + 0.22, 0.0, 0.0, 1.0, 0.02, 6, 14);
            bk.rotate_x(-PI / 2.0);
            bk.translate(0.0, sy + 0.05, z0 - 0.0);
            bk.rotate_y(0.0);
            bk.scale(1.0, 0.85, 1.0);
            bk.translate(0.0, 0.0, 0.0);
            c.put(bk, &canvas_n);
            for dx in [-0.22, 0.22] {
                c.put(rod([t.x + dx, -1.05, z1 - 0.03], [t.x + dx, sy, z1 - 0.03], 0.014, 8), &alum);
                c.put(rod([t.x + dx, sy, z0], [t.x + dx, sy + 0.6, z0], 0.014, 8), &alum);
            }
        }
        for x in [-0.31, 0.31] {
            let quilt = c.pm("quilt", N, |_| role_mat(0x5d6248, "fabric", Opts::default(), None));
            c.put(xyz(h::rbox(0.56, 0.5, 0.05, 0.02, 2), x, 0.05, rear - 0.03), &quilt);
        }
        let redp = c.pm("redp", N, |_| role_mat(0xa4261a, "paint", Opts::default(), None));
        c.put(
            xyz(
                h::lathe(
                    &[[0.0, 0.0], [0.05, 0.0], [0.055, 0.02], [0.055, 0.3], [0.04, 0.34], [0.015, 0.36], [0.0, 0.37]],
                    14,
                ),
                1.07,
                -1.0,
                -1.42,
            ),
            &redp,
        );
        let od2 = c.mat("od2", N);
        c.put(xyz(h::rbox(0.08, 0.14, 0.22, 0.015, 2), -1.13, -0.1, -1.4), &od2);
    }

    // ======================================================================== doghouse, cowling, exhaust, boom cover
    let heat_m;
    {
        let zd = h::stations(&[[-0.97, -0.6, 0.03], [-0.6, 1.9, 0.12], [1.9, 2.5, 0.04]], &[]);
        let dog_n = c.mat("dog", N);
        c.mesh(h::grid_geo(&dg_s, &zd, &ph(64), &GridOpts::default()), &dog_n, lod0, "doghouse", N);
        let dog_m = c.mat("dog", M);
        let zdm = h::stations(&[[-0.97, -0.6, 0.12], [-0.6, 1.9, 0.8], [1.9, 2.5, 0.2]], &[]);
        c.mesh(h::grid_geo(&dg_s, &zdm, &ph(24), &GridOpts::default()), &dog_m, lod1, "doghouseMid", M);
        let od_f = c.mat("od", F);
        let zdf = h::stations(&[[-0.97, 2.5, 0.7]], &[]);
        c.mesh(h::grid_geo(&dg_s, &zdf, &ph(10), &GridOpts::default()), &od_f, lod2, "doghouseFar", F);
        let mut cap = Vec::new();
        for k in 0..=32 {
            let p = dg_s.at(2.499, TAU * k as f64 / 32.0);
            cap.push(Vector2::new(p.x, p.y));
        }
        let dark = c.mat("dark", N);
        c.put(xyz(shape_geometry(&Shape::from_points(&cap), 1), 0.0, 0.0, 2.499), &dark);
        let black = c.mat("black", N);
        for sd in [-1.0, 1.0] {
            let mut pts = Vec::new();
            let mut nrm = Vec::new();
            let cc = [[0.36, 0.49], [0.76, 0.49], [0.76, 0.71], [0.36, 0.71], [0.36, 0.49]];
            for k in 0..=40 {
                let t = k as f64 / 40.0 * 4.0;
                let e = t.floor() as usize;
                let f = t - e as f64;
                let e1 = (e + 1).min(4);
                let (z, y) = (mix(cc[e][0], cc[e1][0], f), mix(cc[e][1], cc[e1][1], f));
                let phv = dg_s.y_to_phi(z, y, sd);
                let p = dg_s.at(z, phv);
                let n = dg_s.normal(z, phv);
                pts.push(v3(p.x, p.y, p.z));
                nrm.push(v3(n.x, n.y, n.z));
            }
            c.put(h::sweep(&pts, &nrm, &h::strip_profile(0.03, 0.012, 0.01, 4), false), &dark);
            for z in [-0.5, 0.1, 1.0, 1.7] {
                let phv = dg_s.y_to_phi(z, 0.7, sd);
                let p = dg_s.at(z, phv);
                c.put(xyz(h::rbox(0.06, 0.025, 0.02, 0.006, 2), p.x + sd * 0.004, p.y, p.z), &black);
            }
        }
        // tailpipe: a short bent stack pointing up and aft, heat-blued, open
        let ex_g = c.group(lod0, "exhaust", 0.0, 0.56, 2.36);
        c.set_rot(ex_g, |e| e.x = -0.32);
        let pipe = rx(
            h::lathe(
                &[
                    [0.2, 0.0],
                    [0.205, 0.05],
                    [0.215, 0.3],
                    [0.225, 0.42],
                    [0.235, 0.46],
                    [0.218, 0.46],
                    [0.205, 0.3],
                    [0.19, 0.06],
                    [0.185, 0.0],
                ],
                24,
            ),
            PI / 2.0,
        );
        let pipe_n = c
            .pm("pipe", N, |_| role_mat(0x3d3833, "grimy", Opts { side: Some(Side::Double), ..Opts::default() }, None));
        c.mesh(pipe, &pipe_n, ex_g, "tailpipe", N);
        heat_m = c.m.add_material(Material { key: "heat".into(), ..basic(0x000000) });
        let heat = c.mesh(circle_geometry(0.19, 20.0, 0.0, TAU), &heat_m, ex_g, "exhaustGlow", N);
        c.m.graph[heat].position.z = 0.12;
        let ex_m = c.group(lod1, "exhaustMid", 0.0, 0.56, 2.36);
        c.set_rot(ex_m, |e| e.x = -0.32);
        let cyl = xyz(
            rx(
                cylinder_geometry_with(CylinderParams {
                    radius_top: 0.22,
                    radius_bottom: 0.2,
                    height: 0.46,
                    radial_segments: 10.0,
                    height_segments: 1.0,
                    open_ended: true,
                    ..CylinderParams::default()
                }),
                PI / 2.0,
            ),
            0.0,
            0.0,
            0.23,
        );
        let pipe_m = c
            .pm("pipe", M, |_| role_mat(0x3d3833, "grimy", Opts { side: Some(Side::Double), ..Opts::default() }, None));
        c.mesh(cyl, &pipe_m, ex_m, "tailpipeMid", M);
        // drive shaft cover along the top of the boom, in hinged sections
        let mut cov: Vec<Vec<f64>> = Vec::new();
        for z in steps(2.62, 6.86, 22, &[]) {
            let t = s.params(z)[0];
            let ct = m::max(t + 0.05, m::min(t + 0.14, tr.side(z)));
            cov.push(vec![z, ct, t - 0.04, 0.105, t + 0.0, 2.6, 10.0]);
        }
        cov.insert(
            0,
            vec![2.52, s.params(2.52)[0] + 0.02, s.params(2.52)[0] - 0.04, 0.0, s.params(2.52)[0], 2.4, 10.0],
        );
        cov.push(vec![6.94, s.params(6.94)[0] + 0.02, s.params(6.94)[0] - 0.04, 0.0, s.params(6.94)[0], 2.4, 10.0]);
        let cs = h::body_surface(&cov);
        let od2 = c.mat("od2", N);
        let zc = h::stations(&[[2.52, 2.67, 0.03], [2.67, 6.8, 0.25], [6.8, 6.94, 0.03]], &[]);
        c.mesh(h::grid_geo(&cs, &zc, &steps(0.0, TAU, 40, &[]), &GridOpts::default()), &od2, lod0, "shaftCover", N);
        let od2_m = c.mat("od2", M);
        let zcm = h::stations(&[[2.52, 6.94, 1.1]], &[]);
        c.mesh(
            h::grid_geo(&cs, &zcm, &steps(0.0, TAU, 10, &[]), &GridOpts::default()),
            &od2_m,
            lod1,
            "shaftCoverMid",
            M,
        );
        for z in [3.6, 4.7, 5.85, 6.95] {
            let t = s.params(z)[0];
            let l = h::lathe(&[[0.112, 0.0], [0.116, 0.004], [0.116, 0.022], [0.112, 0.026]], 16);
            c.put(xyz(sc(rx(l, PI / 2.0), 1.0, 1.0, 1.0), 0.0, t + 0.0, z), &dark);
        }
    }

    // ======================================================================== tail: fin, gearboxes, tail skid, elevator
    const FINS: [[f64; 4]; 6] = [
        [0.06, 6.92, 1.06, 0.15],
        [0.5, 7.40, 0.88, 0.14],
        [1.0, 7.94, 0.68, 0.12],
        [1.4, 8.38, 0.52, 0.11],
        [1.58, 8.58, 0.38, 0.10],
        [1.63, 8.63, 0.32, 0.08],
    ];
    let fin_side = |sgn: f64, nc: usize| {
        let mut ys = Vec::new();
        for k in 0..FINS.len() - 1 {
            for j in 0..4 {
                ys.push(k as f64 + j as f64 / 4.0);
            }
        }
        ys.push((FINS.len() - 1) as f64);
        let cs: Vec<f64> = steps(0.0, 1.0, nc, &[]).iter().map(|&t| 0.5 * (1.0 - m::cos(PI * t))).collect();
        let at = |q: f64| {
            let k = m::min((FINS.len() - 2) as f64, q.floor()) as usize;
            let f = q - k as f64;
            let (a, bf) = (FINS[k], FINS[k + 1]);
            [mix(a[0], bf[0], f), mix(a[1], bf[1], f), mix(a[2], bf[2], f), mix(a[3], bf[3], f)]
        };
        let (mut pos, mut uv, mut idx) = (Vec::new(), Vec::new(), Vec::<u32>::new());
        for &q in &ys {
            let [y, le, ch, t] = at(q);
            for &x in &cs {
                let z = le + x * ch;
                let w = sgn * h::naca(x, t) * ch;
                pos.extend_from_slice(&[w, y, z]);
                uv.extend_from_slice(&[(if sgn > 0.0 { 0.0 } else { 0.5 }) + (z - 6.9) / 2.0 * 0.5, (y + 0.05) / 1.75]);
            }
        }
        let w = cs.len();
        for i in 0..ys.len() - 1 {
            for j in 0..w - 1 {
                let a = (i * w + j) as u32;
                let b = a + 1;
                let cc = a + w as u32;
                let d = cc + 1;
                if sgn > 0.0 {
                    idx.extend_from_slice(&[a, cc, b, b, cc, d]);
                } else {
                    idx.extend_from_slice(&[a, b, cc, b, d, cc]);
                }
            }
        }
        let mut q = BufferGeometry::new();
        q.set_attribute("position", BufferAttribute::from_f64(&pos, 3));
        q.set_attribute("uv", BufferAttribute::from_f64(&uv, 2));
        q.set_index(idx);
        q.compute_vertex_normals();
        q
    };
    let fin_n = c.mat("fin", N);
    c.mesh(h::merge(vec![fin_side(1.0, 28), fin_side(-1.0, 28)]), &fin_n, lod0, "fin", N);
    let fin_m = c.mat("fin", M);
    c.mesh(h::merge(vec![fin_side(1.0, 7), fin_side(-1.0, 7)]), &fin_m, lod1, "finMid", M);
    let od_f = c.mat("od", F);
    c.mesh(h::merge(vec![fin_side(1.0, 3), fin_side(-1.0, 3)]), &od_f, lod2, "finFar", F);
    let od = c.mat("od", N);
    let od2 = c.mat("od2", N);
    let steel = c.mat("steel", N);
    let dark = c.mat("dark", N);
    let black = c.mat("black", N);
    let metal = c.mat("metal", N);
    let alum = c.mat("alum", N);
    c.put(
        airfoil(
            &[st4(1.61, 8.61, 0.35, 0.09), st4(1.67, 8.66, 0.27, 0.07)],
            Axis::Y,
            Axis::Z,
            Axis::X,
            20,
            0.0,
            false,
            true,
        ),
        &od,
    );
    let [_, t_y, t_z] = Geo::TR_HUB;
    c.put(
        h::tube(&[[0.0, 0.16, 6.98], [0.0, 0.55, 7.43], [0.0, 1.05, 7.98], [0.0, t_y, t_z - 0.24]], 0.062, 24, 14),
        &od2,
    );
    {
        let l = h::lathe(
            &[[0.0, -0.2], [0.1, -0.18], [0.16, -0.08], [0.17, 0.08], [0.13, 0.2], [0.07, 0.26], [0.0, 0.27]],
            18,
        );
        c.put(xyz(rx(sc(l, 1.0, 1.0, 0.9), PI / 2.0 - 0.5), 0.0, 0.14, 6.9), &od2);
    }
    let sdv = Geo::TR_SIDE;
    {
        let l = h::lathe(
            &[
                [0.0, 0.0],
                [0.13, 0.0],
                [0.155, 0.04],
                [0.16, 0.14],
                [0.14, 0.24],
                [0.1, 0.3],
                [0.05, 0.32],
                [0.0, 0.32],
            ],
            18,
        );
        c.put(xyz(rz(l, -sdv * PI / 2.0), sdv * 0.02, t_y, t_z + 0.02), &od2);
        let l = h::lathe(&[[0.0, -0.14], [0.12, -0.12], [0.15, 0.0], [0.12, 0.12], [0.0, 0.15]], 16);
        c.put(xyz(sc(l, 0.8, 1.0, 1.25), -sdv * 0.02, t_y, t_z + 0.06), &od2);
    }
    c.put(
        h::tube(&[[0.0, -0.12, 7.6], [0.0, -0.22, 7.95], [0.0, -0.28, 8.4], [0.0, -0.29, 8.86]], 0.035, 20, 10),
        &steel,
    );
    c.put(h::tube(&[[0.0, -0.02, 8.0], [0.0, -0.16, 8.3], [0.0, -0.28, 8.55]], 0.028, 16, 10), &steel);
    c.put(xyz(sphere_geometry(0.042, 12.0, 8.0), 0.0, -0.29, 8.87), &steel);
    // synchronized elevator: inverted cambered airfoil, rounded tips; pivots with the cyclic
    let elev_g = c.group(g, "elevator", 0.0, Geo::ELEV_Y, Geo::ELEV_Z + Geo::ELEV_CHORD * 0.25);
    {
        let hs = Geo::ELEV_SPAN / 2.0;
        let ec = Geo::ELEV_CHORD;
        let el = -0.25 * ec;
        let elv = |sp: [f64; 3]| Station { s: sp[0], chord: sp[1], le: sp[2], t: 0.13, ..Station::default() };
        let es: Vec<Station> = [
            [-hs, ec * 0.5, el * 0.45],
            [-hs + 0.05, ec * 0.83, el * 0.8],
            [-hs + 0.16, ec * 0.98, el],
            [0.0, ec, el],
            [hs - 0.16, ec * 0.98, el],
            [hs - 0.05, ec * 0.83, el * 0.8],
            [hs, ec * 0.5, el * 0.45],
        ]
        .into_iter()
        .map(elv)
        .collect();
        c.mesh(airfoil(&es, Axis::X, Axis::Z, Axis::Y, 28, -0.02, true, true), &od2, elev_g, "elevatorSkin", N);
        let od2_mf = c.mat("od2", MF);
        c.mesh(
            airfoil(&[es[0], es[3], es[6]], Axis::X, Axis::Z, Axis::Y, 8, -0.02, true, true),
            &od2_mf,
            elev_g,
            "elevatorLow",
            MF,
        );
        c.mesh(xyz(rod([0.0, 0.0, 0.0], [0.0, -0.1, 0.0], 0.04, 10), 0.0, 0.06, 0.0), &dark, elev_g, "elevatorRoot", N);
    }

    // ======================================================================== skids
    let (sx, cz0, cz1) = (Geo::SKID_X, Geo::SKID_CROSS[0], Geo::SKID_CROSS[1]);
    let (sz0, sz1) = (Geo::SKID_Z0, Geo::SKID_Z1);
    let skid = |sd: f64, rr: bool| {
        h::tube(
            &[
                [sd * sx, -1.50, sz0 - 0.04],
                [sd * sx, -1.58, sz0 + 0.04],
                [sd * sx, -1.69, sz0 + 0.2],
                [sd * sx, -1.775, sz0 + 0.45],
                [sd * sx, -1.795, sz0 + 0.8],
                [sd * sx, -1.795, cz0],
                [sd * sx, -1.795, cz1],
                [sd * sx, -1.792, sz1 - 0.12],
                [sd * sx, -1.775, sz1],
            ],
            0.051,
            if rr { 64 } else { 16 },
            if rr { 14 } else { 6 },
        )
    };
    let cross_pts = |z: f64| {
        let yb = s.params(z)[1] - 0.075;
        vec![
            [-sx, -1.795, z],
            [-sx + 0.01, -1.66, z],
            [-sx + 0.05, -1.56, z],
            [-sx + 0.15, -1.49, z],
            [-0.85, yb - 0.025, z],
            [-0.5, yb, z],
            [0.0, yb, z],
            [0.5, yb, z],
            [0.85, yb - 0.025, z],
            [sx - 0.15, -1.49, z],
            [sx - 0.05, -1.56, z],
            [sx - 0.01, -1.66, z],
            [sx, -1.795, z],
        ]
    };
    let od_m = c.mat("od", M);
    for sd in [-1.0, 1.0] {
        c.put(skid(sd, true), &od);
        c.put(xyz(sphere_geometry(0.051, 14.0, 8.0), sd * sx, -1.775, sz1), &od);
        let l = h::lathe(&[[0.0, 0.0], [0.05, 0.0], [0.051, 0.01], [0.0, 0.012]], 14);
        c.put(xyz(rx(rx(l, PI / 2.0), 0.5), sd * sx, -1.495, sz0 - 0.05), &od);
        c.put(
            xyz(h::rbox(0.07, 0.016, sz1 - sz0 - 0.75, 0.006, 2), sd * sx, -1.838, (sz0 + 0.65 + sz1 - 0.1) / 2.0),
            &alum,
        );
        for z in [cz0, cz1] {
            let l = h::lathe(&[[0.057, -0.06], [0.061, 0.0], [0.057, 0.06]], 16);
            c.put(xyz(sc(rz(l, PI / 2.0), 0.8, 1.0, 1.0), sd * sx, -1.795, z), &dark);
        }
        c.put(
            h::tube(
                &[
                    [sd * (sx - 0.1), -1.52, cz0 - 0.13],
                    [sd * (sx + 0.05), -1.56, cz0 - 0.13],
                    [sd * (sx + 0.05), -1.56, cz0 + 0.13],
                    [sd * (sx - 0.1), -1.52, cz0 + 0.13],
                ],
                0.016,
                16,
                8,
            ),
            &alum,
        );
        c.put(xyz(h::rbox(0.12, 0.012, 0.24, 0.004, 2), sd * (sx + 0.0), -1.55, cz0), &dark);
        c.mesh(skid(sd, false), &od_m, lod1, "skidMid", M);
    }
    for z in [cz0, cz1] {
        c.put(h::tube(&cross_pts(z), 0.055, 48, 14), &od);
        c.mesh(h::tube(&cross_pts(z), 0.055, 10, 5), &od_m, lod1, "crossMid", M);
        let yb = s.params(z)[1];
        for sd in [-1.0, 1.0] {
            c.put(xyz(h::rbox(0.22, 0.12, 0.18, 0.02, 2), sd * 0.6, yb - 0.03, z), &dark);
        }
    }
    // kick-in steps and handholds up the side to the roof (behind the cargo door)
    for sd in [-1.0, 1.0] {
        let on = |z: f64, y: f64, o: f64| {
            let p = s.at(z, s.y_to_phi(z, y, sd));
            [p.x + sd * o, p.y, z]
        };
        for (y, z) in [(-0.6, 0.98), (-0.05, 1.0)] {
            let p = on(z, y, -0.005);
            c.put(xyz(h::rbox(0.012, 0.05, 0.14, 0.006, 2), p[0], p[1], p[2]), &black);
        }
        c.put(
            h::tube(&[on(0.92, 0.2, 0.0), on(0.97, 0.21, 0.04), on(1.15, 0.21, 0.04), on(1.2, 0.2, 0.0)], 0.011, 12, 6),
            &metal,
        );
        c.put(
            h::tube(
                &[on(-1.5, 0.42, 0.0), on(-1.45, 0.43, 0.04), on(-1.25, 0.43, 0.04), on(-1.2, 0.42, 0.0)],
                0.011,
                12,
                6,
            ),
            &metal,
        );
    }

    // ======================================================================== sliding cargo doors (both sides) and rails
    const DOOR_RUN: f64 = 1.82;
    let dz = DOORWAY_Z;
    let door_ph = [s.y_to_phi(dz, 0.36, 1.0), s.y_to_phi(dz, -1.16, 1.0)];
    let door_uv = |_z: f64, p: f64| {
        let pp = s.at(dz, p);
        [(_z - dz + 0.98) / 1.96, (0.36 - pp.y) / 1.52]
    };
    let door_geo = |n: usize| {
        h::grid_geo(
            &s,
            &steps(dz - 0.98, dz + 0.98, n, &[]),
            &steps(door_ph[0], door_ph[1], m::round(n as f64 * 0.7) as usize, &[]),
            &GridOpts { off: 0.024, uv: Some(&door_uv), ..Default::default() },
        )
    };
    let mut doors = Vec::new();
    for sd in [-1.0, 1.0] {
        let dg = c.group(lod0, if sd > 0.0 { "cargoDoorR" } else { "cargoDoorL" }, 0.0, 0.0, 0.0);
        let mut skin_g = door_geo(24);
        let mut glass_g = h::grid_geo(
            &s,
            &steps(dz - 0.8, dz + 0.79, 8, &[]),
            &steps(s.y_to_phi(dz, 0.1, 1.0), s.y_to_phi(dz, -0.54, 1.0), 6, &[]),
            &GridOpts { off: 0.016, ..Default::default() },
        );
        if sd < 0.0 {
            skin_g = h::mirror_x(&skin_g);
            glass_g = h::mirror_x(&glass_g);
        }
        c.mesh(skin_g, &door_skin_n, dg, "cargoDoor", N);
        let dgl = c.mesh(glass_g, &door_glass_n, dg, "cargoDoorGlass", N);
        c.m.scene.meshes.get_mut(&dgl).unwrap().render_order = 3.0;
        c.put_in(xyz(h::rbox(0.03, 0.05, 0.16, 0.01, 2), sd * 1.25, -0.5, dz - 0.74), &black, dg, N);
        for z in [-0.85, 0.85] {
            c.put_in(xyz(h::rbox(0.05, 0.05, 0.08, 0.015, 2), sd * 1.23, 0.38, dz + z), &dark, dg, N);
            c.put_in(xyz(h::rbox(0.05, 0.05, 0.08, 0.015, 2), sd * 1.235, -1.18, dz + z), &dark, dg, N);
        }
        let dgm = c.group(lod1, if sd > 0.0 { "cargoDoorRMid" } else { "cargoDoorLMid" }, 0.0, 0.0, 0.0);
        let mut mg = door_geo(6);
        if sd < 0.0 {
            mg = h::mirror_x(&mg);
        }
        c.mesh(mg, &door_skin_m, dgm, "cargoDoorMid", M);
        doors.push(dg);
        doors.push(dgm);
        let rz0 = dz - 1.0;
        let rz1 = dz + 0.98 + DOOR_RUN;
        for (y, x, z_end) in [(0.40, 1.225, rz1), (-1.19, 1.235, 1.45)] {
            c.put(xyz(h::rbox(0.05, 0.035, z_end - rz0, 0.012, 2), sd * x, y, (rz0 + z_end) / 2.0), &steel);
            for z in steps(rz0 + 0.05, z_end - 0.05, if y > 0.0 { 5 } else { 3 }, &[]) {
                let pr = s.params(z);
                let p = s.at(z, s.y_to_phi(z, clamp(y, pr[1] + 0.06, pr[0] - 0.06), sd));
                let a = v3(sd * x, y, z);
                let b = v3(p.x, p.y, z);
                if a.distance_to(b) > 0.03 {
                    c.put(rod_v(a, b, 0.016, 8), &steel);
                }
            }
        }
    }

    // ======================================================================== cockpit as seen from outside (shell)
    let mut crew = Vec::new();
    {
        let rot_x = |a: f64| Matrix4::make_rotation_x(a);
        c.put_in(xyz(mat4(h::rbox(2.0, 0.5, 0.12, 0.03, 2), &rot_x(-0.25)), 0.0, -0.4, -2.68), &black, shell_g, N);
        c.put_in(xyz(h::rbox(2.06, 0.04, 0.32, 0.018, 2), 0.0, -0.12, -2.8), &black, shell_g, N);
        c.put_in(xyz(h::rbox(0.36, 0.42, 0.85, 0.03, 2), 0.0, -0.85, -2.05), &dark, shell_g, N);
        c.put_in(xyz(h::rbox(0.36, 0.11, 0.7, 0.03, 2), 0.0, 0.41, -1.9), &dark, shell_g, N);
        let dial = c.m.add_material(Material { key: "dial".into(), ..basic(0x8a8d86) });
        for [x, y] in [
            [0.4, 0.14],
            [0.555, 0.14],
            [0.71, 0.14],
            [0.4, 0.005],
            [0.555, 0.005],
            [0.71, 0.005],
            [-0.4, 0.14],
            [-0.555, 0.14],
            [-0.71, 0.14],
            [0.1, 0.15],
            [-0.03, 0.15],
            [0.235, 0.145],
        ] {
            let ci = xyz(circle_geometry(0.05, 14.0, 0.0, TAU), x, y - 0.4 + 0.397 - 0.397, 0.0);
            c.put_in(xyz(mat4(ci, &rot_x(-0.25)), 0.0, -0.397, -2.615), &dial, shell_g, N);
        }
        for sd in [-1.0, 1.0] {
            let x = sd * 0.55;
            c.put_in(xyz(h::rbox(0.52, 0.08, 0.5, 0.03, 2), x, -0.64, -1.88), &dark, shell_g, N);
            let armour = c.pm("armour", N, |cx| role_mat(0x515a3c, "armor", Opts::default(), Some(cx.army)));
            c.put_in(xyz(mat4(h::rbox(0.5, 0.76, 0.05, 0.03, 2), &rot_x(0.105)), x, -0.28, -1.62), &armour, shell_g, N);
            c.put_in(xyz(h::rbox(0.028, 0.7, 0.44, 0.02, 2), x + sd * 0.28, -0.3, -1.86), &armour, shell_g, N);
            c.put_in(rod([x, -1.04, -2.08], [x, -0.42, -2.1], 0.016, 10), &black, shell_g, N);
            c.put_in(xyz(h::rbox(0.045, 0.12, 0.05, 0.015, 2), x, -0.38, -2.11), &black, shell_g, N);
        }
        // the pilots (crewfig.js figures: their places only)
        for sd in [-1.0, 1.0] {
            let p = c.m.add_group(shell_g, "pilot");
            c.m.graph[p].position = v3(sd * 0.5, -0.62, -1.6);
            c.set_rot(p, |e| e.y = PI);
            crew.push(CrewSlot {
                obj: p,
                role: "heloPilot",
                pose: "seated",
                arms: "controls",
                seed: if sd > 0.0 { 3 } else { 1 },
            });
        }
        // nose details: wire strike protection, pitot, nose vents
        let wsp = c.pm("wsps", N, |_| role_mat(0x8b8e88, "metal", Opts::default(), None));
        let ex = |pts: &[[f64; 2]]| {
            extrude_geometry(
                &[&shape(pts)],
                &ExtrudeOptions { depth: 0.012, bevel_enabled: false, ..ExtrudeOptions::default() },
            )
        };
        c.put_in(
            xyz(ry(ex(&[[0.0, 0.0], [0.38, 0.02], [0.36, 0.06], [0.02, 0.1]]), PI / 2.0), -0.006, 0.49, -2.08),
            &wsp,
            nose_g,
            N,
        );
        let wp: Vec<[f64; 3]> =
            [-3.12, -2.98, -2.84, -2.7, -2.56, -2.44].iter().map(|&z| [0.0, s.params(z)[0] + 0.022, z]).collect();
        c.put_in(h::tube(&wp, 0.012, 20, 6), &wsp, nose_g, N);
        c.put_in(
            xyz(
                ry(ex(&[[0.0, 0.0], [0.34, 0.0], [0.3, -0.05], [0.02, -0.06]]), -PI / 2.0),
                0.006,
                s.params(-3.3)[1] + 0.01,
                -3.58,
            ),
            &wsp,
            nose_g,
            N,
        );
        c.put_in(rod([0.32, 0.495, -2.2], [0.32, 0.63, -2.28], 0.012, 8), &metal, nose_g, N);
        c.put_in(rod([0.32, 0.63, -2.25], [0.32, 0.63, -2.68], 0.009, 8), &metal, nose_g, N);
        for px in [0.32, -0.32] {
            if px < 0.0 {
                c.put_in(rod([px, 0.495, -2.2], [px, 0.63, -2.28], 0.012, 8), &metal, nose_g, N);
                c.put_in(rod([px, 0.63, -2.25], [px, 0.63, -2.68], 0.009, 8), &metal, nose_g, N);
            }
            let l = h::lathe(&[[0.0, 0.0], [0.012, 0.0], [0.012, 0.06], [0.0, 0.07]], 8);
            c.put_in(xyz(rx(l, -PI / 2.0), px, 0.63, -2.68), &metal, nose_g, N);
        }
        c.put(xyz(h::rbox(0.34, 0.1, 0.2, 0.04, 2), 0.0, ROOF + 0.045, -0.9), &od2);
        c.put(xyz(h::rbox(0.26, 0.05, 0.012, 0.01, 2), 0.0, ROOF + 0.05, -1.0), &black);
        for sd in [-1.0, 1.0] {
            let p = s.at(-3.36, s.y_to_phi(-3.36, -0.66, sd));
            c.put_in(xyz(h::rbox(0.012, 0.06, 0.12, 0.005, 2), p.x + sd * 0.003, p.y, -3.36), &black, nose_g, N);
        }
        for sd in [-1.0, 1.0] {
            for y in [-0.85, -0.05] {
                let z = pillar_z(m::min(y, -0.47)) + 0.03;
                let p = s.at(z, s.y_to_phi(z, y, sd));
                c.put_in(xyz(h::rbox(0.025, 0.06, 0.05, 0.008, 2), p.x + sd * 0.006, y, z), &dark, nose_g, N);
            }
            c.put_in(xyz(h::rbox(0.025, 0.035, 0.14, 0.01, 2), sd * 1.225, -0.5, -2.05), &black, nose_g, N);
        }
    }

    // ======================================================================== antennas, lights
    let ant = c.pm("ant", N, |_| role_mat(0x1c1d1a, "dark", Opts::default(), None));
    {
        let l = h::lathe(&[[0.025, 0.0], [0.012, 0.03], [0.005, 0.06], [0.003, 0.9], [0.0, 0.92]], 8);
        c.put(xyz(mat4(l, &Matrix4::make_rotation_x(-0.6)), 0.0, 0.765, 1.5), &ant);
        let blade = |hh: f64, c0: f64, c1: f64, sweep_b: f64| {
            extrude_geometry(
                &[&shape(&[[0.0, 0.0], [c0, 0.0], [c0 - (c0 - c1) * 0.3 + sweep_b, hh], [sweep_b, hh]])],
                &ExtrudeOptions {
                    depth: 0.012,
                    bevel_enabled: true,
                    bevel_thickness: 0.004,
                    bevel_size: Some(0.004),
                    bevel_segments: 2,
                    curve_segments: 2,
                    ..ExtrudeOptions::default()
                },
            )
        };
        let b1 = h::smooth_geo(&blade(0.28, 0.32, 0.14, 0.14), 1e-4);
        c.put(xyz(rz(ry(b1, -PI / 2.0), PI), 0.006, s.params(-0.75)[1] + 0.01, -0.6), &ant);
        let b2 = h::smooth_geo(&blade(0.22, 0.24, 0.12, 0.1), 1e-4);
        c.put(xyz(ry(b2, -PI / 2.0), -0.006, s.params(4.6)[0] + 0.0, 4.4), &ant);
        for sd in [-1.0, 1.0] {
            let (t55, t64) = (s.params(5.5)[0], s.params(6.4)[0]);
            c.put(
                h::tube(
                    &[
                        [sd * 0.22, t55 - 0.03, 5.5],
                        [sd * 0.24, t55 + 0.04, 5.55],
                        [sd * 0.24, t64 + 0.04, 6.35],
                        [sd * 0.22, t64 - 0.03, 6.4],
                    ],
                    0.01,
                    24,
                    6,
                ),
                &ant,
            );
        }
        c.put(rod([0.0, s.params(1.0)[1] + 0.01, 1.0], [0.0, -1.6, 1.3], 0.008, 6), &ant);
        c.put(xyz(h::rbox(0.3, 0.04, 0.5, 0.02, 2), 0.0, s.params(1.55)[1] - 0.01, 1.55), &dark);
        for sd in [-1.0, 1.0] {
            for (p, n) in
                [([sd * 0.74, -0.5, -3.42], [sd * 0.7, 0.0, -0.7]), ([sd * 0.11, 0.0, 7.97], [sd * 0.6, 0.0, 0.8])]
            {
                let a = v3(p[0], p[1], p[2]);
                let nn = v3(n[0], n[1], n[2]).normalize();
                let mut l = h::lathe(&[[0.055, 0.0], [0.058, 0.02], [0.05, 0.04], [0.0, 0.045]], 16);
                h::align_y(&mut l, a, a.add(nn));
                c.put(l, &dark);
            }
        }
    }
    // landing light (belly, forward) and searchlight, beam
    let lens_m = c.m.add_material(Material { key: "lens".into(), ..basic(0x3a3a34) });
    let lens = c.mesh(circle_geometry(0.105, 20.0, 0.0, TAU), &lens_m, lod0, "landingLight", N);
    let ll = v3(0.0, s.params(-2.95)[1] - 0.02, -2.95);
    c.m.graph[lens].position = ll;
    c.m.graph.look_at(lens, v3(0.0, ll.y - 0.8, -3.6));
    {
        let l = h::lathe(&[[0.11, 0.0], [0.13, 0.0], [0.135, 0.06], [0.12, 0.09], [0.11, 0.09]], 20);
        let q = c.m.graph[lens].quaternion();
        c.put(xyz(mat4(rx(l, -PI / 2.0), &Matrix4::compose(ll, q, v3(1.0, 1.0, 1.0))), 0.0, 0.005, 0.005), &dark);
    }
    let beam_m = c.m.add_material(Material { key: "beam".into(), ..basic_fx(0xfff2c0, 0.1, true) });
    let beam_geo = rx(
        xyz(
            cylinder_geometry_with(CylinderParams {
                radius_top: 1.3,
                radius_bottom: 0.1,
                height: 7.0,
                radial_segments: 16.0,
                height_segments: 1.0,
                open_ended: true,
                ..CylinderParams::default()
            }),
            0.0,
            3.55,
            0.0,
        ),
        -PI / 2.0,
    );
    let beam = c.mesh(beam_geo, &beam_m, lens, "landingBeam", N);
    c.set_rot(beam, |e| e.y = PI);
    {
        let y = s.at(-2.35, s.x_to_phi(-2.35, 0.35, false, -1.0)).y;
        let l = h::lathe(&[[0.0, -0.06], [0.08, -0.05], [0.1, 0.0], [0.1, 0.05], [0.0, 0.06]], 16);
        c.put(xyz(l, -0.35, y - 0.04, -2.35), &dark);
        let lens_lamp = c.pm("lens", N, |_| role_mat(0xb8b8a8, "lamp", Opts::default(), None));
        c.put(xyz(rx(circle_geometry(0.075, 16.0, 0.0, TAU), PI / 2.0), -0.35, y - 0.105, -2.35), &lens_lamp);
    }
    // anti-collision beacons and position lights
    let beacon_m = c.m.add_material(Material { key: "beaconOn".into(), ..basic(0xff2414) });
    let beacon_off_m = c.pm("beacon", N, |_| {
        role_mat(0x6a140e, "lamp", Opts { transparent: Some(true), opacity: Some(0.9), ..Opts::default() }, None)
    });
    let mut beacons = Vec::new();
    for (i, [x, y, z]) in
        [[0.0, dg_s.params(1.75)[0] + 0.01, 1.75], [0.0, s.params(1.25)[1] - 0.01, 1.25]].into_iter().enumerate()
    {
        let fi = i == 1;
        let l = h::lathe(&[[0.07, 0.0], [0.075, 0.02], [0.06, 0.03]], 16);
        c.put(xyz(rx(l, if fi { PI } else { 0.0 }), x, y + if fi { 0.01 } else { -0.01 }, z), &dark);
        let sph = rx(
            sphere_geometry_with(SphereParams {
                radius: 0.06,
                width_segments: 16.0,
                height_segments: 8.0,
                phi_start: 0.0,
                phi_length: TAU,
                theta_start: 0.0,
                theta_length: PI / 2.0,
            }),
            if fi { PI } else { 0.0 },
        );
        let hh = c.mesh(sph, &beacon_off_m, lod0, "beacon", N);
        c.m.graph[hh].position = v3(x, y + if fi { -0.02 } else { 0.02 }, z);
        beacons.push(hh);
    }
    let nav_r = c.m.add_material(Material { key: "navR".into(), ..basic(0xff2a1a) });
    let nav_g = c.m.add_material(Material { key: "navG".into(), ..basic(0x2aff5a) });
    let nav_off = c.pm("navoff", N, |_| role_mat(0x4a4a46, "lamp", Opts::default(), None));
    let roof_nav = |sd: f64| {
        let p = s.at(-0.75, s.x_to_phi(-0.75, 1.08, true, sd));
        [p.x + sd * 0.02, p.y + 0.02, -0.75]
    };
    let nav_w = c.m.add_material(Material { key: "navW".into(), ..basic(0xffffff) });
    let mut navs = Vec::new();
    for ([x, y, z], mm) in [
        (roof_nav(-1.0), nav_r.clone()),
        (roof_nav(1.0), nav_g.clone()),
        ([-1.235, -1.0, -1.5], nav_r.clone()),
        ([1.235, -1.0, -1.5], nav_g.clone()),
        ([0.0, -0.02, 8.02], nav_w.clone()),
    ] {
        let o = c.mesh(sphere_geometry(0.035, 12.0, 6.0), &nav_off, lod0, "navLight", N);
        c.m.graph[o].position = v3(x, y, z);
        c.m.graph[o].scale = v3(1.0, 0.8, 1.6);
        navs.push((o, mm));
    }

    // ======================================================================== weapons: M158 pods, M60D door guns, crew
    let (pr, plh, ts) = (Geo::POD_R, Geo::POD_L / 2.0, 0.079);
    let mut hex = vec![[0.0, 0.0]];
    for i in 0..6 {
        let a = i as f64 * PI / 3.0 + PI / 6.0;
        hex.push([ts * m::cos(a), ts * m::sin(a)]);
    }
    let rnose_g = rx(h::lathe(&[[0.0, 0.1], [0.012, 0.085], [0.028, 0.04], [0.034, 0.0]], 10), -PI / 2.0);
    let nose_m = c.pm("rnose", N, |_| role_mat(0x8c8a62, "paint", Opts::default(), None));
    let pod_prof = [
        [0.0, -plh],
        [pr - 0.02, -plh],
        [pr, -plh + 0.025],
        [pr + 0.004, -plh + 0.06],
        [pr, -plh + 0.08],
        [pr, plh - 0.22],
        [pr + 0.004, plh - 0.2],
        [pr + 0.004, plh - 0.15],
        [pr - 0.012, plh - 0.1],
        [pr * 0.6, plh - 0.03],
        [pr * 0.28, plh],
        [0.0, plh + 0.01],
    ];
    let od2_m = c.mat("od2", M);
    let mut pods = Vec::new();
    for [px, py, pz] in Geo::PODS {
        let sd = m::sign(px);
        let z0 = pz - plh;
        let yb = s.params(pz)[1] + 0.25;
        c.put(xyz(rx(h::lathe(&pod_prof, 24), PI / 2.0), px, py, pz), &od2);
        let even: Vec<[f64; 2]> = pod_prof.iter().enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, p)| *p).collect();
        c.put_in(xyz(rx(h::lathe(&even, 8), PI / 2.0), px, py, pz), &od2_m, lod1, M);
        for &[hx, hy] in &hex {
            c.put(xyz(ry(circle_geometry(0.036, 12.0, 0.0, TAU), PI), px + hx, py + hy, z0 - 0.002), &black);
        }
        for z in [z0 + 0.1, pz + plh - 0.2] {
            let l = h::lathe(&[[pr, -0.02], [pr + 0.007, -0.012], [pr + 0.007, 0.012], [pr, 0.02]], 24);
            c.put(xyz(rx(l, PI / 2.0), px, py, z), &dark);
        }
        c.put(xyz(h::rbox(0.07, 0.07, 0.7, 0.015, 2), px, py + pr + 0.03, pz), &dark);
        let p = s.at(pz, s.y_to_phi(pz, py + pr + 0.06, sd));
        c.put(xyz(h::rbox((px - p.x).abs(), 0.08, 0.14, 0.02, 2), (px + p.x) / 2.0, py + pr + 0.07, pz), &od);
        c.put(rod([p.x - sd * 0.02, yb, pz + 0.3], [px - sd * 0.05, py + pr + 0.05, pz + 0.05], 0.022, 10), &od);
        c.put(xyz(h::rbox(0.06, 0.18, 0.22, 0.02, 2), p.x + sd * 0.02, py + pr + 0.07, pz), &dark);
        let mut noses = [ObjId(0); 7];
        for (k, &[hx, hy]) in hex.iter().enumerate() {
            let o = c.mesh(rnose_g.clone(), &nose_m, lod0, "rocket", N);
            c.m.graph[o].position = v3(px + hx, py + hy, z0 + 0.03);
            noses[k] = o;
        }
        pods.push(noses);
    }
    // M60D on the pintle: receiver, butt with spade grips, barrel with flash hider, feed tray, ammo can + chute
    let m60 = |c: &mut Ctx| -> Vec<(String, Vec<BufferGeometry>)> {
        let mut loc: Vec<(String, Vec<BufferGeometry>)> = Vec::new();
        let mut pp = |geo: BufferGeometry, mat: &str| {
            if let Some(e) = loc.iter_mut().find(|e| e.0 == mat) {
                e.1.push(geo);
            } else {
                loc.push((mat.to_string(), vec![geo]));
            }
        };
        let (bk, st) = (c.mat("black", N), c.mat("steel", N));
        let (od2, dark) = (c.mat("od2", N), c.mat("dark", N));
        pp(xyz(h::rbox(0.07, 0.1, 0.42, 0.012, 2), 0.0, 0.02, 0.0), &bk);
        pp(xyz(h::rbox(0.055, 0.1, 0.22, 0.012, 2), 0.0, 0.0, 0.32), &bk);
        let l = h::lathe(&[[0.017, 0.0], [0.017, 0.52], [0.022, 0.53], [0.022, 0.6], [0.0, 0.6]], 12);
        pp(xyz(rx(l, -PI / 2.0), 0.0, 0.03, -0.2), &bk);
        let l = h::lathe(&[[0.03, 0.0], [0.032, 0.02], [0.032, 0.14], [0.03, 0.16]], 12);
        pp(xyz(rx(l, -PI / 2.0), 0.0, 0.03, -0.26), &st);
        pp(xyz(h::rbox(0.03, 0.03, 0.3, 0.008, 2), 0.0, -0.01, -0.36), &bk);
        pp(xyz(h::rbox(0.06, 0.05, 0.18, 0.01, 2), 0.0, -0.02, -0.28), &bk);
        for s2 in [-1.0, 1.0] {
            pp(h::tube(&[[s2 * 0.04, 0.0, 0.42], [s2 * 0.07, 0.0, 0.47], [s2 * 0.07, -0.08, 0.47]], 0.012, 10, 6), &bk);
        }
        pp(xyz(h::rbox(0.09, 0.03, 0.1, 0.01, 2), 0.0, 0.075, -0.02), &bk);
        pp(xyz(h::rbox(0.11, 0.17, 0.25, 0.012, 2), 0.11, -0.1, -0.02), &od2);
        pp(h::tube(&[[0.06, -0.02, -0.04], [0.09, 0.0, -0.06], [0.11, -0.02, -0.06]], 0.018, 8, 6), &dark);
        pp(xyz(h::rbox(0.05, 0.06, 0.06, 0.01, 2), 0.0, -0.06, 0.0), &st);
        loc
    };
    let [gx, gy, gz] = CABIN.gun;
    for sd in [-1.0, 1.0] {
        let x = sd * gx.abs();
        c.put(rod([x + sd * -0.08, -1.05, gz], [x + sd * -0.08, 0.44, gz], 0.025, 12), &steel);
        c.put(rod([x + sd * -0.08, gy - 0.06, gz], [x, gy - 0.06, gz], 0.02, 10), &steel);
        c.put(
            xyz(h::lathe(&[[0.035, -0.05], [0.04, -0.04], [0.04, 0.04], [0.035, 0.05]], 12), x, gy - 0.06, gz),
            &steel,
        );
    }
    let gun_yaw = c.group(lod0, "doorGun", gx, gy, gz);
    let gun_pitch = c.group(gun_yaw, "gunPitch", 0.0, 0.0, 0.0);
    let gun_body = c.group(gun_pitch, "m60", 0.0, 0.0, 0.0);
    for (mk, gs) in m60(&mut c) {
        c.mesh(h::merge(gs), &mk, gun_body, "m60Parts", N);
    }
    let flash_m = c.m.add_material(Material { key: "flash".into(), ..basic_fx(0xffc860, 0.9, true) });
    let flash = {
        let p1 = rx(plane_geometry(0.22, 0.5, 1.0, 1.0), PI / 2.0);
        let p2 = rz(rx(plane_geometry(0.22, 0.5, 1.0, 1.0), PI / 2.0), PI / 2.0);
        c.mesh(xyz(h::merge(vec![p1, p2]), 0.0, 0.03, -1.05), &flash_m, gun_body, "muzzleFlash", N)
    };
    let gunner_g = c.group(lod0, "gunner", CABIN.crew[0], -0.74, CABIN.crew[1]);
    {
        let p = c.m.add_group(gunner_g, "gunnerBody");
        c.set_rot(p, |e| e.y = PI);
        crew.push(CrewSlot { obj: p, role: "heloPilot", pose: "seated", arms: "controls", seed: 4 });
    }
    let yaw_r = c.group(lod0, "doorGunR", -gx, gy, gz);
    c.set_rot(yaw_r, |e| e.y = -PI / 2.0);
    let p_r = c.group(yaw_r, "gunPitchR", 0.0, 0.0, 0.0);
    c.set_rot(p_r, |e| e.x = -0.35);
    for (mk, gs) in m60(&mut c) {
        c.mesh(h::merge(gs), &mk, p_r, "m60RParts", N);
    }
    let chief = c.group(lod0, "crewChief", -CABIN.crew[0], -0.74, CABIN.crew[1]);
    c.set_rot(chief, |e| e.y = -PI / 2.0);
    {
        let p = c.m.add_group(chief, "crewChiefBody");
        c.set_rot(p, |e| e.y = PI);
        crew.push(CrewSlot { obj: p, role: "heloPilot", pose: "seated", arms: "controls", seed: 2 });
    }

    // ======================================================================== main rotor
    let mast = c.group(g, "mast", Geo::HUB[0], Geo::HUB[1], Geo::HUB[2]);
    c.set_rot(mast, |e| e.x = -huey.mast_tilt);
    let rubber = c.mat("rubber", N);
    let metal_mf = c.mat("metal", MF);
    {
        let mut mb: Vec<(String, Vec<BufferGeometry>)> = Vec::new();
        let mut mp = |geo: BufferGeometry, mat: &str| push_bucket(&mut mb, geo, mat);
        mp(h::lathe(&[[0.078, -1.26], [0.078, 0.12], [0.07, 0.14], [0.07, 0.2]], 20), &metal);
        mp(h::lathe(&[[0.0, 0.2], [0.085, 0.2], [0.09, 0.22], [0.09, 0.27], [0.06, 0.3], [0.0, 0.31]], 20), &steel);
        mp(h::lathe(&[[0.2, -1.25], [0.17, -1.19], [0.13, -1.13], [0.1, -1.09], [0.085, -1.05]], 20), &rubber);
        mp(xyz(h::rbox(0.5, 0.2, 0.46, 0.07, 2), 0.0, -1.28, 0.02), &od2);
        for a in [0.0, 2.1, 4.2] {
            let x = m::cos(a) * 0.2;
            let z = m::sin(a) * 0.2;
            mp(rod([x, -1.2, z], [x * 1.05, -0.8, z * 1.05], 0.012, 8), &steel);
        }
        for (mk, gs) in mb {
            c.mesh(h::merge(gs), &mk, mast, "mastTube", N);
        }
        c.mesh(xyz(cylinder_geometry(0.075, 0.075, 1.5, 8.0), 0.0, -0.5, 0.0), &metal_mf, mast, "mastMid", MF);
    }
    let swash = c.group(mast, "swashplate", 0.0, -0.78, 0.0);
    let sw_spin = c.group(swash, "swashSpin", 0.0, 0.0, 0.0);
    {
        let mut sb: Vec<(String, Vec<BufferGeometry>)> = Vec::new();
        push_bucket(
            &mut sb,
            h::lathe(&[[0.1, -0.04], [0.24, -0.035], [0.26, -0.015], [0.26, 0.01], [0.1, 0.02]], 28),
            &steel,
        );
        for a in [0.0, 2.1, 4.2] {
            push_bucket(
                &mut sb,
                xyz(h::rbox(0.06, 0.03, 0.05, 0.01, 2), m::cos(a) * 0.27, -0.02, m::sin(a) * 0.27),
                &steel,
            );
        }
        for (mk, gs) in sb {
            c.mesh(h::merge(gs), &mk, swash, "swashLower", N);
        }
    }
    {
        let mut sb: Vec<(String, Vec<BufferGeometry>)> = Vec::new();
        push_bucket(
            &mut sb,
            h::lathe(&[[0.1, 0.02], [0.23, 0.025], [0.24, 0.045], [0.22, 0.07], [0.1, 0.075]], 28),
            &metal,
        );
        for sd in [-1.0, 1.0] {
            push_bucket(&mut sb, xyz(h::rbox(0.08, 0.035, 0.06, 0.012, 2), sd * 0.26, 0.05, sd * 0.06), &metal);
            push_bucket(&mut sb, rod([sd * 0.27, 0.06, sd * 0.06], [sd * 0.4, 0.74, sd * 0.1], 0.013, 8), &metal);
            let l = h::lathe(&[[0.02, -0.02], [0.022, 0.0], [0.02, 0.02]], 10);
            push_bucket(&mut sb, xyz(l, sd * 0.4, 0.74, sd * 0.1), &steel);
        }
        push_bucket(&mut sb, rod([0.0, 0.07, 0.17], [0.0, 0.35, 0.22], 0.012, 8), &steel);
        push_bucket(&mut sb, rod([0.0, 0.35, 0.22], [0.0, 0.64, 0.12], 0.012, 8), &steel);
        for (mk, gs) in sb {
            c.mesh(h::merge(gs), &mk, sw_spin, "swashUpper", N);
        }
    }
    let spin = c.group(mast, "rotorHub", 0.0, 0.0, 0.0);
    let teeter = c.group(spin, "teeter", 0.0, 0.0, 0.0);
    {
        let mut hb: Vec<(String, Vec<BufferGeometry>)> = Vec::new();
        push_bucket(&mut hb, h::rbox(0.86, 0.1, 0.24, 0.035, 2), &metal);
        push_bucket(
            &mut hb,
            rz(h::lathe(&[[0.1, -0.08], [0.11, -0.05], [0.11, 0.05], [0.1, 0.08]], 20), PI / 2.0),
            &steel,
        );
        for sd in [-1.0, 1.0] {
            let l = h::lathe(&[[0.07, 0.0], [0.085, 0.02], [0.09, 0.08], [0.085, 0.3], [0.07, 0.36], [0.06, 0.4]], 16);
            push_bucket(&mut hb, xyz(rz(l, -sd * PI / 2.0), sd * 0.4, 0.0, 0.02), &metal);
            push_bucket(&mut hb, xyz(h::rbox(0.32, 0.03, 0.2, 0.01, 2), sd * 0.75, 0.035, 0.03), &metal);
            push_bucket(&mut hb, xyz(h::rbox(0.32, 0.03, 0.2, 0.01, 2), sd * 0.75, -0.035, 0.03), &metal);
            for dx in [0.68, 0.84] {
                let l = h::lathe(&[[0.016, -0.06], [0.02, -0.055], [0.02, 0.055], [0.016, 0.06]], 10);
                push_bucket(&mut hb, xyz(l, sd * dx, 0.0, 0.03), &steel);
            }
            push_bucket(&mut hb, xyz(h::rbox(0.06, 0.04, 0.2, 0.012, 2), sd * 0.45, -0.01, sd * 0.15), &metal);
        }
        for (mk, gs) in hb {
            c.mesh(h::merge(gs), &mk, teeter, "yoke", N);
        }
        c.mesh(box_geometry(0.9, 0.1, 0.24), &metal_mf, teeter, "yokeMid", MF);
    }
    // blades: NACA 0012, 21 in chord, ~10 deg washout, quarter-chord pitch axis; yellow tip band; root doublers
    let (r, ch) = (huey.r, huey.chord);
    let le0 = -0.25 * ch;
    let b_stations = |r0: f64, r1: f64, n: usize| -> Vec<Station> {
        steps(r0, r1, n, &[])
            .into_iter()
            .map(|rr| Station {
                s: rr,
                chord: ch,
                le: le0,
                pivot: 0.25,
                t: 0.12,
                twist: -10.0 * D2R * (rr / r - 0.75),
                off: 0.0,
            })
            .collect()
    };
    let mut body_stations = vec![
        Station { s: 0.86, chord: ch * 0.8, le: le0 * 0.8, pivot: 0.25, t: 0.2, twist: 0.05, off: 0.0 },
        Station { s: 1.15, chord: ch, le: le0, pivot: 0.25, t: 0.15, twist: 0.05, off: 0.0 },
    ];
    body_stations.extend(b_stations(1.5, r - 0.32, 14));
    let blade_body = airfoil(&body_stations, Axis::X, Axis::Z, Axis::Y, 28, 0.0, true, false);
    let mut tip_st = b_stations(r - 0.32, r - 0.01, 3);
    tip_st.push(Station {
        s: r,
        chord: ch * 0.9,
        le: le0 * 0.9,
        pivot: 0.25,
        t: 0.06,
        twist: -10.0 * D2R * 0.25,
        off: 0.0,
    });
    let blade_tip = airfoil(&tip_st, Axis::X, Axis::Z, Axis::Y, 28, 0.0, false, true);
    let mut low_st = vec![body_stations[1]];
    low_st.extend(b_stations(3.0, r, 2));
    let blade_low = airfoil(&low_st, Axis::X, Axis::Z, Axis::Y, 6, 0.0, true, true);
    let tab_g = xyz(h::rbox(0.18, 0.004, 0.05, 0.002, 2), 5.6, 0.0, 0.75 * ch + 0.02);
    let (blade_n, tip_n, blade_mf) = (c.mat("blade", N), c.mat("tip", N), c.mat("blade", MF));
    let mut blades = Vec::new();
    for k in 0..2 {
        let arm = c.group(teeter, &format!("bladeArm{k}"), 0.0, 0.0, 0.0);
        c.set_rot(arm, |e| e.y = k as f64 * PI);
        let flap = c.group(arm, &format!("flap{k}"), 0.0, 0.0, 0.0);
        let pitch = c.group(flap, &format!("pitch{k}"), 0.0, 0.0, 0.0);
        let body = c.mesh(blade_body.clone(), &blade_n, pitch, "blade", N);
        let tip = c.mesh(blade_tip.clone(), &tip_n, pitch, "bladeTip", N);
        c.mesh(
            h::merge(vec![xyz(h::rbox(0.5, 0.075, 0.42, 0.02, 2), 0.98, 0.0, 0.06), tab_g.clone()]),
            &dark,
            pitch,
            "bladeRoot",
            N,
        );
        c.mesh(blade_low.clone(), &blade_mf, pitch, "bladeLow", MF);
        blades.push(BladeParts { flap, pitch, body, tip });
    }
    // stabilizer bar
    let stab = c.group(spin, "stabBar", 0.0, 0.3, 0.0);
    {
        let mut sb: Vec<(String, Vec<BufferGeometry>)> = Vec::new();
        push_bucket(&mut sb, rod([0.0, 0.0, -1.3], [0.0, 0.0, 1.3], 0.02, 10), &metal);
        for sd in [-1.0, 1.0] {
            let l = h::lathe(
                &[[0.02, 0.0], [0.04, 0.04], [0.055, 0.12], [0.06, 0.3], [0.058, 0.38], [0.04, 0.43], [0.0, 0.45]],
                16,
            );
            push_bucket(&mut sb, xyz(rx(l, sd * PI / 2.0), 0.0, 0.0, sd * 0.9), &black);
        }
        push_bucket(&mut sb, h::rbox(0.12, 0.1, 0.22, 0.03, 2), &metal);
        for sd in [-1.0, 1.0] {
            push_bucket(&mut sb, rod([sd * 0.1, -0.02, -0.15], [sd * 0.1, -0.02, 0.15], 0.03, 12), &steel);
            push_bucket(&mut sb, rod([sd * 0.1, -0.02, sd * 0.12], [sd * 0.38, -0.25, sd * 0.12], 0.012, 8), &steel);
        }
        for (mk, gs) in sb {
            c.mesh(h::merge(gs), &mk, stab, "stabBarParts", N);
        }
    }
    {
        let mut pb: Vec<(String, Vec<BufferGeometry>)> = Vec::new();
        push_bucket(&mut pb, xyz(h::rbox(0.06, 0.3, 0.06, 0.015, 2), 0.0, 0.15, 0.0), &metal);
        for sd in [-1.0, 1.0] {
            push_bucket(&mut pb, rod([0.0, 0.02, sd * 0.12], [0.0, 0.26, sd * 0.5], 0.015, 8), &metal);
        }
        for (mk, gs) in pb {
            c.mesh(h::merge(gs), &mk, spin, "stabMount", N);
        }
    }
    // motion-blur disc: a shallow cone in the tip-path plane
    let disc_g = c.group(mast, "rotorDisc", 0.0, 0.0, 0.0);
    let disc_m = c.m.add_material(Material { key: "disc".into(), ..basic_fx(0x1a1c1a, 0.0, false) });
    let tip_ring_m = c.m.add_material(Material { key: "discTips".into(), ..basic_fx(0xd8b020, 0.0, false) });
    let disc = c.m.add_mesh(disc_g, "disc", ring_geo(0.9, r - 0.32, 64), &disc_m);
    let tip_ring = c.m.add_mesh(disc_g, "discTips", ring_geo(r - 0.32, r, 64), &tip_ring_m);
    c.m.scene.meshes.get_mut(&disc).unwrap().render_order = 2.0;
    c.m.scene.meshes.get_mut(&tip_ring).unwrap().render_order = 2.0;

    // ======================================================================== tail rotor (right of the fin, tractor)
    let tr_g = c.group(g, "tailRotor", Geo::TR_HUB[0], Geo::TR_HUB[1], Geo::TR_HUB[2]);
    let tr_spin = c.group(tr_g, "trSpin", 0.0, 0.0, 0.0);
    {
        let mut tb: Vec<(String, Vec<BufferGeometry>)> = Vec::new();
        let l = h::lathe(&[[0.0, -0.12], [0.04, -0.12], [0.045, -0.06], [0.045, 0.08], [0.03, 0.12], [0.0, 0.13]], 14);
        push_bucket(&mut tb, rz(l, PI / 2.0), &metal);
        push_bucket(&mut tb, h::rbox(0.06, 0.32, 0.1, 0.02, 2), &metal);
        for sd in [-1.0, 1.0] {
            push_bucket(&mut tb, xyz(h::rbox(0.05, 0.08, 0.05, 0.01, 2), 0.0, sd * 0.13, -0.06), &steel);
            push_bucket(&mut tb, rod([0.08, sd * 0.02, -0.06], [0.01, sd * 0.12, -0.06], 0.008, 6), &steel);
        }
        let l = h::lathe(&[[0.05, 0.0], [0.06, 0.02], [0.06, 0.05], [0.03, 0.06]], 12);
        push_bucket(&mut tb, xyz(rz(l, -PI / 2.0), 0.07, 0.0, 0.0), &steel);
        for (mk, gs) in tb {
            let mg = h::merge(gs);
            c.mesh(if Geo::TR_SIDE > 0.0 { h::mirror_x(&mg) } else { mg }, &mk, tr_spin, "trHub", N);
        }
    }
    const TRC: f64 = 0.214;
    let tr_st = |r0: f64, r1: f64, n: usize, t: f64| -> Vec<Station> {
        steps(r0, r1, n, &[])
            .into_iter()
            .map(|sv| Station { s: sv, chord: TRC, le: -0.25 * TRC + 0.03, pivot: 0.25, t, twist: 0.0, off: 0.0 })
            .collect()
    };
    let (white, red) = (c.mat("white", N), c.mat("red", N));
    let mut tr_blades = Vec::new();
    for k in 0..2 {
        let arm = c.group(tr_spin, &format!("trArm{k}"), 0.0, 0.0, 0.0);
        c.set_rot(arm, |e| e.x = k as f64 * PI);
        let p = c.group(arm, &format!("trPitch{k}"), 0.0, 0.0, 0.0);
        let rr = huey.tr_r;
        let seg = |st: &[Station], ca: bool, cb: bool| airfoil(st, Axis::Y, Axis::Z, Axis::X, 16, 0.0, ca, cb);
        let mut st1 =
            vec![Station { s: 0.1, chord: 0.12, le: -0.03 + 0.03, pivot: 0.25, t: 0.25, twist: 0.0, off: 0.0 }];
        st1.extend(tr_st(0.22, rr - 0.36, 4, 0.12));
        c.mesh(seg(&st1, true, false), &blade_n, p, "trBlade", N);
        c.mesh(seg(&tr_st(rr - 0.36, rr - 0.2, 1, 0.12), false, false), &white, p, "trWhite", N);
        c.mesh(seg(&tr_st(rr - 0.2, rr, 2, 0.12), false, true), &red, p, "trRed", N);
        let low = airfoil(&tr_st(0.15, rr, 1, 0.12), Axis::Y, Axis::Z, Axis::X, 6, 0.0, true, true);
        c.mesh(low, &blade_mf, p, "trBladeLow", MF);
        tr_blades.push(p);
    }
    let tr_disc_m = c.m.add_material(Material { key: "trDisc".into(), ..basic_fx(0x2a2a2a, 0.0, false) });
    let tr_disc =
        c.m.add_mesh(tr_g, "trDisc", ry(ring_geometry(0.15, huey.tr_r, 32.0, 1.0, 0.0, TAU), PI / 2.0), &tr_disc_m);
    c.m.graph[tr_disc].position.x = -0.02 * Geo::TR_SIDE * -1.0;
    let stub_g = h::merge(vec![
        rod([-0.13, 0.0, 0.0], [0.03, 0.0, 0.0], 0.045, 10),
        rx(xyz(h::rbox(0.05, 0.3, 0.1, 0.01, 2), -0.1, 0.08, 0.0), 0.5),
    ]);
    let tr_stub = c.mesh(if Geo::TR_SIDE > 0.0 { h::mirror_x(&stub_g) } else { stub_g }, &dark, lod0, "trStub", N);
    c.m.graph[tr_stub].position = c.m.graph[tr_g].position;
    c.m.graph[tr_stub].visible = false;

    c.flush();

    // far LOD: the pods / skids / cross tubes folded into simple shapes so the silhouette holds
    {
        let mut fp = Vec::new();
        for [px, py, pz] in Geo::PODS {
            let cy = cylinder_geometry(Geo::POD_R, Geo::POD_R, Geo::POD_L, 6.0);
            fp.push(xyz(rx(cy, PI / 2.0), px, py, pz));
        }
        for sd in [-1.0, 1.0] {
            let cy = cylinder_geometry(0.05, 0.05, Geo::SKID_Z1 - Geo::SKID_Z0, 4.0);
            fp.push(xyz(rx(cy, PI / 2.0), sd * Geo::SKID_X, -1.79, (Geo::SKID_Z0 + Geo::SKID_Z1) / 2.0));
        }
        for z in Geo::SKID_CROSS {
            fp.push(xyz(box_geometry(2.6, 0.08, 0.08), 0.0, -1.45, z));
        }
        let od2_f = c.mat("od2", F);
        c.mesh(h::merge(fp), &od2_f, lod2, "farParts", F);
    }
    // the probe: an empty draw that learns the camera distance every time the model is drawn
    let probe_m = c.m.add_material(Material {
        key: "probe".into(),
        kind: MaterialKind::Basic,
        color_write: false,
        depth_write: false,
        ..Material::default()
    });
    {
        let mut pg = BufferGeometry::new();
        pg.set_attribute("position", BufferAttribute::from_f64(&[0.0; 9], 3));
        pg.set_draw_range(0.0, 0.0);
        let probe = c.m.add_mesh(g, "lodProbe", pg, &probe_m);
        c.m.scene.meshes.get_mut(&probe).unwrap().eligible = false; // frustumCulled = false, a render callback
    }

    // budgets per LOD: triangles and draw calls of what each LOD band draws
    let mut stats = HueyStats::default();
    {
        let crew_ids: Vec<ObjId> = crew.iter().map(|c| c.obj).collect();
        for (o, part) in c.m.meshes() {
            let name = c.m.graph[o].name.as_str();
            if matches!(name, "lodProbe" | "landingBeam" | "trStub" | "muzzleFlash") || crew_ids.contains(&o) {
                continue;
            }
            let mut tag = None;
            let mut q = Some(o);
            while let Some(x) = q {
                if x == lod0 {
                    tag = Some("n");
                    break;
                }
                if x == lod1 {
                    tag = Some("m");
                    break;
                }
                if x == lod2 {
                    tag = Some("f");
                    break;
                }
                q = c.m.graph[x].parent();
            }
            let tag = tag.unwrap_or_else(|| {
                // userData.hyLod (set by mesh()) or 'all'
                [N, M, F, MF, NM].into_iter().find(|l| c.reg[*l as usize].contains(&o)).map_or("all", |l| l.tag())
            });
            let set: &[&str] = match tag {
                "all" => &["n", "m", "f"],
                "mf" => &["m", "f"],
                "nm" => &["n", "m"],
                "n" => &["n"],
                "m" => &["m"],
                _ => &["f"],
            };
            let tris = h::tri_count(&part.geometry);
            let draws =
                if c.m.material_arrays.iter().any(|(x, _)| *x == o) { part.geometry.groups.len().max(1) } else { 1 };
            for k in set {
                let st = match *k {
                    "n" => &mut stats.n,
                    "m" => &mut stats.m,
                    _ => &mut stats.f,
                };
                st.tris += tris;
                st.draws += draws;
            }
        }
    }

    let parts = HueyParts {
        mast,
        spin,
        teeter,
        stab,
        blades: [blades[0], blades[1]],
        disc: disc_g,
        swash,
        tail_rotor: tr_g,
        elevator: elev_g,
        gun: gun_yaw,
        gunner: gunner_g,
        pods: [pods[0], pods[1]],
        beam,
        doors,
        lod: [lod0, lod1, lod2],
        shell: vec![shell_g],
        crew,
    };
    let mut hf = HueyHiFi {
        model: c.m,
        parts,
        stats,
        lod_u: [[0.0, 2.0], [2.0, 2.0], [2.0, 2.0], [2.0, 2.0], [0.0, 2.0]],
        huey: *huey,
        anim: Anim { psi: 0.0, tpsi: 0.0, g_yaw: PI / 2.0, g_pitch: -0.2, door_t: 1.0, lod_d: 0.0, min_d: 0.0 },
        inner: Inner {
            sw_spin,
            gun_pitch,
            gun_body,
            flash,
            tr_spin,
            tr_blades: [tr_blades[0], tr_blades[1]],
            tr_stub,
            beacons: [beacons[0], beacons[1]],
            navs,
            reg: c.reg,
            root: g,
        },
        keys: Keys {
            disc: disc_m,
            tip_ring: tip_ring_m,
            tr_disc: tr_disc_m,
            beam: beam_m,
            lens: lens_m,
            heat: heat_m,
            beacon_on: beacon_m,
            beacon_off: beacon_off_m,
            nav_off,
        },
    };
    hf.animate(&HueyLook::default(), 0.0, 0.0, false);
    hf
}

fn push_bucket(b: &mut Vec<(String, Vec<BufferGeometry>)>, geo: BufferGeometry, mat: &str) {
    if let Some(e) = b.iter_mut().find(|e| e.0 == mat) {
        e.1.push(geo);
    } else {
        b.push((mat.to_string(), vec![geo]));
    }
}

impl HueyHiFi {
    fn rot(&mut self, o: ObjId, f: impl FnOnce(&mut Euler)) {
        let mut e = self.model.graph[o].rotation();
        f(&mut e);
        self.model.graph[o].set_rotation(e);
    }

    fn mat_mut(&mut self, key: &str) -> &mut Material {
        self.model.material_mut(key).expect("material")
    }

    fn set_material(&mut self, o: ObjId, key: &str) {
        self.model.scene.meshes.get_mut(&o).expect("mesh").material = key.to_string();
    }

    /// `setW(d)`: the dissolve bands for a camera distance.
    fn set_w(&mut self, d: f64) {
        let w_n = 1.0 - sstep(HUEY_LOD_NM[0], HUEY_LOD_NM[1], d);
        let w_f = sstep(HUEY_LOD_MF[0], HUEY_LOD_MF[1], d);
        let a = w_n;
        let b = 1.0 - w_f;
        self.lod_u[Lod::N as usize] = [0.0, if a >= 1.0 { 2.0 } else { a }];
        self.lod_u[Lod::M as usize] = [a, b];
        self.lod_u[Lod::F as usize] = [if b <= 0.0 { -1.0 } else { b }, 2.0];
        self.lod_u[Lod::MF as usize] = [a, 2.0];
        self.lod_u[Lod::NM as usize] = [0.0, if b >= 1.0 { 2.0 } else { b }];
    }

    /// `vis(d)`: which LOD bands are drawn at all.
    fn vis(&mut self, d: f64) {
        let vn = d < HUEY_LOD_NM[1] + 6.0;
        let vm = d > HUEY_LOD_NM[0] - 6.0 && d < HUEY_LOD_MF[1] + 15.0;
        let vf = d > HUEY_LOD_MF[0] - 15.0;
        let on = [vn, vm, vf, vm || vf, vn || vm];
        for (k, v) in on.into_iter().enumerate() {
            for i in 0..self.inner.reg[k].len() {
                let o = self.inner.reg[k][i];
                self.model.graph[o].visible = v;
            }
        }
    }

    /// The LOD probe's `onBeforeRender`: the model is being drawn from a camera at `camera` (world position).
    pub fn probe(&mut self, camera: Vector3) {
        let g = self.inner.root;
        let gp = self.model.graph.get_world_position(g);
        let sc = m::max(1e-3, self.model.graph[g].matrix_world.get_max_scale_on_axis());
        let d = camera.distance_to(gp) / sc;
        self.set_w(d);
        self.anim.min_d = m::min(self.anim.min_d, d);
    }

    /// `animate(S, dt, time, inside)`.
    pub fn animate(&mut self, s0: &HueyLook, dt: f64, time: f64, inside: bool) {
        let huey = self.huey;
        let p = self.parts.clone();
        let nr = or0(s0.nr);
        let tx = or0(s0.tx);
        let ty = or0(s0.ty);
        let coll = or0(s0.coll);
        // LOD: the nearest distance any camera drew the model from since the last frame
        if self.anim.min_d.is_finite() {
            self.anim.lod_d = self.anim.min_d;
        }
        self.anim.min_d = f64::INFINITY;
        if inside {
            self.anim.lod_d = 0.0;
        }
        self.vis(self.anim.lod_d);
        if inside {
            self.set_w(0.0);
        }
        self.anim.psi = (self.anim.psi + nr * huey.omega * dt) % TAU;
        let psi = self.anim.psi;
        self.rot(p.spin, |e| e.y = psi);
        self.rot(self.inner.sw_spin, |e| e.y = psi);
        let s = m::sin(psi);
        let c = m::cos(psi);
        let kr = sstep(0.15, 0.75, nr);
        let cone = DROOP + (s0.cone.unwrap_or(0.05) - DROOP) * kr;
        self.rot(p.teeter, |e| e.z = -tx * s - ty * c);
        self.rot(p.stab, |e| e.x = -(tx * c - ty * s) * 0.85);
        let broken = s0.rotor_hp.unwrap_or(1.0) <= 0.0;
        let pitch = 0.03 + coll * 0.2;
        for b in p.blades {
            self.rot(b.flap, |e| e.z = cone);
            self.rot(b.pitch, |e| e.x = pitch);
            self.model.graph[b.body].scale.x = if broken { 0.32 } else { 1.0 };
            self.model.graph[b.tip].visible = !broken;
        }
        self.rot(p.swash, |e| {
            e.x = -tx * 0.9;
            e.y = 0.0;
            e.z = -ty * 0.9;
        });
        self.model.graph[p.swash].position.y = -0.8 + coll * 0.07;
        self.rot(p.disc, |e| {
            e.x = -tx;
            e.y = 0.0;
            e.z = -ty;
        });
        self.model.graph[p.disc].scale.y = cone;
        let dk = if broken { 0.0 } else { sstep(0.35, 0.9, nr) };
        let (kd, kt) = (self.keys.disc.clone(), self.keys.tip_ring.clone());
        self.mat_mut(&kd).opacity = (if inside { 0.06 } else { 0.16 }) * dk;
        self.mat_mut(&kt).opacity = (if inside { 0.07 } else { 0.16 }) * dk;
        self.model.graph[p.disc].visible = dk > 0.01;
        let lost = s0.tail_lost;
        self.model.graph[p.tail_rotor].visible = !lost;
        self.model.graph[self.inner.tr_stub].visible = lost && self.anim.lod_d < HUEY_LOD_NM[1] + 6.0;
        self.anim.tpsi = (self.anim.tpsi + nr * huey.omega * huey.tr_gear * dt) % TAU;
        let tpsi = self.anim.tpsi;
        self.rot(self.inner.tr_spin, |e| e.x = if Geo::TR_SIDE > 0.0 { tpsi } else { -tpsi });
        let ped = or0(s0.ped);
        for b in self.inner.tr_blades {
            self.rot(b, |e| e.y = 0.08 - ped * 0.22);
        }
        let ktr = self.keys.tr_disc.clone();
        self.mat_mut(&ktr).opacity = 0.07 * sstep(0.3, 0.8, nr);
        self.rot(p.elevator, |e| e.x = -clamp(tx * 1.5, -0.15, 0.15));
        // cargo doors: open (slid back over the aft cabin) unless the game says otherwise
        let want = s0.cargo_door.unwrap_or(1.0);
        self.anim.door_t += (want - self.anim.door_t) * m::min(1.0, 3.0 * dt);
        if dt == 0.0 {
            self.anim.door_t = want;
        }
        for d in &p.doors {
            self.model.graph[*d].position.z = self.anim.door_t * 1.82;
        }
        // door gun
        let mut y_t = PI / 2.0;
        let mut p_t = -0.3;
        if let Some(aim) = s0.aim
            && aim.length_sq() > 0.5
        {
            let q_w = self.model.graph.get_world_quaternion(self.inner.root);
            let va = aim.apply_quaternion(q_w.invert());
            if va.x < 0.1 {
                y_t = clamp(m::atan2(-va.x, -va.z), 0.35, PI - 0.25);
                p_t = clamp(m::asin(clamp(va.y, -1.0, 1.0)), -1.0, 0.55);
            }
        }
        let kg = 1.0 - m::exp(-12.0 * dt);
        self.anim.g_yaw += (y_t - self.anim.g_yaw) * kg;
        self.anim.g_pitch += (p_t - self.anim.g_pitch) * kg;
        let (gy, gp) = (self.anim.g_yaw, self.anim.g_pitch);
        self.rot(p.gun, |e| e.y = gy);
        self.rot(self.inner.gun_pitch, |e| e.x = gp);
        self.rot(p.gunner, |e| e.y = PI / 2.0 + (gy - PI / 2.0) * 0.55);
        let fire = s0.firing;
        let flash = self.inner.flash;
        let fv = fire && ((time * 37.0) % 1.0) < 0.6;
        self.model.graph[flash].visible = fv;
        if fv {
            self.rot(flash, |e| e.z = time * 97.0 % 6.28);
            let k = 0.7 + ((time * 53.0) % 1.0) * 0.6;
            self.model.graph[flash].scale = Vector3::new(k, k, k);
        }
        self.model.graph[self.inner.gun_body].position.z = if fire { 0.025 * m::sin(time * 70.0).abs() } else { 0.0 };
        let rk = m::round(s0.rockets.unwrap_or(16.0));
        let left = m::min(7.0, (rk / 2.0).ceil());
        let right = m::min(7.0, (rk / 2.0).floor());
        for i in 0..7 {
            self.model.graph[p.pods[0][i]].visible = (i as f64) < left;
            self.model.graph[p.pods[1][i]].visible = (i as f64) < right;
        }
        let (kl, kb) = (self.keys.lens.clone(), self.keys.beam.clone());
        self.mat_mut(&kl).color = Color::from_hex(if s0.light { 0xfff6d8 } else { 0x3a3a34 } as f64);
        self.model.graph[p.beam].visible = s0.light;
        self.mat_mut(&kb).opacity = if inside { 0.04 } else { 0.1 };
        let live = s0.run || nr > 0.05;
        let fl = live && (time % 1.0) < 0.1;
        let (on, off) = (self.keys.beacon_on.clone(), self.keys.beacon_off.clone());
        for b in self.inner.beacons {
            self.set_material(b, if fl { &on } else { &off });
            let k = if fl { 1.5 } else { 1.0 };
            self.model.graph[b].scale = Vector3::new(k, k, k);
        }
        let nav_off = self.keys.nav_off.clone();
        for i in 0..self.inner.navs.len() {
            let (o, k) = self.inner.navs[i].clone();
            self.set_material(o, if live { &k } else { &nav_off });
        }
        let hh = clamp((or0(s0.n1) - 0.45) / 0.55, 0.0, 1.0);
        let kh = self.keys.heat.clone();
        self.mat_mut(&kh).color = Color::rgb(0.08 + 0.55 * hh, 0.03 + 0.16 * hh, 0.02 + 0.03 * hh);
        for o in &p.shell {
            self.model.graph[*o].visible = !inside;
        }
    }
}

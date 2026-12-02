//! `game/js/hueycockpit.js`: the UH-1H cockpit (the hi-fi variant, RenderKit surface on: the game's default), as data.
//! A full interior in helicopter-local space (x right, y up, nose -z, origin = CG), pilot on the right (x +0.55):
//! the instrument panel of TM 55-1520-210-10 fig. 2-4 (the traced outline with a bezel hole per instrument, 28 round
//! gauges, the caution / RPM / FIRE lamps, the APR-39 scope and its lamps, the M130 counters), the pedestal (caution
//! panel, ENGINE and MISC switches, the radio stack), the overhead console (fig. 2-5 sheet 3, its switches and the DC
//! breaker panel), the armoured seats, the linked cyclics, collectives and pedals, the pilot's legs and forearms, and
//! the XM60 reflex sight (`crate::hueysight`).
//!
//! [`build_huey_cockpit`] returns a [`HueyCockpit`]: the [`Model`], the hit boxes, the canvas faces by name
//! ([`HueyCockpit::canvases`]), the gauges ([`HueyCockpit::gauges`]); [`HueyCockpit::update`] is the JS
//! `update(H, dt, S)` with the panel snapshot [`PanelState`] (main.js `heliPanel()`): damped needle values, the
//! controls, the legs and forearms, the switches, push buttons, lamps, the hover marker, the sight; plus `press` and
//! `labelOf`.
//!
//! Not here:
//! - The drawings themselves are `crate::hueydraw` ([`HueyCockpit::canvas_names`], [`HueyCockpit::draw_canvas`]):
//!   the model names each canvas (`hueycockpit.*`, sizes in [`HueyCockpit::canvases`]) on the mesh that carries it,
//!   and the update says what to redraw ([`HueyCockpit::redraws`]) and keeps what each redraw shows (the needle
//!   angles and failure flags of [`HueyCockpit::dial`], the lit captions [`HueyCockpit::caution_key`], ...).
//! - The pilot's flight-suit sleeves (units/infantry/handkit.js `sleeveGeo`) and gloves (`fpHand` through the SDF
//!   kit, `figMaterial`): another agent's. Their objects are here with the JS transforms (the sleeves re-aimed every
//!   update) and no mesh ([`HueyCockpit::figure_parts`]).

use crate::hueydraw::RwrDraw;
use crate::hueygeo::{self as h, rbox};
use crate::hueysight::{HueySight, SIGHT_CANVASES, build_huey_sight};
use crate::rwrscope::RwrThreat;
use crate::uh1panels::{OVERHEAD_ITEMS, PANEL_ITEMS, PANEL_OUTLINE, PanelItem};
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Quaternion, Vector2, Vector3};
use ngc_geo::extrude::{ExtrudeOptions, extrude_geometry, shape_geometry};
use ngc_geo::path::{Path, Shape};
use ngc_geo::primitives::{
    box_geometry, circle_geometry, cylinder_geometry, edges_geometry, lathe_geometry, plane_geometry, ring_geometry,
    sphere_geometry,
};
use ngc_geo::{BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

/// `HUEY_EYE`: the pilot's design eye.
pub const HUEY_EYE: [f64; 3] = [0.55, 0.16, -1.95];
/// `HUEY_EYE_PITCH`.
pub const HUEY_EYE_PITCH: f64 = -0.16;
const TAU: f64 = PI * 2.0;
const D2R: f64 = PI / 180.0;
/// floor, roof, inner wall
const FL: f64 = -1.05;
const RF: f64 = 0.45;

/// heli.js `CAPTIONS`: the caution panel's 20 segments, 5 rows x 4 as the panel reads.
pub const CAPTIONS: [&str; 20] = [
    "ENGINE OIL PRESS",
    "ENGINE ICING",
    "ENGINE ICE DET",
    "ENGINE CHIP DET",
    "LEFT FUEL BOOST",
    "RIGHT FUEL BOOST",
    "ENG FUEL PUMP",
    "20 MINUTE FUEL",
    "FUEL FILTER",
    "GOV EMER",
    "AUX FUEL LOW",
    "XMSN OIL PRESS",
    "XMSN OIL HOT",
    "HYD PRESSURE",
    "ENGINE INLET AIR",
    "INST INVERTER",
    "DC GENERATOR",
    "EXTERNAL POWER",
    "CHIP DETECTOR",
    "IFF",
];

fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}

fn v3(x: f64, y: f64, z: f64) -> Vector3 {
    Vector3::new(x, y, z)
}

// ------------------------------------------------------------------------------------------------ the panel snapshot

/// The switches the cockpit shows (`S.sw`).
#[derive(Clone, Debug, PartialEq)]
pub struct Switches {
    pub bat: bool,
    /// `gen` (main generator)
    pub main_gen: bool,
    pub inv: bool,
    pub engine: bool,
    /// `AUTO` or `EMER`
    pub gov: String,
    pub hyd: bool,
    pub trim: bool,
    pub light: bool,
    pub sas: bool,
    pub lowrpm: bool,
    pub starter: bool,
}

/// The applied controls (`S.ctl`): cyclic (+right / +aft), pedals (+right), collective (0..1).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Controls {
    pub cx: f64,
    pub cy: f64,
    pub pedal: f64,
    pub coll: f64,
}

/// The radar warning receiver's lamps (`S.rwr`; the scope's threats are the canvas's).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct RwrLamps {
    pub locked: bool,
    pub launch: bool,
    pub laser: bool,
}

/// The M130 dispenser's counters (`S.cm`): flares, chaff, cartridges queued.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Dispenser {
    pub flare: u32,
    pub chaff: u32,
    pub queued: u32,
}

/// main.js `heliPanel()`: everything the cockpit shows. Units as the JS: knots, feet, feet per minute, radians, rotor
/// and engine speeds as fractions of 100 %, psi, degrees C, pounds, volts, amps.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelState {
    pub ias: f64,
    pub alt: f64,
    pub vsi: f64,
    pub pitch: f64,
    pub roll: f64,
    pub hdg: f64,
    pub slip: f64,
    pub turn: f64,
    pub agl: f64,
    pub nr: f64,
    pub n2: f64,
    pub n1: f64,
    pub torque: f64,
    pub egt: f64,
    pub eng_oil_p: f64,
    pub eng_oil_t: f64,
    pub xmsn_oil_p: f64,
    pub xmsn_oil_t: f64,
    pub fuel_lb: f64,
    pub volts: f64,
    pub amps: f64,
    pub ac: bool,
    pub throttle: f64,
    /// the lit caution captions (heli.js names, [`CAPTIONS`])
    pub cautions: Vec<String>,
    pub master_caution: bool,
    pub rpm_warn: bool,
    pub fire: bool,
    /// the switch id under the crosshair / cursor
    pub hover: Option<String>,
    /// the avionics' health (below 0.4 the gauges flicker)
    pub avionics: f64,
    pub rwr: Option<RwrLamps>,
    pub cm: Option<Dispenser>,
    pub sw: Switches,
    pub ctl: Controls,
}

impl Default for PanelState {
    fn default() -> Self {
        PanelState {
            ias: 0.0,
            alt: 0.0,
            vsi: 0.0,
            pitch: 0.0,
            roll: 0.0,
            hdg: 0.0,
            slip: 0.0,
            turn: 0.0,
            agl: 0.0,
            nr: 0.0,
            n2: 0.0,
            n1: 0.0,
            torque: 0.0,
            egt: 0.0,
            eng_oil_p: 0.0,
            eng_oil_t: 0.0,
            xmsn_oil_p: 0.0,
            xmsn_oil_t: 0.0,
            fuel_lb: 0.0,
            volts: 0.0,
            amps: 0.0,
            ac: false,
            throttle: 0.0,
            cautions: Vec::new(),
            master_caution: false,
            rpm_warn: false,
            fire: false,
            hover: None,
            avionics: 1.0,
            rwr: None,
            cm: None,
            sw: Switches {
                bat: false,
                main_gen: false,
                inv: false,
                engine: false,
                gov: "AUTO".to_string(),
                hyd: false,
                trim: false,
                light: false,
                sas: false,
                lowrpm: false,
                starter: false,
            },
            ctl: Controls::default(),
        }
    }
}

// ------------------------------------------------------------------------------------------------ the gauges

/// The damped needle values (`V`): updated every frame, drawn round-robin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Needles {
    pub ias: f64,
    pub alt: f64,
    pub vsi: f64,
    pub turn: f64,
    pub slip: f64,
    pub nr: f64,
    pub n2: f64,
    pub n1: f64,
    pub tq: f64,
    pub egt: f64,
    pub eop: f64,
    pub eot: f64,
    pub xop: f64,
    pub xot: f64,
    pub fuel: f64,
    pub fp: f64,
    pub dcv: f64,
    pub load: f64,
    pub acv: f64,
    pub agl: f64,
    pub p: f64,
    pub r: f64,
}

impl Default for Needles {
    fn default() -> Self {
        Needles {
            ias: 0.0,
            alt: 0.0,
            vsi: 0.0,
            turn: 0.0,
            slip: 0.0,
            nr: 0.0,
            n2: 0.0,
            n1: 0.0,
            tq: 0.0,
            egt: 20.0,
            eop: 0.0,
            eot: 20.0,
            xop: 0.0,
            xot: 20.0,
            fuel: 0.0,
            fp: 0.0,
            dcv: 0.0,
            load: 0.0,
            acv: 0.0,
            agl: 0.0,
            p: 0.0,
            r: 0.0,
        }
    }
}

/// `asiMap(v)`: knots -> dial degrees.
pub fn asi_map(v: f64) -> f64 {
    if v <= 20.0 { v } else { 20.0 + (m::min(v, 160.0) - 20.0) * 300.0 / 130.0 }
}

/// `vsiMap(v)`: feet per minute -> dial degrees.
pub fn vsi_map(v: f64) -> f64 {
    let a = m::min(4.0, v.abs() / 1000.0);
    let f = if a <= 1.0 {
        a * 70.0
    } else if a <= 2.0 {
        70.0 + (a - 1.0) * 45.0
    } else {
        115.0 + (a - 2.0) / 2.0 * 45.0
    };
    -90.0 + m::sign(v) * f
}

/// `tachMap(e)`: engine rpm -> dial degrees.
pub fn tach_map(e: f64) -> f64 {
    if e <= 5000.0 { -150.0 + e / 5000.0 * 180.0 } else { 30.0 + (m::min(e, 7200.0) - 5000.0) / 2000.0 * 120.0 }
}

/// `raltMap(f)`: feet -> dial degrees.
pub fn ralt_map(f: f64) -> f64 {
    if f <= 200.0 { f / 200.0 * 180.0 } else { 180.0 + (m::min(f, 1500.0) - 200.0) / 1300.0 * 120.0 }
}

/// `clkDraw`'s hands for a wall-clock time: hour, minute, second hands in dial degrees.
pub fn clock_hands(hours: f64, minutes: f64, seconds: f64) -> [f64; 3] {
    let mm = minutes + seconds / 60.0;
    let hh = (hours % 12.0) + mm / 60.0;
    [hh * 30.0, mm * 6.0, seconds * 6.0]
}

/// `lin(v0, a0, v1, a1)(v)`: a linear scale; needles stop just past the ends.
pub fn lin(v0: f64, a0: f64, v1: f64, a1: f64, v: f64) -> f64 {
    a0 + clamp((v - v0) / (v1 - v0), -0.02, 1.04) * (a1 - a0)
}

/// Which drawing a gauge's face gets (`gauge(key, size, face, dyn)`'s `dyn`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GaugeKind {
    Asi,
    Adi,
    Alt,
    Rmi,
    Ts,
    Vsi,
    Cdi,
    Clk,
    Ralt,
    Tach,
    N1,
    /// `simple(key, ...)`: one needle on the scale `lin(v0, a0, v1, a1)` of a value; `ac`: flagged OFF without AC
    Simple {
        value: SimpleValue,
        v0: f64,
        a0: f64,
        v1: f64,
        a1: f64,
        ac: bool,
    },
}

/// The value a simple gauge reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SimpleValue {
    Tq,
    Egt,
    Xop,
    Xot,
    Eop,
    Eot,
    Fp,
    Dcv,
    Load,
    Sload,
    Acv,
    Fuel,
}

/// One gauge: its key, the canvas it is drawn on (`hueycockpit.gauge.<key>`, size x size), its place on the panel
/// (`GL[key]`: x, y, diameter in panel metres), the face mesh, its index (`G.i`).
#[derive(Clone, Debug, PartialEq)]
pub struct Gauge {
    pub key: &'static str,
    pub canvas: String,
    pub size: u32,
    pub at: [f64; 3],
    pub kind: GaugeKind,
    pub face: ObjId,
    pub i: usize,
}

/// A failure flag the face shows (`offFlag(c, W, text, x, y, rot)`): red and white stripes, the text in a black box,
/// at (x, y) of the face size, turned `rot` rad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flag {
    pub text: &'static str,
    pub x: f64,
    pub y: f64,
    pub rot: f64,
}

/// What a gauge's face shows now (what its `dyn` draw puts on the canvas): needle angles in degrees clockwise from
/// 12 in draw order (the canvas turns by angle x PI / 180), the attitude ball's roll / the compass card's heading
/// (the rotation the canvas applies, rad), the attitude ball's pitch (deg, clamped to +-60; the face moves the
/// horizon 0.024 R px per degree), the slip ball's place on its arc (deg, 180 = centred), the gas producer's units
/// hand (deg), the radar altimeter's digits, the failure flags. `failed`: the failing-avionics flicker (`flaky`):
/// only the OFF flag.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Dial {
    pub failed: bool,
    pub needles: Vec<f64>,
    pub card: Option<f64>,
    pub pitch_deg: f64,
    pub ball: Option<f64>,
    pub sub: Option<f64>,
    pub readout: Option<String>,
    pub flags: Vec<Flag>,
}

const OFF: Flag = Flag { text: "OFF", x: 0.3, y: 0.62, rot: -0.35 };

// ------------------------------------------------------------------------------------------------ the result

/// A hit box (`hit(id, w, h, d, x, y, z, p, label)`): an invisible box the crosshair picks.
#[derive(Clone, Debug, PartialEq)]
pub struct HitBox {
    pub obj: ObjId,
    pub id: &'static str,
    pub label: &'static str,
    pub size: [f64; 3],
}

/// A canvas face the renderer draws: its texture name and size (px). Every one is an sRGB `CanvasTexture` with
/// anisotropy 4 (`canvasTex`), but the sight's drum (no colour space, repeating in u).
#[derive(Clone, Debug, PartialEq)]
pub struct Canvas {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub srgb: bool,
}

/// A caption lamp (`lamp(...)`): two pre-drawn faces swapped by `setLamp`.
#[derive(Clone, Debug, PartialEq)]
pub struct Lamp {
    pub obj: ObjId,
    pub material: String,
    pub on_tex: String,
    pub off_tex: String,
    pub on: bool,
}

/// The figure parts another agent builds (sleeves, gloves): object, kind, and for a sleeve its radius.
#[derive(Clone, Debug, PartialEq)]
pub struct FigurePart {
    pub obj: ObjId,
    /// `sleeve` (units/infantry/handkit.js sleeveGeo, scaled (r, length, r)) or `glove` (fpHand)
    pub kind: &'static str,
    pub r: f64,
    /// a glove: `fpHand({ side, gripR, trigger })`
    pub side: &'static str,
    pub grip_r: f64,
    pub trigger: bool,
    /// the material the JS draws it with (a sleeve: the flight suit's; a glove: figgeo.js figMaterial, not here)
    pub material: Option<String>,
}

#[derive(Clone, Debug)]
struct Collective {
    cl: ObjId,
    tw: ObjId,
    trig: ObjId,
    ll: ObjId,
}

#[derive(Clone, Debug)]
struct Leg {
    knee: Vector3,
    shin: ObjId,
    boot: ObjId,
    dx: f64,
}

/// `buildHueyCockpit()`'s result.
pub struct HueyCockpit {
    pub model: Model,
    /// the instrument panel group (`panel`)
    pub panel: ObjId,
    pub sight: HueySight,
    pub hits: Vec<HitBox>,
    pub canvases: Vec<Canvas>,
    pub gauges: Vec<Gauge>,
    pub figure_parts: Vec<FigurePart>,
    /// the damped needle values
    pub v: Needles,
    /// the canvases the last update redrew (`needsUpdate`), in order
    pub redraws: Vec<String>,
    /// the lit caution captions as drawn (bit i = [`CAPTIONS`] i); -1 before the first draw
    pub caution_key: i64,
    /// lamps: fire, rpm, mc, rpm2 (INLET FILTER), lock (RADAR), msl (SAM), las (hidden)
    pub lamps: Vec<(&'static str, Lamp)>,
    pub hover_markers: [ObjId; 2],
    cyclics: Vec<(ObjId, ObjId)>,
    collectives: Vec<Collective>,
    pedal_sets: Vec<[ObjId; 2]>,
    legs: Vec<Leg>,
    fore_r: ObjId,
    fore_l: ObjId,
    sw: Vec<(&'static str, ObjId, f64)>,
    push: Vec<(&'static str, ObjId, f64)>,
    pt: Vec<(&'static str, f64)>,
    slot: usize,
    pub(crate) ped_pw: Option<bool>,
    lamp_test: f64,
    cm_key: String,
    last_sw: Option<Switches>,
    /// the wall clock the panel clock shows (`new Date()`): hours (0..23), minutes, seconds, local time; the caller
    /// sets it before each update (the clock gauge keeps the hands of the update that redrew it)
    pub clock: [f64; 3],
    /// the radar warning picture (`S.rwr.threats`) the scope draws: the caller sets it before each update
    pub rwr_threats: Vec<RwrThreat>,
    // what each redrawn canvas was last drawn with (crate::hueydraw draws from these)
    pub(crate) faces: std::sync::OnceLock<Vec<Option<std::sync::Arc<ngc_canvas::Tape>>>>,
    pub(crate) drawn_dials: Vec<Option<Dial>>,
    pub(crate) compass_hdg: Option<f64>,
    pub(crate) rwr_drawn: Option<RwrDraw>,
    pub(crate) cm_drawn: (bool, Option<Dispenser>),
    /// the pedestal faces' lengths (m): the pedestal canvases are 2000 px a metre
    pub(crate) la: f64,
    pub(crate) lb: f64,
}

// ------------------------------------------------------------------------------------------------ the build

struct B {
    m: Model,
    g: ObjId,
    hit_m: String,
    hits: Vec<HitBox>,
    canvases: Vec<Canvas>,
    sw: Vec<(&'static str, ObjId, f64)>,
    push: Vec<(&'static str, ObjId, f64)>,
    figs: Vec<FigurePart>,
}

impl B {
    /// `M(c)`: Lambert with half its colour as self-light (the cabin is lit through the greenhouse).
    fn mat(&mut self, c: u32) -> String {
        let col = Color::from_hex(c as f64);
        self.m.add_material(Material {
            kind: MaterialKind::Lambert,
            color: col,
            emissive: col.multiply_scalar(0.5),
            ..Material::default()
        })
    }

    /// `lit(c)`: unlit, not tone mapped.
    fn lit(&mut self, c: u32) -> String {
        self.m.add_material(Material {
            kind: MaterialKind::Basic,
            color: Color::from_hex(c as f64),
            tone_mapped: false,
            ..Material::default()
        })
    }

    /// An unlit canvas face (`new THREE.MeshBasicMaterial({ map, toneMapped: false })`).
    fn basic_map(&mut self, tex: &str) -> String {
        self.m.add_material(Material {
            kind: MaterialKind::Basic,
            map: Some(tex.to_string()),
            tone_mapped: false,
            ..Material::default()
        })
    }

    /// `canvasMat(t, k = 0.6)`: Lambert with the canvas as colour and as glow.
    fn canvas_mat(&mut self, tex: &str, k: f64) -> String {
        self.m.add_material(Material {
            kind: MaterialKind::Lambert,
            map: Some(tex.to_string()),
            emissive: Color::from_hex(0xffffff as f64),
            emissive_map: Some(tex.to_string()),
            emissive_intensity: k,
            ..Material::default()
        })
    }

    /// `canvasTex(w, h)`: a canvas face the renderer draws, by name.
    fn canvas(&mut self, name: &str, w: f64, h: f64) -> String {
        let name = format!("hueycockpit.{name}");
        self.canvases.push(Canvas { name: name.clone(), width: w as u32, height: h as u32, srgb: true });
        name
    }

    fn mesh(&mut self, p: ObjId, geo: BufferGeometry, mat: &str, pos: [f64; 3], rot: [f64; 3]) -> ObjId {
        let o = self.m.add_mesh(p, "", geo, mat);
        self.m.graph[o].position = v3(pos[0], pos[1], pos[2]);
        if rot != [0.0, 0.0, 0.0] {
            self.m.graph[o].set_rotation(Euler::xyz(rot[0], rot[1], rot[2]));
        }
        o
    }

    fn group(&mut self, p: ObjId, pos: [f64; 3]) -> ObjId {
        let o = self.m.add_group(p, "");
        self.m.graph[o].position = v3(pos[0], pos[1], pos[2]);
        o
    }

    /// `box(w, h, d, m, x, y, z, p, rx, ry, rz)`: hi-fi, a rounded box (no knife edges).
    #[allow(clippy::too_many_arguments)]
    fn bx(&mut self, w: f64, hh: f64, d: f64, mat: &str, x: f64, y: f64, z: f64, p: ObjId, r: [f64; 3]) -> ObjId {
        let geo = rbox(w, hh, d, m::min(0.012, 0.3 * m::min(m::min(w, hh), d)), 2);
        self.mesh(p, geo, mat, [x, y, z], r)
    }

    /// `cyl(r0, r1, h, m, x, y, z, p, rx, rz, seg = 8)`: hi-fi, twice the segments (16 at least).
    #[allow(clippy::too_many_arguments)]
    fn cyl(
        &mut self,
        r0: f64,
        r1: f64,
        hh: f64,
        mat: &str,
        x: f64,
        y: f64,
        z: f64,
        p: ObjId,
        rx: f64,
        rz: f64,
        seg: f64,
    ) -> ObjId {
        let geo = cylinder_geometry(r0, r1, hh, m::max(16.0, seg * 2.0));
        self.mesh(p, geo, mat, [x, y, z], [rx, 0.0, rz])
    }

    /// `plane(w, h, mat, x, y, z, p)`.
    #[allow(clippy::too_many_arguments)]
    fn plane(&mut self, w: f64, hh: f64, mat: &str, x: f64, y: f64, z: f64, p: ObjId) -> ObjId {
        self.mesh(p, plane_geometry(w, hh, 1.0, 1.0), mat, [x, y, z], [0.0, 0.0, 0.0])
    }

    /// `tube(pts, r, m = frameM, p = g)`: a centripetal Catmull-Rom tube, 4 segments per point, 6 round.
    fn tube(&mut self, pts: &[Vector3], r: f64, mat: &str, p: ObjId) -> ObjId {
        let seg = m::max(4.0, pts.len() as f64 * 4.0) as usize;
        self.mesh(p, h::tube_v(pts, r, seg, 6, false), mat, [0.0, 0.0, 0.0], [0.0, 0.0, 0.0])
    }

    /// `wallGeo(pts)` + `wall(x, pts, m)`: a flat polygon in the y-z plane at x (pts as [z, y]); the material
    /// becomes double sided.
    fn wall(&mut self, x: f64, pts: &[[f64; 2]], mat: &str) -> ObjId {
        let sh = Shape::from_points(&pts.iter().map(|&[z, y]| Vector2::new(-z, y)).collect::<Vec<_>>());
        let mut geo = shape_geometry(&sh, 12);
        geo.rotate_y(PI / 2.0);
        let o = self.mesh(self.g, geo, mat, [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
        self.m.material_mut(mat).unwrap().side = Side::Double;
        self.m.graph[o].position.x = x;
        o
    }

    /// `hit(id, w, h, d, x, y, z, p, label)`.
    #[allow(clippy::too_many_arguments)]
    fn hit(&mut self, id: &'static str, s: [f64; 3], x: f64, y: f64, z: f64, p: ObjId, label: &'static str) -> ObjId {
        let hm = self.hit_m.clone();
        let o = self.mesh(p, box_geometry(s[0], s[1], s[2]), &hm, [x, y, z], [0.0, 0.0, 0.0]);
        self.hits.push(HitBox { obj: o, id, label, size: s });
        o
    }

    /// `toggle(id, p, x, y, label, { sign, guard, dummy, on })`: a bat on a panel (local z out of the face); on =
    /// tipped toward local +y (sign -1 flips it). A dummy is set once and has no hit box.
    #[allow(clippy::too_many_arguments)]
    fn toggle(
        &mut self,
        id: &'static str,
        p: ObjId,
        x: f64,
        y: f64,
        label: &'static str,
        guard: bool,
        dummy: bool,
        on: bool,
        mats: &Mats,
    ) -> ObjId {
        let sign = 1.0;
        self.cyl(0.009, 0.009, 0.006, &mats.metal, x, y, 0.003, p, PI / 2.0, 0.0, 8.0);
        let piv = self.group(p, [x, y, 0.005]);
        self.cyl(0.0035, 0.005, 0.03, &mats.bat, 0.0, 0.0, 0.015, piv, PI / 2.0, 0.0, 8.0);
        if guard {
            for s in [-1.0, 1.0] {
                self.bx(0.003, 0.024, 0.03, &mats.red, x + s * 0.013, y, 0.015, p, [0.0; 3]); // red guard cheeks
            }
        }
        if !dummy {
            self.hit(id, [0.05, 0.055, 0.05], x, y, 0.02, p, label);
            if let Some(e) = self.sw.iter_mut().find(|e| e.0 == id) {
                *e = (id, piv, sign);
            } else {
                self.sw.push((id, piv, sign));
            }
        } else {
            let mut e = self.m.graph[piv].rotation();
            e.x = -(if on { 0.5 } else { -0.5 }) * sign;
            self.m.graph[piv].set_rotation(e);
        }
        piv
    }

    /// `button(id, p, x, y, r, mat, label)`: a push button and its hit box.
    #[allow(clippy::too_many_arguments)]
    fn button(&mut self, id: &'static str, p: ObjId, x: f64, y: f64, r: f64, mat: &str, label: &'static str) -> ObjId {
        let b = self.cyl(r, r, 0.012, mat, x, y, 0.006, p, PI / 2.0, 0.0, 14.0);
        self.push.push((id, b, 0.006));
        self.hit(id, [r * 3.0, r * 3.0, 0.04], x, y, 0.015, p, label);
        b
    }

    /// `lamp(parent, w, h, x, y, z, text, on, off, ink)`: a caption lamp with its two faces (off drawn first).
    #[allow(clippy::too_many_arguments)]
    fn lamp(&mut self, key: &'static str, p: ObjId, w: f64, hh: f64, x: f64, y: f64, z: f64) -> Lamp {
        let (cw, ch) = (m::round(w * 2400.0), m::round(hh * 2400.0));
        let off = self.canvas(&format!("lamp.{key}.off"), cw, ch);
        let on = self.canvas(&format!("lamp.{key}.on"), cw, ch);
        let mat = self.basic_map(&off);
        let o = self.plane(w, hh, &mat, x, y, z, p);
        Lamp { obj: o, material: mat, on_tex: on, off_tex: off, on: false }
    }

    /// `limb(a, b, r, m)`: a flight-suit sleeve between two points (the mesh is another agent's: an empty object
    /// here with the JS transform).
    fn limb(&mut self, a: Vector3, b: Vector3, r: f64, suit: &str) -> ObjId {
        let o = self.m.add_group(self.g, "");
        let material = Some(suit.to_string());
        self.figs.push(FigurePart { obj: o, kind: "sleeve", r, side: "", grip_r: 0.0, trigger: false, material });
        set_limb(&mut self.m, o, r, a, b);
        o
    }
}

/// `setLimb(o, a, b)`: a limb (unit length along +y, radius 1) from a to b, scaled (r, L, r).
fn set_limb(m: &mut Model, o: ObjId, r: f64, a: Vector3, b: Vector3) {
    let v = b.sub(a);
    let l = v.length();
    m.graph[o].position = a.add_scaled_vector(v, 0.5);
    m.graph[o].set_quaternion(Quaternion::from_unit_vectors(v3(0.0, 1.0, 0.0), v.multiply_scalar(1.0 / l)));
    m.graph[o].scale = v3(r, l, r);
}

/// The materials made at the top of `buildHueyCockpit` that the helpers use.
struct Mats {
    metal: String,
    red: String,
    bat: String,
}

/// `PT.items.find(i => i.id === id)`.
fn panel_item(id: &str) -> &'static PanelItem {
    PANEL_ITEMS.iter().find(|i| i.id == Some(id)).expect("panel item")
}

/// `buildHueyCockpit()`: the hi-fi cockpit (`HF = RKS && !classic`, the game's default; FIG on: sleeves and gloves).
pub fn build_huey_cockpit() -> HueyCockpit {
    let mut model = Model::new();
    let g = model.root;
    model.graph[g].visible = false;
    model.graph[g].name = "hueyCockpit".to_string();
    let mut b = B {
        m: model,
        g,
        hit_m: String::new(),
        hits: Vec::new(),
        canvases: Vec::new(),
        sw: Vec::new(),
        push: Vec::new(),
        figs: Vec::new(),
    };
    let z3 = [0.0; 3];
    // the palette (every M() is its own material, as in the JS)
    let black = b.mat(0x161718);
    let panel_m = b.mat(0x1d1f20);
    let glare_m = b.mat(0x101112);
    let _olive = b.mat(0x4a5236);
    let olive_d = b.mat(0x353b28);
    let _lining = b.mat(0x5c604c);
    let floor_m = b.mat(0x34372e);
    let _seat_m = b.mat(0x3a3e34);
    let _cushion = b.mat(0x2c3127);
    let _armour = b.mat(0x56603f);
    let metal = b.mat(0x7b8186);
    let _frame_m = b.mat(0x2c3029);
    let suit = b.mat(0x5b6340);
    let vest = b.mat(0x4a5233);
    let _glove = b.mat(0x5a4a3a);
    let boot_m = b.mat(0x141414);
    let red_m = b.mat(0xb81a10);
    let white_m = b.mat(0xd8d8d0);
    // hi-fi with the figure kit: the limbs are flight-suit sleeves (sleeveGeo: another agent's), seen from inside too
    b.m.material_mut(&suit).unwrap().side = Side::Double;
    // glass and green tint (the classic cockpit's panes; the hi-fi airframe provides the glazing)
    for (c, o) in [(0xb8dcff, 0.06), (0x3fae5a, 0.26)] {
        b.m.add_material(Material {
            kind: MaterialKind::Basic,
            color: Color::from_hex(c as f64),
            transparent: true,
            opacity: o,
            depth_write: false,
            side: Side::Double,
            ..Material::default()
        });
    }

    // cockpit floor up to the cabin floor (hueyhifi.js, from z -1.62)
    b.bx(2.2, 0.03, 1.04, &floor_m, 0.0, FL - 0.016, -2.14, g, z3);
    // fire extinguisher bottle on the floor at the aft end of the pedestal
    b.cyl(0.055, 0.055, 0.34, &red_m, 0.0, FL + 0.17, -1.28, g, 0.0, 0.0, 8.0);
    b.cyl(0.02, 0.02, 0.06, &metal, 0.0, FL + 0.37, -1.28, g, 0.0, 0.0, 8.0);
    // the glare shield's own strip is the classic cockpit's (hi-fi: the hood over the panel); its material is made
    // double sided all the same
    b.m.material_mut(&glare_m).unwrap().side = Side::Double;
    // standby magnetic compass (fig. 2-4 item 27, on a bracket at the panel's right edge)
    let cmp = [0.63, -0.43, -2.6];
    b.bx(0.075, 0.06, 0.06, &black, cmp[0], cmp[1], cmp[2], g, z3);
    let compass = b.canvas("compass", 160.0, 64.0);
    {
        let lm = b.lit(0xffffff);
        b.m.material_mut(&lm).unwrap().map = Some(compass.clone());
        b.plane(0.05, 0.02, &lm, cmp[0], cmp[1], cmp[2] + 0.031, g);
    }

    // ---- instrument panel: x right, y up the face, z toward the crew; tilted back
    let pg = b.group(g, [0.0, -0.397, -2.653]);
    b.m.graph[pg].set_rotation(Euler::xyz(-0.25, 0.0, 0.0));
    // the traced panel table (fig. 2-4): panel millimetres -> metres
    let pto = &PANEL_OUTLINE;
    let med = |k: usize, i: usize| {
        let mut v = Vec::new();
        let lo = i.saturating_sub(2);
        let hi = (i + 2).min(pto.len() - 1);
        for o in &pto[lo..=hi] {
            v.push(if k == 0 { o.shield_top } else { o.bottom });
        }
        v.sort_by(|p, q| p.partial_cmp(q).unwrap());
        v[v.len() >> 1]
    };
    // (x, top, bot, sh) per column: the glare shield's traced top edge less its 60 mm depth, the bottom edge
    let face_cols: Vec<[f64; 4]> = (0..pto.len())
        .map(|i| [pto[i].x / 1000.0, (med(0, i) - 60.0) / 1000.0, med(1, i) / 1000.0, med(0, i) / 1000.0])
        .collect();
    let fc: Vec<[f64; 4]> = face_cols.iter().copied().filter(|c| c[0] >= -0.468 && c[0] <= 0.452).collect();
    let mut panel_out: Vec<[f64; 2]> = fc.iter().map(|c| [c[0], c[1]]).collect();
    panel_out.extend(fc.iter().rev().map(|c| [c[0], m::min(c[2], c[1] - 0.05)]));
    {
        // the glare shield hood: its traced top edge over the face's top, back to the windscreen
        let sc: Vec<[f64; 4]> = face_cols.iter().copied().filter(|c| c[0] >= -0.5 && c[0] <= 0.49).collect();
        let mut pts: Vec<Vector2> = sc.iter().map(|c| Vector2::new(c[0], c[3])).collect();
        pts.extend(sc.iter().rev().map(|c| Vector2::new(c[0], m::max(c[1] - 0.005, c[3] - 0.075))));
        let lip = Shape::from_points(&pts);
        let mut geo = extrude_geometry(
            &[&lip],
            &ExtrudeOptions {
                depth: 0.36,
                bevel_enabled: true,
                bevel_thickness: 0.01,
                bevel_size: Some(0.01),
                bevel_segments: 2,
                ..ExtrudeOptions::default()
            },
        );
        geo.translate(0.0, 0.0, -0.33);
        b.mesh(pg, geo, &glare_m, z3, z3);
    }
    // gauge layout (panel coords, diameter), the hi-fi one from the traced items (the dial inside a 6 mm bezel)
    let mut gl: Vec<(&'static str, [f64; 3])> = vec![
        ("asi", [0.40, 0.14, 0.115]),
        ("adi", [0.555, 0.14, 0.13]),
        ("alt", [0.71, 0.14, 0.115]),
        ("rmi", [0.40, 0.005, 0.105]),
        ("ts", [0.555, 0.005, 0.095]),
        ("vsi", [0.71, 0.005, 0.105]),
        ("cdi", [0.40, -0.125, 0.095]),
        ("ralt", [0.555, -0.125, 0.09]),
        ("clk", [0.71, -0.125, 0.075]),
        ("egt", [-0.155, 0.15, 0.1]),
        ("n1", [-0.03, 0.15, 0.1]),
        ("tq", [0.1, 0.15, 0.11]),
        ("tach", [0.235, 0.145, 0.12]),
        ("xop", [-0.16, 0.025, 0.08]),
        ("xot", [-0.07, 0.025, 0.08]),
        ("eop", [0.02, 0.025, 0.08]),
        ("eot", [0.11, 0.025, 0.08]),
        ("fp", [0.2, 0.025, 0.08]),
        ("dcv", [-0.16, -0.085, 0.08]),
        ("load", [-0.07, -0.085, 0.08]),
        ("sload", [0.02, -0.085, 0.08]),
        ("acv", [0.11, -0.085, 0.08]),
        ("fuel", [0.235, -0.09, 0.1]),
        ("asi2", [-0.71, 0.14, 0.115]),
        ("adi2", [-0.555, 0.14, 0.13]),
        ("alt2", [-0.40, 0.14, 0.115]),
        ("rmi2", [-0.71, 0.005, 0.105]),
        ("ts2", [-0.555, 0.005, 0.095]),
        ("vsi2", [-0.40, 0.005, 0.105]),
        ("cdi2", [-0.71, -0.125, 0.095]),
        ("clk2", [-0.40, -0.125, 0.075]),
    ];
    for it in PANEL_ITEMS.iter() {
        if let Some(id) = it.id
            && let Some(e) = gl.iter_mut().find(|e| e.0 == id)
        {
            e.1 = [it.x / 1000.0, it.y / 1000.0, m::min(it.w, it.h) / 1000.0 - 0.012];
        }
    }
    // fig. 2-4: the copilot has no turn and slip, course indicator or clock
    gl.retain(|e| !matches!(e.0, "ts2" | "cdi2" | "clk2"));
    let gl_of = |gl: &[(&'static str, [f64; 3])], k: &str| gl.iter().find(|e| e.0 == k).map(|e| e.1);
    {
        // the panel face: the traced outline with a bezel hole per instrument (round; the turn and slip square)
        let mut sh = Shape::from_points(&panel_out.iter().map(|&[x, y]| Vector2::new(x, y)).collect::<Vec<_>>());
        for &(k, [x, y, d]) in &gl {
            let r = d / 2.0 + 0.004;
            let mut hp = Path::new();
            if k == "ts" {
                hp.move_to(x - r, y - r);
                hp.line_to(x + r, y - r);
                hp.line_to(x + r, y + r);
                hp.line_to(x - r, y + r);
                hp.close_path();
            } else {
                hp.absarc(x, y, r, 0.0, PI * 2.0, true);
            }
            sh.holes.push(hp);
        }
        let mut geo = extrude_geometry(
            &[&sh],
            &ExtrudeOptions {
                depth: 0.03,
                bevel_enabled: true,
                bevel_thickness: 0.004,
                bevel_size: Some(0.004),
                bevel_segments: 1,
                curve_segments: 10,
                ..ExtrudeOptions::default()
            },
        );
        geo.translate(0.0, 0.0, -0.034);
        b.mesh(pg, geo, &panel_m, z3, z3);
        // the instrument cases' dark back
        let back = Shape::from_points(&panel_out.iter().map(|&[x, y]| Vector2::new(x, y)).collect::<Vec<_>>());
        let mut geo = shape_geometry(&back, 12);
        geo.translate(0.0, 0.0, -0.03);
        let dark = b.mat(0x0c0d0e);
        b.mesh(pg, geo, &dark, z3, z3);
    }
    // the panel art (decals in their fig. 2-4 places: operating limits, cargo and engine caution, compass card...)
    let art = b.canvas("panelArt", 1920.0, 700.0);
    {
        let am = b.m.add_material(Material {
            kind: MaterialKind::Lambert,
            map: Some(art.clone()),
            emissive: Color::from_hex(0xffffff as f64),
            emissive_map: Some(art.clone()),
            emissive_intensity: 0.55,
            alpha_test: 0.5,
            ..Material::default()
        });
        b.plane(1.92, 0.7, &am, 0.0, -0.08, 0.001, pg);
    }
    let ring_m = b.mat(0x2a2c2e);

    // ---- lamps
    let pm = |id: &str| {
        let it = panel_item(id);
        [it.x / 1000.0, it.y / 1000.0]
    };
    let (lp_fire, lp_rpm, lp_mc, lp_rpm2, lp_fire_btn, lp_rwr) =
        (pm("L7"), pm("L5"), pm("L4"), pm("L3"), pm("L6"), [0.535, 0.05]);
    let lamp_fire = b.lamp("fire", pg, 0.05, 0.026, lp_fire[0], lp_fire[1], 0.005);
    let lamp_rpm = b.lamp("rpm", pg, 0.05, 0.026, lp_rpm[0], lp_rpm[1], 0.005);
    let lamp_mc = b.lamp("mc", pg, 0.065, 0.026, lp_mc[0], lp_mc[1], 0.005);
    let mut lamps = vec![("fire", lamp_fire), ("rpm", lamp_rpm), ("mc", lamp_mc)];
    // hi-fi: item 3, the engine inlet filter clogged light, driven like the RPM light
    lamps.push(("rpm2", b.lamp("rpm2", pg, 0.05, 0.026, lp_rpm2[0], lp_rpm2[1], 0.005)));
    // the AN/APR-39 radar warning scope on a small add-on panel outboard of the pilot's flight group
    let rwr_t = b.canvas("rwr", 192.0, 192.0);
    let [rx, ry] = lp_rwr;
    b.bx(0.13, 0.42, 0.03, &panel_m, rx, ry - 0.11, -0.02, pg, z3);
    {
        let sm = b.basic_map(&rwr_t);
        b.mesh(pg, circle_geometry(0.05, 32.0, 0.0, TAU), &sm, [rx, ry, 0.004], z3);
        b.mesh(pg, ring_geometry(0.05, 0.057, 32.0, 1.0, 0.0, TAU), &ring_m, [rx, ry, 0.006], z3);
    }
    lamps.push(("lock", b.lamp("lock", pg, 0.075, 0.024, rx, ry - 0.078, 0.005)));
    lamps.push(("msl", b.lamp("msl", pg, 0.075, 0.024, rx, ry - 0.106, 0.005)));
    let las = b.lamp("las", pg, 0.075, 0.024, rx, ry - 0.134, 0.005);
    b.m.graph[las.obj].visible = false; // no laser warning in 1980: kept dark for the game's LANCE events
    lamps.push(("las", las));
    // the M130 dispenser control (fit option)
    let cm_t = b.canvas("m130", 240.0, 150.0);
    {
        let cmm = b.basic_map(&cm_t);
        b.plane(0.088, 0.055, &cmm, rx, ry - 0.26, 0.004, pg);
    }

    // ---- switches and hit boxes
    b.hit_m = b.m.add_material(Material { kind: MaterialKind::Basic, visible: false, ..Material::default() });
    let bat_m = b.mat(0xd6d6ce);
    let mats = Mats { metal: metal.clone(), red: red_m.clone(), bat: bat_m.clone() };
    // panel top: the FIRE EXT push button
    b.button("fire", pg, lp_fire_btn[0], lp_fire_btn[1], 0.011, &red_m, "FIRE EXTINGUISHER  -  PUSH");
    {
        // the APR-39 control head under the lamps: PWR and DSCRM toggles, BRIL and AUDIO knobs, legends
        for (x, t) in [(-0.03, "PWR"), (0.03, "DSCRM")] {
            let id = if t == "PWR" { "aprPWR" } else { "aprDSCRM" };
            b.toggle(id, pg, rx + x, ry - 0.15, "", false, true, t == "PWR", &mats);
        }
        for x in [-0.03, 0.03] {
            b.cyl(0.011, 0.012, 0.012, &black, rx + x, ry - 0.215, 0.006, pg, PI / 2.0, 0.0, 16.0);
        }
        let lt = b.canvas("apr39Legend", 240.0, 120.0);
        let ltm = b.basic_map(&lt);
        b.plane(0.11, 0.055, &ltm, rx, ry - 0.183, 0.0035, pg);
    }
    b.hit("mc", [0.075, 0.036, 0.03], lp_mc[0], lp_mc[1], 0.01, pg, "MASTER CAUTION RESET");
    // hover marker: a thin yellow frame on whatever the crosshair is over (one per hit box of the id)
    let mut hovs = [g; 2];
    for hv in hovs.iter_mut() {
        let lm = b.m.add_material(Material {
            kind: MaterialKind::Line,
            color: Color::from_hex(0xffd040 as f64),
            depth_test: false,
            transparent: true,
            ..Material::default()
        });
        let o = b.mesh(g, edges_geometry(&box_geometry(1.0, 1.0, 1.0), 1.0), &lm, z3, z3);
        b.m.scene.meshes.get_mut(&o).unwrap().render_order = 9.0;
        b.m.graph[o].visible = false;
        b.m.graph[o].matrix_auto_update = false;
        *hv = o;
    }

    // ---- pedestal: face A slopes from the panel bottom down / aft (caution, ENGINE, MISC), B nearly flat (radios);
    // a face group: x right, y forward along the face, z up out of it
    let face = |b: &mut B, y0: f64, z0: f64, y1: f64, z1: f64| {
        let l = m::hypot2(y1 - y0, z1 - z0);
        let s = m::atan2(y0 - y1, z1 - z0);
        let o = b.group(g, [0.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0]);
        b.m.graph[o].set_rotation(Euler::xyz(-PI / 2.0 + s, 0.0, 0.0));
        (o, l)
    };
    let (pa, la) = face(&mut b, -0.66, -2.59, -0.83, -2.02);
    let (pb, lb) = face(&mut b, -0.83, -2.02, -0.87, -1.4);
    for s in [-1.0, 1.0] {
        b.wall(s * 0.17, &[[-2.6, -0.65], [-2.02, -0.83], [-1.4, -0.87], [-1.4, FL], [-2.6, FL]], &panel_m);
    }
    b.bx(0.34, 0.18, 0.02, &panel_m, 0.0, -0.96, -1.4, g, z3);
    let ped_a = b.canvas("pedestalA", 680.0, m::round(la * 2000.0));
    let ped_b = b.canvas("pedestalB", 680.0, m::round(lb * 2000.0));
    {
        let ma = b.canvas_mat(&ped_a, 0.55);
        b.plane(0.34, la, &ma, 0.0, 0.0, 0.001, pa);
        let mb = b.canvas_mat(&ped_b, 0.55);
        b.plane(0.34, lb, &mb, 0.0, 0.0, 0.001, pb);
    }
    // caution panel captions (own canvas, redrawn when the lit set changes)
    let caut_t = b.canvas("caution", 480.0, 320.0);
    {
        let cm = b.basic_map(&caut_t);
        b.plane(0.235, 0.155, &cm, -0.042, 0.175, 0.003, pa);
    }
    // the ENGINE and MISC panels laid out as TM -10 fig. 2-6
    b.toggle("mc", pa, 0.125, 0.22, "MASTER CAUTION RESET", false, false, false, &mats);
    b.toggle("lowrpm", pa, -0.11, 0.03, "LOW RPM AUDIO", false, false, false, &mats);
    b.toggle("engine", pa, 0.0, 0.03, "MAIN FUEL", true, false, false, &mats);
    b.toggle("auxL", pa, -0.13, -0.05, "", false, true, true, &mats);
    b.toggle("auxR", pa, -0.075, -0.05, "", false, true, true, &mats);
    b.toggle("deice", pa, 0.0, -0.05, "", false, true, false, &mats);
    b.toggle("gov", pa, 0.11, -0.05, "GOVERNOR  AUTO / EMER", true, false, false, &mats);
    b.toggle("trim", pa, -0.04, -0.18, "FORCE TRIM", false, false, false, &mats);
    b.toggle("hyd", pa, 0.05, -0.18, "HYD CONTROL", false, false, false, &mats);
    b.toggle("sas", pa, 0.13, -0.18, "STABILITY ASSIST  (GAME AID)", false, false, false, &mats);
    b.cyl(0.016, 0.016, 0.012, &black, -0.125, -0.18, 0.006, pa, PI / 2.0, 0.0, 16.0); // CHIP DET rotary selector
    for x in [-0.12, -0.06, 0.0, 0.06, 0.12] {
        for y in [0.27, 0.16, 0.06, -0.05, -0.15, -0.25] {
            if (x * 100.0 + y * 10.0) % 3.0 > 1.0 {
                b.cyl(0.008, 0.009, 0.012, &black, x, y, 0.006, pb, PI / 2.0, 0.0, 10.0); // radio knobs
            }
        }
    }
    {
        let blue = b.mat(0x2a62c8);
        b.button("radio", pb, 0.12, 0.13, 0.011, &blue, "LOGISTICS  -  RADIO CALL (FUEL DROP / FIELD REPAIR)");
    }

    // ---- overhead console (fig. 2-5 sheet 3): it hangs from the roof between the greenhouse windows; the DC breaker
    // panel forward, the switch panels aft, all on the downward face
    let (ohw, ohl, ohz1) = (0.332, 0.4287, -1.40);
    let ohz0 = ohz1 - ohl;
    let cbl = 0.46;
    let cbz0 = ohz0 - cbl;
    let ohy = 0.33;
    {
        let pts = [[-0.215, RF], [0.215, RF], [ohw / 2.0 + 0.012, ohy], [-ohw / 2.0 - 0.012, ohy]];
        let l = ohz1 - cbz0;
        let sh = Shape::from_points(&pts.iter().map(|&[x, y]| Vector2::new(x, y)).collect::<Vec<_>>());
        let mut geo =
            extrude_geometry(&[&sh], &ExtrudeOptions { depth: l, bevel_enabled: false, ..ExtrudeOptions::default() });
        geo.translate(0.0, 0.0, cbz0);
        b.mesh(g, geo, &panel_m, z3, z3);
        let rail = b.mat(0x2e3134);
        b.bx(0.012, 0.012, l, &rail, 0.0, ohy - 0.004, (ohz1 + cbz0) / 2.0, g, z3); // the centre Dzus rail
        for s in [-1.0, 1.0] {
            let rail = b.mat(0x2e3134);
            b.bx(0.012, 0.012, l, &rail, s * (ohw / 2.0 + 0.006), ohy - 0.004, (ohz1 + cbz0) / 2.0, g, z3);
        }
        // cockpit (map) lights beside the console's forward end, the free air temperature indicator at the aft end
        for s in [-1.0, 1.0] {
            b.cyl(0.016, 0.014, 0.05, &black, s * 0.36, RF - 0.03, -2.22, g, 0.6 * s, 0.0, 10.0);
            let lm = b.lit(0xfff4d8);
            b.cyl(0.017, 0.017, 0.004, &lm, s * 0.36, RF - 0.055, -2.228, g, 0.6 * s, 0.0, 10.0);
        }
        b.cyl(0.006, 0.006, 0.07, &metal, 0.0, ohy - 0.03, ohz1 - 0.02, g, 0.0, 0.0, 8.0);
        b.cyl(0.012, 0.012, 0.012, &black, 0.0, ohy - 0.07, ohz1 - 0.02, g, 0.0, 0.0, 10.0);
    }
    // the switch section's downward face: local x right, local y aft (lettering up), z down (toward the crew)
    let ob = b.group(g, [0.0, ohy - 0.002, (ohz0 + ohz1) / 2.0]);
    let ob_q = Quaternion::from_rotation_matrix(&Matrix4::make_basis(
        v3(1.0, 0.0, 0.0),
        v3(0.0, 0.0, 1.0),
        v3(0.0, -1.0, 0.0),
    ));
    b.m.graph[ob].set_quaternion(ob_q);
    let oh_b = b.canvas("overhead", 1992.0, 2572.0);
    {
        let om = b.canvas_mat(&oh_b, 0.85);
        b.plane(ohw, ohl, &om, 0.0, 0.0, 0.0005, ob);
    }
    let ob_x = |x: f64| x / 1000.0;
    let ob_y = |y: f64| y / 1000.0 - ohl / 2.0;
    let knob = |b: &mut B, x: f64, y: f64, r: f64, hh: f64, mat: &str| {
        b.cyl(r, r * 0.92, hh, mat, x, y, hh / 2.0 + 0.001, ob, PI / 2.0, 0.0, 18.0);
    };
    for it in OVERHEAD_ITEMS.iter() {
        let (x, y, r) = (ob_x(it.x), ob_y(it.y), it.w / 2000.0);
        match it.kind {
            "toggle" => {
                let live = match it.id {
                    "bat" => Some("BATTERY"),
                    "gen" => Some("MAIN GENERATOR"),
                    "inv" => Some("INVERTER  MAIN / OFF"),
                    _ => None,
                };
                let id: &'static str = it.id;
                match live {
                    Some(l) => b.toggle(id, ob, x, y, l, false, false, false, &mats),
                    None => {
                        let on = matches!(it.id, "stgen" | "noness" | "posFlash");
                        b.toggle(id, ob, x, y, "", false, true, on, &mats)
                    }
                };
            }
            "rheostat" => {
                knob(&mut b, x, y, 0.0105, 0.016, &black);
                b.bx(0.003, 0.009, 0.004, &white_m, x, y + 0.004, 0.017, ob, z3);
            }
            "rotary" => {
                let km = b.mat(0x2a2c2e);
                knob(&mut b, x, y, m::min(0.014, r * 0.55), 0.014, &km);
                let pm = b.mat(0x3a3c3e);
                b.bx(0.006, m::min(0.03, r * 1.2), 0.005, &pm, x, y, 0.017, ob, z3);
            }
            "guard" => {
                let gm = b.mat(0x9b1c14);
                b.bx(it.w / 1000.0 + 0.004, it.h / 1000.0 + 0.004, 0.018, &gm, x, y, 0.008, ob, z3);
                let gm = b.mat(0x1d1f20);
                b.bx(it.w / 1000.0 - 0.004, it.h / 1000.0 - 0.004, 0.02, &gm, x, y, 0.008, ob, z3);
                b.toggle("gen", ob, x, y - 0.006, "MAIN GENERATOR", false, false, false, &mats);
            }
            k => unreachable!("overhead item kind {k}"),
        }
    }
    // the DC circuit breaker panel forward of the switch panels (fig. 2-8); breakers as one instanced draw
    let cbx = 0.332;
    let cb_t = b.canvas("breakers", 1328.0, 1840.0);
    let cbf = b.group(g, [0.0, ohy - 0.002, cbz0 + cbl / 2.0]);
    b.m.graph[cbf].set_quaternion(ob_q);
    {
        let cm = b.canvas_mat(&cb_t, 0.8);
        b.plane(cbx, cbl, &cm, 0.0, 0.0, 0.0005, cbf);
    }
    // the breakers' places on the face (metres), as the art lays them out (4 px per mm)
    let mut cbrows: Vec<[f64; 2]> = Vec::new();
    let mut cb_at = |x: f64, y: f64| cbrows.push([x / 1000.0 - cbx / 2.0, cbl / 2.0 - y / 1000.0]);
    for r in 0..3 {
        for i in 0..19 {
            cb_at(14.0 + i as f64 * 16.6, 24.0 + r as f64 * 58.0);
        }
    }
    for i in 0..6 {
        cb_at(16.0 + i as f64 * 18.0, 232.0);
    }
    for i in 0..7 {
        cb_at(138.0 + i as f64 * 19.0, 232.0);
    }
    for i in 0..3 {
        cb_at(286.0 + i as f64 * 15.0, 232.0);
    }
    {
        let cb = b.mesh(cbf, cylinder_geometry(0.0045, 0.0052, 0.012, 10.0), &black, z3, z3);
        let q = Quaternion::from_axis_angle(v3(1.0, 0.0, 0.0), PI / 2.0);
        let ms = cbrows.iter().map(|&[x, y]| Matrix4::compose(v3(x, y, 0.007), q, v3(1.0, 1.0, 1.0))).collect();
        b.m.instances.push((cb, ms));
    }

    // ---- seats (TM 55-1520-210-10 fig. 2-3, para 2-10b: the armoured pilot / copilot seat)
    let armour_m = b.mat(0x4f5740);
    let armour_d = b.mat(0x3d4433);
    let cushion_m = b.mat(0x4a5038);
    let belt_m = b.mat(0x6a6a50);
    let buckle_m = b.mat(0x8a8d86);
    let seat_profile = |b: &mut B, pts: &[[f64; 2]], depth: f64, mat: &str, p: ObjId| {
        let sh = Shape::from_points(&pts.iter().map(|&[a, c]| Vector2::new(a, c)).collect::<Vec<_>>());
        let geo = extrude_geometry(
            &[&sh],
            &ExtrudeOptions {
                depth,
                bevel_enabled: true,
                bevel_thickness: 0.006,
                bevel_size: Some(0.006),
                bevel_segments: 2,
                ..ExtrudeOptions::default()
            },
        );
        b.mesh(p, geo, mat, z3, z3)
    };
    for s in [-1.0, 1.0] {
        let x = s * 0.55;
        let seat = b.group(g, [x, -0.66, -1.86]); // origin: the pan's top centre
        // pan: armoured bucket with side walls, the cushion inside, a rounded front lip
        b.bx(0.50, 0.05, 0.48, &armour_m, 0.0, -0.025, 0.0, seat, z3);
        for sx in [-1.0, 1.0] {
            b.bx(0.03, 0.09, 0.44, &armour_m, sx * 0.235, 0.02, 0.0, seat, z3);
        }
        b.bx(0.44, 0.065, 0.42, &cushion_m, 0.0, 0.03, 0.0, seat, z3);
        b.bx(0.44, 0.03, 0.06, &cushion_m, 0.0, 0.03, -0.23, seat, z3);
        // back: the bucket shell and its cushion, leaning 6 deg aft
        let back = b.group(seat, [0.0, 0.0, 0.22]);
        b.m.graph[back].set_rotation(Euler::xyz(-0.105, 0.0, 0.0));
        let shell = seat_profile(
            &mut b,
            &[
                [-0.25, 0.0],
                [0.25, 0.0],
                [0.25, 0.42],
                [0.22, 0.56],
                [0.17, 0.68],
                [0.1, 0.72],
                [-0.1, 0.72],
                [-0.17, 0.68],
                [-0.22, 0.56],
                [-0.25, 0.42],
            ],
            0.05,
            &armour_m,
            back,
        );
        b.m.graph[shell].position.z = 0.0;
        let pad = seat_profile(
            &mut b,
            &[
                [-0.21, 0.04],
                [0.21, 0.04],
                [0.21, 0.4],
                [0.18, 0.52],
                [0.13, 0.62],
                [-0.13, 0.62],
                [-0.18, 0.52],
                [-0.21, 0.4],
            ],
            0.04,
            &cushion_m,
            back,
        );
        b.m.graph[pad].position.z = -0.04;
        b.bx(0.12, 0.05, 0.08, &black, 0.0, 0.66, 0.06, back, z3); // inertia reel housing
        for sx in [-1.0, 1.0] {
            b.bx(0.03, 0.26, 0.04, &armour_d, sx * 0.235, 0.14, 0.03, back, z3); // hip armour
        }
        // outboard sliding armour plate (in the z-y plane: shape x = -z), a low plate inboard
        let wing = seat_profile(
            &mut b,
            &[[0.24, 0.0], [-0.2, 0.0], [-0.2, 0.74], [0.0, 0.74], [0.2, 0.52], [0.24, 0.42]],
            0.028,
            &armour_m,
            seat,
        );
        b.m.graph[wing].set_rotation(Euler::xyz(0.0, PI / 2.0, 0.0));
        b.m.graph[wing].position = v3(if s > 0.0 { 0.265 } else { -0.293 }, 0.0, 0.0);
        b.bx(0.02, 0.03, 0.4, &black, s * 0.278, 0.6, -0.02, seat, z3);
        b.bx(0.028, 0.28, 0.44, &armour_m, -s * 0.265, 0.14, 0.0, seat, z3);
        // belts: lap belt to the quick release, the shoulder straps from the reel slot
        b.tube(&[v3(-0.22, 0.02, -0.02), v3(-0.12, 0.08, -0.08), v3(-0.03, 0.09, -0.1)], 0.012, &belt_m, seat);
        b.tube(&[v3(0.22, 0.02, -0.02), v3(0.12, 0.08, -0.08), v3(0.03, 0.09, -0.1)], 0.012, &belt_m, seat);
        b.bx(0.07, 0.025, 0.05, &buckle_m, 0.0, 0.095, -0.1, seat, z3); // quick release
        if s < 0.0 {
            // empty copilot seat: the harness hangs loose on the cushion
            for sx in [-0.06, 0.06] {
                b.tube(
                    &[v3(sx, 0.62, 0.2), v3(sx * 1.2, 0.4, 0.14), v3(sx * 1.4, 0.15, 0.0), v3(sx * 0.6, 0.1, -0.1)],
                    0.012,
                    &belt_m,
                    seat,
                );
            }
        }
        // frame: the pan on its vertical adjuster links, fore-aft rails on the floor
        for sx in [-0.19, 0.19] {
            b.bx(0.035, 0.3, 0.035, &metal, sx, -0.2, -0.12, seat, z3);
            b.bx(0.035, 0.3, 0.035, &metal, sx, -0.2, 0.14, seat, z3);
            b.bx(0.04, 0.03, 0.5, &metal, sx, -0.375, 0.0, seat, z3);
        }
        b.bx(0.46, 0.03, 0.04, &metal, 0.0, -0.36, 0.22, seat, z3);
        b.bx(0.05, 0.02, 0.1, &black, s * 0.2, -0.3, -0.26, seat, z3);
        b.bx(0.012, 0.02, 0.14, &metal, -s * 0.2, -0.3, -0.28, seat, z3);
        b.bx(0.012, 0.06, 0.03, &buckle_m, s * 0.24, 0.08, -0.2, seat, z3); // harness lock (item 1)
    }

    // ---- flight controls (both seats, linked)
    let mut cyclics = Vec::new();
    let mut collectives = Vec::new();
    let mut pedal_sets = Vec::new();
    for s in [1.0, -1.0] {
        // cyclic: pivot in the floor, the S-bend stick, the friction collar, the grip
        let cp = b.group(g, [s * 0.55, FL + 0.04, -2.08]);
        b.cyl(0.06, 0.075, 0.07, &black, 0.0, 0.0, 0.0, cp, 0.0, 0.0, 8.0); // boot
        b.tube(
            &[
                v3(0.0, 0.03, 0.0),
                v3(0.0, 0.3, 0.0),
                v3(0.0, 0.44, 0.03),
                v3(0.0, 0.52, 0.09),
                v3(0.0, 0.6, 0.06),
                v3(0.0, 0.64, -0.01),
            ],
            0.016,
            &black,
            cp,
        );
        b.cyl(0.03, 0.03, 0.04, &metal, 0.0, 0.1, 0.0, cp, 0.0, 0.0, 8.0);
        let grip = b.group(cp, [0.0, 0.68, -0.02]);
        {
            // the Army cyclic grip (TM 55-1520-210-10 para 2-29)
            let grip_m = b.mat(0x16181a);
            let grip_d = b.mat(0x0d0e10);
            let hd = b.group(grip, z3);
            b.m.graph[hd].set_rotation(Euler::xyz(0.12, 0.0, 0.0));
            b.bx(0.036, 0.062, 0.046, &grip_m, 0.0, -0.03, 0.004, hd, z3); // handle, lower half
            for i in 0..4 {
                let odd = i % 2 == 1;
                let fm = if odd { grip_d.clone() } else { grip_m.clone() };
                b.bx(0.037, 0.0125, 0.049 - (i % 2) as f64 * 0.004, &fm, 0.0, 0.004 + i as f64 * 0.013, 0.003, hd, z3);
            }
            b.bx(0.038, 0.02, 0.05, &grip_m, 0.0, 0.062, 0.003, hd, z3); // neck
            b.bx(0.062, 0.03, 0.06, &grip_m, 0.0, 0.087, 0.0, hd, z3); // head
            b.cyl(0.0105, 0.0115, 0.004, &metal, 0.0, 0.103, -0.004, hd, 0.0, 0.0, 16.0); // hat switch bezel
            b.cyl(0.0045, 0.006, 0.012, &bat_m, 0.0, 0.109, -0.004, hd, 0.0, 0.0, 10.0); // four-way hat
            b.mesh(hd, sphere_geometry(0.0065, 10.0, 6.0), &bat_m, [0.0, 0.115, -0.004], z3);
            let m1 = b.mat(0x4a4c4e);
            b.cyl(0.0055, 0.0055, 0.006, &m1, 0.019, 0.104, 0.012, hd, 0.0, 0.0, 12.0); // armament fire control
            b.cyl(0.005, 0.005, 0.007, &red_m, -0.019, 0.104, 0.014, hd, 0.0, 0.0, 12.0); // cargo release
            let m2 = b.mat(0x9a9a92);
            b.cyl(0.0045, 0.0045, 0.007, &m2, 0.021, 0.098, -0.022, hd, PI / 2.0, 0.0, 12.0); // force trim release
            let m3 = b.mat(0x3c3e40);
            b.cyl(0.0045, 0.0045, 0.006, &m3, -0.021, 0.098, -0.022, hd, PI / 2.0, 0.0, 12.0); // ICS / spare
            let trig = b.group(hd, [0.0, 0.07, -0.026]);
            let m4 = b.mat(0x55585a);
            b.bx(0.013, 0.034, 0.005, &m4, 0.0, -0.016, 0.0, trig, [-0.15, 0.0, 0.0]); // radio / ICS trigger
            b.bx(0.046, 0.006, 0.052, &grip_d, 0.0, -0.064, 0.004, hd, z3); // base ring onto the stick
        }
        cyclics.push((cp, grip));
        // collective: pivot aft beside the seat, lever forward and up; the twist grip and the switch box at its end
        let cx = if s > 0.0 { 0.255 } else { -0.88 };
        let cl = b.group(g, [cx, -0.72, -1.55]);
        b.bx(0.05, 0.08, 0.1, &black, 0.0, -0.02, 0.02, cl, z3); // pivot housing
        b.cyl(0.017, 0.017, 0.4, &metal, 0.0, 0.0, -0.2, cl, PI / 2.0, 0.0, 8.0);
        b.bx(0.035, 0.012, 0.25, &black, 0.0, -0.025, -0.15, cl, z3); // friction rail
        b.cyl(0.021, 0.019, 0.03, &black, 0.0, 0.0, -0.395, cl, PI / 2.0, 0.0, 16.0); // throttle friction collar
        {
            let im = b.mat(0x9a9a92);
            b.cyl(0.004, 0.004, 0.012, &im, 0.02, 0.0, -0.375, cl, 0.0, PI / 2.0, 10.0); // idle stop release
        }
        let tw = b.group(cl, [0.0, 0.0, -0.455]);
        {
            let rm = b.mat(0x25272a);
            b.cyl(0.023, 0.023, 0.1, &rm, 0.0, 0.0, 0.0, tw, PI / 2.0, 0.0, 16.0); // twist grip (rubber)
            for i in -4..=4 {
                let rib = b.mat(0x1a1b1d);
                b.cyl(0.0238, 0.0238, 0.004, &rib, 0.0, 0.0, i as f64 * 0.011, tw, PI / 2.0, 0.0, 16.0);
            }
            b.bx(0.004, 0.006, 0.1, &white_m, 0.0, 0.023, 0.0, tw, z3); // index mark
        }
        let sb = b.group(cl, [0.0, 0.0, -0.545]);
        let box_m = b.mat(0x45494c);
        b.bx(0.066, 0.05, 0.085, &box_m, 0.0, 0.004, 0.0, sb, z3); // switch box
        let trig = {
            let tm = b.mat(0x9a9a92);
            b.bx(0.016, 0.022, 0.02, &tm, 0.0, -0.03, 0.012, sb, z3) // starter trigger underneath
        };
        b.cyl(0.008, 0.008, 0.004, &metal, -0.018, 0.03, -0.02, sb, 0.0, 0.0, 12.0);
        let gov = b.group(sb, [-0.018, 0.031, -0.02]);
        b.cyl(0.0025, 0.0035, 0.018, &bat_m, 0.0, 0.009, 0.0, gov, 0.0, 0.0, 8.0); // GOV RPM INCR / DECR
        let ll = b.group(sb, [0.018, 0.031, -0.02]);
        if s > 0.0 {
            b.cyl(0.008, 0.008, 0.004, &metal, 0.018, 0.03, -0.02, sb, 0.0, 0.0, 12.0);
            b.cyl(0.0025, 0.0035, 0.018, &bat_m, 0.0, 0.009, 0.0, ll, 0.0, 0.0, 8.0); // LDG LT ON / OFF
            b.cyl(0.008, 0.008, 0.004, &metal, 0.018, 0.03, 0.012, sb, 0.0, 0.0, 12.0);
            let sl = b.group(sb, [0.018, 0.031, 0.012]);
            b.m.graph[sl].set_rotation(Euler::xyz(0.5, 0.0, 0.0));
            b.cyl(0.0025, 0.0035, 0.018, &bat_m, 0.0, 0.009, 0.0, sl, 0.0, 0.0, 8.0); // SEARCH LT (at STOW)
            b.cyl(0.0095, 0.0105, 0.004, &metal, -0.018, 0.03, 0.014, sb, 0.0, 0.0, 14.0);
            b.cyl(0.004, 0.0055, 0.011, &bat_m, -0.018, 0.035, 0.014, sb, 0.0, 0.0, 10.0); // four-way searchlight
            b.mesh(sb, sphere_geometry(0.0058, 10.0, 6.0), &bat_m, [-0.018, 0.041, 0.014], z3);
            // the placard on the box top
            let pc = b.canvas("collectivePlacard", 396.0, 510.0);
            let pcm = b.canvas_mat(&pc, 0.5);
            let pl = b.plane(0.066, 0.085, &pcm, 0.0, 0.0295, 0.0, sb);
            b.m.graph[pl].set_rotation(Euler::xyz(-PI / 2.0, 0.0, 0.0));
            b.hit("starter", [0.05, 0.035, 0.05], 0.0, -0.035, 0.0, sb, "STARTER TRIGGER  -  ENGAGE TO 40% N1");
            b.hit("light", [0.04, 0.035, 0.035], 0.018, 0.04, -0.02, sb, "LANDING LIGHT");
        } else {
            b.bx(0.03, 0.03, 0.04, &box_m, 0.012, 0.0, 0.0, sb, z3);
        }
        collectives.push(Collective { cl, tw, trig, ll });
        // pedals hanging in front of the seat
        let mut ps = [g; 2];
        for (k, dx) in [-0.13, 0.13].into_iter().enumerate() {
            let p = b.group(g, [s * 0.55 + dx, -0.9, -2.8]);
            b.bx(0.1, 0.2, 0.025, &metal, 0.0, 0.0, 0.0, p, [-0.45, 0.0, 0.0]);
            b.bx(0.02, 0.02, 0.2, &olive_d, 0.0, 0.09, 0.08, p, z3);
            b.bx(0.08, 0.02, 0.01, &black, 0.0, 0.0, 0.015, p, [-0.45, 0.0, 0.0]);
            ps[k] = p;
        }
        pedal_sets.push(ps);
    }
    // the pilot: legs to the pedals, right hand on the cyclic grip, left hand on the collective twist grip
    let mut legs = Vec::new();
    for dx in [-0.13, 0.13] {
        let hip = v3(0.55 + dx * 0.9, -0.52, -1.82);
        let knee = v3(0.55 + dx * 1.4, -0.47, -2.36);
        b.limb(hip, knee, 0.066, &suit);
        let shin = b.limb(knee, v3(0.55 + dx, -0.88, -2.74), 0.05, &suit);
        let boot = b.bx(0.1, 0.09, 0.27, &boot_m, 0.55 + dx, -0.88, -2.82, g, z3);
        b.m.graph[boot].set_rotation(Euler::xyz(-0.45, 0.0, 0.0));
        legs.push(Leg { knee, shin, boot, dx });
    }
    b.bx(0.36, 0.38, 0.2, &vest, 0.55, -0.31, -1.76, g, z3); // torso (survival vest) below the eye
    for x in [0.48, 0.62] {
        let hm = b.mat(0x6a6a50);
        b.bx(0.05, 0.005, 0.22, &hm, x, -0.12, -1.86, g, [-0.5, 0.0, 0.0]); // harness straps
    }
    // forearms only: elbows low beside the body, re-aimed at the grips per frame
    let fore_r = b.limb(v3(0.8, -0.44, -1.84), v3(0.55, -0.35, -2.1), 0.04, &suit);
    let fore_l = b.limb(v3(0.32, -0.5, -1.76), v3(0.255, -0.68, -1.98), 0.04, &suit);
    let hand_r = b.group(cyclics[0].1, z3);
    let hand_l = b.group(collectives[0].cl, [0.0, 0.0, -0.455]);
    {
        // Nomex flight gloves (the look-people hand closed round each grip): another agent's meshes, their places
        let r = b.group(hand_r, [0.0, -0.005, 0.0]);
        b.figs.push(FigurePart {
            obj: r,
            kind: "glove",
            r: 0.0,
            side: "R",
            grip_r: 0.022,
            trigger: true,
            material: None,
        });
        let l = b.group(hand_l, z3);
        b.m.graph[l].set_rotation(Euler::xyz(-PI / 2.0, 0.0, 0.0));
        b.figs.push(FigurePart {
            obj: l,
            kind: "glove",
            r: 0.0,
            side: "L",
            grip_r: 0.024,
            trigger: false,
            material: None,
        });
    }

    // ---- instruments: a canvas face on a disc (the turn and slip square), recessed behind a bezel with a glass
    let mut gauges: Vec<Gauge> = Vec::new();
    let mut gauge = |b: &mut B, key: &'static str, size: f64, kind: GaugeKind| {
        let [x, y, d] = gl_of(&gl, key).expect("gauge place");
        let t = b.canvas(&format!("gauge.{key}"), size, size);
        let sq = key == "ts";
        let fm = b.m.add_material(Material {
            kind: MaterialKind::Basic,
            map: Some(t.clone()),
            tone_mapped: false,
            color: Color::from_hex(0xe2e2e2 as f64),
            ..Material::default()
        });
        let geo =
            if sq { plane_geometry(d * 0.98, d * 0.98, 1.0, 1.0) } else { circle_geometry(d / 2.0, 36.0, 0.0, TAU) };
        let face = b.mesh(pg, geo, &fm, [x, y, -0.012], z3);
        if sq {
            for [w, hh, dx, dy] in [
                [d + 0.014, 0.007, 0.0, d / 2.0 + 0.0035],
                [d + 0.014, 0.007, 0.0, -d / 2.0 - 0.0035],
                [0.007, d, d / 2.0 + 0.0035, 0.0],
                [0.007, d, -d / 2.0 - 0.0035, 0.0],
            ] {
                b.bx(w, hh, 0.02, &ring_m, x + dx, y + dy, -0.004, pg, z3);
            }
        } else {
            let pts = [
                Vector2::new(d / 2.0 + 0.004, -0.016),
                Vector2::new(d / 2.0 + 0.004, 0.002),
                Vector2::new(d / 2.0 + 0.006, 0.005),
                Vector2::new(d / 2.0 + 0.002, 0.007),
            ];
            let mut geo = lathe_geometry(&pts, 36.0, 0.0, TAU);
            geo.rotate_x(PI / 2.0);
            b.mesh(pg, geo, &ring_m, [x, y, 0.0], z3);
        }
        let glm = b.m.add_material(Material {
            kind: MaterialKind::Basic,
            color: Color::from_hex(0x9fb4c0 as f64),
            transparent: true,
            opacity: 0.07,
            depth_write: false,
            ..Material::default()
        });
        let geo = if sq { plane_geometry(d, d, 1.0, 1.0) } else { circle_geometry(d / 2.0 + 0.003, 36.0, 0.0, TAU) };
        let gm = b.mesh(pg, geo, &glm, [x, y, 0.004], z3);
        b.m.scene.meshes.get_mut(&gm).unwrap().render_order = 4.0;
        let i = gauges.len();
        gauges.push(Gauge { key, canvas: t, size: size as u32, at: [x, y, d], kind, face, i });
    };
    // pilot + copilot flight instruments
    for sfx in ["", "2"] {
        let k = |base: &str| -> &'static str {
            match (base, sfx) {
                ("asi", "") => "asi",
                ("asi", _) => "asi2",
                ("adi", "") => "adi",
                ("adi", _) => "adi2",
                ("alt", "") => "alt",
                ("alt", _) => "alt2",
                ("rmi", "") => "rmi",
                ("rmi", _) => "rmi2",
                ("ts", "") => "ts",
                ("ts", _) => "ts2",
                ("vsi", "") => "vsi",
                ("vsi", _) => "vsi2",
                ("cdi", "") => "cdi",
                ("clk", "") => "clk",
                _ => unreachable!(),
            }
        };
        gauge(&mut b, k("asi"), 256.0, GaugeKind::Asi);
        gauge(&mut b, k("adi"), 320.0, GaugeKind::Adi);
        gauge(&mut b, k("alt"), 256.0, GaugeKind::Alt);
        gauge(&mut b, k("rmi"), 256.0, GaugeKind::Rmi);
        if gl_of(&gl, k("ts")).is_some() {
            gauge(&mut b, k("ts"), 224.0, GaugeKind::Ts);
        }
        gauge(&mut b, k("vsi"), 256.0, GaugeKind::Vsi);
        if !sfx.is_empty() {
            continue; // fig. 2-4: no copilot turn and slip / course indicator / clock
        }
        gauge(&mut b, k("cdi"), 224.0, GaugeKind::Cdi);
        gauge(&mut b, k("clk"), 192.0, GaugeKind::Clk);
    }
    gauge(&mut b, "ralt", 224.0, GaugeKind::Ralt);
    // engine and systems
    gauge(&mut b, "tach", 320.0, GaugeKind::Tach);
    gauge(&mut b, "n1", 256.0, GaugeKind::N1);
    use SimpleValue as SV;
    let simple = |value: SimpleValue, v0: f64, a0: f64, v1: f64, a1: f64, ac: bool| GaugeKind::Simple {
        value,
        v0,
        a0,
        v1,
        a1,
        ac,
    };
    gauge(&mut b, "tq", 256.0, simple(SV::Tq, 0.0, -150.0, 60.0, 150.0, true));
    gauge(&mut b, "egt", 256.0, simple(SV::Egt, 0.0, -135.0, 1000.0, 135.0, false));
    gauge(&mut b, "xop", 192.0, simple(SV::Xop, 0.0, -135.0, 100.0, 135.0, true));
    gauge(&mut b, "xot", 192.0, simple(SV::Xot, -70.0, -135.0, 150.0, 135.0, false));
    gauge(&mut b, "eop", 192.0, simple(SV::Eop, 0.0, -135.0, 100.0, 135.0, true));
    gauge(&mut b, "eot", 192.0, simple(SV::Eot, -70.0, -135.0, 150.0, 135.0, false));
    gauge(&mut b, "fp", 192.0, simple(SV::Fp, 0.0, -135.0, 50.0, 135.0, true));
    gauge(&mut b, "dcv", 192.0, simple(SV::Dcv, 0.0, -135.0, 30.0, 135.0, false));
    gauge(&mut b, "load", 192.0, simple(SV::Load, 0.0, -135.0, 1.0, 135.0, false));
    gauge(&mut b, "sload", 192.0, simple(SV::Sload, 0.0, -135.0, 1.0, 135.0, false));
    gauge(&mut b, "acv", 192.0, simple(SV::Acv, 0.0, -135.0, 150.0, 135.0, false));
    gauge(&mut b, "fuel", 256.0, simple(SV::Fuel, 0.0, -135.0, 1600.0, 135.0, true));

    // ---- the armament sight hangs from the cabin top in front of the pilot
    let sg = b.m.add_group(g, "");
    let sight = {
        let hit_m = b.hit_m.clone();
        let mut sight_hits: Vec<HitBox> = Vec::new();
        let mut mk = |md: &mut Model, c: u32| {
            let col = Color::from_hex(c as f64);
            md.add_material(Material {
                kind: MaterialKind::Lambert,
                color: col,
                emissive: col.multiply_scalar(0.5),
                ..Material::default()
            })
        };
        let mut hit = |md: &mut Model, id: &'static str, s: [f64; 6], p: ObjId, label: &'static str| {
            let o = md.add_mesh(p, "", box_geometry(s[0], s[1], s[2]), &hit_m);
            md.graph[o].position = v3(s[3], s[4], s[5]);
            sight_hits.push(HitBox { obj: o, id, label, size: [s[0], s[1], s[2]] });
            o
        };
        let eye = v3(HUEY_EYE[0], HUEY_EYE[1], HUEY_EYE[2]);
        let sight = build_huey_sight(&mut b.m, sg, eye, &mut mk, &mut hit, [0.55, 0.455, -2.28]);
        b.hits.extend(sight_hits);
        for (name, width, height, srgb) in SIGHT_CANVASES {
            b.canvases.push(Canvas { name: name.to_string(), width, height, srgb });
        }
        sight
    };

    let n_gauges = gauges.len();
    let mut ck = HueyCockpit {
        model: b.m,
        panel: pg,
        sight,
        hits: b.hits,
        canvases: b.canvases,
        gauges,
        figure_parts: b.figs,
        v: Needles::default(),
        redraws: Vec::new(),
        caution_key: -1,
        lamps,
        hover_markers: hovs,
        cyclics,
        collectives,
        pedal_sets,
        legs,
        fore_r,
        fore_l,
        sw: b.sw,
        push: b.push,
        pt: Vec::new(),
        slot: 0,
        ped_pw: None,
        lamp_test: 0.0,
        cm_key: String::new(),
        last_sw: None,
        clock: [10.0, 8.0, 30.0],
        rwr_threats: Vec::new(),
        faces: std::sync::OnceLock::new(),
        drawn_dials: vec![None; n_gauges],
        compass_hdg: None,
        rwr_drawn: None,
        cm_drawn: (false, None),
        la,
        lb,
    };
    // drawCm({ volts: 0, cm: null }): the unpowered face until the countermeasures update it
    ck.cm_key = "-".to_string();
    ck
}

// ------------------------------------------------------------------------------------------------ per frame

impl HueyCockpit {
    /// The radius of a figure part's sleeve (`userData.r`).
    fn limb_r(&self, o: ObjId) -> f64 {
        self.figure_parts.iter().find(|f| f.obj == o).map_or(1.0, |f| f.r)
    }

    fn pt(&self, id: &str) -> Option<f64> {
        self.pt.iter().find(|e| e.0 == id).map(|e| e.1)
    }

    /// `press(id)`: a momentary switch held 0.18 s; the TEST / RESET switch also starts a 1.2 s lamp test.
    pub fn press(&mut self, id: &'static str) {
        if let Some(e) = self.pt.iter_mut().find(|e| e.0 == id) {
            e.1 = 0.18;
        } else {
            self.pt.push((id, 0.18));
        }
        if id == "mc" {
            self.lamp_test = 1.2;
        }
    }

    /// `LBL[id]`: the first hit box's label of a switch.
    fn lbl(&self, id: &str) -> Option<&'static str> {
        self.hits.iter().find(|h| h.id == id).map(|h| h.label)
    }

    /// `labelOf(id)`: the switch's label with its state after the last update (`<label>  [ON]`).
    pub fn label_of(&self, id: &str) -> String {
        let lbl = self.lbl(id);
        let (Some(s), Some(l)) = (&self.last_sw, lbl.filter(|l| !l.is_empty())) else {
            return lbl.filter(|l| !l.is_empty()).unwrap_or(id).to_string();
        };
        let st = |v: bool| if v { "ON" } else { "OFF" };
        let state: Option<String> = match id {
            "gov" => Some(s.gov.clone()),
            "engine" => Some(st(s.engine).into()),
            "inv" => Some(st(s.inv).into()),
            "bat" => Some(st(s.bat).into()),
            "gen" => Some(st(s.main_gen).into()),
            "hyd" => Some(st(s.hyd).into()),
            "trim" => Some(st(s.trim).into()),
            "light" => Some(st(s.light).into()),
            "sas" => Some(st(s.sas).into()),
            "lowrpm" => Some(st(s.lowrpm).into()),
            "starter" => Some((if s.starter { "ENGAGED" } else { "OFF" }).into()),
            "sight" => Some((if self.sight.state.deployed { "OPERATE" } else { "STOW" }).into()),
            "sightLamp" => Some(st(self.sight.state.lamp).into()),
            "sightBril" => Some(format!("{}%", ngc_core::jsutil::js_num_str(m::round(self.sight.state.bril * 100.0)))),
            _ => None,
        };
        match state {
            Some(t) => format!("{l}  [{t}]"),
            None => l.to_string(),
        }
    }

    /// `flaky(S, i)`: failing avionics drop gauges in and out (`now_ms`: `performance.now()`).
    pub fn flaky(s: &PanelState, i: usize, now_ms: f64) -> bool {
        s.avionics < 0.4 && (now_ms / 700.0 + i as f64 * 1.7) % 3.0 < 1.2
    }

    /// What gauge `i` shows now (its `dyn` draw, with the needle values as they are).
    pub fn dial(&self, i: usize, s: &PanelState, now_ms: f64) -> Dial {
        let gg = &self.gauges[i];
        let v = &self.v;
        let fl = Self::flaky(s, gg.i, now_ms);
        let mut d = Dial::default();
        let failed = |mut d: Dial| {
            d.failed = true;
            d.flags.push(OFF);
            d
        };
        match gg.kind {
            GaugeKind::Asi => {
                if fl {
                    return failed(d);
                }
                d.needles.push(asi_map(v.ias));
            }
            GaugeKind::Vsi => {
                if fl {
                    return failed(d);
                }
                d.needles.push(vsi_map(v.vsi));
            }
            GaugeKind::Simple { value, v0, a0, v1, a1, ac } => {
                if fl {
                    return failed(d);
                }
                let val = match value {
                    SimpleValue::Tq => v.tq,
                    SimpleValue::Egt => v.egt,
                    SimpleValue::Xop => v.xop,
                    SimpleValue::Xot => v.xot,
                    SimpleValue::Eop => v.eop,
                    SimpleValue::Eot => v.eot,
                    SimpleValue::Fp => v.fp,
                    SimpleValue::Dcv => v.dcv,
                    SimpleValue::Load => v.load,
                    SimpleValue::Sload => 0.0,
                    SimpleValue::Acv => v.acv,
                    SimpleValue::Fuel => v.fuel,
                };
                d.needles.push(lin(v0, a0, v1, a1, val));
                if ac && !s.ac {
                    d.flags.push(Flag { x: 0.32, y: 0.7, ..OFF });
                }
            }
            GaugeKind::Adi => {
                d.card = Some(-v.r);
                d.pitch_deg = clamp(v.p / D2R, -60.0, 60.0);
                if !s.ac || fl {
                    d.flags.push(Flag { x: 0.28, y: 0.68, rot: -0.5, ..OFF });
                }
            }
            GaugeKind::Rmi => {
                if fl {
                    return failed(d);
                }
                d.card = Some(-s.hdg);
                d.needles.push(90.0); // no station tuned: both needles parked at 3 o'clock
                d.needles.push(94.0);
                if !s.ac {
                    d.flags.push(Flag { x: 0.32, y: 0.72, ..OFF });
                }
            }
            GaugeKind::Alt => {
                if fl {
                    return failed(d);
                }
                let ft = m::max(0.0, v.alt);
                d.needles.push((ft % 10000.0) / 10000.0 * 360.0);
                d.needles.push((ft % 10000.0) / 10000.0 * 360.0 * 10.0 % 360.0);
                d.needles.push((ft % 1000.0) / 1000.0 * 360.0);
            }
            GaugeKind::Ts => {
                if fl {
                    return failed(d);
                }
                let dc = s.volts > 18.0;
                let a = if dc { clamp(v.turn / D2R / 3.0, -2.2, 2.2) * 18.0 } else { 0.0 };
                d.needles.push(a);
                d.ball = Some(180.0 - clamp(v.slip, -1.0, 1.0) * 24.0);
                if !dc {
                    d.flags.push(Flag { x: 0.3, y: 0.38, ..OFF });
                }
            }
            GaugeKind::Tach => {
                d.needles.push(tach_map(v.n2 * 6600.0));
                d.needles.push(tach_map(v.nr * 324.0 * 6600.0 / 324.0));
            }
            GaugeKind::N1 => {
                d.needles.push(-150.0 + v.n1 * 100.0 * 3.0);
                d.sub = Some((v.n1 * 100.0) % 10.0 / 10.0 * 360.0); // the units sub-dial's hand
            }
            GaugeKind::Ralt => {
                let ft = v.agl * 3.28084;
                let on = s.volts > 18.0 && s.ac && !fl;
                if on && ft <= 1500.0 {
                    d.needles.push(ralt_map(ft));
                }
                d.readout = Some(if on {
                    ngc_core::jsutil::js_num_str(m::round(m::min(ft, 9999.0)))
                } else {
                    "----".to_string()
                });
                if !on {
                    d.flags.push(Flag { x: 0.32, y: 0.36, ..OFF });
                }
            }
            GaugeKind::Clk => {} // the wall clock (new Date()): clock_hands with the local time
            GaugeKind::Cdi => {
                // course indicator: nothing tuned, so the NAV flag is in view and the bars are centred
                d.flags.push(Flag { text: "NAV", x: 0.7, y: 0.32, rot: 0.3 });
            }
        }
        d
    }

    fn set_lamp(&mut self, k: usize, v: bool) {
        let l = &mut self.lamps[k].1;
        if l.on != v {
            l.on = v;
            let t = if v { l.on_tex.clone() } else { l.off_tex.clone() };
            let key = l.material.clone();
            self.model.material_mut(&key).unwrap().map = Some(t);
        }
    }

    fn lamp_index(&self, key: &str) -> usize {
        self.lamps.iter().position(|l| l.0 == key).unwrap()
    }

    fn set_rx(&mut self, o: ObjId, x: f64) {
        let mut e = self.model.graph[o].rotation();
        e.x = x;
        self.model.graph[o].set_rotation(e);
    }

    /// `update(H, dt, S)`: `now_ms` is `performance.now()` (the failing-avionics flicker, the missile lamp's flash).
    /// The model's root is the cockpit group: its transform (the aircraft's pose) is the caller's.
    pub fn update(&mut self, dt: f64, s: &PanelState, now_ms: f64) {
        let g = self.model.root;
        self.model.graph.update_world_matrix(g, true, false);
        let frame = self.model.graph[g].matrix_world;
        self.sight.update(&mut self.model, dt, &frame);
        self.last_sw = Some(s.sw.clone());
        self.redraws.clear();
        let k = m::min(1.0, 7.0 * dt);
        let kk = m::min(1.0, 2.5 * dt);
        let ac = s.ac;
        let sw = &s.sw;
        let c = s.ctl;
        // needles: pneumatic and self-generating ones always live, AC ones fall to zero without the inverter
        let v = &mut self.v;
        v.ias += (m::max(0.0, s.ias) - v.ias) * k;
        v.alt += (s.alt - v.alt) * k;
        v.vsi += (s.vsi - v.vsi) * m::min(1.0, 3.0 * dt);
        v.turn += (s.turn - v.turn) * k;
        v.slip += (s.slip - v.slip) * m::min(1.0, 4.0 * dt);
        v.agl += (s.agl - v.agl) * k;
        v.nr += (s.nr - v.nr) * k;
        v.n2 += (s.n2 - v.n2) * k;
        v.n1 += (s.n1 - v.n1) * k;
        v.egt += (s.egt - v.egt) * k;
        v.tq += ((if ac { s.torque } else { 0.0 }) - v.tq) * k;
        v.eop += ((if ac { s.eng_oil_p } else { 0.0 }) - v.eop) * kk;
        v.xop += ((if ac { s.xmsn_oil_p } else { 0.0 }) - v.xop) * kk;
        v.eot += ((if s.volts > 18.0 { s.eng_oil_t } else { -70.0 }) - v.eot) * kk;
        v.xot += ((if s.volts > 18.0 { s.xmsn_oil_t } else { -70.0 }) - v.xot) * kk;
        v.fuel += ((if ac { s.fuel_lb } else { 0.0 }) - v.fuel) * kk;
        v.fp +=
            ((if ac && sw.engine && s.volts > 12.0 { 10.0 + 14.0 * m::min(1.0, s.n1 * 1.4) } else { 0.0 }) - v.fp) * kk;
        v.dcv += (s.volts - v.dcv) * k;
        v.load += (s.amps / 150.0 - v.load) * k;
        v.acv += ((if ac { 115.0 } else { 0.0 }) - v.acv) * k;
        // attitude gyro: follows when powered, slowly topples when the AC goes away
        if ac {
            v.p += (s.pitch - v.p) * m::min(1.0, 12.0 * dt);
            v.r += (s.roll - v.r) * m::min(1.0, 12.0 * dt);
        } else {
            v.p += (0.35 - v.p) * 0.03 * dt;
            v.r += (0.6 - v.r) * 0.03 * dt;
        }
        // controls: cyclic (+right / +aft), collective (+up, twist grip = throttle), pedals (+right forward)
        for i in 0..self.cyclics.len() {
            let cp = self.cyclics[i].0;
            self.model.graph[cp].set_rotation(Euler::xyz(c.cy * 0.2, 0.0, -c.cx * 0.16));
        }
        let starter_held = sw.starter || self.pt("starter").is_some_and(|t| t > 0.0);
        for i in 0..self.collectives.len() {
            let cl = self.collectives[i].clone();
            self.set_rx(cl.cl, 0.29 + c.coll * 0.38);
            let mut e = self.model.graph[cl.tw].rotation();
            e.z = -s.throttle * 1.3;
            self.model.graph[cl.tw].set_rotation(e);
            self.model.graph[cl.trig].position.y = if starter_held { -0.026 } else { -0.032 };
            self.set_rx(cl.ll, if sw.light { -0.5 } else { 0.5 });
        }
        for ps in &self.pedal_sets {
            self.model.graph[ps[0]].position.z = -2.8 + c.pedal * 0.07;
            self.model.graph[ps[1]].position.z = -2.8 - c.pedal * 0.07;
        }
        for i in 0..self.legs.len() {
            let l = self.legs[i].clone();
            let pz = if l.dx < 0.0 { -2.8 + c.pedal * 0.07 } else { -2.8 - c.pedal * 0.07 };
            let w = v3(0.55 + l.dx, -0.88, pz + 0.06);
            let r = self.limb_r(l.shin);
            set_limb(&mut self.model, l.shin, r, l.knee, w);
            self.model.graph[l.boot].position.z = pz - 0.02;
        }
        // forearms reach the grips (in cockpit space from the lever angles)
        {
            let cy = self.cyclics[0].0;
            let w = v3(0.0, 0.66, 0.0).apply_euler(self.model.graph[cy].rotation()).add(self.model.graph[cy].position);
            let r = self.limb_r(self.fore_r);
            set_limb(&mut self.model, self.fore_r, r, v3(0.8, -0.44, -1.84), w);
        }
        {
            let cl = self.collectives[0].cl;
            let w =
                v3(0.0, 0.012, -0.455).apply_euler(self.model.graph[cl].rotation()).add(self.model.graph[cl].position);
            let r = self.limb_r(self.fore_l);
            set_limb(&mut self.model, self.fore_l, r, v3(0.32, -0.5, -1.76), w);
        }
        // switches
        let flips = [
            ("bat", sw.bat),
            ("gen", sw.main_gen),
            ("inv", sw.inv),
            ("engine", sw.engine),
            ("gov", sw.gov == "AUTO"),
            ("hyd", sw.hyd),
            ("trim", sw.trim),
            ("sas", sw.sas),
            ("lowrpm", sw.lowrpm),
        ];
        for (id, on) in flips {
            if let Some(&(_, p, sign)) = self.sw.iter().find(|e| e.0 == id) {
                self.set_rx(p, -(if on { 0.5 } else { -0.5 }) * sign);
            }
        }
        // TEST / RESET rests in the centre, flicked down to reset
        let mc = self.sw.iter().find(|e| e.0 == "mc").unwrap().1;
        let mc_held = self.pt("mc").is_some_and(|t| t > 0.0);
        self.set_rx(mc, if mc_held { 0.5 } else { 0.0 });
        for e in self.pt.iter_mut() {
            e.1 -= dt;
        }
        for i in 0..self.push.len() {
            let (id, o, z) = self.push[i];
            let held = self.pt(id).is_some_and(|t| t > 0.0);
            self.model.graph[o].position.z = z - (if held { 0.005 } else { 0.0 });
        }
        // lamps (DC powered); master caution steady amber, RPM / FIRE red
        let pw = s.volts > 18.0;
        self.lamp_test -= dt;
        let lt = self.lamp_test;
        let li = |me: &Self, k: &str| me.lamp_index(k);
        let (i_mc, i_rpm, i_rpm2, i_fire) = (li(self, "mc"), li(self, "rpm"), li(self, "rpm2"), li(self, "fire"));
        self.set_lamp(i_mc, pw && (s.master_caution || lt > 0.0));
        self.set_lamp(i_rpm, pw && s.rpm_warn);
        self.set_lamp(i_rpm2, pw && s.rpm_warn);
        self.set_lamp(i_fire, s.volts > 12.0 && s.fire);
        if let Some(r) = s.rwr {
            // threat lamps: RADAR steady, SAM flashing, the dark laser lamp; the scope and the counters on slot 3
            let fl = now_ms % 400.0 < 220.0;
            let (i_lock, i_msl, i_las) = (li(self, "lock"), li(self, "msl"), li(self, "las"));
            self.set_lamp(i_lock, pw && r.locked && !r.launch);
            self.set_lamp(i_msl, pw && r.launch && fl);
            self.set_lamp(i_las, pw && r.laser);
            if self.slot == 3 {
                self.redraws.push("hueycockpit.rwr".to_string());
                let threats = self.rwr_threats.clone();
                self.rwr_drawn = Some(RwrDraw { threats, yaw: s.hdg, t: now_ms / 1000.0, power: pw });
                let key = match s.cm {
                    Some(d) => format!("{}{}{}{}", pw, d.flare, d.chaff, d.queued > 0),
                    None => "-".to_string(),
                };
                if key != self.cm_key {
                    self.cm_key = key;
                    self.redraws.push("hueycockpit.m130".to_string());
                    self.cm_drawn = (pw, s.cm);
                }
            }
        }
        // hover marker
        for hv in self.hover_markers {
            self.model.graph[hv].visible = false;
        }
        if let Some(hid) = &s.hover {
            let hl: Vec<(ObjId, [f64; 3])> =
                self.hits.iter().filter(|h| h.id == hid.as_str()).map(|h| (h.obj, h.size)).collect();
            for (i, &(o, z)) in hl.iter().enumerate().take(2) {
                self.model.graph.update_world_matrix(o, true, false);
                let m4 = self.model.graph[g].matrix_world.invert().multiply(&self.model.graph[o].matrix_world);
                let sc =
                    Matrix4::set(z[0], 0.0, 0.0, 0.0, 0.0, z[1], 0.0, 0.0, 0.0, 0.0, z[2], 0.0, 0.0, 0.0, 0.0, 1.0);
                let hv = self.hover_markers[i];
                self.model.graph[hv].matrix = m4.multiply(&sc);
                self.model.graph[hv].visible = true;
            }
        }
        // canvases: a quarter of the gauges per frame (~15 Hz each at 60 fps), plus the caution panel / radios /
        // compass
        self.slot = (self.slot + 1) % 4;
        let mut i = self.slot;
        while i < self.gauges.len() {
            self.redraws.push(self.gauges[i].canvas.clone());
            let mut d = self.dial(i, s, now_ms);
            if self.gauges[i].kind == GaugeKind::Clk {
                // the wall clock (new Date()) at this redraw
                d.needles = clock_hands(self.clock[0], self.clock[1], self.clock[2]).to_vec();
            }
            self.drawn_dials[i] = Some(d);
            i += 4;
        }
        match self.slot {
            0 => {
                // drawCaut(pw ? S : NOCAUT): TEST lights every segment
                let mut key: i64 = 0;
                for (i, cap) in CAPTIONS.iter().enumerate() {
                    let lit = pw && s.cautions.iter().any(|c| c == cap);
                    if lit || (self.lamp_test > 0.0 && pw) {
                        key |= 1 << i;
                    }
                }
                if key != self.caution_key {
                    self.caution_key = key;
                    self.redraws.push("hueycockpit.caution".to_string());
                }
            }
            1 => {
                self.redraws.push("hueycockpit.compass".to_string());
                self.compass_hdg = Some(s.hdg);
            }
            2 if self.ped_pw != Some(pw) => {
                self.ped_pw = Some(pw);
                self.redraws.push("hueycockpit.pedestalB".to_string());
            }
            _ => {}
        }
    }
}

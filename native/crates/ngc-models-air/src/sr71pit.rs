//! The SR-71A's cockpits built from open photographs: a **native departure** beside the exact port
//! (`crate::sr71cockpit`, `game/js/units/air/sr71cockpit.js`), which builds the side panels, the four consoles and the
//! RSO's panel as flat planes carrying pictures cut from a limited flight manual. Here every panel is geometry: the
//! pilot's instrument panel measured on photograph p11 (`crate::sr71pittrace`) with a bezel hole per instrument, each
//! instrument a bezel, a recessed face, a needle and a glass; switches a body and a lever in their position; knobs,
//! guards, handles, lamps and breakers built; placards lettering drawn by this module. No picture file is loaded.
//!
//! The readings: the port's dials keep their faces from the port's atlas (`crate::sr71draw`, redrawn at 12 Hz, the
//! needle drawn on the face), now recessed behind a bezel and a glass; the dials the port does not have (or draws
//! where the real panel has another instrument) get faces drawn here and **needles that are geometry**, turned by
//! [`Sr71Pit::update`] from [`Sr71Systems`] and the port's [`Sr71Airframe`]. An instrument the simulation has no value
//! for shows a stated rest value ([`REST`]).
//!
//! The JS-faithful cockpit stays `build_sr71_cockpit()`; the program stands both, `--show sr71` and `--show
//! sr71-port` (showcase.rs); docs/ngc1980/findings/native-sr71-cockpit.md has the tables and the departures.

use crate::gaugekit::{D2R, DialFace, SANS, dial_face, drum, lin, txt, txt_full};
use crate::meshkit::{self as k, v};
use crate::sr71cockpit::{Sr71Cockpit, build_sr71_cockpit};
use crate::sr71draw::{Sr71Airframe, Sr71Controls, Sr71Extra};
use crate::sr71model::Sr71M;
use crate::sr71pittrace::{self as t, ConsolePanel, Face, Fill, Item, Kind};
use crate::tomcatcockpit::Canvas;
use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Quaternion, Vector2, Vector3};
use ngc_geo::extrude::{ExtrudeOptions, extrude_geometry};
use ngc_geo::gamemats::{Opts, Rk};
use ngc_geo::path::{Path, Shape};
use ngc_geo::primitives::{
    CylinderParams, box_geometry, circle_geometry, cylinder_geometry, cylinder_geometry_with, lathe_geometry,
    plane_geometry, torus_geometry,
};
use ngc_geo::{BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

const TAU: f64 = PI * 2.0;

/// The pilot's panel: the attitude director's centre 0.62 m ahead of the eye and 0.25 m below it, the panel tilted
/// back 12 deg. **Estimated** (the photographs give no eye point): the glare shield's top then lies 4 deg under the
/// eye line and the trim dials 0.58 m under it, over the pilot's knees.
pub const PANEL_DIST: f64 = 0.62;
pub const PANEL_DROP: f64 = 0.25;
pub const PANEL_TILT: f64 = 12.0 * PI / 180.0;
/// The RSO's panel: its display's centre 0.60 m ahead of the RSO's eye, 0.33 m below it, tilted back 10 deg
/// (estimated from p9).
pub const RSO_DIST: f64 = 0.60;
pub const RSO_DROP: f64 = 0.33;
pub const RSO_TILT: f64 = 10.0 * PI / 180.0;

/// The rest values of the instruments the simulation has no value for (a sensible reading on the ground and in
/// cruise, not a random one): LIQ N 40 (of 50), LIQ N 80 litres, CG 20 % MAC, fuel tank 1.5 psi, LOX 8 litres,
/// cockpit 70 deg F, roll trim 0.
pub const REST: Rest =
    Rest { liq_n: 40.0, liq_n_l: 80.0, cg: 20.0, tank_psi: 1.5, lox: 8.0, temp_f: 70.0, roll_trim: 0.0 };

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rest {
    pub liq_n: f64,
    pub liq_n_l: f64,
    pub cg: f64,
    pub tank_psi: f64,
    pub lox: f64,
    pub temp_f: f64,
    pub roll_trim: f64,
}

/// What the cockpit reads of the simulation beyond the port's [`Sr71Airframe`] (`ngc-air`'s `Sr71`): the host
/// copies these fields. Absent values read as their rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sr71Systems {
    /// `fuel` (kg)
    pub fuel_kg: Option<f64>,
    /// `gear` (0 up, 1 down) and `gear_cmd`
    pub gear: f64,
    pub gear_cmd: bool,
    /// the drag chute out (`chute` is Deployed or Failed or Jettisoned)
    pub chute_pulled: bool,
    /// `spike_auto`, `spike_manual` (0-1)
    pub spike_auto: bool,
    pub spike_manual: [f64; 2],
    /// `restart_arm`
    pub restart_arm: bool,
    /// `sas` pitch, roll, yaw
    pub sas: [bool; 3],
    /// `ap.on`; `ap.pitch` 0 att, 1 KEAS, 2 Mach, 3 alt; `ap.roll_hdg`
    pub ap_on: bool,
    pub ap_pitch: u8,
    pub ap_roll_hdg: bool,
    /// nose-wheel steering engaged (`steer` > 0)
    pub steer: bool,
    /// the refuelling receptacle open (`refuel` > 0)
    pub refuel: bool,
}

impl Default for Sr71Systems {
    fn default() -> Self {
        Sr71Systems {
            fuel_kg: None,
            gear: 1.0,
            gear_cmd: true,
            chute_pulled: false,
            spike_auto: true,
            spike_manual: [0.0; 2],
            restart_arm: false,
            sas: [true; 3],
            ap_on: false,
            ap_pitch: 0,
            ap_roll_hdg: false,
            steer: false,
            refuel: false,
        }
    }
}

/// What a geometry needle reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reads {
    /// an engine's spike position (0-1 of 26 in aft), bypass door (0-1)
    Spike(usize),
    Bypass(usize),
    /// the fuel (klb)
    Fuel,
    /// cabin altitude (kft): the aircraft's altitude, held at 26,000 ft above it (the commonly quoted SR-71 cabin
    /// schedule: unsourced here, to be checked)
    Cabin,
    /// a stated rest value
    Rest(f64),
}

/// A needle that is geometry: its pivot, what it reads, and the face's scale (value -> degrees clockwise from 12).
#[derive(Clone, Copy, Debug)]
pub struct Needle {
    pub pivot: ObjId,
    pub reads: Reads,
    pub face: Face,
}

/// A switch, knob, lever or handle that moves: its pivot and how.
#[derive(Clone, Debug)]
pub struct Moving {
    pub id: &'static str,
    pub pivot: ObjId,
    pub kind: Kind,
}

/// A lamp: its material (the colour is the state) and its lit / dark colours.
#[derive(Clone, Debug)]
pub struct PitLamp {
    pub id: &'static str,
    pub material: String,
    pub on: u32,
    pub off: u32,
    pub lit: bool,
}

/// The native cockpit.
pub struct Sr71Pit {
    pub model: Model,
    /// the exact port, built alongside for its atlas, displays and their 12 Hz redraws (its model is not shown)
    pub port: Sr71Cockpit,
    /// every canvas this cockpit's materials name: the port's atlas and displays, and its own
    pub canvases: Vec<Canvas>,
    pub needles: Vec<Needle>,
    pub moving: Vec<Moving>,
    pub lamps: Vec<PitLamp>,
    pub levers: [ObjId; 2],
    pub stick: ObjId,
    pub pedals: [ObjId; 2],
    pub ped_z0: f64,
    /// the pilot's and the RSO's panel groups
    pub panel: ObjId,
    pub rso_panel: ObjId,
    /// the fuel totaliser's last value (lb): drawn on `sr71pit.live`
    pub fuel_lb: f64,
    /// the canvases the last update redrew
    pub redraws: Vec<String>,
    /// the lamps' legends by cell (`sr71pit.lamps`) and the console titles (`sr71pit.titles`)
    lamp_cells: Vec<(&'static str, String)>,
    titles: Vec<String>,
}

// ------------------------------------------------------------------------------------------------ the faces

/// The own faces' cells in `sr71pit.faces` (256 px each, 4 a row).
const FACES: [Face; 11] = [
    Face::Fuel,
    Face::LiqN,
    Face::LiqNLitres,
    Face::Cg,
    Face::FuelTank,
    Face::TempF,
    Face::Spike,
    Face::Bypass,
    Face::RollTrim,
    Face::Cabin,
    Face::Lox,
];
const CELL: f64 = 256.0;

fn face_cell(f: Face) -> [f64; 2] {
    let i = FACES.iter().position(|x| *x == f).unwrap();
    [(i % 4) as f64 * CELL, (i / 4) as f64 * CELL]
}

/// The face's scale: value -> degrees clockwise from 12 o'clock (as read on the photographs: see each arm).
pub fn face_angle(f: Face, val: f64) -> f64 {
    match f {
        // 0 just under 9 o'clock, 40 at the top, 80 just under 3 o'clock (p11)
        Face::Fuel => lin(0.0, -100.0, 80.0, 100.0, val),
        // 10 ... 50 over the top (p11)
        Face::LiqN => lin(0.0, -100.0, 50.0, 100.0, val),
        // 20 at 9 o'clock, 100 low on the right (p11)
        Face::LiqNLitres => lin(0.0, -135.0, 100.0, 135.0, val),
        // 22 at the top, 14 and 30 low on each side (p11, p9)
        Face::Cg => lin(14.0, -135.0, 30.0, 135.0, val),
        // 0 at the bottom, 6 at the top, +8 at 2 o'clock, -2 at 4 o'clock (p11)
        Face::FuelTank => lin(-2.0, 120.0, 8.0, 420.0, val),
        // 100 at the top, 40 and 160 low on each side (p11)
        Face::TempF => lin(40.0, -120.0, 160.0, 120.0, val),
        // 15 near the top, 0 low left, 25 low right (p11); the port's spike range, 26 in
        Face::Spike => lin(0.0, -135.0, 30.0, 135.0, val),
        // % open: 100 low left, 50 at the top, 0 low right (p11: the numerals run anticlockwise)
        Face::Bypass => lin(0.0, 135.0, 100.0, -135.0, val),
        Face::RollTrim => lin(-1.0, -60.0, 1.0, 60.0, val),
        // 30 at the top, 40 and 50 on the right (p10)
        Face::Cabin => lin(0.0, -150.0, 50.0, 100.0, val),
        Face::Lox => lin(0.0, -135.0, 10.0, 135.0, val),
    }
}

/// Draws one own face (no needle: the needles are geometry) into a `w` px cell at the context's origin.
fn draw_face(c: &mut Ctx2d, f: Face, w: f64) {
    let mp = move |v: f64| face_angle(f, v);
    let base = |v0: f64, v1: f64, major: f64, minor: f64| DialFace {
        map: &mp,
        v0,
        v1,
        minor,
        major,
        bands: &[],
        reds: &[],
        labels: &[],
        lr: None,
        ls: None,
        title: None,
        ty: None,
        ts: None,
    };
    let mut o = match f {
        Face::Fuel => {
            let mut o = base(0.0, 80.0, 10.0, 2.0);
            o.labels = &[
                (0.0, "0"),
                (10.0, "10"),
                (20.0, "20"),
                (30.0, "30"),
                (40.0, "40"),
                (50.0, "50"),
                (60.0, "60"),
                (70.0, "70"),
                (80.0, "80"),
            ];
            o.title = Some("FUEL|POUNDS|X 1000");
            o.ty = Some(0.62);
            o
        }
        Face::LiqN => {
            let mut o = base(0.0, 50.0, 10.0, 5.0);
            o.labels = &[(10.0, "10"), (20.0, "20"), (30.0, "30"), (40.0, "40"), (50.0, "50")];
            o.title = Some("LIQ N");
            o
        }
        Face::LiqNLitres => {
            let mut o = base(0.0, 100.0, 20.0, 5.0);
            o.labels = &[(20.0, "20"), (40.0, "40"), (60.0, "60"), (80.0, "80"), (100.0, "100")];
            o.title = Some("LITERS|LIQ|N");
            o.ty = Some(1.2);
            o
        }
        Face::Cg => {
            let mut o = base(14.0, 30.0, 2.0, 1.0);
            o.labels = &[
                (14.0, "14"),
                (16.0, "16"),
                (18.0, "18"),
                (20.0, "20"),
                (22.0, "22"),
                (24.0, "24"),
                (26.0, "26"),
                (28.0, "28"),
                (30.0, "30"),
            ];
            o.bands = &[(25.5, 30.0, "#d82a1a")];
            o.title = Some("CG|% MAC");
            o.ty = Some(1.25);
            o
        }
        Face::FuelTank => {
            let mut o = base(-2.0, 8.0, 2.0, 1.0);
            o.labels = &[(-2.0, "-2"), (0.0, "0"), (2.0, "2"), (4.0, "4"), (6.0, "6"), (8.0, "+8")];
            o.reds = &[-2.0];
            o.title = Some("FUEL TANK|PSI");
            o.ty = Some(0.72);
            o
        }
        Face::TempF => {
            let mut o = base(40.0, 160.0, 20.0, 5.0);
            o.labels = &[
                (40.0, "40"),
                (60.0, "60"),
                (80.0, "80"),
                (100.0, "100"),
                (120.0, "120"),
                (140.0, "140"),
                (160.0, "160"),
            ];
            o.title = Some("\u{b0}F");
            o.ty = Some(1.45);
            o
        }
        Face::Spike => {
            let mut o = base(0.0, 30.0, 5.0, 1.0);
            o.labels = &[(0.0, "0"), (5.0, "5"), (10.0, "10"), (15.0, "15"), (20.0, "20"), (25.0, "25")];
            o.title = Some("SPIKE|INCHES|AFT");
            o.ty = Some(1.3);
            o
        }
        Face::Bypass => {
            let mut o = base(0.0, 100.0, 20.0, 10.0);
            o.labels = &[(0.0, "0"), (20.0, "20"), (40.0, "40"), (60.0, "60"), (80.0, "80"), (100.0, "100")];
            o.title = Some("FWD BYPASS|DOOR|% OPEN");
            o.ty = Some(1.3);
            o
        }
        Face::RollTrim => {
            let mut o = base(-1.0, 1.0, 0.5, 0.25);
            o.labels = &[(-1.0, "L"), (1.0, "R")];
            o.title = Some("ROLL|TRIM");
            o.ty = Some(1.3);
            o
        }
        Face::Cabin => {
            let mut o = base(0.0, 50.0, 10.0, 2.0);
            o.labels = &[(0.0, "0"), (10.0, "10"), (20.0, "20"), (30.0, "30"), (40.0, "40"), (50.0, "50")];
            o.title = Some("CABIN|ALT");
            o.ty = Some(1.3);
            o
        }
        Face::Lox => {
            let mut o = base(0.0, 10.0, 2.0, 1.0);
            o.labels = &[(0.0, "E"), (5.0, "5"), (10.0, "10")];
            o.title = Some("LIQUID|OXYGEN|LITERS");
            o.ty = Some(1.3);
            o
        }
    };
    if o.ls.is_none() {
        o.ls = Some(0.16);
    }
    dial_face(c, w, &o);
    if f == Face::Fuel {
        // the totaliser's window (its drum is drawn live on `sr71pit.live`, a plate over this window)
        c.set_fill_style("#050505");
        c.fill_rect(w * 0.3, w * 0.66, w * 0.4, w * 0.12);
    }
    if matches!(f, Face::Spike | Face::Bypass) {
        txt(c, "L", w * 0.36, w * 0.5, "#ecebe2", w * 0.08);
        txt(c, "R", w * 0.64, w * 0.5, "#ecebe2", w * 0.08);
    }
}

// ------------------------------------------------------------------------------------------------ the build

struct B {
    md: Model,
    canvases: Vec<Canvas>,
    needles: Vec<Needle>,
    moving: Vec<Moving>,
    lamps: Vec<PitLamp>,
    lamp_cells: Vec<(&'static str, String)>,
    titles: Vec<String>,
    // materials
    panel: String,
    bezel: String,
    glass: String,
    needle: String,
    black: String,
    metal: String,
    lever: String,
    red: String,
    yellow: String,
    grey: String,
    atlas_face: String,
    own_face: String,
    plac: String,
    titles_m: String,
}

fn opts(r: &'static str) -> Opts<'static> {
    Opts { rk: Rk::Role(r), ..Opts::default() }
}
fn tr(mut g: BufferGeometry, x: f64, y: f64, z: f64) -> BufferGeometry {
    g.translate(x, y, z);
    g
}
/// A cylinder standing out of a panel (its axis along +z).
fn cyl_z(r0: f64, r1: f64, h: f64, seg: f64) -> BufferGeometry {
    let mut g = cylinder_geometry(r0, r1, h, seg);
    g.rotate_x(PI / 2.0);
    g
}
/// UVs of a geometry remapped into a cell (x, y, w, h px) of a `cw` x `ch` canvas (the canvas's top row is v = 1).
fn cell_uv(g: &mut BufferGeometry, x: f64, y: f64, w: f64, h: f64, cw: f64, ch: f64) {
    let uv = g.attribute_mut("uv").unwrap();
    for i in 0..uv.count() {
        let (u, vv) = (uv.get_x(i), uv.get_y(i));
        uv.set_xy(i, (x + u * w) / cw, 1.0 - (y + (1.0 - vv) * h) / ch);
    }
}

impl B {
    fn canvas(&mut self, name: &str, w: u32, h: u32) -> String {
        self.canvases.push(Canvas { name: name.into(), width: w, height: h });
        name.into()
    }
    fn mat(&mut self, c: u32, role: &'static str) -> String {
        k::m_mat(&mut self.md, "", c, &opts(role))
    }
    fn mesh(&mut self, g: BufferGeometry, mat: &str, p: ObjId, name: &str) -> ObjId {
        k::mesh(&mut self.md, g, mat, p, name)
    }
    fn group(&mut self, p: ObjId, name: &str, x: f64, y: f64, z: f64) -> ObjId {
        let o = self.md.add_group(p, name);
        self.md.graph[o].position = v(x, y, z);
        o
    }

    /// A lamp plate with its legend cell; returns the plate.
    #[allow(clippy::too_many_arguments)]
    fn lamp(&mut self, id: &'static str, legend: &str, on: u32, p: ObjId, x: f64, y: f64, w: f64, h: f64) -> ObjId {
        let cell = self.lamp_cells.len();
        self.lamp_cells.push((id, legend.to_string()));
        let (cx, cy) = ((cell % 8) as f64 * 128.0, (cell / 8) as f64 * 64.0);
        let off = 0x2a2620;
        let mat = self.md.add_material(Material {
            kind: MaterialKind::Basic,
            map: Some("sr71pit.lamps".into()),
            color: Color::from_hex(off as f64),
            ..Material::default()
        });
        let round = h == 0.0;
        let hh = if round { w } else { h };
        let mut g = if round { circle_geometry(w / 2.0, 20.0, 0.0, TAU) } else { plane_geometry(w, hh, 1.0, 1.0) };
        cell_uv(&mut g, cx + 4.0, cy + 4.0, 120.0, 56.0, 1024.0, 512.0);
        let plate = self.mesh(tr(g, x, y, 0.006), &mat, p, &format!("lamp_{id}"));
        // the lamp's body standing out of the panel
        let bm = self.black.clone();
        let body = if round {
            cyl_z(w / 2.0 + 0.003, w / 2.0 + 0.004, 0.008, 16.0)
        } else {
            box_geometry(w + 0.006, hh + 0.006, 0.008)
        };
        self.mesh(tr(body, x, y, 0.0015), &bm, p, "lampBody");
        self.lamps.push(PitLamp { id, material: mat, on, off, lit: false });
        plate
    }

    /// A toggle switch at (x, y) on `p`: the nut and the lever on its pivot (rotation x: + up).
    fn toggle(&mut self, id: &'static str, p: ObjId, x: f64, y: f64, guarded: bool) -> ObjId {
        let metal = self.metal.clone();
        self.mesh(tr(cyl_z(0.0065, 0.0065, 0.005, 12.0), x, y, 0.0025), &metal, p, "toggleNut");
        let piv = self.group(p, &format!("sw_{id}"), x, y, 0.004);
        let lv = self.lever.clone();
        self.mesh(tr(cyl_z(0.0018, 0.0028, 0.022, 8.0), 0.0, 0.0, 0.011), &lv, piv, "toggleLever");
        self.mesh(tr(cyl_z(0.0032, 0.0032, 0.004, 8.0), 0.0, 0.0, 0.022), &lv, piv, "toggleTip");
        if guarded {
            let g = self.group(p, &format!("guard_{id}"), x, y + 0.012, 0.004);
            let red = self.red.clone();
            let mut cover = box_geometry(0.018, 0.03, 0.02);
            cover.translate(0.0, -0.012, 0.012);
            self.mesh(cover, &red, g, "guard");
        }
        self.moving.push(Moving { id, pivot: piv, kind: if guarded { Kind::Guarded } else { Kind::Toggle } });
        piv
    }

    /// A rotary selector or knob (diameter `d`): the skirt, the knob, a pointer bar on its pivot (rotation z).
    fn rotary(&mut self, id: &'static str, p: ObjId, x: f64, y: f64, d: f64, pointer: bool) -> ObjId {
        let r = m::max(d / 2.0, 0.008);
        let black = self.black.clone();
        self.mesh(tr(cyl_z(r * 1.1, r * 1.15, 0.003, 20.0), x, y, 0.0015), &black, p, "knobSkirt");
        let piv = self.group(p, &format!("rot_{id}"), x, y, 0.003);
        let km = self.black.clone();
        let kr = m::min(r * 0.62, 0.014);
        self.mesh(tr(cyl_z(kr, kr * 1.08, 0.014, 16.0), 0.0, 0.0, 0.007), &km, piv, "knob");
        if pointer {
            let lv = self.lever.clone();
            self.mesh(tr(box_geometry(0.004, kr * 2.4, 0.005), 0.0, kr * 0.3, 0.016), &lv, piv, "knobPointer");
        }
        self.moving.push(Moving { id, pivot: piv, kind: Kind::Rotary });
        piv
    }

    /// An instrument: bezel ring (round) or frame (square case), recessed face, glass. `face` is the face's material
    /// and UV cell (x, y, size px of a `cw` canvas).
    #[allow(clippy::too_many_arguments)]
    fn instrument(
        &mut self,
        p: ObjId,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        sq: bool,
        face: (&str, [f64; 3], f64),
        name: &str,
    ) -> f64 {
        let round = h == 0.0;
        let hh = if round { w } else { h };
        // the face: round for every dial, the plate for the two rectangular displays (counters, map)
        let rect_face = !round && (name.contains("tdi") || name.contains("map"));
        let fr = m::min(w, hh) / 2.0 * 0.86;
        let (fm, [ux, uy, us], cw) = face;
        let fm = fm.to_string();
        let mut g =
            if rect_face { plane_geometry(w * 0.86, hh * 0.86, 1.0, 1.0) } else { circle_geometry(fr, 40.0, 0.0, TAU) };
        cell_uv(&mut g, ux, uy, us, us, cw, cw);
        self.mesh(tr(g, x, y, -0.012), &fm, p, &format!("face_{name}"));
        // the bezel: a lathed ring round the hole, standing 6 mm proud
        let bz = self.bezel.clone();
        if rect_face {
            let (a, b) = (w * 0.86 / 2.0, hh * 0.86 / 2.0);
            for [bw, bh, dx, dy] in [
                [2.0 * a + 0.012, 0.006, 0.0, b + 0.003],
                [2.0 * a + 0.012, 0.006, 0.0, -b - 0.003],
                [0.006, 2.0 * b, a + 0.003, 0.0],
                [0.006, 2.0 * b, -a - 0.003, 0.0],
            ] {
                self.mesh(tr(box_geometry(bw, bh, 0.024), x + dx, y + dy, -0.006), &bz, p, "bezel");
            }
        } else {
            let pts = [
                Vector2::new(fr + 0.001, -0.016),
                Vector2::new(fr + 0.001, 0.002),
                Vector2::new(fr + 0.004, 0.006),
                Vector2::new(fr + 0.007, 0.006),
                Vector2::new(fr + 0.009, 0.002),
            ];
            let mut g = lathe_geometry(&pts, 32.0, 0.0, TAU);
            g.rotate_x(PI / 2.0);
            self.mesh(tr(g, x, y, 0.0), &bz, p, "bezel");
        }
        if sq && !rect_face {
            // the square case's flange on the panel, with its four screws
            let s = m::max(w, hh) / 2.0;
            for [bw, bh, dx, dy] in [
                [2.0 * s, 0.005, 0.0, s - 0.0025],
                [2.0 * s, 0.005, 0.0, -s + 0.0025],
                [0.005, 2.0 * s, s - 0.0025, 0.0],
                [0.005, 2.0 * s, -s + 0.0025, 0.0],
            ] {
                self.mesh(tr(box_geometry(bw, bh, 0.004), x + dx, y + dy, 0.002), &bz, p, "caseFlange");
            }
            let metal = self.metal.clone();
            for [sx, sy] in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]] {
                self.mesh(
                    tr(cyl_z(0.0022, 0.0022, 0.002, 8.0), x + sx * (s - 0.006), y + sy * (s - 0.006), 0.004),
                    &metal,
                    p,
                    "screw",
                );
            }
        }
        // the glass
        let gm = self.glass.clone();
        let gg = if rect_face {
            plane_geometry(w * 0.86, hh * 0.86, 1.0, 1.0)
        } else {
            circle_geometry(fr + 0.001, 32.0, 0.0, TAU)
        };
        let o = self.mesh(tr(gg, x, y, 0.003), &gm, p, "glass");
        self.md.scene.meshes.get_mut(&o).unwrap().render_order = 4.0;
        fr
    }

    /// A geometry needle on a face of radius `fr` at (x, y): white, tapered, with its hub.
    fn needle(&mut self, p: ObjId, x: f64, y: f64, fr: f64, len: f64, reads: Reads, face: Face) -> ObjId {
        let piv = self.group(p, "needle", x, y, -0.007);
        let nm = self.needle.clone();
        let sh = Shape::from_points(&[
            Vector2::new(-fr * 0.035, -fr * 0.18),
            Vector2::new(fr * 0.035, -fr * 0.18),
            Vector2::new(fr * 0.018, fr * len),
            Vector2::new(0.0, fr * len + fr * 0.04),
            Vector2::new(-fr * 0.018, fr * len),
        ]);
        let g = extrude_geometry(
            &[&sh],
            &ExtrudeOptions { depth: 0.0012, bevel_enabled: false, ..ExtrudeOptions::default() },
        );
        self.mesh(g, &nm, piv, "needle");
        let black = self.black.clone();
        self.mesh(tr(cyl_z(fr * 0.08, fr * 0.08, 0.003, 12.0), 0.0, 0.0, 0.0015), &black, piv, "needleHub");
        self.needles.push(Needle { pivot: piv, reads, face });
        piv
    }

    /// A panel face: the outline (m) extruded 30 mm deep behind z 0, with a hole per instrument.
    fn face(&mut self, p: ObjId, outline: &[[f64; 2]], holes: &[(f64, f64, f64, f64)], name: &str) {
        let mut sh = Shape::from_points(&outline.iter().map(|&[x, y]| Vector2::new(x, y)).collect::<Vec<_>>());
        for &(x, y, w, h) in holes {
            let mut hp = Path::new();
            if h == 0.0 {
                hp.absarc(x, y, w, 0.0, TAU, true);
            } else {
                hp.move_to(x - w / 2.0, y - h / 2.0);
                hp.line_to(x + w / 2.0, y - h / 2.0);
                hp.line_to(x + w / 2.0, y + h / 2.0);
                hp.line_to(x - w / 2.0, y + h / 2.0);
                hp.close_path();
            }
            sh.holes.push(hp);
        }
        let mut g = extrude_geometry(
            &[&sh],
            &ExtrudeOptions {
                depth: 0.026,
                bevel_enabled: true,
                bevel_thickness: 0.002,
                bevel_size: Some(0.002),
                bevel_segments: 1,
                curve_segments: 12,
                ..ExtrudeOptions::default()
            },
        );
        g.translate(0.0, 0.0, -0.028);
        let pm = self.panel.clone();
        self.mesh(g, &pm, p, name);
        // the instrument cases' dark back
        let back = Shape::from_points(&outline.iter().map(|&[x, y]| Vector2::new(x, y)).collect::<Vec<_>>());
        let mut g = extrude_geometry(
            &[&back],
            &ExtrudeOptions { depth: 0.002, bevel_enabled: false, ..ExtrudeOptions::default() },
        );
        g.translate(0.0, 0.0, -0.032);
        let bm = self.black.clone();
        self.mesh(g, &bm, p, "panelBack");
    }

    /// A console title on its own small plate (a cell of `sr71pit.titles`).
    fn title(&mut self, text: &str, p: ObjId, x: f64, y: f64, w: f64) {
        if text.is_empty() {
            return;
        }
        let i = self.titles.len();
        self.titles.push(text.to_string());
        let (cx, cy) = ((i % 4) as f64 * 256.0, (i / 4) as f64 * 48.0);
        let mut g = plane_geometry(w, w * 48.0 / 256.0, 1.0, 1.0);
        cell_uv(&mut g, cx, cy, 256.0, 48.0, 1024.0, 512.0);
        let tm = self.titles_m.clone();
        self.mesh(tr(g, x, y, 0.0015), &tm, p, "title");
    }
}

/// Builds one item of the pilot's panel into its section group (`ox`: the section's seam in p11 px; `dir` +1 for
/// the centre and right sections, -1 for the left wing measured outward from its seam).
fn build_item(b: &mut B, it: &Item, p: ObjId, ox: f64, slots: &[crate::sr71cockpit::Slot]) {
    let [px, py] = t::p2m(it.x, it.y);
    let [sx, _] = t::p2m(ox, 0.0);
    let (x, y) = (px - sx, py);
    let s = t::PX_PER_M;
    let (w, h) = (it.w / s, it.h / s);
    match it.kind {
        Kind::Atlas(key) => {
            let sl = slots.iter().find(|sl| sl.key == key).expect("atlas cell");
            let am = b.atlas_face.clone();
            b.instrument(p, x, y, w, h, it.sq, (&am, [sl.x, sl.y, sl.w], 1024.0), it.id);
        }
        Kind::Own(f) => {
            let [cx, cy] = face_cell(f);
            let om = b.own_face.clone();
            let fr = b.instrument(p, x, y, w, h, it.sq, (&om, [cx, cy, CELL], 1024.0), it.id);
            match f {
                Face::Spike => {
                    b.needle(p, x, y, fr, 0.84, Reads::Spike(0), f);
                    b.needle(p, x, y, fr, 0.66, Reads::Spike(1), f);
                }
                Face::Bypass => {
                    b.needle(p, x, y, fr, 0.84, Reads::Bypass(0), f);
                    b.needle(p, x, y, fr, 0.66, Reads::Bypass(1), f);
                }
                Face::Fuel => {
                    b.needle(p, x, y, fr, 0.84, Reads::Fuel, f);
                    // the totaliser drum's plate over the face's window
                    let lm = b.md.add_material(Material {
                        kind: MaterialKind::Basic,
                        map: Some("sr71pit.live".into()),
                        tone_mapped: false,
                        color: Color::from_hex(0xe0e0e0 as f64),
                        ..Material::default()
                    });
                    // the face cell spans the disc's diameter: its window (0.3-0.7 w across, 0.66-0.78 w down) is 0.8 fr
                    // wide, 0.24 fr tall, 0.44 fr under the centre
                    let mut g = plane_geometry(fr * 0.8, fr * 0.24, 1.0, 1.0);
                    cell_uv(&mut g, 0.0, 0.0, 256.0, 64.0, 256.0, 64.0);
                    b.mesh(tr(g, x, y - fr * 0.44, -0.0115), &lm, p, "fuelDrum");
                }
                Face::Cabin => {
                    b.needle(p, x, y, fr, 0.84, Reads::Cabin, f);
                }
                _ => {
                    let rest = match f {
                        Face::LiqN => REST.liq_n,
                        Face::LiqNLitres => REST.liq_n_l,
                        Face::Cg => REST.cg,
                        Face::FuelTank => REST.tank_psi,
                        Face::TempF => REST.temp_f,
                        Face::Lox => REST.lox,
                        _ => REST.roll_trim,
                    };
                    b.needle(p, x, y, fr, 0.84, Reads::Rest(rest), f);
                }
            }
        }
        Kind::Lamp(c) => {
            let legend = match it.id {
                "lampMC" => "MASTER|CAUTION",
                "lampKEAS" => "KEAS",
                "lampNWS" => "NWS",
                "lampRefuel" => "READY|DISC",
                "lampUnstL" => "L|UNSTART",
                "lampUnstR" => "R|UNSTART",
                "lampRsoEj" => "RSO|EJECTED",
                _ => "",
            };
            b.lamp(it.id, legend, c, p, x, y, w, h);
        }
        Kind::LampColumn(c, n) => {
            let bm = b.black.clone();
            b.mesh(tr(box_geometry(w, h, 0.006), x, y, 0.001), &bm, p, "lampColumn");
            let ch = h / n as f64;
            const SEQ: [&str; 7] = ["lampSeq1", "lampSeq2", "lampSeq3", "lampSeq4", "lampSeq5", "lampSeq6", "lampSeq7"];
            for (i, id) in SEQ.iter().enumerate().take(n) {
                b.lamp(id, "", c, p, x, y + h / 2.0 - ch * (i as f64 + 0.5), w * 0.7, ch * 0.8);
            }
        }
        Kind::Toggle => {
            b.toggle(it.id, p, x, y, false);
        }
        Kind::Guarded => {
            b.toggle(it.id, p, x, y, true);
        }
        Kind::Rotary => {
            b.rotary(it.id, p, x, y, w, true);
        }
        Kind::Knob => {
            b.rotary(it.id, p, x, y, w, false);
        }
        Kind::Button => {
            let bm = b.black.clone();
            b.mesh(tr(box_geometry(w + 0.004, h + 0.004, 0.004), x, y, 0.002), &bm, p, "buttonBody");
            let cap = b.mat(0x3a3c3e, "dark");
            let o = b.mesh(tr(box_geometry(w * 0.8, h * 0.8, 0.008), 0.0, 0.0, 0.0), &cap, p, "buttonCap");
            b.md.graph[o].position = v(x, y, 0.006);
            b.moving.push(Moving { id: it.id, pivot: o, kind: Kind::Button });
        }
        Kind::ChuteHandle => {
            // the yellow T-handle on its shaft, pulled straight out toward the pilot when the chute is deployed
            let piv = b.group(p, "chuteHandle", x, y, 0.0);
            let mt = b.metal.clone();
            b.mesh(tr(cyl_z(0.004, 0.004, 0.03, 8.0), 0.0, 0.0, 0.015), &mt, piv, "chuteShaft");
            let ym = b.yellow.clone();
            b.mesh(tr(box_geometry(w, h, 0.014), 0.0, 0.0, 0.034), &ym, piv, "chuteGrip");
            b.moving.push(Moving { id: it.id, pivot: piv, kind: Kind::ChuteHandle });
        }
        Kind::GearHandle => {
            // the wheel-shaped knob on its lever, with the red light in it (lit while the gear is in transit)
            let piv = b.group(p, "gearHandle", x, y, 0.004);
            let mt = b.metal.clone();
            let mut lv = box_geometry(0.012, 0.07, 0.012);
            lv.translate(0.0, 0.035, 0.012);
            b.mesh(lv, &mt, piv, "gearLever");
            let km = b.mat(0xe0e0d8, "paint");
            b.mesh(tr(torus_geometry(0.016, 0.006, 8.0, 16.0, TAU), 0.0, 0.075, 0.02), &km, piv, "gearKnob");
            let lamp = b.lamp("lampGearHandle", "", 0xff2010, piv, 0.0, 0.075, 0.014, 0.0);
            b.md.graph[lamp].position.z = 0.022;
            b.moving.push(Moving { id: it.id, pivot: piv, kind: Kind::GearHandle });
        }
        Kind::Title => {}
    }
}

/// The holes an item cuts in the panel face (x, y, radius or w, h; h 0 round), in its section's frame.
fn holes_of(it: &Item, ox: f64) -> Option<(f64, f64, f64, f64)> {
    let [px, py] = t::p2m(it.x, it.y);
    let [sx, _] = t::p2m(ox, 0.0);
    let s = t::PX_PER_M;
    match it.kind {
        Kind::Atlas(_) | Kind::Own(_) => {
            let (w, h) = (it.w / s, it.h / s);
            let rect = h != 0.0 && (it.id == "tdi" || it.id == "map");
            if rect {
                Some((px - sx, py, w * 0.86 + 0.012, h * 0.86 + 0.012))
            } else {
                Some((px - sx, py, m::min(w, if h == 0.0 { w } else { h }) / 2.0 * 0.86 + 0.0012, 0.0))
            }
        }
        _ => None,
    }
}

fn section_of(it: &Item) -> usize {
    if it.x < t::SEAM_L {
        0
    } else if it.x > t::SEAM_R {
        2
    } else {
        1
    }
}

/// A console (estimated): its body, its panels with what is on them, the titles. `inboard_x` is the console's
/// inboard edge (m, signed), `s` -1 left, +1 right; the top at `top_y`, the forward end at `z0`.
#[allow(clippy::too_many_arguments)]
fn console(b: &mut B, g: ObjId, panels: &[ConsolePanel], s: f64, inboard_x: f64, top_y: f64, z0: f64, len: f64) {
    let w = t::CONSOLE_W;
    let cx = inboard_x + s * w / 2.0;
    let grey = b.grey.clone();
    b.mesh(tr(box_geometry(w, 0.40, len), cx, top_y - 0.20 - 0.003, z0 + len / 2.0), &grey, g, "consoleBody");
    // the top: x across (inboard -> outboard is u 0 -> 1), z aft; panels face up
    let top = b.group(g, "consoleTop", cx, top_y, z0);
    b.md.graph[top].set_rotation(Euler::new(-PI / 2.0, 0.0, 0.0, Order::XYZ));
    // in `top`'s frame: x across (+ right), y forward (- aft), z up
    let ux = |u: f64| -s * w / 2.0 + s * u * w;
    for cp in panels {
        let (x0, x1) = (ux(cp.u0), ux(cp.u1));
        let (pw, pl) = ((x1 - x0).abs(), (cp.z1 - cp.z0) * len);
        let (pcx, pcy) = ((x0 + x1) / 2.0, -(cp.z0 + cp.z1) / 2.0 * len);
        let pm = b.panel.clone();
        if !matches!(cp.fill, Fill::Quadrant) {
            b.mesh(tr(box_geometry(pw - 0.004, pl - 0.004, 0.004), pcx, pcy, 0.002), &pm, top, "consolePanel");
            let mt = b.metal.clone();
            for [dx, dy] in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]] {
                b.mesh(
                    tr(
                        cyl_z(0.0025, 0.0025, 0.002, 8.0),
                        pcx + dx * (pw / 2.0 - 0.008),
                        pcy + dy * (pl / 2.0 - 0.008),
                        0.005,
                    ),
                    &mt,
                    top,
                    "dzus",
                );
            }
        }
        let pg = b.group(top, "panel", pcx, pcy, 0.004);
        if !cp.title.is_empty() {
            b.title(cp.title, pg, 0.0, pl / 2.0 - 0.012, m::min(pw * 0.9, 0.12));
        }
        // the panel's own fractions: u across (inboard 0), v aft (forward edge 0)
        let pos =
            |u: f64, vv: f64| ((if s < 0.0 { pw / 2.0 - u * pw } else { -pw / 2.0 + u * pw }), pl / 2.0 - vv * pl);
        match cp.fill {
            Fill::Quadrant => {}
            Fill::Items(items) => {
                for &(id, _legend, kind, u, vv) in items {
                    let (x, y) = pos(u, vv);
                    match kind {
                        Kind::Toggle => {
                            b.toggle(id, pg, x, y, false);
                        }
                        Kind::Guarded => {
                            b.toggle(id, pg, x, y, true);
                        }
                        Kind::Rotary => {
                            b.rotary(id, pg, x, y, 0.03, true);
                        }
                        Kind::Knob => {
                            b.rotary(id, pg, x, y, 0.03, false);
                        }
                        Kind::Lamp(c) => {
                            b.lamp(id, "", c, pg, x, y, 0.016, 0.012);
                        }
                        Kind::Button => {
                            let bm = b.black.clone();
                            b.mesh(tr(box_geometry(0.018, 0.012, 0.006), x, y, 0.003), &bm, pg, "button");
                        }
                        _ => {}
                    }
                }
            }
            Fill::Unread(nk, ns) => {
                // the places are not settled by the photographs: knobs in a row, toggles in a row below
                let rows = usize::from(nk > 0) + usize::from(ns > 0);
                let mut row = 0;
                for (n, knob) in [(nk, true), (ns, false)] {
                    if n == 0 {
                        continue;
                    }
                    let vv = (row as f64 + 0.5) / rows as f64 * 0.8 + 0.15;
                    for i in 0..n {
                        let u = (i as f64 + 0.5) / n as f64;
                        let (x, y) = pos(u, vv);
                        if knob {
                            let km = b.black.clone();
                            b.mesh(tr(cyl_z(0.008, 0.009, 0.012, 12.0), x, y, 0.006), &km, pg, "knob");
                        } else {
                            let mt = b.metal.clone();
                            b.mesh(tr(cyl_z(0.005, 0.005, 0.004, 8.0), x, y, 0.002), &mt, pg, "toggleNut");
                            let lv = b.lever.clone();
                            let mut l = cyl_z(0.0016, 0.0025, 0.018, 6.0);
                            l.rotate_x(0.35);
                            b.mesh(tr(l, x, y, 0.012), &lv, pg, "toggleLever");
                        }
                    }
                    row += 1;
                }
            }
            Fill::Breakers(nc, nr) => {
                let bk = b.black.clone();
                let o = b.mesh(cyl_z(0.0042, 0.0048, 0.01, 10.0), &bk, pg, "breakers");
                let mut ms = Vec::new();
                for r in 0..nr {
                    for c in 0..nc {
                        let (x, y) = pos((c as f64 + 0.5) / nc as f64, (r as f64 + 0.5) / nr as f64 * 0.86 + 0.1);
                        ms.push(Matrix4::compose(
                            Vector3::new(x, y, 0.005),
                            Quaternion::IDENTITY,
                            Vector3::new(1.0, 1.0, 1.0),
                        ));
                    }
                }
                b.md.instances.push((o, ms));
            }
            Fill::Blank => {}
        }
    }
}

/// Builds the native cockpit (both seats) in the airframe's frame, as `build_sr71_cockpit` does.
pub fn build_sr71_pit() -> Sr71Pit {
    let port = build_sr71_cockpit();
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "sr71Pit".into();
    let mats = |md: &mut Model, c: u32, r: &'static str| k::m_mat(md, "", c, &opts(r));
    // the panels' black, the bezels' black, the tub's and consoles' grey (p10, p12: FS 36118-like grey, black panels)
    let panel = mats(&mut md, 0x16171a, "dark");
    let bezel = mats(&mut md, 0x0d0e10, "dark");
    let black = mats(&mut md, 0x0b0b0c, "dark");
    let metal = mats(&mut md, 0x9a9c9e, "metal");
    let lever = mats(&mut md, 0xd8d8d2, "metal");
    let red = mats(&mut md, 0xa01810, "paint");
    let yellow = mats(&mut md, 0xe6c21e, "paint");
    let grey = k::m_mat(&mut md, "", 0x5a6068, &Opts { side: Some(Side::Double), ..opts("paint") });
    let needle = md.add_material(Material {
        kind: MaterialKind::Basic,
        color: Color::from_hex(0xf2f2ea as f64),
        tone_mapped: false,
        ..Material::default()
    });
    let glass = k::glass_mat(&mut md, "", 0x9fb4c0, 0.08);
    let atlas_face = md.add_material(Material {
        kind: MaterialKind::Basic,
        map: Some("sr71cockpit.atlas".into()),
        tone_mapped: false,
        color: Color::from_hex(0xe4e4e4 as f64),
        ..Material::default()
    });
    let own_face = md.add_material(Material {
        kind: MaterialKind::Basic,
        map: Some("sr71pit.faces".into()),
        tone_mapped: false,
        color: Color::from_hex(0xe4e4e4 as f64),
        ..Material::default()
    });
    let plac = md.add_material(Material {
        kind: MaterialKind::Lambert,
        map: Some("sr71pit.plac".into()),
        emissive: Color::from_hex(0xffffff as f64),
        emissive_map: Some("sr71pit.plac".into()),
        emissive_intensity: 0.35,
        alpha_test: 0.5,
        ..Material::default()
    });
    let titles_m = md.add_material(Material {
        kind: MaterialKind::Lambert,
        map: Some("sr71pit.titles".into()),
        emissive: Color::from_hex(0xffffff as f64),
        emissive_map: Some("sr71pit.titles".into()),
        emissive_intensity: 0.35,
        alpha_test: 0.5,
        ..Material::default()
    });
    let mut b = B {
        md,
        canvases: Vec::new(),
        needles: Vec::new(),
        moving: Vec::new(),
        lamps: Vec::new(),
        lamp_cells: Vec::new(),
        titles: Vec::new(),
        panel,
        bezel,
        glass,
        needle,
        black,
        metal,
        lever,
        red,
        yellow,
        grey,
        atlas_face,
        own_face,
        plac,
        titles_m,
    };
    for c in &port.canvases {
        if c.name == "sr71cockpit.atlas"
            || c.name.ends_with("viewsight")
            || c.name.ends_with("rsoDisplay")
            || c.name.ends_with("obc")
        {
            b.canvases.push(c.clone());
        }
    }
    b.canvas("sr71pit.faces", 1024, 1024);
    b.canvas("sr71pit.plac", 2048, 1152);
    b.canvas("sr71pit.lamps", 1024, 512);
    b.canvas("sr71pit.titles", 1024, 512);
    b.canvas("sr71pit.live", 256, 64);

    // ---- the pilot's panel: three sections (left wing, centre, right wing), each its own face
    let eye = Sr71M::eye();
    let pp = b.group(g, "panelFwd", eye[0], eye[1] - PANEL_DROP, eye[2] - PANEL_DIST);
    b.md.graph[pp].set_rotation(Euler::new(-PANEL_TILT, 0.0, 0.0, Order::XYZ));
    let [sl, _] = t::p2m(t::SEAM_L, 0.0);
    let [sr, _] = t::p2m(t::SEAM_R, 0.0);
    let left = b.group(pp, "wingL", sl, 0.0, 0.0);
    b.md.graph[left].set_rotation(Euler::new(0.0, t::FOLD, 0.0, Order::XYZ));
    let centre = b.group(pp, "centre", 0.0, 0.0, 0.0);
    let right = b.group(pp, "wingR", sr, 0.0, 0.0);
    b.md.graph[right].set_rotation(Euler::new(0.0, -t::FOLD, 0.0, Order::XYZ));
    let sections = [
        (left, t::SEAM_L, t::TOP[0][0], t::SEAM_L),
        (centre, t::ORIGIN[0], t::SEAM_L, t::SEAM_R),
        (right, t::SEAM_R, t::SEAM_R, t::TOP[t::TOP.len() - 1][0]),
    ];
    for (si, &(grp, ox, xa, xb)) in sections.iter().enumerate() {
        // the outline: the foot, up the near edge, along the top, down the far edge
        let mut pts: Vec<[f64; 2]> = Vec::new();
        let pm = |x: f64, y: f64| {
            let [px, py] = t::p2m(x, y);
            let [sx, _] = t::p2m(ox, 0.0);
            [px - sx, py]
        };
        pts.push(pm(xa, t::BOTTOM));
        pts.push(pm(xa, t::top_at(xa)));
        for p in t::TOP.iter().filter(|p| p[0] > xa && p[0] < xb) {
            pts.push(pm(p[0], p[1]));
        }
        pts.push(pm(xb, t::top_at(xb)));
        pts.push(pm(xb, t::BOTTOM));
        pts.reverse();
        let holes: Vec<_> =
            t::PANEL.iter().filter(|it| section_of(it) == si).filter_map(|it| holes_of(it, ox)).collect();
        b.face(grp, &pts, &holes, "panelFace");
        // the placards: this section's part of `sr71pit.plac` (2048 x 1152 over p11's x -40..2008, y 0..1152)
        let [a0, a1] = [pm(xa, 0.0)[0], pm(xb, 0.0)[0]];
        let (y0, y1) = (t::p2m(0.0, 0.0)[1], t::p2m(0.0, t::BOTTOM)[1]);
        let mut pg = plane_geometry(a1 - a0, y0 - y1, 1.0, 1.0);
        cell_uv(&mut pg, xa + 40.0, 0.0, xb - xa, t::BOTTOM, 2048.0, 1152.0);
        let pl = b.plac.clone();
        b.mesh(tr(pg, (a0 + a1) / 2.0, (y0 + y1) / 2.0, 0.0006), &pl, grp, "placards");
        for it in t::PANEL.iter().filter(|it| section_of(it) == si) {
            build_item(&mut b, it, grp, ox, &port.slots);
        }
    }
    // the glare shield: a hood over the centre section's top, back to the windscreen
    {
        let pts: Vec<Vector2> = {
            let mut p: Vec<Vector2> = t::TOP
                .iter()
                .filter(|p| p[0] >= t::SEAM_L && p[0] <= t::SEAM_R)
                .map(|p| {
                    let [x, y] = t::p2m(p[0], p[1]);
                    Vector2::new(x, y + 0.012)
                })
                .collect();
            let back: Vec<Vector2> = p.iter().rev().map(|q| Vector2::new(q.x, q.y - 0.01)).collect();
            p.extend(back);
            p
        };
        let mut gg = extrude_geometry(
            &[&Shape::from_points(&pts)],
            &ExtrudeOptions { depth: 0.30, bevel_enabled: false, ..ExtrudeOptions::default() },
        );
        gg.translate(0.0, 0.0, -0.30);
        let bm = b.black.clone();
        b.mesh(gg, &bm, pp, "glareshield");
    }

    // ---- the consoles, the throttles, the stick, the pedals, the seat
    let cy = eye[1] - t::CONSOLE_DROP;
    let cz0 = eye[2] - t::CONSOLE_FWD;
    console(&mut b, g, &t::LEFT_CONSOLE, -1.0, -0.235, cy, cz0, t::CONSOLE_L);
    console(&mut b, g, &t::RIGHT_CONSOLE, 1.0, 0.235, cy, cz0, t::CONSOLE_L);
    // the throttle quadrant: its drum along the left console's outboard part (p10: "INCREASE FRICTION" on it)
    let qx = -0.235 - t::CONSOLE_W * 0.71;
    let quad = b.group(g, "throttles", qx, cy, cz0 + 0.15);
    {
        let mut d = cylinder_geometry_with(CylinderParams {
            radius_top: 0.09,
            radius_bottom: 0.09,
            height: 0.11,
            radial_segments: 24.0,
            height_segments: 1.0,
            theta_start: 0.0,
            theta_length: PI,
            ..Default::default()
        });
        d.rotate_z(PI / 2.0);
        d.rotate_x(PI / 2.0);
        let gm = b.mat(0x6a7078, "metal");
        b.mesh(tr(d, 0.0, -0.035, 0.0), &gm, quad, "quadrantDrum");
    }
    let mut levers = [quad; 2];
    for (i, dx) in [-0.025, 0.025].into_iter().enumerate() {
        let l = b.group(quad, &format!("throttle{i}"), dx, 0.0, 0.0);
        let mt = b.metal.clone();
        let mut sh = box_geometry(0.014, 0.12, 0.02);
        sh.translate(0.0, 0.06, 0.0);
        b.mesh(sh, &mt, l, "throttleLever");
        let gm = b.mat(0x8a8e92, "metal");
        let mut grip = cyl_z(0.022, 0.022, 0.05, 16.0);
        grip.rotate_y(PI / 2.0);
        b.mesh(tr(grip, 0.0, 0.13, 0.0), &gm, l, "throttleGrip");
        levers[i] = l;
    }
    let stick = b.group(g, "stick", eye[0], eye[1] - 0.95, eye[2] - 0.38);
    {
        let bm = b.black.clone();
        b.mesh(tr(cylinder_geometry(0.05, 0.07, 0.08, 16.0), 0.0, 0.04, 0.0), &bm, stick, "stickBoot");
        b.mesh(tr(cylinder_geometry(0.013, 0.016, 0.36, 12.0), 0.0, 0.25, 0.0), &bm, stick, "stickShaft");
        let mut gr = cylinder_geometry(0.02, 0.024, 0.13, 12.0);
        gr.rotate_x(-0.25);
        b.mesh(tr(gr, 0.0, 0.49, 0.015), &bm, stick, "stickGrip");
        let mut top = box_geometry(0.05, 0.03, 0.06);
        top.rotate_x(-0.25);
        b.mesh(tr(top, 0.0, 0.565, -0.005), &bm, stick, "stickHead");
        let mt = b.metal.clone();
        b.mesh(tr(box_geometry(0.012, 0.02, 0.014), 0.0, 0.52, -0.04), &mt, stick, "stickTrigger");
    }
    let mut pedals = [g; 2];
    for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
        let mut pg = box_geometry(0.09, 0.15, 0.02);
        pg.rotate_x(-0.5);
        let mt = b.mat(0x3a3c3e, "metal");
        let p = b.mesh(pg, &mt, g, "rudderPedal");
        b.md.graph[p].position = v(eye[0] + s * 0.14, eye[1] - 0.95, eye[2] - 0.92);
        pedals[i] = p;
    }
    let ped_z0 = eye[2] - 0.92;
    seat(&mut b, g, eye);

    // ---- the RSO's cockpit
    let er = Sr71M::eye_rso();
    let rp = b.group(g, "panelRSO", er[0], er[1] - RSO_DROP, er[2] - RSO_DIST);
    b.md.graph[rp].set_rotation(Euler::new(-RSO_TILT, 0.0, 0.0, Order::XYZ));
    {
        let [sx, sy, srad] = t::RSO_SIGHT;
        let [dx, dy, dw, dh] = t::RSO_DISPLAY;
        let mut holes = vec![(sx, sy, srad, 0.0), (dx, dy, dw, dh)];
        for &(_, _, kind, x, y, w, h) in &t::RSO_PANEL {
            if matches!(kind, Kind::Atlas(_) | Kind::Own(_)) {
                holes.push((x, y, m::min(w, if h == 0.0 { w } else { h }) / 2.0 * 0.86 + 0.0012, 0.0));
            }
        }
        b.face(rp, &t::RSO_OUTLINE, &holes, "rsoFace");
        // the viewsight: its screen (the port's live drawing) recessed in its hood
        let vs = b.md.add_material(Material {
            kind: MaterialKind::Basic,
            map: Some("sr71cockpit.viewsight".into()),
            tone_mapped: false,
            ..Material::default()
        });
        b.mesh(tr(circle_geometry(srad, 40.0, 0.0, TAU), sx, sy, -0.02), &vs, rp, "viewsightScreen");
        let mut hood = cylinder_geometry_with(CylinderParams {
            radius_top: srad + 0.01,
            radius_bottom: srad + 0.016,
            height: 0.12,
            radial_segments: 32.0,
            height_segments: 1.0,
            open_ended: true,
            ..Default::default()
        });
        hood.rotate_x(PI / 2.0);
        let gm = b.grey.clone();
        b.mesh(tr(hood, sx, sy, 0.04), &gm, rp, "viewsightHood");
        // the display: the port's live drawing in a grey frame (p9: a grey bezel with screws)
        let dm = b.md.add_material(Material {
            kind: MaterialKind::Basic,
            map: Some("sr71cockpit.rsoDisplay".into()),
            tone_mapped: false,
            ..Material::default()
        });
        b.mesh(tr(plane_geometry(dw, dh, 1.0, 1.0), dx, dy, -0.015), &dm, rp, "rsoDisplay");
        for [bw, bh, ox, oy] in [
            [dw + 0.05, 0.025, 0.0, dh / 2.0 + 0.0125],
            [dw + 0.05, 0.025, 0.0, -dh / 2.0 - 0.0125],
            [0.025, dh, dw / 2.0 + 0.0125, 0.0],
            [0.025, dh, -dw / 2.0 - 0.0125, 0.0],
        ] {
            b.mesh(tr(box_geometry(bw, bh, 0.03), dx + ox, dy + oy, 0.0), &gm, rp, "displayFrame");
        }
        let gl = b.glass.clone();
        b.mesh(tr(plane_geometry(dw, dh, 1.0, 1.0), dx, dy, 0.002), &gl, rp, "displayGlass");
        for &(id, _legend, kind, x, y, w, h) in &t::RSO_PANEL {
            match kind {
                Kind::Atlas(key) => {
                    let slv = port.slots.iter().find(|sl| sl.key == key).expect("atlas cell");
                    let am = b.atlas_face.clone();
                    b.instrument(rp, x, y, w, h, false, (&am, [slv.x, slv.y, slv.w], 1024.0), id);
                }
                Kind::Own(f) => {
                    let [cx, cyy] = face_cell(f);
                    let om = b.own_face.clone();
                    let fr = b.instrument(rp, x, y, w, h, false, (&om, [cx, cyy, CELL], 1024.0), id);
                    let reads = match f {
                        Face::Cabin => Reads::Cabin,
                        Face::Cg => Reads::Rest(REST.cg),
                        _ => Reads::Rest(REST.lox),
                    };
                    b.needle(rp, x, y, fr, 0.84, reads, f);
                }
                Kind::Lamp(c) => {
                    b.lamp(id, if id == "rsoFwdTr" { "FWD|TRANSFER" } else { "" }, c, rp, x, y, w, h);
                }
                Kind::Toggle => {
                    b.toggle(id, rp, x, y, false);
                }
                Kind::Rotary => {
                    b.rotary(id, rp, x, y, w, true);
                }
                Kind::Knob => {
                    b.rotary(id, rp, x, y, w, false);
                }
                Kind::Button => {
                    // the blank plate where equipment was removed (p9)
                    let bm = b.black.clone();
                    b.mesh(tr(box_geometry(w, h, 0.006), x, y, 0.003), &bm, rp, "blankPlate");
                }
                _ => {}
            }
        }
        // the row of push buttons under the left column (p9: eight, legends unread)
        let bm = b.mat(0x8a8c8e, "metal");
        for i in 0..8 {
            b.mesh(
                tr(cyl_z(0.004, 0.004, 0.006, 10.0), -0.245 + i as f64 * 0.012, -0.19 + i as f64 * 0.004, 0.003),
                &bm,
                rp,
                "pushButton",
            );
        }
        b.title("FACE HEAT", rp, -0.225, -0.125, 0.05);
        b.title("CAMERA", rp, -0.165, -0.09, 0.05);
    }
    let rcy = er[1] - t::CONSOLE_DROP;
    let rcz0 = er[2] - 0.40;
    console(&mut b, g, &t::RSO_LEFT, -1.0, -0.235, rcy, rcz0, 0.6);
    console(&mut b, g, &t::RSO_RIGHT, 1.0, 0.235, rcy, rcz0, 0.6);
    {
        // the NOSE optical bar camera panel the port draws, on the right console aft of the lighting panel (place
        // not settled by any photograph)
        let om = b.md.add_material(Material {
            kind: MaterialKind::Basic,
            map: Some("sr71cockpit.obc".into()),
            tone_mapped: false,
            ..Material::default()
        });
        let mut og = plane_geometry(0.18, 0.056, 1.0, 1.0);
        og.rotate_x(-PI / 2.0);
        b.mesh(tr(og, 0.235 + t::CONSOLE_W / 2.0, rcy + 0.008, rcz0 + 0.6 * 0.28), &om, g, "obcPanel");
    }
    seat(&mut b, g, er);
    // the tubs' floors and walls (grey), the bulkhead between the seats
    let tub = k::m_mat(&mut b.md, "", 0x5f656c, &Opts { side: Some(Side::Double), ..opts("paint") });
    for (e, z0, z1) in [(eye, -1.0, 0.55), (er, -0.75, 0.55)] {
        b.mesh(tr(box_geometry(0.86, 0.02, z1 - z0), e[0], e[1] - 1.02, e[2] + (z0 + z1) / 2.0), &tub, g, "tubFloor");
        for s in [-1.0, 1.0] {
            b.mesh(
                tr(box_geometry(0.02, 0.62, z1 - z0), e[0] + s * 0.44, e[1] - 0.71, e[2] + (z0 + z1) / 2.0),
                &tub,
                g,
                "tubWall",
            );
        }
    }
    let bh = b.mat(0x2a2c2f, "paint");
    b.mesh(tr(box_geometry(0.9, 1.15, 0.03), eye[0], eye[1] - 0.45, eye[2] + 0.56), &bh, g, "bulkhead");

    let B { md, canvases, needles, moving, lamps, lamp_cells, titles, .. } = b;
    let mut pit = Sr71Pit {
        model: md,
        port,
        canvases,
        needles,
        moving,
        lamps,
        levers,
        stick,
        pedals,
        ped_z0,
        panel: pp,
        rso_panel: rp,
        fuel_lb: 0.0,
        redraws: Vec::new(),
        lamp_cells,
        titles,
    };
    pit.set_needles(&Sr71Airframe::parked(), &Sr71Systems::default());
    pit.set_moving(&Sr71Systems::default(), &Sr71Controls::default());
    pit
}

/// An SR-1 ejection seat (p2, p3: black bucket and back, the headrest, the yellow D-ring between the knees).
fn seat(b: &mut B, g: ObjId, e: [f64; 3]) {
    let sg = b.group(g, "seat", e[0], e[1], e[2]);
    let sm = b.mat(0x141516, "dark");
    b.mesh(tr(box_geometry(0.46, 0.62, 0.08), 0.0, -0.48, 0.32), &sm, sg, "seatBack");
    let hr = b.mat(0x8a1a12, "paint");
    b.mesh(tr(box_geometry(0.30, 0.20, 0.14), 0.0, -0.06, 0.30), &hr, sg, "seatHeadrest");
    b.mesh(tr(box_geometry(0.48, 0.14, 0.50), 0.0, -0.86, -0.02), &sm, sg, "seatBucket");
    for s in [-1.0, 1.0] {
        b.mesh(tr(box_geometry(0.03, 0.34, 0.50), s * 0.245, -0.66, -0.02), &sm, sg, "seatSide");
    }
    let mut dr = torus_geometry(0.045, 0.008, 6.0, 14.0, PI);
    dr.rotate_z(PI);
    let ym = b.yellow.clone();
    b.mesh(tr(dr, 0.0, -0.76, -0.27), &ym, sg, "seatDRing");
}

/// Copies `src`'s whole tree under `parent` in `dst` (objects with their transforms, meshes, instances), its
/// materials registered under `prefix` + their key (two models' automatic keys `m<n>` would collide otherwise).
/// For standing a cockpit in an airframe model (the showcase). Returns `src`'s root's copy.
pub fn graft(dst: &mut Model, parent: ObjId, src: &Model, prefix: &str) -> ObjId {
    let mut ids = std::collections::HashMap::new();
    for o in src.graph.subtree(src.root) {
        let n = dst.graph.insert(src.graph[o].clone());
        let p = match src.graph[o].parent() {
            Some(sp) if o != src.root => ids[&sp],
            _ => parent,
        };
        dst.graph.add(p, n);
        ids.insert(o, n);
        if let Some(part) = src.scene.meshes.get(&o) {
            let key = format!("{prefix}{}", part.material);
            if dst.material(&key).is_none() {
                let mut mm = src.material(&part.material).expect("material").clone();
                mm.key = key.clone();
                dst.add_material(mm);
            }
            let mut part = part.clone();
            part.material = key;
            dst.scene.meshes.insert(n, part);
        }
    }
    for (o, list) in &src.instances {
        if let Some(&n) = ids.get(o) {
            dst.instances.push((n, list.clone()));
        }
    }
    ids[&src.root]
}

// ------------------------------------------------------------------------------------------------ per frame

impl Sr71Airframe {
    /// A parked aircraft (engines stopped, level, on the ground) for the cockpit's rest pose.
    pub fn parked() -> Sr71Airframe {
        Sr71Airframe {
            q: Quaternion::IDENTITY,
            vel: Vector3::ZERO,
            keas: 0.0,
            mach: 0.0,
            alt_ft: 0.0,
            alpha: 0.0,
            cit: 15.0,
            sigma: 1.0,
            skin_t: 15.0,
            nz: 1.0,
            nz_max: 1.0,
            trim: 0.0,
            eng: Default::default(),
            dm: None,
        }
    }
}

impl Sr71Pit {
    /// The cockpit's update: the port's (its atlas, displays and their 12 Hz redraws), then this cockpit's own
    /// needles, switches, levers, stick, pedals and lamps.
    pub fn update(&mut self, a: &Sr71Airframe, inp: &Sr71Controls, dt: f64, extra: &Sr71Extra, sys: &Sr71Systems) {
        self.port.update(a, inp, dt, extra);
        self.redraws.clear();
        self.redraws.extend(self.port.redraws().iter().filter(|n| !n.starts_with("sr71cockpit.lamp")).cloned());
        self.set_needles(a, sys);
        self.set_moving(sys, inp);
        for k in 0..2 {
            let thr = match inp.throttle {
                Some(t) => t[k],
                None => a.eng[k].thr,
            };
            // forward (toward the nose, -z) is more power
            let o = self.levers[k];
            self.model.graph[o].set_rotation(Euler::new(0.6 - thr * 1.2, 0.0, 0.0, Order::XYZ));
        }
        let st = self.stick;
        self.model.graph[st].set_rotation(Euler::new(inp.pitch * 0.25, 0.0, -inp.roll * 0.25, Order::XYZ));
        let (p0, p1) = (self.pedals[0], self.pedals[1]);
        self.model.graph[p0].position.z = self.ped_z0 + inp.yaw * 0.05;
        self.model.graph[p1].position.z = self.ped_z0 - inp.yaw * 0.05;
        let unst = |k: usize| a.eng[k].unstart != 0.0 && !a.eng[k].unstart.is_nan();
        let gear_moving = (sys.gear > 0.01 && sys.gear < 0.99) || (sys.gear_cmd != (sys.gear > 0.5));
        let states: Vec<(&'static str, bool)> = vec![
            ("lampUnstL", unst(0)),
            ("lampUnstR", unst(1)),
            ("lampMC", extra.caution),
            ("lampKEAS", a.keas > 440.0),
            ("lampNWS", sys.steer),
            ("lampRefuel", sys.refuel),
            ("lampGearL", sys.gear >= 0.99),
            ("lampGearN", sys.gear >= 0.99),
            ("lampGearR", sys.gear >= 0.99),
            ("lampGearHandle", gear_moving),
            ("lampSasP", !sys.sas[0]),
            ("lampSasR", !sys.sas[1]),
            ("lampSasY", !sys.sas[2]),
        ];
        for l in self.lamps.iter_mut() {
            let on = states.iter().find(|s| s.0 == l.id).map(|s| s.1).unwrap_or(false);
            l.lit = on;
            self.model.material_mut(&l.material).unwrap().color =
                Color::from_hex((if on { l.on } else { l.off }) as f64);
        }
        let lb = sys.fuel_kg.map(|kg| kg * 2.20462).unwrap_or(0.0);
        if self.redraws.iter().any(|n| n == "sr71cockpit.atlas") || lb != self.fuel_lb {
            self.fuel_lb = lb;
            self.redraws.push("sr71pit.live".into());
        }
    }

    fn set_needles(&mut self, a: &Sr71Airframe, sys: &Sr71Systems) {
        for n in &self.needles {
            let val = match n.reads {
                Reads::Spike(k) => a.eng[k].spike * 26.0,
                Reads::Bypass(k) => a.eng[k].bypass * 100.0,
                Reads::Fuel => sys.fuel_kg.map(|kg| kg * 2.20462 / 1000.0).unwrap_or(0.0),
                Reads::Cabin => m::min(a.alt_ft, 26000.0) / 1000.0,
                Reads::Rest(v) => v,
            };
            let ang = face_angle(n.face, val);
            self.model.graph[n.pivot].set_rotation(Euler::new(0.0, 0.0, -ang * D2R, Order::XYZ));
        }
    }

    fn set_moving(&mut self, sys: &Sr71Systems, _inp: &Sr71Controls) {
        for mv in &self.moving {
            let o = mv.pivot;
            match mv.kind {
                Kind::Toggle | Kind::Guarded => {
                    let up = match mv.id {
                        "swRestartL" | "swRestartR" => sys.restart_arm,
                        "swAirRefuel" => sys.refuel,
                        "swSasP" => sys.sas[0],
                        "swSasR" => sys.sas[1],
                        "swSasY" => sys.sas[2],
                        "swApMach" => sys.ap_on && matches!(sys.ap_pitch, 1 | 2),
                        "swApHdg" => sys.ap_on && sys.ap_roll_hdg,
                        "swApNav" => false,
                        // the rest stand in their normal flight position: up (on / normal)
                        "swFuelDump" | "swRsoBailout" | "swIgniter" | "swManFuel" | "swFwdTrans" | "swBit" => false,
                        _ => true,
                    };
                    self.model.graph[o].set_rotation(Euler::new(if up { -0.45 } else { 0.45 }, 0.0, 0.0, Order::XYZ));
                }
                Kind::Rotary => {
                    let ang = match mv.id {
                        // AUTO at 9 o'clock, then Mach 2.2 ... 3.2 clockwise (p11)
                        "rotSpikeL" => {
                            if sys.spike_auto {
                                -90.0
                            } else {
                                -60.0 + sys.spike_manual[0] * 150.0
                            }
                        }
                        "rotSpikeR" => {
                            if sys.spike_auto {
                                -90.0
                            } else {
                                -60.0 + sys.spike_manual[1] * 150.0
                            }
                        }
                        "rotBypL" | "rotBypR" => -90.0,
                        "rotMode" => -60.0,
                        "rotTempSel" => 0.0,
                        _ => 0.0,
                    };
                    self.model.graph[o].set_rotation(Euler::new(0.0, 0.0, -ang * D2R, Order::XYZ));
                }
                Kind::ChuteHandle => {
                    self.model.graph[o].position.z = if sys.chute_pulled { 0.06 } else { 0.0 };
                }
                Kind::GearHandle => {
                    self.model.graph[o].set_rotation(Euler::new(
                        if sys.gear_cmd { 0.5 } else { -0.4 },
                        0.0,
                        0.0,
                        Order::XYZ,
                    ));
                }
                _ => {}
            }
        }
    }

    /// The canvases the last update redrew (draw them with [`Sr71Pit::draw_canvas`]).
    pub fn redraws(&self) -> &[String] {
        &self.redraws
    }

    /// Every canvas the cockpit's materials name.
    pub fn canvas_names(&self) -> Vec<String> {
        self.canvases.iter().map(|c| c.name.clone()).collect()
    }

    /// The named canvas now: the port's atlas and displays as the port draws them; this cockpit's faces, placards,
    /// lamp legends, titles and the fuel totaliser. `None` for a name the cockpit does not have.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        if name.starts_with("sr71cockpit.") {
            return self.port.draw_canvas(name, measure);
        }
        let cv = self.canvases.iter().find(|c| c.name == name)?;
        let mut c = Ctx2d::with_measure(cv.width, cv.height, measure.clone());
        match name {
            "sr71pit.faces" => {
                for f in FACES {
                    let [x, y] = face_cell(f);
                    c.save();
                    c.translate(x, y);
                    draw_face(&mut c, f, CELL);
                    c.restore();
                }
            }
            "sr71pit.plac" => {
                for it in t::PANEL.iter().filter(|it| !it.plac.is_empty()) {
                    let hh = if it.h != 0.0 {
                        it.h
                    } else if it.w != 0.0 {
                        it.w
                    } else {
                        24.0
                    };
                    let y = if matches!(it.kind, Kind::Title) { it.y } else { it.y - hh / 2.0 - 12.0 };
                    txt_full(&mut c, it.plac, it.x + 40.0, y, "#e6e4d8", 13.0, "center", SANS, true);
                }
            }
            "sr71pit.lamps" => {
                for (i, (_, legend)) in self.lamp_cells.iter().enumerate() {
                    let (x, y) = ((i % 8) as f64 * 128.0, (i / 8) as f64 * 64.0);
                    c.set_fill_style("#ffffff");
                    c.fill_rect(x, y, 128.0, 64.0);
                    let lines: Vec<&str> = legend.split('|').filter(|l| !l.is_empty()).collect();
                    let n = lines.len() as f64;
                    for (j, l) in lines.iter().enumerate() {
                        txt_full(
                            &mut c,
                            l,
                            x + 64.0,
                            y + 32.0 + (j as f64 - (n - 1.0) / 2.0) * 20.0,
                            "#111",
                            17.0,
                            "center",
                            SANS,
                            true,
                        );
                    }
                }
            }
            "sr71pit.titles" => {
                for (i, tx) in self.titles.iter().enumerate() {
                    let (x, y) = ((i % 4) as f64 * 256.0, (i / 4) as f64 * 48.0);
                    txt_full(&mut c, tx, x + 128.0, y + 24.0, "#e6e4d8", 26.0, "center", SANS, true);
                }
            }
            "sr71pit.live" => {
                drum(&mut c, 0.0, 0.0, 256.0, 64.0, self.fuel_lb / 100.0, 3, "#f2f2ea", "#050505");
                txt(&mut c, "00", 232.0, 34.0, "#f2f2ea", 18.0);
            }
            _ => return None,
        }
        Some(c.into_tape())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_picture_file_and_every_canvas_drawn() {
        let mut pit = build_sr71_pit();
        let mut nmat = 0;
        for mt in &pit.model.materials {
            nmat += 1;
            assert!(!mt.extra.iter().any(|(k, _)| k == "mapFile"), "a picture file in the native cockpit: {}", mt.key);
            if let Some(map) = &mt.map {
                assert!(pit.canvases.iter().any(|c| &c.name == map), "material maps an unknown canvas {map}");
            }
        }
        assert!(nmat > 10);
        pit.update(
            &Sr71Airframe::parked(),
            &Sr71Controls::default(),
            0.2,
            &Sr71Extra::default(),
            &Sr71Systems::default(),
        );
        let ms: Measure = std::sync::Arc::new(ngc_canvas::stub_measure);
        for n in pit.canvas_names() {
            assert!(pit.draw_canvas(&n, &ms).is_some(), "canvas {n} not drawn");
        }
    }

    #[test]
    fn every_panel_item_built_and_counted() {
        let pit = build_sr71_pit();
        let built: usize = t::PANEL.iter().filter(|i| !t::is_title(i)).count();
        assert_eq!(built, 83);
        // the geometry needles: spike 2, bypass 2, roll trim, temp, cabin, fuel, LIQ N 2, CG, fuel tank; the RSO's 3
        assert_eq!(pit.needles.len(), 12 + 3);
        assert!(pit.lamps.len() >= 20);
    }

    #[test]
    fn needles_read_the_simulation() {
        let mut pit = build_sr71_pit();
        let mut a = Sr71Airframe::parked();
        a.eng[0].spike = 1.0;
        a.eng[1].bypass = 0.5;
        let sys = Sr71Systems { fuel_kg: Some(80000.0 / 2.20462 / 2.0), ..Sr71Systems::default() };
        pit.update(&a, &Sr71Controls::default(), 0.1, &Sr71Extra::default(), &sys);
        let rz = |n: &Needle| pit.model.graph[n.pivot].rotation().z;
        let spike_l = pit.needles.iter().find(|n| n.reads == Reads::Spike(0)).unwrap();
        assert!((rz(spike_l) + face_angle(Face::Spike, 26.0) * D2R).abs() < 1e-12);
        let fuel = pit.needles.iter().find(|n| n.reads == Reads::Fuel).unwrap();
        // 40,000 lb: the top of the dial
        assert!(rz(fuel).abs() < 1e-9);
        let byp_r = pit.needles.iter().find(|n| n.reads == Reads::Bypass(1)).unwrap();
        assert!(rz(byp_r).abs() < 1e-9);
    }

    #[test]
    fn controls_move_with_the_input() {
        let mut pit = build_sr71_pit();
        let a = Sr71Airframe::parked();
        let sys = Sr71Systems::default();
        let inp = Sr71Controls { throttle: Some([0.0, 1.0]), pitch: 1.0, roll: 1.0, yaw: 1.0 };
        pit.update(&a, &inp, 0.1, &Sr71Extra::default(), &sys);
        // throttle forward = the lever leans to the nose (rotation x smaller)
        let r = |o: ObjId, p: &Sr71Pit| p.model.graph[o].rotation().x;
        assert!(r(pit.levers[1], &pit) < r(pit.levers[0], &pit));
        // pitch +1 is a pull (sr71.rs: positive pitch raises the elevons): the stick leans aft (its top to +z);
        // right roll leans it right
        let e = pit.model.graph[pit.stick].rotation();
        assert!(e.x > 0.0 && e.z < 0.0);
        // right pedal forward
        assert!(pit.model.graph[pit.pedals[1]].position.z < pit.model.graph[pit.pedals[0]].position.z);
    }

    #[test]
    fn lamps_follow_the_state() {
        let mut pit = build_sr71_pit();
        let mut a = Sr71Airframe::parked();
        a.eng[1].unstart = 1.0;
        a.keas = 450.0;
        let sys = Sr71Systems { gear: 0.5, ..Sr71Systems::default() };
        pit.update(&a, &Sr71Controls::default(), 0.1, &Sr71Extra { caution: true, ..Sr71Extra::default() }, &sys);
        let lit = |id: &str| pit.lamps.iter().find(|l| l.id == id).unwrap().lit;
        assert!(lit("lampUnstR") && !lit("lampUnstL") && lit("lampMC") && lit("lampKEAS") && lit("lampGearHandle"));
        assert!(!lit("lampGearL"));
    }

    #[test]
    fn triangles() {
        let pit = build_sr71_pit();
        let mut tris = 0usize;
        for (o, part) in &pit.model.scene.meshes {
            let g = &part.geometry;
            let n = match g.index.as_ref() {
                Some(ix) => ix.count() / 3,
                None => g.attribute("position").map(|p| p.count() / 3).unwrap_or(0),
            };
            let inst = pit.model.instances.iter().find(|(i, _)| i == o).map(|(_, l)| l.len()).unwrap_or(1);
            tris += n * inst;
        }
        println!("sr71pit: {} meshes, {tris} triangles (instances counted)", pit.model.scene.meshes.len());
        assert!(tris > 20_000 && tris < 400_000, "{tris}");
    }
}

/// The configuration tables as markdown (for the findings): `cargo test -p ngc-models-air --lib print_config --
/// --ignored --nocapture`.
#[cfg(test)]
mod table {
    use super::*;

    fn status(kind: Kind, id: &str) -> &'static str {
        match kind {
            Kind::Atlas(_) => "(b) the port's live face, recessed behind bezel and glass",
            Kind::Own(Face::Spike | Face::Bypass | Face::Fuel | Face::Cabin) => "(a) geometry needle, live",
            Kind::Own(_) => "(a) geometry needle at its rest value (no simulation value)",
            Kind::Lamp(_) | Kind::LampColumn(..) => match id {
                "lampUnstL" | "lampUnstR" | "lampMC" | "lampKEAS" | "lampNWS" | "lampRefuel" | "lampGearL"
                | "lampGearN" | "lampGearR" | "lampSasP" | "lampSasR" | "lampSasY" => "built, live",
                _ => "built, dark (no simulation value)",
            },
            Kind::Toggle | Kind::Guarded => match id {
                "swRestartL" | "swRestartR" | "swAirRefuel" | "swSasP" | "swSasR" | "swSasY" | "swApMach"
                | "swApHdg" => "(a) built, lever live",
                _ => "built, lever in its normal position",
            },
            Kind::Rotary => match id {
                "rotSpikeL" | "rotSpikeR" => "(a) built, pointer live",
                _ => "built, pointer at a fixed position",
            },
            Kind::ChuteHandle | Kind::GearHandle => "(a) built, live",
            Kind::Knob | Kind::Button => "built (static)",
            Kind::Title => "placard only",
        }
    }

    #[test]
    #[ignore]
    fn print_config() {
        let (e, r) = (Sr71M::eye(), Sr71M::eye_rso());
        println!("EYES {:?} {:?} GROUND_Y {}", e, r, Sr71M::GROUND_Y);
        println!("| id | legend as read | centre on p11 (px) | case (px) | panel frame (m) | status |");
        println!("|---|---|---|---|---|---|");
        for it in t::PANEL {
            let [x, y] = t::p2m(it.x, it.y);
            let case = if it.w == 0.0 {
                "-".to_string()
            } else if it.h == 0.0 {
                format!("{}", it.w)
            } else {
                format!("{} x {}", it.w, it.h)
            };
            println!(
                "| `{}` | {} | {}, {} | {} | {:.3}, {:.3} | {} |",
                it.id,
                it.legend,
                it.x,
                it.y,
                case,
                x,
                y,
                status(it.kind, it.id)
            );
        }
        for (name, list) in [("left console", &t::LEFT_CONSOLE[..]), ("right console", &t::RIGHT_CONSOLE[..])] {
            println!("\n| {name}: panel | span aft of the forward end (m) | contents | read on | status |");
            println!("|---|---|---|---|---|");
            for cp in list {
                let what = match cp.fill {
                    Fill::Quadrant => "throttle quadrant, two levers".to_string(),
                    Fill::Items(items) => items.iter().map(|i| i.1).collect::<Vec<_>>().join("; "),
                    Fill::Breakers(c, r) => format!("{} circuit breakers", c * r),
                    Fill::Unread(k, s) => format!("{k} knobs, {s} toggles: legends unread, places not settled"),
                    Fill::Blank => "blank plate".into(),
                };
                let st = match cp.fill {
                    Fill::Unread(..) => "built as knobs and toggles in rows (places estimated)",
                    Fill::Blank => "blank plate (not sourced)",
                    _ => "built",
                };
                println!(
                    "| {} | {:.2} - {:.2} | {} | {} | {} |",
                    if cp.title.is_empty() { "(unread)" } else { cp.title },
                    cp.z0 * t::CONSOLE_L,
                    cp.z1 * t::CONSOLE_L,
                    what,
                    cp.src,
                    st
                );
            }
        }
        println!("\n| RSO panel: id | legend as read | place (m, estimated) | status |");
        println!("|---|---|---|---|");
        for &(id, legend, kind, x, y, _, _) in &t::RSO_PANEL {
            println!("| `{id}` | {legend} | {x:.3}, {y:.3} | {} |", status(kind, id));
        }
    }
}

//! `game/js/units/wheeled/cabin.js`: the working cab on top of the interior (`createCabin(V, ctx)` + `attach(model,
//! interior)`): the hit boxes of every switch and lever you can click (their ids, places and sizes), the wipers on
//! their pivots, the fire extinguisher, the lamps' glow sprites, the driver's legs, boots and body; `update` sweeps
//! the wipers, shows the lamps for the light switch, puts the feet on the pedals. `click` / `labelOf` are the cab's
//! own switch states (the vehicle's ignition, crank, transfer and the extinguisher's effect are the craft's: returned
//! as [`Click`]).

use crate::interior::Interior;
use crate::modelkit::Look;
use ngc_core::three::{Color, ObjId, Vector3};
use ngc_geo::primitives::{BoxParams, CylinderParams, box_geometry, box_geometry_with, cylinder_geometry_with};
use ngc_geo::{Blending, BufferGeometry, Material, MaterialKind, Model};
use ngc_ground::wheeled::spec::Spec;
use std::f64::consts::PI;

pub const MIL_LIGHTS: [&str; 4] = ["OFF", "BO MARKER", "BO DRIVE", "SERVICE DRIVE"];
pub const CIV_LIGHTS: [&str; 3] = ["OFF", "SIDE LIGHTS", "HEADLIGHTS"];

/// `FIT[type]`: the wipers (on the windscreen frame or the cowl), the lamps, the extinguisher.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub wipers_on_screen: bool,
    pub wipers_at: Option<Vec<[f64; 3]>>,
    pub wipers_len: f64,
    pub wipers_top: bool,
    pub head: Option<Vec<[f64; 3]>>,
    pub bo: Option<[f64; 3]>,
    pub tail: Option<Vec<[f64; 3]>>,
    pub ext: Option<[f64; 3]>,
}

/// `FIT[type] || FIT.civ`
pub fn fit(vtype: &str) -> Fit {
    match vtype {
        "m151" => Fit {
            wipers_on_screen: true,
            wipers_at: Some(vec![[-0.38, 0.57, -0.03], [0.30, 0.57, -0.03]]),
            wipers_len: 0.40,
            wipers_top: true,
            head: Some(vec![[-0.378, 0.88, -1.515], [0.378, 0.88, -1.515]]),
            bo: Some([-0.30, 0.955, -1.51]),
            tail: Some(vec![[-0.67, 0.77, 1.60], [0.67, 0.77, 1.60]]),
            ext: Some([0.55, 0.62, -0.32]),
        },
        "m35" => Fit {
            wipers_on_screen: true,
            wipers_at: Some(vec![[-0.5, 0.41, -0.03], [0.4, 0.41, -0.03]]),
            wipers_len: 0.36,
            wipers_top: true,
            head: Some(vec![[-0.80, 1.38, -2.67], [0.80, 1.38, -2.67]]),
            bo: Some([-1.02, 1.32, -2.6]),
            tail: Some(vec![[-1.0, 1.0, 3.66], [1.0, 1.0, 3.66]]),
            ext: Some([0.86, 1.55, -1.25]),
        },
        _ => Fit {
            wipers_on_screen: false,
            wipers_at: None,
            wipers_len: 0.38,
            wipers_top: false,
            head: None,
            bo: None,
            tail: None,
            ext: None,
        },
    }
}

/// A switch you can click: an invisible box (`userData.sw` = id) on its parent.
#[derive(Clone, Debug, PartialEq)]
pub struct HitBox {
    pub id: &'static str,
    pub mesh: ObjId,
    pub size: f64,
}

/// A wiper: its pivot, the parked angle, the hang (-1 top-hung).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wiper {
    pub piv: ObjId,
    pub rest: f64,
    pub s: f64,
}

/// A lamp's glow sprite and its kind ('head' | 'bo' | 'tail').
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub sp: ObjId,
    pub kind: &'static str,
}

/// The driver's legs (thigh, shin, boot per leg) and torso.
#[derive(Clone, Debug, PartialEq)]
pub struct Legs {
    pub legs: [(ObjId, ObjId, ObjId); 2],
    pub torso: ObjId,
    pub drv_at: [f64; 3],
}

/// What the craft hands the cab per frame from the vehicle (`V.sim`): the battery charge, the engine running, the
/// speed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CabSim {
    pub battery: f64,
    pub running: bool,
    pub speed: f64,
}

/// What a click asks of the vehicle (the craft's to carry out; the cab's own switches change here).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    None,
    /// ignition on (the lamp test) / off; `crank`: start the engine (V.crank = 1.6)
    Ignition {
        on: bool,
        crank: bool,
    },
    Crank,
    /// `V.key('KeyU')`: front-wheel drive; `V.key('KeyL')`: the transfer range
    Key(&'static str),
    Extinguish,
    /// a message that the craft shows (`ctx.say`)
    Say(&'static str),
}

/// The cab (`createCabin(V, ctx)` and its `attach`).
#[derive(Clone, Debug)]
pub struct Cabin {
    pub mil: bool,
    pub vtype: String,
    pub fit: Fit,
    pub hit_mat: String,
    pub hit_boxes: Vec<HitBox>,
    pub wipers: Vec<Wiper>,
    pub ext_mesh: Option<ObjId>,
    pub glows: Vec<Glow>,
    pub legs: Option<Legs>,
    /// the cab's switch states
    pub lights: usize,
    pub panel: bool,
    pub wiper: bool,
    pub wipe_t: f64,
    pub park: bool,
    pub ext: u32,
    pub spare: u32,
    pub horn_t: f64,
}

fn hit_geo(size: f64) -> BufferGeometry {
    box_geometry(size, size, size)
}

/// `onPanel(panel, px, py)`: a point on the instrument panel from its canvas pixel coordinates.
fn on_panel(md: &Model, i: &Interior, px: f64, py: f64) -> Vector3 {
    let pd = &i.panel_def;
    let p = &md.graph[i.panel];
    Vector3::new((px / pd.px[0] as f64 - 0.5) * pd.w, (0.5 - py / pd.px[1] as f64) * pd.h, 0.02)
        .apply_euler(p.rotation())
        .add(p.position)
}

impl Cabin {
    /// The lamp sprites' canvas (`cabin.glow`, cabin.js `glowTex()`: one per process, made by the first cab with
    /// lamps), when this cab has lamps.
    pub fn canvas_names(&self) -> Vec<String> {
        if self.glows.is_empty() { Vec::new() } else { vec!["cabin.glow".into()] }
    }

    /// `cabin.glow`: a static white radial falloff, 64 x 64.
    pub fn draw_canvas(&self, name: &str, measure: &ngc_canvas::Measure) -> Option<ngc_canvas::Tape> {
        if name != "cabin.glow" || self.glows.is_empty() {
            return None;
        }
        let mut x = ngc_canvas::Ctx2d::with_measure(64, 64, measure.clone());
        crate::canvas::glow(&mut x);
        Some(x.into_tape())
    }

    /// `createCabin(V, ctx)`: `vtype` the craft type (`m151`, `m35`, or a car's id), `mil` its TYPES entry's flag.
    pub fn new(vtype: &str, mil: bool) -> Cabin {
        Cabin {
            mil,
            vtype: vtype.to_string(),
            fit: fit(vtype),
            hit_mat: String::new(),
            hit_boxes: Vec::new(),
            wipers: Vec::new(),
            ext_mesh: None,
            glows: Vec::new(),
            legs: None,
            lights: 0,
            panel: false,
            wiper: false,
            wipe_t: 0.0,
            park: false,
            ext: if mil { 2 } else { 0 },
            spare: 1,
            horn_t: 0.0,
        }
    }

    fn hit(&mut self, md: &mut Model, id: &'static str, parent: ObjId, p: Vector3, size: f64) -> ObjId {
        let m = md.add_mesh(parent, "", hit_geo(size), &self.hit_mat.clone());
        md.graph[m].position = p;
        self.hit_boxes.push(HitBox { id, mesh: m, size });
        m
    }

    /// `attach(model, interior)`: `screen` is the model's `parts.screen` (the windscreen group the military wipers
    /// hang on), `spec` the vehicle's.
    pub fn attach(&mut self, md: &mut Model, interior: Option<&Interior>, screen: Option<ObjId>, spec: &Spec) {
        let g = md.root;
        self.hit_boxes.clear();
        // const hitMat = new THREE.MeshBasicMaterial({ visible: false }) (made in createCabin, shared by every box)
        self.hit_mat = md.add_material(Material { kind: MaterialKind::Basic, visible: false, ..Material::default() });
        // ---- the switches
        if let Some(i) = interior {
            match self.vtype.as_str() {
                "m151" => {
                    let p = on_panel(md, i, 118.0, 170.0);
                    self.hit(md, "lights", g, p, 0.07);
                    let p = on_panel(md, i, 181.0, 170.0);
                    self.hit(md, "panel", g, p, 0.07);
                    let p = on_panel(md, i, 63.0, 70.0);
                    self.hit(md, "ign", g, p, 0.08);
                }
                "m35" => {
                    let p = on_panel(md, i, 60.0, 70.0);
                    self.hit(md, "lights", g, p, 0.07);
                    let p = on_panel(md, i, 60.0, 160.0);
                    self.hit(md, "ign", g, p, 0.07);
                    let p = on_panel(md, i, 110.0, 215.0);
                    self.hit(md, "start", g, p, 0.07);
                }
                _ => {
                    let col = &md.graph[i.wheel_pivot];
                    let (r, c) = (col.rotation(), col.position);
                    let at = |x: f64, y: f64, z: f64| Vector3::new(x, y, z).apply_euler(r).add(c);
                    let (a, b, d) = (at(0.13, -0.08, 0.03), at(-0.24, -0.02, 0.06), at(0.24, -0.02, 0.06));
                    self.hit(md, "ign", g, a, 0.06);
                    self.hit(md, "lights", g, b, 0.06);
                    self.hit(md, "wiper", g, d, 0.06);
                }
            }
            let col = &md.graph[i.wheel_pivot];
            let p = Vector3::new(0.0, 0.03, 0.0).apply_euler(col.rotation()).add(col.position);
            self.hit(md, "horn", g, p, 0.07);
            for l in &i.levers {
                let w = md.graph.get_world_position(l.piv);
                let mut w = md.graph.world_to_local(g, w);
                w.y += l.def.len * 0.9;
                let id = if l.def.id == "park" { "park" } else { l.def.id };
                self.hit(md, id, g, w, 0.08);
            }
            if let Some(pg) = i.park_g {
                let w = md.graph.get_world_position(pg);
                let w = md.graph.world_to_local(g, w);
                self.hit(md, "park", g, w, 0.09);
            }
        }
        // ---- wipers
        self.wipers.clear();
        let parent = if self.fit.wipers_on_screen { screen.unwrap_or(g) } else { g };
        let mut wat = self.fit.wipers_at.clone();
        if wat.is_none()
            && let Some(i) = interior
        {
            let p = md.graph[i.panel].position;
            wat = Some(vec![[p.x - 0.32, p.y + 0.2, p.z - 0.3], [p.x + 0.12, p.y + 0.2, p.z - 0.3]]);
        }
        let arm_m = md.add_material(Material {
            kind: MaterialKind::Lambert,
            color: Color::from_hex(0x141414 as f64),
            ..Material::default()
        });
        let (len, top) = (self.fit.wipers_len, self.fit.wipers_top);
        for a in wat.clone().unwrap_or_default() {
            let piv = md.add_group(parent, "");
            md.graph[piv].position = Vector3::new(a[0], a[1], a[2]);
            let s = if top { -1.0 } else { 1.0 };
            let mut ag = box_geometry(0.012, len, 0.012);
            ag.translate(0.0, s * len / 2.0, 0.0);
            md.add_mesh(piv, "", ag, &arm_m);
            let mut bg = box_geometry(0.014, len * 0.85, 0.02);
            bg.translate(0.0, s * len * 0.55, -0.012);
            md.add_mesh(piv, "", bg, &arm_m);
            let rest = if top { -0.9 } else { 1.2 };
            crate::rot(md, piv, |e| e.z = rest);
            self.wipers.push(Wiper { piv, rest: md.graph[piv].rotation().z, s });
        }
        if self.fit.wipers_on_screen {
            let w0 = wat.as_ref().unwrap()[0];
            self.hit(md, "wiper", parent, Vector3::new(w0[0], w0[1] + 0.02, w0[2] + 0.03), 0.07);
        }
        // ---- the extinguisher
        if let Some(e) = self.fit.ext {
            let eg = md.add_group(g, "");
            md.graph[eg].position = Vector3::new(e[0], e[1], e[2]);
            let red = md.add_material(Material {
                kind: MaterialKind::Lambert,
                color: Color::from_hex(0x9a1a14 as f64),
                ..Material::default()
            });
            let mut c = cylinder_geometry_with(CylinderParams {
                radius_top: 0.05,
                radius_bottom: 0.05,
                height: 0.32,
                radial_segments: 10.0,
                ..Default::default()
            });
            c.translate(0.0, 0.16, 0.0);
            md.add_mesh(eg, "", c, &red);
            let dark = md.add_material(Material {
                kind: MaterialKind::Lambert,
                color: Color::from_hex(0x222222 as f64),
                ..Material::default()
            });
            let mut bx = box_geometry_with(BoxParams { width: 0.06, height: 0.06, depth: 0.05, ..Default::default() });
            bx.translate(0.0, 0.35, 0.0);
            md.add_mesh(eg, "", bx, &dark);
            self.ext_mesh = Some(eg);
            self.hit(md, "ext", g, Vector3::new(e[0], e[1] + 0.18, e[2]), 0.12);
        }
        // ---- lamps: glow sprites
        self.glows.clear();
        let add = |md: &mut Model, glows: &mut Vec<Glow>, p: [f64; 3], col: u32, kind: &'static str| {
            let m = md.add_material(Material {
                kind: MaterialKind::Sprite,
                map: Some("cabin.glow".to_string()),
                color: Color::from_hex(col as f64),
                blending: Blending::Additive,
                depth_write: false,
                transparent: true,
                ..Material::default()
            });
            let sp = md.add_mesh(g, "", BufferGeometry::new(), &m);
            md.graph[sp].position = Vector3::new(p[0], p[1], p[2] - if kind == "tail" { -0.03 } else { 0.03 });
            md.graph[sp].visible = false;
            glows.push(Glow { sp, kind });
        };
        let mut glows = Vec::new();
        for p in self.fit.head.clone().unwrap_or_default() {
            add(md, &mut glows, p, 0xfff2d0, "head");
        }
        if let Some(p) = self.fit.bo {
            add(md, &mut glows, p, 0xfff0c8, "bo");
        }
        for p in self.fit.tail.clone().unwrap_or_default() {
            add(md, &mut glows, p, 0xff3020, "tail");
        }
        if !self.mil {
            let zs: Vec<f64> = spec.hull.iter().map(|q| q[2]).collect();
            let f = zs.iter().copied().fold(f64::INFINITY, ngc_core::jsmath::min) + 0.05;
            let b = zs.iter().copied().fold(f64::NEG_INFINITY, ngc_core::jsmath::max) - 0.05;
            let w = spec.dims.w / 2.0 - 0.25;
            for s in [-1.0, 1.0] {
                add(md, &mut glows, [s * w, 0.72, f], 0xfff2d0, "head");
                add(md, &mut glows, [s * w, 0.78, b], 0xff3020, "tail");
            }
        }
        self.glows = glows;
        // ---- the driver's legs and boots and his body in the seat
        let drv = spec.seats.iter().find(|s| s.role == "driver");
        if let (Some(drv), Some(_)) = (drv, interior) {
            let cloth = md.add_material(Material {
                kind: MaterialKind::Lambert,
                color: Color::from_hex(if self.mil { 0x575b3c } else { 0x34405a } as f64),
                flat_shading: true,
                ..Material::default()
            });
            let boot = md.add_material(Material {
                kind: MaterialKind::Lambert,
                color: Color::from_hex(if self.mil { 0x1a1816 } else { 0x3a2a1e } as f64),
                flat_shading: true,
                ..Material::default()
            });
            let seg = |md: &mut Model, r0: f64, r1: f64| {
                let mut c = cylinder_geometry_with(CylinderParams {
                    radius_top: r1,
                    radius_bottom: r0,
                    height: 1.0,
                    radial_segments: 7.0,
                    ..Default::default()
                });
                c.rotate_x(PI / 2.0);
                md.add_mesh(g, "", c, &cloth)
            };
            let legs = [0, 1].map(|_| {
                let thigh = seg(md, 0.075, 0.06);
                let shin = seg(md, 0.055, 0.045);
                let b = md.add_mesh(g, "", box_geometry(0.1, 0.09, 0.28), &boot);
                (thigh, shin, b)
            });
            let mut tg = box_geometry(0.4, 0.5, 0.24);
            tg.translate(0.0, 0.25, 0.0);
            let torso = md.add_mesh(g, "", tg, &cloth);
            md.graph[torso].position = Vector3::new(drv.at[0], drv.at[1] + 0.08, drv.at[2] + 0.16);
            self.legs = Some(Legs { legs, torso, drv_at: drv.at });
        }
        self.set_body(md, false);
    }

    /// `setBody(on)`: the driver's legs and body shown (first person: look down) or not.
    pub fn set_body(&self, md: &mut Model, on: bool) {
        if let Some(l) = &self.legs {
            md.graph[l.torso].visible = on;
            for (a, b, c) in l.legs {
                md.graph[a].visible = on;
                md.graph[b].visible = on;
                md.graph[c].visible = on;
            }
        }
    }

    fn lights_names(&self) -> &'static [&'static str] {
        if self.mil { &MIL_LIGHTS } else { &CIV_LIGHTS }
    }

    /// `labelOf(id)`: the hover label (`ignition` / `running` / `fwd` / `range` from the vehicle).
    pub fn label_of(&self, id: &str, ignition: bool, running: bool, fwd: bool, range: char) -> String {
        let l = self.lights_names();
        match id {
            "ign" => {
                if self.mil && self.vtype == "m151" {
                    format!(
                        "IGNITION  ({})",
                        if ignition { if running { "ON" } else { "ON  -  CLICK AGAIN: START" } } else { "OFF" }
                    )
                } else if self.mil {
                    format!("ENGINE SWITCH  ({})", if ignition { "ON" } else { "OFF" })
                } else {
                    format!(
                        "KEY  ({})",
                        if ignition { if running { "ON" } else { "ON  -  CLICK AGAIN: START" } } else { "OFF" }
                    )
                }
            }
            "start" => "START BUTTON".into(),
            "lights" => format!("{}  ({})", if self.mil { "MAIN LIGHT SWITCH" } else { "LIGHTS" }, l[self.lights]),
            "panel" => format!("PANEL LIGHT  ({})", if self.panel { "ON" } else { "OFF" }),
            "wiper" => format!("WIPERS  ({})", if self.wiper { "ON" } else { "OFF" }),
            "horn" => "HORN".into(),
            "park" => format!("PARKING BRAKE  ({})", if self.park { "SET" } else { "OFF" }),
            "fwd" => format!("FRONT-WHEEL DRIVE LEVER  ({})", if fwd { "ENGAGED" } else { "DISENGAGED" }),
            "range" => format!(
                "TRANSFER LEVER  ({})",
                if range == 'L' {
                    "LOW"
                } else if range == 'N' {
                    "NEUTRAL"
                } else {
                    "HIGH"
                }
            ),
            "ext" => format!("FIRE EXTINGUISHER  ({} LEFT)", self.ext),
            _ => id.to_uppercase(),
        }
    }

    /// `click(id)`: the cab's own switches change here; what the vehicle must do comes back.
    pub fn click(&mut self, id: &str, ignition: bool, running: bool) -> Click {
        match id {
            "ign" => {
                if !ignition {
                    Click::Ignition { on: true, crank: false }
                } else if !running && (self.vtype == "m151" || !self.mil) {
                    Click::Crank
                } else {
                    Click::Ignition { on: false, crank: false }
                }
            }
            "start" => {
                if !ignition {
                    Click::Say("ENGINE SWITCH FIRST")
                } else if !running {
                    Click::Crank
                } else {
                    Click::None
                }
            }
            "lights" => {
                self.lights = (self.lights + 1) % self.lights_names().len();
                Click::None
            }
            "panel" => {
                self.panel = !self.panel;
                Click::None
            }
            "wiper" => {
                self.wiper = !self.wiper;
                Click::None
            }
            "horn" => {
                self.horn_t = 0.5;
                Click::None
            }
            "park" => {
                self.park = !self.park;
                Click::None
            }
            "fwd" => Click::Key("KeyU"),
            "range" => Click::Key("KeyL"),
            "ext" => Click::Extinguish,
            _ => Click::None,
        }
    }

    /// `extinguish()`: one charge on a burning vehicle (`burning`: the damage model's `fire > 0`; `put_out`: its
    /// `extinguish()`, true when the fire is out). False with no charge left or no fire. (The spray particles and the
    /// messages are the craft's.)
    pub fn extinguish(&mut self, burning: bool, put_out: impl FnOnce() -> bool) -> bool {
        if self.ext == 0 || !burning {
            return false;
        }
        self.ext -= 1;
        put_out()
    }

    /// `update(dt, look, st)`, the cab's own part: the horn timer, the wipers (~45 sweeps a minute, running back to
    /// park when off), the lamps per the light switch, the extinguisher shown while it has charges, the driver's legs
    /// (hips from the seat, feet on the pedals) when `body`. Returns `S.lights` (the switch is past OFF).
    pub fn update(
        &mut self,
        md: &mut Model,
        dt: f64,
        look: &Look,
        sim: &CabSim,
        body: bool,
        interior: &Interior,
    ) -> bool {
        if self.horn_t > 0.0 {
            self.horn_t -= dt;
        }
        let lights_on = self.lights > 0;
        if !self.wipers.is_empty() {
            if self.wiper && (sim.battery > 0.05 || sim.running) {
                self.wipe_t += dt * 4.7;
            } else if self.wipe_t % (PI * 2.0) > 0.05 {
                self.wipe_t += dt * 4.7;
            }
            let a = (1.0 - ngc_core::jsmath::cos(self.wipe_t)) * 0.5;
            let k = if self.fit.wipers_top { 1.8 } else { -2.0 };
            for w in &self.wipers {
                crate::rot(md, w.piv, |e| e.z = w.rest + k * a);
            }
        }
        let m = self.lights;
        for gl in &self.glows {
            let on = match gl.kind {
                "head" => {
                    if self.mil {
                        m == 3
                    } else {
                        m == 2
                    }
                }
                "bo" => m == 2,
                "tail" => m >= 1,
                _ => false,
            };
            md.graph[gl.sp].visible = on && sim.battery > 0.02;
            let k = match gl.kind {
                "head" => 0.75,
                "bo" => 0.35,
                _ => 0.3,
            };
            md.graph[gl.sp].scale = Vector3::new(k, k, k);
        }
        if let Some(e) = self.ext_mesh {
            md.graph[e].visible = self.ext > 0;
        }
        if let (Some(legs), true) = (&self.legs, body) {
            let g = md.root;
            let d = legs.drv_at;
            let pad_pos = |md: &mut Model, i: usize| {
                let p = interior.pedals[i];
                let h = interior.layout.pedals.len; // the arm box's height (`geometry.parameters.height`)
                let w = md.graph.local_to_world(p, Vector3::new(0.0, -h, 0.02));
                md.graph.world_to_local(g, w)
            };
            for k in 0..2 {
                let (thigh, shin, boot) = legs.legs[k];
                let s = if k == 1 { 1.0 } else { -1.0 };
                let hip = Vector3::new(d[0] + s * 0.1, d[1] + 0.12, d[2] + 0.02);
                let foot = if k == 1 {
                    pad_pos(md, if look.brake > 0.05 { 1 } else { 2 })
                } else {
                    let c = look.clutch > 0.3;
                    pad_pos(md, 0).add(Vector3::new(
                        if c { 0.0 } else { -0.1 },
                        if c { 0.0 } else { 0.02 },
                        if c { 0.0 } else { 0.06 },
                    ))
                };
                let mut knee = hip.lerp(foot, 0.5);
                knee.y = ngc_core::jsmath::max(hip.y, foot.y) + 0.16;
                knee.z -= 0.04;
                limb(md, thigh, hip, knee);
                limb(md, shin, knee, Vector3::new(foot.x, foot.y + 0.07, foot.z + 0.05));
                md.graph[boot].position = Vector3::new(foot.x, foot.y + 0.03, foot.z + 0.03);
                crate::rot(md, boot, |e| e.x = -0.3);
            }
        }
        lights_on
    }
}

/// `limb(m, a, b)`: a segment from a to b (the model frame), aimed with lookAt at b in the world.
fn limb(md: &mut Model, m: ObjId, a: Vector3, b: Vector3) {
    md.graph[m].position = a.add(b).multiply_scalar(0.5);
    md.graph[m].scale = Vector3::new(1.0, 1.0, a.distance_to(b));
    let root = md.root;
    let w = md.graph.local_to_world(root, b);
    md.graph.look_at(m, w);
}

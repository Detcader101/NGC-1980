//! `game/js/jetcockpit.js`: the F/A-18A cockpit's `update(J, ctl, dt, S)` and `press(id)`: the stick, throttles,
//! pedals, canopy, gear and hook handles, the switches, every lamp, the gear handle's and the APU READY lights, the
//! EMER JETT button, the hover frame, and which canvases each update redraws (crate::jetdraw draws them).
//!
//! The cockpit's input is what the JS update reads, as plain data: [`JetAirframe`] (`J`: the jet sim), [`JetControls`]
//! (`ctl`) and [`JetPanel`] (`S`: jetplay.js `hudState(hover)`). From the world: `now_ms` (`performance.now()`: the
//! lamps' blink, the CHK page's and the EFD's blink, the threat lights' launch flash, the HUD's cues) and `rnd`
//! (`Math.random`: the HUD's and the DDIs' flicker, in that order within an update).

use crate::jetcockpit::{JetCockpit, JetLamp, jeye};
use crate::rwrscope::RwrThreat;
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Quaternion, Vector3};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::Arc;

pub use crate::tomcatupdate::{TcCarrier as JetCarrier, TcSeeker as JetSeeker, TcWpt as JetWpt};

/// jetfm.js `KT`, `FT`, `LB` (airframe.js's)
pub use crate::tomcatupdate::{FT, KT, LB};

pub(crate) fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
pub(crate) fn deg(r: f64) -> f64 {
    r * 180.0 / PI
}

/// One engine as the cockpit reads it (`J.eng[k]`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct JetEngine {
    pub n: f64,
    pub egt: f64,
    pub ff: f64,
    pub nozzle: f64,
    pub oil: f64,
    pub thrust: f64,
}

/// `J.surf`
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct JetSurf {
    pub lef: f64,
    pub flap: f64,
    pub ail: f64,
    pub rud: f64,
    pub stab: f64,
    pub brake: f64,
}

/// `J`: the jet sim, the fields the cockpit reads.
#[derive(Clone, Debug, PartialEq)]
pub struct JetAirframe {
    pub q: Quaternion,
    pub pos: Vector3,
    pub vel: Vector3,
    pub tas: f64,
    pub eas: f64,
    pub mach: f64,
    pub nz: f64,
    /// `J.nzMax` (`undefined > 4` is false: `None`)
    pub nz_max: Option<f64>,
    pub alpha: f64,
    pub canopy: f64,
    pub canopy_cmd: bool,
    pub gear: f64,
    pub gear_cmd: bool,
    pub hook_cmd: bool,
    pub hook: f64,
    /// 0 AUTO, 1 HALF, 2 FULL
    pub flap_sel: usize,
    pub cas: bool,
    pub cas_active: bool,
    pub pa: bool,
    pub limiter: bool,
    pub on_ground: bool,
    /// `!!J.wire`
    pub wire: bool,
    pub trap_wire: f64,
    /// `J.cat && J.cat.state`
    pub cat: Option<String>,
    pub surf: JetSurf,
    pub eng: [JetEngine; 2],
    /// kg
    pub fuel: f64,
    pub mass: f64,
    /// `J.stores.aam`, `J.stores.bomb`: which stations still carry (truthy)
    pub aam: Vec<bool>,
    pub bomb: Vec<bool>,
    pub gun: f64,
    pub launch_bar: bool,
}

impl JetAirframe {
    /// `J.heading()`
    pub fn heading(&self) -> f64 {
        let f = self.forward();
        m::atan2(f.x, -f.z)
    }
    /// `J.forward()`
    pub fn forward(&self) -> Vector3 {
        Vector3::new(0.0, 0.0, -1.0).apply_quaternion(self.q)
    }
    /// `J.attitude()`: (pitch, roll)
    pub fn attitude(&self) -> (f64, f64) {
        let e = Euler::from_quaternion(self.q, Order::YXZ);
        (e.x, -e.z)
    }
}

/// `ctl`: the pilot's inputs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JetControls {
    pub pitch: f64,
    pub roll: f64,
    pub yaw: f64,
    pub throttle: Option<[f64; 2]>,
    pub brake_l: f64,
    pub brake_r: f64,
}

/// A radar contact (`S.radar.contacts`).
#[derive(Clone, Debug, PartialEq)]
pub struct JetContact {
    pub az: f64,
    pub range: f64,
    pub ship: bool,
    pub locked: bool,
    pub alt: String,
}

/// `S.tgt`
#[derive(Clone, Debug, PartialEq)]
pub struct JetTarget {
    pub name: String,
    pub pos: Vector3,
    pub range: f64,
    pub lock: bool,
    pub shoot: Option<bool>,
}

/// `S.rwr` (cm.js `RWR`): the radar warning picture
#[derive(Clone, Debug, PartialEq)]
pub struct JetRwr {
    pub threats: Vec<RwrThreat>,
    pub locked: bool,
    pub launch: bool,
    pub laser: bool,
}

/// `S`: jetplay.js `hudState(hover)`, the fields the cockpit reads.
#[derive(Clone, Debug, PartialEq)]
pub struct JetPanel {
    /// `S.power` (a generator on line), `S.battPower`, `S.batt`
    pub power: bool,
    pub batt_power: bool,
    pub batt: bool,
    /// 'OFF', 'START' or 'READY'
    pub apu: String,
    /// -1, 0 (L) or 1 (R)
    pub crank: f64,
    pub caut_lights: Vec<String>,
    pub ddi_cautions: Vec<String>,
    pub ufc_opt: Vec<String>,
    pub flicker: bool,
    /// 'NAV', 'AA' or 'AG'
    pub mode: String,
    pub arm: bool,
    pub agl: f64,
    pub bingo: f64,
    /// `S.dmg.fcsOk`
    pub fcs_ok: bool,
    pub tgt: Option<JetTarget>,
    pub seeker: Option<JetSeeker>,
    pub pipper: Option<Vector3>,
    pub ccip: Option<Vector3>,
    pub carrier: Option<JetCarrier>,
    /// `S.radar`: range, contacts
    pub radar_range: f64,
    pub contacts: Vec<JetContact>,
    pub wpt: Option<JetWpt>,
    pub master_caution: bool,
    pub fire: [bool; 2],
    pub lights: bool,
    pub pbrake: bool,
    pub warn: Option<String>,
    pub hover: Option<String>,
    pub rwr: Option<JetRwr>,
    /// `S.cm`: flares, chaff, the dispense queue's length
    pub cm: Option<(f64, f64, usize)>,
    pub ufc: Option<String>,
}

/// What one update drew from.
#[derive(Clone, Debug)]
pub(crate) struct JetFrame {
    pub j: JetAirframe,
    pub s: JetPanel,
    pub now: f64,
    pub t: f64,
    pub page_l: &'static str,
    pub page_r: &'static str,
    pub map_zoom: f64,
    pub map_track: bool,
    pub eye: Vector3,
    pub iq: Quaternion,
}

/// A redrawn canvas: the frame of its last redraw and the dice that redraw drew.
#[derive(Clone, Debug)]
pub(crate) struct JetDrawn {
    pub f: Arc<JetFrame>,
    pub dice: Vec<f64>,
    /// the line width the canvas carries into this redraw from the one before (the DDIs' FCS page strokes its cells
    /// without setting one: the JS canvas keeps the last redraw's)
    pub carry_lw: f64,
}

/// `update`'s state between calls, and the canvases' last redraws.
#[derive(Clone, Debug)]
pub struct JetLive {
    /// the canvases the last update redrew, in order
    pub redraws: Vec<String>,
    /// the DDIs' pages (`page.L`, `page.R`), the HI's scale and orientation (`mapZoom`, `mapTrack`)
    pub page_l: &'static str,
    pub page_r: &'static str,
    pub map_zoom: f64,
    pub map_track: bool,
    pub(crate) t: f64,
    pub(crate) slot: usize,
    pub(crate) mc_flash: f64,
    pub(crate) adv_key: Option<[bool; 4]>,
    pub(crate) thr_key: Option<String>,
    pub(crate) caut_key: Option<String>,
    pub(crate) art_key: String,
    pub(crate) drawn: HashMap<String, JetDrawn>,
}
impl Default for JetLive {
    fn default() -> Self {
        JetLive {
            redraws: Vec::new(),
            page_l: "RDR",
            page_r: "FCS",
            map_zoom: 1.0,
            map_track: true,
            t: 0.0,
            slot: 0,
            mc_flash: 0.0,
            adv_key: None,
            thr_key: None,
            caut_key: None,
            art_key: String::new(),
            drawn: HashMap::new(),
        }
    }
}

/// the threat panel's lights from the picture (`drawThreat`): SAM, AAA, AI, CW, the launch flash; `pw` power
pub(crate) fn threat_lights(s: &JetPanel, now: f64) -> [bool; 7] {
    let bl = now % 400.0 < 220.0;
    let pw = s.power;
    let (lk, ln, lz, sam, aaa, ai) = match &s.rwr {
        Some(r) => {
            let t = &r.threats;
            let ln = pw && r.launch && bl;
            (
                pw && r.locked && !r.launch,
                ln,
                pw && r.laser,
                pw && (t.iter().any(|o| (o.kind == "T" || o.kind == "2") && o.locked) && !r.launch || ln),
                pw && t.iter().any(|o| o.kind == "A" && o.locked),
                pw && t.iter().any(|o| o.kind == "W" && (o.locked || o.lock > 0.5)),
            )
        }
        None => (false, false, false, false, false, false),
    };
    [lk, ln, lz, pw, sam, aaa, ai]
}

/// the advisory lights (`drawAdv`): power, SPD BRK, L BAR red (in the air), L BAR green (on deck)
pub(crate) fn adv_lights(s: &JetPanel, j: &JetAirframe) -> [bool; 4] {
    let pw = s.power;
    [pw, pw && j.surf.brake > 0.05, pw && j.launch_bar && !j.on_ground, pw && j.launch_bar && j.on_ground]
}

/// `!S.power`, then `S.flicker && Math.random() < thr`: the dice a HUD / DDI redraw draws
fn flicker_dice(s: &JetPanel, rnd: &mut dyn FnMut() -> f64) -> Vec<f64> {
    if s.power && s.flicker { vec![rnd()] } else { Vec::new() }
}

impl JetCockpit {
    fn set_rx(&mut self, o: ObjId, x: f64) {
        let mut e = self.model.graph[o].rotation();
        e.x = x;
        self.model.graph[o].set_rotation(e);
    }
    /// `setLamp(o, v)`
    fn set_lamp(&mut self, key: &str, v: bool) {
        let i = self.lamps.iter().position(|l| l.0 == key).unwrap_or_else(|| panic!("lamp {key}"));
        match &mut self.lamps[i].1 {
            JetLamp::Colour { on, off, material, .. } => {
                let c = Color::from_hex((if v { *on } else { *off }) as f64);
                let k = material.clone();
                self.model.material_mut(&k).unwrap().color = c;
            }
            JetLamp::Caption { on, off, material, lit, .. } => {
                let t = if v { on.clone() } else { off.clone() };
                let k = material.clone();
                *lit = v;
                let mat = self.model.material_mut(&k).unwrap();
                if mat.map.as_deref() != Some(t.as_str()) {
                    mat.map = Some(t);
                }
            }
        }
    }
    /// `flip(id, on, three)`: a bat on the panel flips about x; a console's (flat) about x from lying down; the flap
    /// switch's three positions
    fn flip(&mut self, id: &str, on: bool, three: Option<usize>) {
        let Some(&(_, o)) = self.switches.iter().rev().find(|s| s.0 == id) else {
            return;
        };
        let on_panel = self.model.graph[o].parent() == self.model.graph[self.gear_handle].parent();
        let x = if let Some(k) = three {
            -PI / 2.0 + [-0.5, 0.0, 0.5][k]
        } else if on_panel {
            if on { -0.5 } else { 0.5 }
        } else {
            -PI / 2.0 + (if on { -0.5 } else { 0.5 })
        };
        self.model.graph[o].set_rotation(Euler::new(x, 0.0, 0.0, Order::XYZ));
    }

    /// `press(id)`: the DDI pages, the HI's orientation and scale, the master caution reset.
    pub fn press(&mut self, id: &str) {
        let p = &mut self.panel;
        let page = |s: &str| crate::jetcockpit::PAGES.iter().find(|x| **x == s).copied();
        if let Some(pg) = id.strip_prefix("ddiL:") {
            if let Some(pg) = page(pg) {
                p.page_l = pg;
            }
        } else if let Some(pg) = id.strip_prefix("ddiR:") {
            if let Some(pg) = page(pg) {
                p.page_r = pg;
            }
        } else if id == "ampcd:MAP" {
            p.map_track = !p.map_track;
        } else if id == "ampcd:MAP+" {
            p.map_zoom = m::min(8.0, p.map_zoom * 2.0);
        } else if id == "ampcd:MAP-" {
            p.map_zoom = m::max(0.5, p.map_zoom / 2.0);
        }
        if id == "mc" {
            p.mc_flash = 0.2;
        }
    }

    /// The canvases the last update redrew, in order (draw these with `draw_canvas` after each update).
    pub fn redraws(&self) -> &[String] {
        &self.panel.redraws
    }

    /// `update(J, ctl, dt, S)`. `now_ms` is `performance.now()`; `rnd` is `Math.random` (the HUD's and the DDIs'
    /// flicker only). The model's root is the cockpit group; its parent's transform (the jet's pose) is the caller's.
    pub fn update(
        &mut self,
        j: &JetAirframe,
        ctl: &JetControls,
        dt: f64,
        s: &JetPanel,
        now_ms: f64,
        rnd: &mut dyn FnMut() -> f64,
    ) {
        let g = self.model.root;
        self.panel.redraws.clear();
        self.panel.t += dt;
        let eye = jeye().apply_quaternion(j.q).add(j.pos);
        let iq = j.q.invert();
        // moving parts follow the pilot's hands and feet
        let stick = self.stick;
        self.model.graph[stick].set_rotation(Euler::new(ctl.pitch * 0.28, 0.0, -ctl.roll * 0.28, Order::XYZ));
        for i in 0..2 {
            let o = self.throttles[i];
            let v = clamp(if let Some(t) = ctl.throttle { t[i] } else { 0.0 }, 0.0, 1.0);
            self.model.graph[o].position.z = -3.98 - 0.4 * v;
            self.set_rx(o, 0.0);
        }
        let (p0, p1) = (self.pedals[0], self.pedals[1]);
        self.model.graph[p0.0].position.z = -5.12 + ctl.yaw * 0.07;
        self.model.graph[p1.0].position.z = -5.12 - ctl.yaw * 0.07;
        self.set_rx(p0.1, -0.35 - ctl.brake_l * 0.25);
        self.set_rx(p1.1, -0.35 - ctl.brake_r * 0.25);
        self.set_rx(self.canopy, j.canopy * 0.75);
        self.set_rx(self.gear_handle, if j.gear_cmd { 0.0 } else { 0.5 });
        self.model.graph[self.gear_handle].position.y = if j.gear_cmd { -0.1 } else { -0.06 };
        self.model.graph[self.hook_handle].position.y = if j.hook_cmd { -0.1 } else { -0.06 };
        self.flip("arm", s.arm, None);
        self.flip("flaps", false, Some(j.flap_sel));
        self.flip("cas", j.cas, None);
        self.flip("batt", s.batt, None);
        // `!!S.apu`: the APU switch shows ON for 'OFF' too (a non-empty string; JS defect carried)
        self.flip("apu", !s.apu.is_empty(), None);
        let crank = self.crank;
        let mut e = self.model.graph[crank].rotation();
        e.z = if s.crank == 0.0 {
            0.5
        } else if s.crank == 1.0 {
            -0.5
        } else {
            0.0
        };
        self.model.graph[crank].set_rotation(e);
        self.flip("lights", s.lights, None);
        self.flip("canopy", j.canopy_cmd, None);
        self.flip("pbrake", s.pbrake, None);
        // lamps
        let a = deg(j.alpha);
        let pa = j.pa && !j.on_ground;
        self.set_lamp("aoaHi", pa && a > 8.8);
        self.set_lamp("aoaOn", pa && a > 7.4 && a < 8.8);
        self.set_lamp("aoaLo", pa && a < 7.4);
        self.set_lamp("lock", s.tgt.as_ref().is_some_and(|t| t.lock));
        self.set_lamp("shoot", s.tgt.as_ref().is_some_and(|t| t.shoot == Some(true)));
        let blink = now_ms % 500.0 < 260.0;
        let bp = s.batt_power;
        self.set_lamp("fireL", bp && s.fire[0] && blink);
        self.set_lamp("fireR", bp && s.fire[1] && blink);
        self.set_lamp("apu", false);
        let ak = self.apu_ready.clone();
        self.model.material_mut(&ak).unwrap().color =
            Color::from_hex((if s.apu == "READY" { 0x40ff50 } else { 0x0c240c }) as f64);
        self.panel.mc_flash -= dt;
        let mcf = self.panel.mc_flash > 0.0;
        self.set_lamp("mc", (s.master_caution && blink) || mcf);
        self.set_lamp("hook", j.hook > 0.01 && j.hook < 0.99 || (j.hook_cmd && !j.wire && j.on_ground));
        let jb = self.jett_button;
        self.model.graph[jb].position.z = 0.008 - (if s.hover.as_deref() == Some("jett") { 0.003 } else { 0.0 });
        // the hover frame (a child of the cockpit's shift, placed in the cockpit group's frame: JS defect carried, it
        // sits COCKPIT_SHIFT off the control)
        let hov = self.hover;
        self.model.graph[hov].visible = false;
        if let Some(id) = &s.hover
            && let Some(h) = self.hits.iter().find(|h| h.id == *id).map(|h| h.object)
        {
            self.model.graph.update_world_matrix(h, true, false);
            self.model.graph.update_world_matrix(g, true, false);
            self.model.graph[hov].visible = true;
            self.model.graph[hov].matrix_auto_update = false;
            let (mn, mx) = bounding_box(&self.model, h);
            let (sx, sy, sz) = (mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]);
            let sc = Matrix4::set(sx, 0.0, 0.0, 0.0, 0.0, sy, 0.0, 0.0, 0.0, 0.0, sz, 0.0, 0.0, 0.0, 0.0, 1.0);
            let mw = self.model.graph[g].matrix_world.invert().multiply(&self.model.graph[h].matrix_world);
            self.model.graph[hov].matrix = mw.multiply(&sc);
        }
        // displays: HUD every frame, the rest round-robin at ~15 Hz each
        let p = &self.panel;
        let frame = Arc::new(JetFrame {
            j: j.clone(),
            s: s.clone(),
            now: now_ms,
            t: p.t,
            page_l: p.page_l,
            page_r: p.page_r,
            map_zoom: p.map_zoom,
            map_track: p.map_track,
            eye,
            iq,
        });
        let draw = |me: &mut Self, name: &str, dice: Vec<f64>| {
            let n = format!("jetcockpit.{name}");
            me.panel.redraws.push(n.clone());
            let carry_lw = match me.panel.drawn.get(&n) {
                Some(prev) if n.starts_with("jetcockpit.disp.ddi") => crate::jetdraw::ddi_end_line_width(prev, &n),
                _ => 1.0,
            };
            me.panel.drawn.insert(n, JetDrawn { f: frame.clone(), dice, carry_lw });
        };
        let d = flicker_dice(s, rnd);
        draw(self, "hud", d);
        let ak = adv_lights(s, j);
        if self.panel.adv_key != Some(ak) {
            self.panel.adv_key = Some(ak);
            draw(self, "disp.adv", Vec::new());
        }
        if s.rwr.is_some() {
            let l = threat_lights(s, now_ms);
            let mut k: String = l.iter().map(|b| b.to_string()).collect();
            if let Some((fl, ch, q)) = s.cm {
                k += &format!("{}:{}:{}", js_num_str(fl), js_num_str(ch), q);
            }
            if self.panel.thr_key.as_deref() != Some(k.as_str()) {
                self.panel.thr_key = Some(k);
                draw(self, "disp.threat", Vec::new());
            }
            if self.panel.slot % 2 == 1 {
                draw(self, "disp.rwr", Vec::new());
            }
        }
        self.panel.slot = (self.panel.slot + 1) % 4;
        match self.panel.slot {
            0 => {
                let d = flicker_dice(s, rnd);
                draw(self, "disp.ddiL", d);
            }
            1 => {
                let d = flicker_dice(s, rnd);
                draw(self, "disp.ddiR", d);
            }
            2 => draw(self, "disp.hi", Vec::new()),
            _ => {
                draw(self, "disp.efd", Vec::new());
                draw(self, "disp.stby", Vec::new());
                let k = s.caut_lights.join(",");
                if self.panel.caut_key.as_deref() != Some(k.as_str()) {
                    self.panel.caut_key = Some(k);
                    draw(self, "disp.caut", Vec::new());
                }
                draw(self, "disp.gearLights", Vec::new());
                let moving = bp && j.gear > 0.01 && j.gear <= 0.99;
                let gk = self.gear_red.clone();
                self.model.material_mut(&gk).unwrap().color =
                    Color::from_hex((if moving { 0xff2010 } else { 0x300808 }) as f64);
                let k = format!(
                    "{}{}{}{}{}",
                    s.mode,
                    s.arm,
                    s.ufc.as_deref().unwrap_or("null"),
                    s.power,
                    s.ufc_opt.join(",")
                );
                if k != self.panel.art_key {
                    self.panel.art_key = k;
                    draw(self, "disp.ufc", Vec::new());
                }
            }
        }
    }
}

/// `geometry.computeBoundingBox()` of a mesh: (min, max) over its position attribute
pub(crate) fn bounding_box(md: &ngc_geo::Model, o: ObjId) -> ([f64; 3], [f64; 3]) {
    let p = md.scene.meshes[&o].geometry.attribute("position").unwrap();
    let mut mn = [f64::INFINITY; 3];
    let mut mx = [f64::NEG_INFINITY; 3];
    for i in 0..p.count() {
        let v = [p.get_x(i), p.get_y(i), p.get_z(i)];
        for k in 0..3 {
            mn[k] = m::min(mn[k], v[k]);
            mx[k] = m::max(mx[k], v[k]);
        }
    }
    (mn, mx)
}

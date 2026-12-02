//! `game/js/units/air/tomcatcockpit.js`: the F-14A cockpit's `update(A, ctl, dt, S)` and `press(id)`: the stick,
//! throttles, pedals, handles, switches and buttons, every lamp, the gear handle's light, the hover frame, the RIO's
//! head pose, the needles' damping, and which canvases each update redraws (crate::tomcatdraw draws them).
//!
//! The cockpit's input is what the JS update reads, as plain data: [`TcAirframe`] (`A`: the airframe sim), [`TcControls`]
//! (`ctl`: the pilot's inputs) and [`TomcatPanel`] (`S`: tomcatplay.js `hudState(hover)`). Three things the JS takes
//! from the world come in as arguments: `now_ms` (`performance.now()`: the lamps' blink, the RWR's launch blink, the
//! HUD's cues, the VDI's furrows, the DDD's sweep, the failing-avionics flicker), the cockpit's `clock` field
//! (`new Date()`: both clocks), and `rnd` (`Math.random`: the rudder pedals' shaker, the CRTs' flicker, the DDD's
//! clutter; the JS draws them in this order within an update).

use crate::tomcatcockpit::{MODES, TomcatCockpit, teye};
use crate::tomcatmodel::Tcat;
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use ngc_core::three::{Color, Euler, Matrix4, Order, Quaternion, Vector3};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::Arc;

/// airframe.js `KT`, `FT`, `LB`
pub const KT: f64 = 1.94384;
pub const FT: f64 = 3.28084;
pub const LB: f64 = 2.20462;

/// `clamp(v, a, b)`
pub(crate) fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
/// `deg(r)`
pub(crate) fn deg(r: f64) -> f64 {
    r * 180.0 / PI
}
/// `units(a)`: AoA units (15 = on speed)
pub(crate) fn units(a: f64) -> f64 {
    clamp(deg(a) * 1.43, -2.0, 32.0)
}

/// One engine as the cockpit reads it (`A.eng[k]`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TcEngine {
    pub n: f64,
    pub egt: f64,
    pub ff: f64,
    pub ab: f64,
    pub nozzle: f64,
    pub oil: f64,
}

/// `A`: the airframe sim, the fields the cockpit reads.
#[derive(Clone, Debug, PartialEq)]
pub struct TcAirframe {
    pub q: Quaternion,
    pub pos: Vector3,
    pub vel: Vector3,
    pub tas: f64,
    pub eas: f64,
    pub mach: f64,
    pub nz: f64,
    pub alpha: f64,
    pub sweep: f64,
    /// `A.surf.flap`, `A.surf.lef`
    pub flap: f64,
    pub lef: f64,
    pub eng: [TcEngine; 2],
    pub gear: f64,
    pub gear_cmd: bool,
    pub hook_cmd: bool,
    pub hook: f64,
    pub flap_sel: bool,
    pub canopy: f64,
    pub canopy_cmd: bool,
    pub on_ground: bool,
    /// `!!A.wire`
    pub wire: bool,
    pub trap_wire: f64,
    /// `A.cat && A.cat.state`
    pub cat: Option<String>,
    /// kg
    pub fuel: f64,
}

impl TcAirframe {
    /// `A.heading()`: atan2 of the nose (0, 0, -1) turned by `q`
    pub fn heading(&self) -> f64 {
        let f = Vector3::new(0.0, 0.0, -1.0).apply_quaternion(self.q);
        m::atan2(f.x, -f.z)
    }
    /// `A.attitude()`: (pitch, roll) from the YXZ Euler angles (roll + = right wing down)
    pub fn attitude(&self) -> (f64, f64) {
        let e = Euler::from_quaternion(self.q, Order::YXZ);
        (e.x, -e.z)
    }
}

/// `ctl`: the pilot's inputs (`P.ctl`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TcControls {
    pub pitch: f64,
    pub roll: f64,
    pub yaw: f64,
    pub throttle: Option<[f64; 2]>,
    pub brake_l: f64,
    pub brake_r: f64,
}

/// `S.ss`: the start / electrics state (tomcatsys.js), the part `update` reads.
#[derive(Clone, Debug, PartialEq)]
pub struct TcStart {
    pub thr_off: [bool; 2],
    pub crank: String,
    pub gen_on: [bool; 2],
}
impl Default for TcStart {
    /// `S.ss || { thrOff: [false, false], crank: 'OFF', gen: [true, true] }`
    fn default() -> Self {
        TcStart { thr_off: [false, false], crank: "OFF".into(), gen_on: [true, true] }
    }
}

/// `S.sweep`: the wing sweep's mode (AUTO / MAN / EMER / OVER / STUCK), command, emergency handle, thumb switch.
#[derive(Clone, Debug, PartialEq)]
pub struct TcSweep {
    pub mode: String,
    pub cmd: f64,
    pub handle: f64,
    pub thumb: f64,
}

/// `S.carrier`: TACAN and ICLS (`icls`: [gs, loc] in degrees off).
#[derive(Clone, Debug, PartialEq)]
pub struct TcCarrier {
    pub pos: Vector3,
    pub dist: f64,
    pub brg: f64,
    pub icls: Option<[f64; 2]>,
}

/// `S.tgt`: the radar target.
#[derive(Clone, Debug, PartialEq)]
pub struct TcTarget {
    pub pos: Vector3,
    pub range: f64,
    pub lock: bool,
    pub shoot: Option<bool>,
}

/// `S.seeker`: the Sidewinder's seeker.
#[derive(Clone, Debug, PartialEq)]
pub struct TcSeeker {
    pub dir: Vector3,
    pub locked: bool,
}

/// One of `S.tracks` (the AWG-9's track file).
#[derive(Clone, Debug, PartialEq)]
pub struct TcTrack {
    pub n: f64,
    pub brg: f64,
    pub range: f64,
    pub az: f64,
    pub ship: bool,
    /// `t.vrel.hdg`, `t.vrel.spd`
    pub vrel_hdg: f64,
    pub vrel_spd: f64,
    pub alt: String,
    pub name: String,
    pub hooked: bool,
    pub locked: bool,
}

/// One of `S.rwr` (the ALR-45's picture).
#[derive(Clone, Debug, PartialEq)]
pub struct TcRwr {
    pub brg: f64,
    pub r: f64,
    pub sym: String,
    pub lock: bool,
    pub launch: bool,
}

/// `S.wpt`: the selected island.
#[derive(Clone, Debug, PartialEq)]
pub struct TcWpt {
    pub name: String,
    pub brg: f64,
    pub dist: f64,
}

/// `S`: tomcatplay.js `hudState(hover)`, the fields the cockpit reads.
#[derive(Clone, Debug, PartialEq)]
pub struct TomcatPanel {
    pub seat: usize,
    /// `S.power` (`P.ss.bus`), `S.ess` (`P.ss.ess`: false darkens every lamp)
    pub power: bool,
    pub ess: bool,
    pub ss: TcStart,
    pub sas_ch: [bool; 3],
    pub dump: bool,
    pub flicker: bool,
    pub avionics: f64,
    pub mode: String,
    pub arm: bool,
    pub wpn: String,
    pub count: f64,
    pub agl: f64,
    pub bingo: f64,
    pub tgt: Option<TcTarget>,
    pub seeker: Option<TcSeeker>,
    pub pipper: Option<Vector3>,
    pub carrier: Option<TcCarrier>,
    pub tracks: Vec<TcTrack>,
    pub lock: bool,
    /// `S.tidRange` (`cockpit.tidRange`; 0 means the cockpit's own)
    pub tid_range: f64,
    pub wpt: Option<TcWpt>,
    pub cautions: Vec<String>,
    pub master_caution: bool,
    pub fire: [bool; 2],
    pub lights: bool,
    pub pbrake: bool,
    pub hover: Option<String>,
    pub sweep: TcSweep,
    /// 'OFF', 'ATT' or 'ALT'
    pub afcs: String,
    /// 'NAV' or 'TID'
    pub hsd_mode: String,
    pub gmax: Option<f64>,
    pub gmin: Option<f64>,
    pub rwr: Vec<TcRwr>,
    pub rwr_launch: bool,
    /// `S.cm`: flares, chaff
    pub cm: Option<[f64; 2]>,
    pub wheels: bool,
    pub alt_low: bool,
    pub shaker: f64,
    pub stall_cue: Option<String>,
    pub stby_off: bool,
    /// `S.cmdSel` (hudState does not set it: the command eject selector shows MCO)
    pub cmd_sel: Option<String>,
}

/// `V`: the needles, damped toward the sim.
#[derive(Clone, Debug, PartialEq)]
pub struct TcNeedles {
    pub ias: f64,
    pub mach: f64,
    pub alt: f64,
    pub vsi: f64,
    pub g: f64,
    pub aoa: f64,
    pub sweep: f64,
    pub cmd: f64,
    pub p: f64,
    pub r: f64,
    pub rpm: [f64; 2],
    pub tit: [f64; 2],
    pub ff: [f64; 2],
    pub noz: [f64; 2],
    pub oil: [f64; 2],
    pub fuel: f64,
    pub flap: f64,
    pub slat: f64,
}
impl Default for TcNeedles {
    fn default() -> Self {
        TcNeedles {
            ias: 0.0,
            mach: 0.0,
            alt: 0.0,
            vsi: 0.0,
            g: 1.0,
            aoa: 0.0,
            sweep: 20.0,
            cmd: 20.0,
            p: 0.0,
            r: 0.0,
            rpm: [0.0; 2],
            tit: [0.0; 2],
            ff: [0.0; 2],
            noz: [0.0; 2],
            oil: [0.0; 2],
            fuel: 0.0,
            flap: 0.0,
            slat: 0.0,
        }
    }
}

/// What one update drew from: the arguments, the needles after the update, the clocks, the TID's range, the HUD's
/// eye and inverse attitude.
#[derive(Clone, Debug)]
pub(crate) struct Frame {
    pub a: TcAirframe,
    pub s: TomcatPanel,
    pub v: TcNeedles,
    pub now: f64,
    pub clock: [f64; 3],
    pub tid_range: f64,
    pub eye: Vector3,
    pub iq: Quaternion,
}

/// A redrawn canvas: the frame its last redraw drew from, and the dice that redraw drew.
#[derive(Clone, Debug)]
pub(crate) struct Drawn {
    pub f: Arc<Frame>,
    pub dice: Vec<f64>,
}

/// The RIO's baked head poses (`rioPoses`: yaw, down), built by the JS on the first update in the front seat: the
/// crew figure is another agent's, so [`PanelLive::rio_pose`] says which one to show.
pub const RIO_POSES: [(f64, bool); 6] =
    [(0.0, true), (-0.9, false), (-0.45, false), (0.0, false), (0.45, false), (0.9, false)];

/// `update`'s state between calls, and the canvases' last redraws.
#[derive(Clone, Debug)]
pub struct PanelLive {
    /// the damped needles (`V`)
    pub v: TcNeedles,
    /// the canvases the last update redrew (`needsUpdate`), in order
    pub redraws: Vec<String>,
    /// the wall clock both clocks show (`new Date()`): hours (0..23), minutes, seconds, local time; set before each
    /// update (a clock keeps the hands of the update that redrew it)
    pub clock: [f64; 3],
    /// `tidRange` (m): `press('rio:rng+' / 'rio:rng-')`
    pub tid_range: f64,
    /// the RIO's head pose shown ([`RIO_POSES`] index), once the front seat has been sat in
    pub rio_pose: Option<usize>,
    pub(crate) t: f64,
    pub(crate) slot: usize,
    pub(crate) mc_flash: f64,
    pub(crate) seat_now: usize,
    pub(crate) cm_key: String,
    pub(crate) cm_drawn: Option<[f64; 2]>,
    pub(crate) drawn: HashMap<String, Drawn>,
}
impl Default for PanelLive {
    fn default() -> Self {
        PanelLive {
            v: TcNeedles::default(),
            redraws: Vec::new(),
            clock: [0.0; 3],
            tid_range: 4000.0,
            rio_pose: None,
            t: 0.0,
            slot: 0,
            mc_flash: 0.0,
            seat_now: 0,
            cm_key: String::new(),
            cm_drawn: None,
            drawn: HashMap::new(),
        }
    }
}

/// The dice a CRT's redraw draws: `!S.power || (S.flicker && Math.random() < thr)` blanks it; a drawn DDD then
/// scatters 60 clutter returns (two numbers each).
fn crt_dice(s: &TomcatPanel, thr: f64, clutter: usize, rnd: &mut dyn FnMut() -> f64) -> Vec<f64> {
    let mut d = Vec::new();
    if !s.power {
        return d;
    }
    if s.flicker {
        let r = rnd();
        d.push(r);
        if r < thr {
            return d;
        }
    }
    for _ in 0..clutter {
        d.push(rnd());
    }
    d
}

impl TomcatCockpit {
    fn set_rx(&mut self, o: ngc_core::three::ObjId, x: f64) {
        let mut e = self.model.graph[o].rotation();
        e.x = x;
        self.model.graph[o].set_rotation(e);
    }
    fn set_ry(&mut self, o: ngc_core::three::ObjId, y: f64) {
        let mut e = self.model.graph[o].rotation();
        e.y = y;
        self.model.graph[o].set_rotation(e);
    }
    fn lamp_index(&self, key: &str) -> usize {
        self.lamps.iter().position(|l| l.0 == key).unwrap_or_else(|| panic!("lamp {key}"))
    }
    /// `setLamp(o, v)`
    fn set_lamp(&mut self, key: &str, v: bool) {
        let i = self.lamp_index(key);
        let l = &mut self.lamps[i].1;
        if l.lit != v {
            l.lit = v;
            let t = if v { l.on.clone() } else { l.off.clone() };
            let k = l.material.clone();
            self.model.material_mut(&k).unwrap().map = Some(t);
        }
    }
    /// `flip(id, on)`: a toggle's bat (`sw[id]`; the JS object keeps the last of a repeated id)
    fn flip(&mut self, id: &str, on: bool) {
        if let Some(&(_, o)) = self.switches.iter().rev().find(|s| s.0 == id) {
            self.set_rx(o, if on { -0.5 } else { 0.5 });
        }
    }

    /// `press(id)`: the master caution reset flashes the lamp 0.2 s; the TID's range doubles / halves (1 .. 16 km).
    pub fn press(&mut self, id: &str) {
        let p = &mut self.panel;
        if id == "mc" {
            p.mc_flash = 0.2;
        }
        if id == "rio:rng+" {
            p.tid_range = m::min(16000.0, p.tid_range * 2.0);
        }
        if id == "rio:rng-" {
            p.tid_range = m::max(1000.0, p.tid_range / 2.0);
        }
    }

    /// The canvases the last update redrew, in order (draw these with `draw_canvas` after each update).
    pub fn redraws(&self) -> &[String] {
        &self.panel.redraws
    }

    /// `update(A, ctl, dt, S)`. `now_ms` is `performance.now()`; set `panel.clock` (the wall clock) before; `rnd` is
    /// `Math.random` (called only by the pedal shaker, the CRTs' flicker and the DDD's clutter). The model's root is
    /// the cockpit group; its parent's transform (the airframe's pose) is the caller's.
    pub fn update(
        &mut self,
        a: &TcAirframe,
        ctl: &TcControls,
        dt: f64,
        s: &TomcatPanel,
        now_ms: f64,
        rnd: &mut dyn FnMut() -> f64,
    ) {
        let g = self.model.root;
        self.panel.redraws.clear();
        self.panel.t += dt;
        let seat = s.seat;
        self.panel.seat_now = seat;
        let e0 = teye()[0];
        let eye = e0.apply_quaternion(a.q).add(a.pos);
        let iq = a.q.invert();
        self.model.graph[self.pilot_fig].visible = seat == 1;
        self.model.graph[self.rio_fig].visible = seat == 0;
        if seat == 0 {
            // the RIO's head: mostly down on the TID, a look out to either side now and then (the baked pose nearest)
            let ph = self.panel.t % 14.0;
            let look = if ph < 6.0 {
                0.0
            } else if ph < 8.0 {
                m::sin((ph - 6.0) / 2.0 * PI) * 0.9
            } else if ph < 10.0 {
                0.0
            } else if ph < 12.0 {
                -m::sin((ph - 10.0) / 2.0 * PI) * 0.8
            } else {
                0.0
            };
            let want = if look != 0.0 && !look.is_nan() {
                let mut b = 1;
                for (i, p) in RIO_POSES.iter().enumerate() {
                    if !p.1 && (p.0 - look).abs() < (RIO_POSES[b].0 - look).abs() {
                        b = i;
                    }
                }
                b
            } else {
                0
            };
            self.panel.rio_pose = Some(want);
        }
        // moving parts
        let stick = self.stick;
        self.model.graph[stick].set_rotation(Euler::new(ctl.pitch * 0.26, 0.0, -ctl.roll * 0.26, Order::XYZ));
        let ss = &s.ss;
        for i in 0..2 {
            let v = clamp(if let Some(t) = ctl.throttle { t[i] } else { 0.0 }, 0.0, 1.0);
            let o = self.throttles[i];
            self.model.graph[o].position.y = if ss.thr_off[i] { -0.138 } else { -0.11 + 0.24 * v };
        }
        let (p0, p1) = (self.pedals[0], self.pedals[1]);
        self.model.graph[p0.0].position.z = -6.35 + ctl.yaw * 0.07;
        self.model.graph[p1.0].position.z = -6.35 - ctl.yaw * 0.07;
        self.set_rx(p0.1, -0.35 - ctl.brake_l * 0.25);
        self.set_rx(p1.1, -0.35 - ctl.brake_r * 0.25);
        if s.shaker > 0.05 {
            let k = s.shaker * 0.004;
            self.model.graph[p0.0].position.x = -0.17 + (rnd() - 0.5) * k;
            self.model.graph[p1.0].position.x = 0.17 + (rnd() - 0.5) * k;
        }
        self.set_rx(self.canopy, a.canopy * Tcat::CANOPY_OPEN);
        self.set_rx(self.gear_handle, if a.gear_cmd { 0.0 } else { 0.5 });
        self.model.graph[self.gear_handle].position.y = if a.gear_cmd { -0.19 } else { -0.15 };
        self.model.graph[self.hook_handle].position.y = if a.hook_cmd { -0.19 } else { -0.15 };
        self.set_rx(self.flap_handle, if a.flap_sel { -0.6 } else { 0.3 });
        let sw0 = &s.sweep;
        let emer = sw0.mode == "EMER" || sw0.mode == "OVER";
        self.set_rx(self.emer_guard, if emer { -1.4 } else { 0.0 });
        self.model.graph[self.emer_lever].position.z = -0.15 + 0.3 * clamp((sw0.handle - 20.0) / 55.0, 0.0, 1.0);
        self.model.graph[self.sweep_switch].position.y =
            if sw0.thumb != 0.0 && !sw0.thumb.is_nan() { sw0.thumb * 0.006 } else { 0.0 };
        let sc = s.sas_ch;
        let afcs_on = !s.afcs.is_empty() && s.afcs != "OFF";
        self.flip("arm", s.arm);
        self.flip("sasP", sc[0]);
        self.flip("sasR", sc[1]);
        self.flip("sasY", sc[2]);
        self.flip("afcs", afcs_on);
        self.flip("alt", s.afcs == "ALT");
        self.flip("genL", ss.gen_on[0]);
        self.flip("genR", ss.gen_on[1]);
        self.flip("dump", s.dump);
        self.set_ry(
            self.crank_switch,
            if ss.crank == "L" {
                -0.5
            } else if ss.crank == "R" {
                0.5
            } else {
                0.0
            },
        );
        self.flip("lights", s.lights);
        self.flip("rio:cmd", s.cmd_sel.as_deref() != Some("RIO"));
        self.model.graph[self.canopy_handle].position.z = if a.canopy_cmd { 0.025 } else { 0.0 };
        self.model.graph[self.pbrake_handle].position.z = if s.pbrake { 0.022 } else { 0.0 };
        for (i, md) in MODES.iter().enumerate() {
            let o = self.mode_buttons[i];
            self.model.graph[o].position.z = 0.006 - (if s.mode == *md { 0.005 } else { 0.0 });
        }
        // the RIO's CHAFF / FLARE counters (right console): redrawn over the console art when they change
        if let Some(cm) = s.cm {
            let k = format!("{}:{}", js_num_str(cm[0]), js_num_str(cm[1]));
            if k != self.panel.cm_key {
                self.panel.cm_key = k;
                self.panel.cm_drawn = Some(cm);
                self.panel.redraws.push("tomcatcockpit.rioConsoleR".into());
            }
        }
        // lamps
        let blink = now_ms % 500.0 < 260.0;
        let u = units(a.alpha);
        let pa = a.gear > 0.5 && !a.on_ground;
        self.set_lamp("idx.hi", pa && u > 16.5);
        self.set_lamp("idx.on", pa && u >= 13.5 && u <= 16.5);
        self.set_lamp("idx.lo", pa && u < 13.5);
        self.panel.mc_flash -= dt;
        let mcf = self.panel.mc_flash > 0.0;
        let has = |c: &str| s.cautions.iter().any(|x| x == c);
        self.set_lamp("mc", (s.master_caution && blink) || mcf);
        self.set_lamp("wheels", s.wheels && blink);
        self.set_lamp("altlo", s.alt_low);
        self.set_lamp("launch", s.rwr_launch && blink);
        self.set_lamp("acm", s.arm);
        self.set_lamp("sweep", has("WING SWEEP") || sw0.mode == "EMER");
        self.set_lamp("hook", a.hook > 0.01 && a.hook < 0.99 || (a.hook_cmd && !a.wire && a.on_ground));
        self.set_lamp("fireL", s.fire[0] && blink);
        self.set_lamp("fireR", s.fire[1] && blink);
        self.set_lamp("rio.mc", (s.master_caution && blink) || mcf);
        self.set_lamp("threat.LAUNCH", s.rwr_launch && blink);
        self.set_lamp("rio.ph", s.wpn == "PH");
        self.set_lamp("rio.sp", s.wpn == "SP");
        self.set_lamp("rio.sw", s.wpn == "SW");
        self.set_lamp("rio.stt", s.lock);
        self.set_lamp("rio.tws", !s.lock && s.power);
        self.set_lamp("rio.rws", !s.lock && s.power);
        self.set_lamp("rio.pd", s.power);
        self.set_lamp("rio.pulse", false);
        self.set_lamp("rio.acm", s.arm && s.power);
        let red = if a.gear > 0.01 && a.gear < 0.99 && s.ess { 0xff2010 } else { 0x300808 };
        let gk = self.gear_red.clone();
        self.model.material_mut(&gk).unwrap().color = Color::from_hex(red as f64);
        if !s.ess {
            // no essential bus: every light in the cockpit dark
            let keys: Vec<String> = self.lamps.iter().map(|l| l.0.clone()).collect();
            for k in keys {
                self.set_lamp(&k, false);
            }
        }
        // the hover frame round the control under the cursor
        let hov = self.hover;
        self.model.graph[hov].visible = false;
        if let Some(id) = &s.hover {
            let hit = self.hits.iter().find(|h| h.seat as usize == seat.min(1) && h.id == *id).map(|h| h.object);
            if let Some(h) = hit {
                self.model.graph.update_world_matrix(h, true, false);
                self.model.graph.update_world_matrix(g, true, false);
                self.model.graph[hov].visible = true;
                let (mn, mx) = self.bounding_box(h);
                let (sx, sy, sz) = (mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]);
                let sc = Matrix4::set(sx, 0.0, 0.0, 0.0, 0.0, sy, 0.0, 0.0, 0.0, 0.0, sz, 0.0, 0.0, 0.0, 0.0, 1.0);
                let mw = self.model.graph[g].matrix_world.invert().multiply(&self.model.graph[h].matrix_world);
                self.model.graph[hov].matrix = mw.multiply(&sc);
            }
        }
        // needles: damped toward the sim
        let r = m::min(1.0, dt * 8.0);
        let (pitch, roll) = a.attitude();
        let v = &mut self.panel.v;
        v.ias += (a.eas * KT - v.ias) * r;
        v.mach += (a.mach - v.mach) * r;
        v.alt += (a.pos.y * FT - v.alt) * r;
        v.vsi += (a.vel.y * FT * 60.0 - v.vsi) * m::min(1.0, dt * 3.0);
        v.g += (a.nz - v.g) * r;
        v.aoa += (units(a.alpha) - v.aoa) * r;
        v.sweep += (a.sweep - v.sweep) * r;
        v.cmd += (sw0.cmd - v.cmd) * r;
        v.p = pitch;
        v.r = roll;
        v.flap += (a.flap - v.flap) * r;
        v.slat += (a.lef - v.slat) * r;
        for k in 0..2 {
            let e = a.eng[k];
            v.rpm[k] += (e.n * 100.0 - v.rpm[k]) * r;
            v.tit[k] += (e.egt * 1.25 - v.tit[k]) * r;
            v.ff[k] += (e.ff * 7937.0 - v.ff[k]) * r;
            v.noz[k] += ((if e.ab > 0.01 { 0.5 + 0.5 * e.ab } else { clamp((e.nozzle - 0.3) / 0.7, 0.0, 1.0) * 0.5 })
                * 100.0
                - v.noz[k])
                * r;
            v.oil[k] += (e.oil - v.oil[k]) * r;
        }
        // displays: the seat you're in every frame / round robin; the other seat slowly
        let frame = Arc::new(Frame {
            a: a.clone(),
            s: s.clone(),
            v: self.panel.v.clone(),
            now: now_ms,
            clock: self.panel.clock,
            tid_range: self.panel.tid_range,
            eye,
            iq,
        });
        let slot = self.panel.slot;
        let draw = |me: &mut Self, name: &str, dice: Vec<f64>| {
            let n = format!("tomcatcockpit.{name}");
            me.panel.redraws.push(n.clone());
            me.panel.drawn.insert(n, Drawn { f: frame.clone(), dice });
        };
        if seat == 0 {
            let d = crt_dice(s, 0.35, 0, rnd);
            draw(self, "hud", d);
            if slot & 1 == 0 {
                let d = crt_dice(s, 0.4, 0, rnd);
                draw(self, "crt.vdi", d);
            } else {
                let d = crt_dice(s, 0.4, 0, rnd);
                draw(self, "crt.hsd", d);
            }
        } else if slot & 1 == 0 {
            let d = crt_dice(s, 0.4, 0, rnd);
            draw(self, "tid", d);
        } else {
            let d = crt_dice(s, 0.4, 120, rnd);
            draw(self, "crt.ddd", d);
        }
        let slot = (slot + 1) % 8;
        self.panel.slot = slot;
        let mut i = slot % 4;
        while i < self.gauges.len() {
            if !(self.gauges[i].seat as usize != seat && slot > 3) {
                let n = self.gauges[i].canvas.clone();
                self.panel.redraws.push(n.clone());
                self.panel.drawn.insert(n, Drawn { f: frame.clone(), dice: Vec::new() });
            }
            i += 4;
        }
        if slot % 4 == 1 {
            for k in 0..self.rects.len() {
                let n = self.rects[k].canvas.clone();
                self.panel.redraws.push(n.clone());
                self.panel.drawn.insert(n, Drawn { f: frame.clone(), dice: Vec::new() });
            }
        }
        if slot % 4 == 3 {
            draw(self, "caut", Vec::new());
        }
    }

    /// `geometry.computeBoundingBox()` of a mesh: (min, max) over its position attribute
    fn bounding_box(&self, o: ngc_core::three::ObjId) -> ([f64; 3], [f64; 3]) {
        let part = &self.model.scene.meshes[&o];
        let p = part.geometry.attribute("position").unwrap();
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
}

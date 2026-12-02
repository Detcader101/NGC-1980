//! The SR-71A as the player's aircraft: port of `game/js/units/air/sr71play.js` `createSR71Play`, everything in it that
//! is not drawing, sound or a camera. Per frame ([`Sr71Play::update`]): the keyboard stick and the throttles with the
//! MIL detent merged with the HOTAS, the start cart cranking one J58 at a time, time compression on long legs, the
//! flight model's steps ([`crate::sr71`]) with the component damage ([`crate::sr71damage`]) and their messages, the
//! reconnaissance cameras (the OBC / TEOC strip under the track, passes, the photographed targets, the track and the
//! strips for the maps), the long-range SAMs (launch geometry, DEF burn-through, the missile's boost / coast and
//! proportional navigation, the burst into the components or the ECM's defeat), the caution words. Commands
//! ([`Sr71Play::cmd`], [`Sr71Play::key`]), placing ([`Sr71Play::place_on_ground`], [`Sr71Play::place_in_air`]), hits
//! ([`Sr71Play::hurt`]), and what the cockpit's update is fed ([`Sr71Play::extra`]: `render`'s `Sr71Extra`).
//!
//! The host ([`Sr71World`]) is the JS's `ctx` and `ctx.hooks`: the ground, `Math.random`, the messages, the recon
//! targets and passes, the SAM sites and the war's launch, losses and events. The sim's own generator (`A.rand`) is
//! [`crate::sr71::Sr71::rand`].
//!
//! Not ported (renderer, sound, cameras): `render` (but its cockpit data, [`Sr71Play::extra`]), the model, cockpit,
//! sky and damage-view objects, `snd`, the SAM rounds' visuals (`m.vis`: `step` / `end` / `release` / `dispose`, the
//! host's), `cockpitCam`, `chaseCam`, `snapChase`, `hudLine`, `hint`, `stow`'s sky reset.

use crate::sr71::{self, ApPitch, Chute, Ctl, Env, Event, KT, LB, ResetOpts, Sr71, spec as S71};
use crate::sr71damage::{Sr71Damage, Sr71DmgEvent, Sr71Geo, sr71_parts};
use crate::{max, min};
use ngc_core::damagecore::HitAt;
use ngc_core::dice::Dice;
use ngc_core::jsmath as m;
use ngc_core::jsutil::{js_num_str, to_fixed};
use ngc_core::three::Vector3;

/// sr71play.js `clamp`: `Math.min(b, Math.max(a, v))`.
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
const D2R: f64 = std::f64::consts::PI / 180.0;

/// `SR71CFG`: the game's tuning.
pub mod cfg {
    pub const RECON_MIN_FT: f64 = 20000.0;
    pub fn recon_max_bank() -> f64 {
        15.0 * super::D2R
    }
    pub const SWATH_K: f64 = 0.12;
    pub const SWATH_MIN: f64 = 400.0;
    pub const SWATH_MAX: f64 = 3200.0;
    /// `DEF`: burn-through range with DEF on, the ECM's chance
    pub const RANGE_DEF: f64 = 30000.0;
    pub const ECM: f64 = 0.35;
    /// `SAM` (world units)
    pub const SAM_RANGE: f64 = 45000.0;
    pub fn sam_ceiling() -> f64 {
        crate::sr71::world_h_of_ft(90000.0)
    }
    pub const SAM_BOOST: f64 = 12.0;
    pub const SAM_SPEED0: f64 = 120.0;
    pub const SAM_ACCEL: f64 = 55.0;
    pub const SAM_VMAX: f64 = 560.0;
    pub const SAM_LIFE: f64 = 70.0;
    pub const SAM_TURN: f64 = 4.0 * 9.81;
    pub const SAM_KILL: f64 = 60.0;
    pub const TIME_K: [f64; 4] = [1.0, 2.0, 4.0, 8.0];
}

/// What `keyDown(...)` answers for the combinations sr71play.js reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sr71Keys {
    /// KeyD / ArrowRight, KeyA / ArrowLeft, KeyS / ArrowDown, KeyW / ArrowUp, KeyE, KeyQ
    pub right: bool,
    pub left: bool,
    pub back: bool,
    pub fwd: bool,
    pub rud_r: bool,
    pub rud_l: bool,
    /// ShiftLeft / ShiftRight / Space / PageUp
    pub thr_up: bool,
    /// ControlLeft / KeyZ / PageDown
    pub thr_dn: bool,
    /// KeyB / Period
    pub brake: bool,
    /// Quote, Semicolon (pitch trim)
    pub trim_up: bool,
    pub trim_dn: bool,
}
impl Sr71Keys {
    pub fn from_codes(held: &[&str]) -> Sr71Keys {
        let k = |codes: &[&str]| codes.iter().any(|c| held.contains(c));
        Sr71Keys {
            right: k(&["KeyD", "ArrowRight"]),
            left: k(&["KeyA", "ArrowLeft"]),
            back: k(&["KeyS", "ArrowDown"]),
            fwd: k(&["KeyW", "ArrowUp"]),
            rud_r: k(&["KeyE"]),
            rud_l: k(&["KeyQ"]),
            thr_up: k(&["ShiftLeft", "ShiftRight", "Space", "PageUp"]),
            thr_dn: k(&["ControlLeft", "KeyZ", "PageDown"]),
            brake: k(&["KeyB", "Period"]),
            trim_up: k(&["Quote"]),
            trim_dn: k(&["Semicolon"]),
        }
    }
}

/// Something the cameras can photograph (`reconTargets()`); `u` stands for the JS's `t.u || t` identity.
#[derive(Clone, Debug, PartialEq)]
pub struct ReconTarget {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub kind: String,
    pub name: String,
    pub u: u64,
}
/// What `onRecon(found, pass)` is told of a pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PassInfo {
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub swath: f64,
    pub t: f64,
}
/// An enemy long-range SAM site (`samSites()`).
#[derive(Clone, Debug, PartialEq)]
pub struct SamSite {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub name: String,
    /// the JS object's identity
    pub id: u64,
}
/// `H.samLaunch(site, pos, { boost, sustain })`: the battery fires a real round off a rail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Launch {
    /// the host has no `samLaunch` hook: the round leaves from the site, straight up
    NoHook,
    /// none loaded: no shot
    Refused,
    /// a round: where it is and its direction
    Fired { p: Vector3, dir: Vector3 },
}

/// The host: sr71play.js's `ctx` (`env`, `say`, `feed`, `Math.random`) and `ctx.hooks`.
pub trait Sr71World {
    fn ground_y(&self, x: f64, z: f64) -> f64;
    fn water(&self, x: f64, z: f64) -> bool;
    /// `Math.random()` (the ECM roll and the damage model's dice)
    fn rnd(&mut self) -> f64;
    fn say(&mut self, _text: &str, _secs: f64) {}
    fn feed(&mut self, _text: &str, _kind: &str) {}
    /// `H.reconTargets` (`None`: no hook)
    fn recon_targets(&mut self) -> Option<Vec<ReconTarget>> {
        None
    }
    /// `H.onRecon(found, pass)`
    fn on_recon(&mut self, _found: &[ReconTarget], _pass: &PassInfo) {}
    /// `H.samSites` (`None`: no hook)
    fn sam_sites(&mut self) -> Option<Vec<SamSite>> {
        None
    }
    /// `H.samLaunch`
    fn sam_launch(&mut self, _site: &SamSite, _pos: Vector3, _boost: f64, _sustain: f64) -> Launch {
        Launch::NoHook
    }
    /// `H.onLost(why)`
    fn on_lost(&mut self, _why: &str) {}
    /// `H.onLost(why)` with where she is (`A.pos` when it is called: craftsr71.js's `lost` puts the explosion there).
    /// The default forwards to [`Sr71World::on_lost`].
    fn on_lost_at(&mut self, why: &str, _pos: Vector3) {
        self.on_lost(why)
    }
    /// `H.onEvent(e)` (the inlet unstarts)
    fn on_event(&mut self, _e: &Event) {}
}
struct WDice<'a>(&'a mut dyn Sr71World);
impl Dice for WDice<'_> {
    fn random(&mut self) -> f64 {
        self.0.rnd()
    }
}

/// A recon pass under way (`R.pass`).
#[derive(Clone, Debug, PartialEq)]
pub struct Pass {
    pub t0: f64,
    pub found: Vec<ReconTarget>,
    pub seen: Vec<u64>,
    pub x0: f64,
    pub z0: f64,
}
/// A photographed target (`R.marks[i]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub x: f64,
    pub z: f64,
    pub kind: String,
    pub name: String,
    pub u: u64,
    pub t: f64,
}
/// A point of the track (`R.trail[i]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrailPt {
    pub x: f64,
    pub z: f64,
    pub t: f64,
    pub on: bool,
}
/// A photographed strip (`R.strips[i]`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub x0: f64,
    pub z0: f64,
    pub x1: f64,
    pub z1: f64,
    pub w: f64,
    pub t: f64,
}
/// `P.recon`: the cameras.
#[derive(Clone, Debug, PartialEq)]
pub struct Recon {
    pub on: bool,
    pub film: f64,
    pub frames: f64,
    pub pass: Option<Pass>,
    /// `R.seen` (a Set: insertion order)
    pub seen: Vec<u64>,
    pub last: f64,
    pub swath: f64,
    pub ok: bool,
    pub why: String,
    pub marks: Vec<Mark>,
    pub trail: Vec<TrailPt>,
    pub strips: Vec<Strip>,
    pub passes: f64,
    /// `R.cur`: the strip of the pass under way (an index into `strips`; undefined before the first pass)
    pub cur: Option<usize>,
}
/// A SAM in the air (`P.sams[i]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Sam {
    pub p: Vector3,
    pub v: Vector3,
    pub t: f64,
    pub site: SamSite,
    pub miss: f64,
    /// a HAWK is on its way to it (basesr71.js sets it): it cannot hurt her
    pub doomed: bool,
    /// basesr71.js: `m.hawk` is set (a HAWK engaged it) and `m.hawkT` (the time since, undefined until the first
    /// frame after)
    pub hawk: bool,
    pub hawk_t: Option<f64>,
    /// The round's identity (the JS's object): the HAWK's callbacks name it.
    pub id: u64,
}
/// `o` of `placeOnGround` / `placeInAir`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlaceOpts {
    pub keep_damage: bool,
    pub hot: bool,
    pub fuel_lb: Option<f64>,
    pub ft: Option<f64>,
    pub y: Option<f64>,
    pub mach: Option<f64>,
    pub keas: Option<f64>,
    pub thr: Option<f64>,
    pub pitch: Option<f64>,
}
/// What the layer reads besides the world each frame: the keys, `CTL.state` (`None`: no `ctx.CTL`), `o.active`, and
/// the test hook `P.override` (the controls it leaves).
#[derive(Clone, Debug, Default)]
pub struct Sr71Input {
    pub keys: Sr71Keys,
    pub hotas: Option<crate::heli::HotasState>,
    /// `o.active !== false`
    pub inactive: bool,
    pub override_ctl: Option<Ctl>,
}
/// `render`'s cockpit data (`ngc_models_air` `Sr71Extra`): the waypoint, the clock, the spike schedule, the cameras.
#[derive(Clone, Debug, PartialEq)]
pub struct Sr71Extra {
    pub brg: f64,
    pub wpt_nm: f64,
    pub wpt_rel: Option<[f64; 2]>,
    pub time: f64,
    pub sched: f64,
    pub recon: bool,
    pub recon_ok: bool,
    pub film: f64,
    pub film_remain: f64,
    pub caution: bool,
    /// the Nav Map's centre and range (m; the track, strips and marks are `recon`'s)
    pub map_x: f64,
    pub map_z: f64,
    pub map_bound: f64,
    pub map_range: f64,
    pub swath: f64,
}

const AP_MODES: [&str; 5] = ["off", "att", "keas", "mach", "alt"];
fn ap_name(p: ApPitch) -> &'static str {
    match p {
        ApPitch::Att => "att",
        ApPitch::Keas => "keas",
        ApPitch::Mach => "mach",
        ApPitch::Alt => "alt",
    }
}

/// `createSR71Play(ctx)`: the layer's state (`P`) with the flight model (`P.A`) and the damage model (`P.dmg`).
#[derive(Clone, Debug)]
pub struct Sr71Play {
    pub a: Sr71,
    pub dmg: Sr71Damage,
    /// the parts' names, in the damage table's order (`dmg.C.TABLE[i].name`)
    pub part_names: Vec<&'static str>,
    pub seat: usize,
    /// 'cockpit' (true) or 'chase'
    pub view_cockpit: bool,
    pub active: bool,
    pub alive: bool,
    pub exists: bool,
    pub thr: f64,
    pub thr_detent: bool,
    /// `P.thrSrc`: undefined, 'kb' (false) or 'hotas' (true)
    pub thr_hotas: Option<bool>,
    /// the closure's `thrLastHw`
    pub thr_last_hw: Option<f64>,
    pub kb: crate::jetplay::KbStick,
    pub ctl: Ctl,
    pub time_k: usize,
    pub lights: bool,
    pub cart: f64,
    pub starting: bool,
    pub def: bool,
    pub recon: Recon,
    pub sams: Vec<Sam>,
    pub rwr: f64,
    pub warn: f64,
    pub caution: bool,
    pub cautions: Vec<String>,
    /// `P.wpt` (the host's: x, z)
    pub wpt: Option<[f64; 2]>,
    pub time: f64,
    /// the closure's `samCd`
    pub sam_cd: f64,
    /// `ctx.bound || 2560` (the Nav Map)
    pub bound: f64,
    /// The rounds launched so far (each round's [`Sam::id`]: the JS's object identity).
    pub sam_seq: u64,
}

impl Sr71Play {
    /// `createSR71Play(ctx)`: `geo` the model's numbers for the damage model's zones, `seed` the sim's generator
    /// (`A.rand`, `Math.random` in the JS), `bound` the map's `ctx.bound`.
    pub fn new(geo: &Sr71Geo, seed: u32, bound: Option<f64>) -> Sr71Play {
        Sr71Play {
            a: Sr71::new(9.80665, seed),
            dmg: Sr71Damage::new(geo),
            part_names: sr71_parts(geo).into_iter().map(|p| p.1).collect(),
            seat: 0,
            view_cockpit: false,
            active: false,
            alive: true,
            exists: false,
            thr: 0.0,
            thr_detent: true,
            thr_hotas: None,
            thr_last_hw: None,
            kb: Default::default(),
            ctl: Ctl { throttle: Some([0.0, 0.0]), ..Ctl::default() },
            time_k: 0,
            lights: true,
            cart: 0.0,
            starting: false,
            def: true,
            recon: Recon {
                on: false,
                film: 0.0,
                frames: 0.0,
                pass: None,
                seen: vec![],
                last: 0.0,
                swath: 0.0,
                ok: false,
                why: String::new(),
                marks: vec![],
                trail: vec![],
                strips: vec![],
                passes: 0.0,
                cur: None,
            },
            sams: vec![],
            rwr: 0.0,
            warn: 0.0,
            caution: false,
            cautions: vec![],
            wpt: None,
            time: 0.0,
            sam_cd: 20.0,
            bound: bound.unwrap_or(2560.0),
            sam_seq: 0,
        }
    }

    // ------------------------------------------------------------------------------------------ placing it
    /// `P.placeOnGround(x, y, z, yaw, o)`.
    pub fn place_on_ground(&mut self, x: f64, y: f64, z: f64, yaw: f64, o: &PlaceOpts) {
        if !o.keep_damage {
            self.dmg.repair(1.0); // out of the shelter: the maintenance crew fixed her
        }
        self.a.reset_ground(x, y, z, yaw, &ResetOpts { running: o.hot, ..ResetOpts::default() });
        self.a.fuel = o.fuel_lb.unwrap_or(65000.0) / LB;
        let c = if o.hot { 0.0 } else { 1.0 };
        self.a.canopy_cmd = c;
        self.a.canopy = c;
        self.thr = 0.0;
        self.exists = true;
        self.alive = true;
        self.recon.film = 0.0;
        self.recon.on = false;
        self.clear_sams();
        self.time_k = 0;
        self.thr_detent = true;
    }
    /// `P.placeInAir(x, y, z, yaw, o)`.
    pub fn place_in_air(&mut self, x: f64, _y: f64, z: f64, yaw: f64, o: &PlaceOpts) {
        let ft = o.ft.unwrap_or(25000.0);
        let h = o.y.unwrap_or_else(|| sr71::world_h_of_ft(ft));
        let sig = m::exp(-h / 6000.0);
        let t = if h > 11000.0 { 216.65 } else { 288.15 - 0.0065 * h };
        let a_s = (1.4 * 287.05 * t).sqrt();
        let mach = o.mach.filter(|&v| crate::truthy(v));
        let v = match mach {
            Some(mm) => mm * a_s / sr71::k_eq(),
            None => o.keas.unwrap_or(350.0) / KT * (1.225 / (4.9 * sig)).sqrt(),
        };
        let gt2 = o.mach.is_some_and(|mm| mm > 2.0);
        let thr = o.thr.unwrap_or(if gt2 { 0.8 } else { 0.6 });
        self.dmg.repair(1.0);
        self.a.reset(
            Vector3::new(x, h, z),
            yaw,
            v,
            &ResetOpts {
                fuel: Some(o.fuel_lb.unwrap_or(60000.0) / LB),
                gear: 0.0,
                thr,
                pitch: o.pitch.unwrap_or(if gt2 { 0.1 } else { 0.05 }),
                skin_t: if gt2 { 300.0 } else { 15.0 },
                ..ResetOpts::default()
            },
        );
        self.thr = thr;
        self.thr_detent = thr <= 0.66;
        self.exists = true;
        self.alive = true;
        self.clear_sams();
        self.sam_cd = 8.0;
    }
    /// `P.stow()` (the model and the sky are the renderer's).
    pub fn stow(&mut self) {
        self.exists = false;
    }

    // ------------------------------------------------------------------------------------------ input
    fn read_controls(&mut self, w: &mut dyn Sr71World, dt: f64, inp: &Sr71Input) -> Ctl {
        let kd = &inp.keys;
        let st = inp.hotas.clone().unwrap_or_default();
        let kbx = (if kd.right { 1.0 } else { 0.0 }) - (if kd.left { 1.0 } else { 0.0 });
        let kby = (if kd.back { 1.0 } else { 0.0 }) - (if kd.fwd { 1.0 } else { 0.0 });
        let kbz = (if kd.rud_r { 1.0 } else { 0.0 }) - (if kd.rud_l { 1.0 } else { 0.0 });
        let ramp = |cur: f64, tgt: f64, r: f64| cur + clamp(tgt - cur, -r * dt, r * dt);
        self.kb.roll = ramp(self.kb.roll, kbx, if kbx != 0.0 { 2.5 } else { 6.0 });
        self.kb.pitch = ramp(self.kb.pitch, kby, if kby != 0.0 { 1.2 } else { 5.0 });
        self.kb.yaw = ramp(self.kb.yaw, kbz, 4.0);
        let c = &mut self.ctl;
        let (sx, sy) = match st.stick {
            Some((x, y)) => (x.filter(|v| v.abs() > 0.001), y.filter(|v| v.abs() > 0.001)),
            None => (None, None),
        };
        c.roll = sx.unwrap_or(self.kb.roll);
        c.pitch = sy.unwrap_or(self.kb.pitch);
        c.yaw = if crate::or0(st.rudder).abs() > 0.001 { st.rudder.unwrap() } else { self.kb.yaw };
        // throttles: keys move both; the MIL detent stops them until the key is pressed again
        let (up, dn) = (kd.thr_up, kd.thr_dn);
        if up || dn {
            let mut t =
                clamp(self.thr + ((if up { 1.0 } else { 0.0 }) - (if dn { 1.0 } else { 0.0 })) * 0.35 * dt, 0.0, 1.0);
            if up && self.thr_detent && self.thr <= 0.66 && t > 0.66 {
                t = 0.66;
            }
            self.thr = t;
            self.thr_hotas = Some(false);
        }
        if !up {
            if self.thr >= 0.66 - 1e-6 && self.thr <= 0.6601 {
                self.thr_detent = false;
            }
            if self.thr < 0.6 {
                self.thr_detent = true;
            }
        }
        if let Some(th) = st.throttle {
            if self.thr_last_hw.is_none() {
                self.thr_last_hw = Some(th);
            }
            if (th - self.thr_last_hw.unwrap()).abs() > 0.02 {
                self.thr_hotas = Some(true);
                self.thr_last_hw = Some(th);
            }
            if self.thr_hotas == Some(true) {
                self.thr = th;
                self.thr_last_hw = Some(th);
            }
        }
        let c = &mut self.ctl;
        let mut thr2 = c.throttle.unwrap_or([0.0, 0.0]);
        thr2[0] = if self.a.eng[0].run { self.thr } else { 0.0 };
        thr2[1] = if self.a.eng[1].run { self.thr } else { 0.0 };
        c.throttle = Some(thr2);
        let wb = if kd.brake || st.actions.is_some_and(|a| a.wheelbrake) { 1.0 } else { 0.0 };
        c.brake_l = max(crate::or0(st.brake_l), wb);
        c.brake_r = max(crate::or0(st.brake_r), wb);
        c.trim_rate = (if kd.trim_up { 1.0 } else { 0.0 }) - (if kd.trim_dn { 1.0 } else { 0.0 });
        let pr = st.pressed.unwrap_or_default();
        if pr.gear {
            self.cmd(w, "gear");
        }
        if pr.view {
            self.cmd(w, "view");
        }
        self.ctl
    }
    /// `P.cmd(what)`.
    pub fn cmd(&mut self, w: &mut dyn Sr71World, what: &str) {
        let a = &mut self.a;
        match what {
            "gear" => {
                if a.on_ground && crate::truthy(a.gear_cmd) {
                    w.say("WEIGHT ON WHEELS  -  GEAR HANDLE LOCKED", 1.2);
                    return;
                }
                a.gear_cmd = if crate::truthy(a.gear_cmd) { 0.0 } else { 1.0 };
                w.say(if crate::truthy(a.gear_cmd) { "GEAR DOWN" } else { "GEAR UP" }, 1.0);
            }
            "chute" => {
                if a.chute == Chute::Stowed {
                    if a.deploy_chute() {
                        w.say("DRAG CHUTE", 1.0);
                    } else {
                        w.say(
                            &format!("DRAG CHUTE TORN AWAY  -  {} KIAS (LIMIT 210)", js_num_str(m::round(a.kias))),
                            2.0,
                        );
                    }
                } else if a.chute == Chute::Deployed {
                    a.jettison_chute();
                    w.say("CHUTE JETTISONED", 1.0);
                }
            }
            "start" => {
                if a.eng.iter().all(|e| e.run) {
                    w.say("BOTH ENGINES RUNNING", 1.0);
                    return;
                }
                if !a.on_ground {
                    w.say("AIR START: WINDMILL ABOVE 450 KEAS, TEB  -  NOT MODELLED", 2.0);
                    return;
                }
                self.starting = true;
                w.say("START CART CONNECTED  -  CRANKING THE LEFT J58  (TEB IGNITION)", 2.5);
            }
            "stop" => {
                for k in 0..2 {
                    a.stop_engine(k);
                }
                self.starting = false;
                w.say("THROTTLES OFF  -  ENGINES SHUT DOWN", 1.5);
            }
            "canopy" => {
                if !a.on_ground && a.canopy_cmd == 0.0 {
                    w.say("CANOPY: NOT IN FLIGHT", 1.0);
                    return;
                }
                a.canopy_cmd = if crate::truthy(a.canopy_cmd) { 0.0 } else { 1.0 };
            }
            "ap" => {
                let cur = if a.ap.on { ap_name(a.ap.pitch) } else { "off" };
                let i =
                    (AP_MODES.iter().position(|x| *x == cur).map_or(-1, |i| i as i64) + 1) as usize % AP_MODES.len();
                let md = AP_MODES[i];
                a.ap.on = md != "off";
                if a.ap.on {
                    a.ap.pitch = match md {
                        "att" => ApPitch::Att,
                        "keas" => ApPitch::Keas,
                        "mach" => ApPitch::Mach,
                        _ => ApPitch::Alt,
                    };
                    a.ap.roll_hdg = true;
                    a.ap.hdg = a.heading();
                    a.ap.att = a.attitude().0;
                    a.ap.keas = m::round(a.keas);
                    a.ap.mach = m::round(a.mach * 100.0) / 100.0;
                    a.ap.alt = a.pos.y;
                }
                let msg = if a.ap.on {
                    let what = match md {
                        "att" => "ATTITUDE".to_string(),
                        "keas" => format!("KEAS {}", js_num_str(a.ap.keas)),
                        "mach" => format!("MACH {}", to_fixed(a.ap.mach, 2)),
                        _ => format!("ALTITUDE {} FT", js_num_str(m::round(a.alt_ft / 100.0) * 100.0)),
                    };
                    format!("AUTOPILOT  {what}  +  HEADING HOLD")
                } else {
                    "AUTOPILOT OFF".into()
                };
                w.say(&msg, 1.6);
            }
            "restart" => {
                a.restart_arm = true;
                for e in &mut a.eng {
                    e.restart = max(e.restart, 3.5);
                }
                w.say("INLET RESTART", 1.2);
            }
            "spikemode" => {
                a.spike_auto = !a.spike_auto;
                a.spike_manual = [a.eng[0].spike, a.eng[1].spike];
                let msg = format!(
                    "SPIKES {}{}",
                    if a.spike_auto { "AUTO" } else { "MANUAL" },
                    if a.spike_auto {
                        String::new()
                    } else {
                        format!(
                            "  -  , / . TO MOVE THEM (SCHEDULE {} IN)",
                            js_num_str(m::round(sr71::spike_sched(a.mach) * 26.0))
                        )
                    }
                );
                w.say(&msg, 1.8);
            }
            "recon" => {
                self.recon.on = !self.recon.on;
                if !self.recon.on && self.recon.pass.is_some() {
                    self.end_pass(w);
                }
                self.recon_state();
                let r = &self.recon;
                let msg = if r.on {
                    if r.ok {
                        format!("CAMERAS ON  -  RUNNING  ·  STRIP {} KM", to_fixed(r.swath * 2.0 / 1000.0, 1))
                    } else {
                        format!("CAMERAS ON  -  NOT RUNNING: {}", r.why)
                    }
                } else {
                    format!("CAMERAS OFF  -  {} FRAMES ON THE FILM", js_num_str(m::round(r.frames)))
                };
                w.say(&msg, 2.2);
            }
            "time" => {
                let why = if a.on_ground {
                    "ON THE GROUND"
                } else if a.alt_ft < 20000.0 {
                    "BELOW 20,000 FT"
                } else if !self.sams.is_empty() {
                    "MISSILE IN THE AIR"
                } else {
                    ""
                };
                if !why.is_empty() {
                    self.time_k = 0;
                    w.say(&format!("TIME x1  -  {why}"), 1.2);
                    return;
                }
                self.time_k = (self.time_k + 1) % cfg::TIME_K.len();
                w.say(&format!("TIME x{}", js_num_str(cfg::TIME_K[self.time_k])), 1.0);
            }
            "lights" => self.lights = !self.lights,
            // F: EMERGENCY FUEL SHUTOFF for the burning engine (no extinguisher: fuel off and it burns out); with no
            // fire, F resets MASTER CAUTION / WARNING; SHIFT+F re-opens a closed valve
            "fuelOff" => {
                let d = &mut self.dmg;
                let k = if d.fire[0] && !d.shutoff[0] {
                    Some(0)
                } else if d.fire[1] && !d.shutoff[1] {
                    Some(1)
                } else {
                    None
                };
                if let Some(k) = k {
                    d.shutoff_toggle(k);
                    w.say(
                        &format!("{} THROTTLE OFF  -  EMERGENCY FUEL SHUTOFF", if k == 1 { "RIGHT" } else { "LEFT" }),
                        2.0,
                    );
                } else {
                    d.ack();
                    w.say("MASTER CAUTION RESET", 0.8);
                }
            }
            "fuelOn" => {
                let d = &mut self.dmg;
                let k = if d.shutoff[0] {
                    Some(0)
                } else if d.shutoff[1] {
                    Some(1)
                } else {
                    None
                };
                if let Some(k) = k {
                    d.shutoff_toggle(k);
                    w.say(
                        &format!(
                            "{} FUEL SHUTOFF OPEN  -  NO AIR START: THE ENGINE STAYS DOWN",
                            if k == 1 { "RIGHT" } else { "LEFT" }
                        ),
                        2.0,
                    );
                }
            }
            "def" => {
                self.def = !self.def;
                w.say(
                    if self.def {
                        "DEF SYSTEMS ON  -  ECM: SAM SITES NEED 30 KM"
                    } else {
                        "DEF SYSTEMS OFF  -  SAM SITES CAN FIRE FROM 45 KM"
                    },
                    1.8,
                );
            }
            "view" => self.view_cockpit = !self.view_cockpit,
            _ => {}
        }
    }
    /// `P.key(code, e)` (`shift`: `e.shiftKey`): returns true if the key was used.
    pub fn key(&mut self, w: &mut dyn Sr71World, code: &str, shift: bool) -> bool {
        if code == "KeyM" {
            if shift {
                self.cmd(w, "spikemode");
                return true;
            }
            return false;
        }
        if code == "KeyF" {
            self.cmd(w, if shift { "fuelOn" } else { "fuelOff" });
            return true;
        }
        if code == "KeyK" && shift {
            self.cmd(w, "def");
            return true;
        }
        let mm = match code {
            "KeyG" => Some("gear"),
            "KeyC" => Some("chute"),
            "KeyI" => Some("start"),
            "KeyO" => Some("stop"),
            "KeyU" => Some("canopy"),
            "Backquote" => Some("ap"),
            "KeyR" => Some("restart"),
            "KeyK" => Some("recon"),
            "KeyT" => Some("time"),
            "KeyN" => Some("lights"),
            "KeyV" => Some("view"),
            _ => None,
        };
        if let Some(mm) = mm {
            self.cmd(w, mm);
            return true;
        }
        if code == "BracketLeft" || code == "BracketRight" {
            self.seat = if code == "BracketRight" { 1 } else { 0 };
            w.say(if self.seat == 1 { "RSO  -  RECONNAISSANCE SYSTEMS OFFICER (K CAMERAS)" } else { "PILOT" }, 1.2);
            return true;
        }
        if (code == "Comma" || code == "Period") && !self.a.spike_auto {
            let d = if code == "Comma" { -1.0 / 26.0 } else { 1.0 / 26.0 };
            self.a.spike_manual = self.a.spike_manual.map(|v| clamp(v + d, 0.0, 1.0));
            return true;
        }
        ["Semicolon", "Quote", "KeyB"].contains(&code)
    }

    // ------------------------------------------------------------------------------------------ the start cart
    fn starting(&mut self, w: &mut dyn Sr71World, dt: f64) {
        self.cart = max(0.0, self.cart - dt * 0.2);
        if !self.starting {
            return;
        }
        let k = if self.a.eng[0].run { 1 } else { 0 };
        if self.a.eng.iter().all(|x| x.run) {
            self.starting = false;
            w.say("BOTH J58s AT IDLE  -  CART DISCONNECTED", 2.0);
            return;
        }
        self.cart = 1.0;
        let e = self.a.eng[k];
        if !crate::truthy(e.start) && !e.run {
            self.a.start_engine(k);
        }
    }

    // ------------------------------------------------------------------------------------------ reconnaissance
    /// `reconState()`: whether the cameras can run now, and why not.
    fn recon_state(&mut self) {
        let a = &self.a;
        let r = &mut self.recon;
        let roll = a.attitude().1;
        r.swath = clamp(a.pos.y * cfg::SWATH_K, cfg::SWATH_MIN, cfg::SWATH_MAX);
        r.why = if !r.on {
            "OFF".into()
        } else if a.on_ground {
            "ON THE GROUND".into()
        } else if a.alt_ft < cfg::RECON_MIN_FT {
            format!("BELOW 20,000 FT ({},000)", js_num_str(m::round(a.alt_ft / 1000.0)))
        } else if roll.abs() >= cfg::recon_max_bank() {
            format!("NOT LEVEL (BANK {}°)", js_num_str(m::round(roll.abs() * 57.3)))
        } else {
            String::new()
        };
        let dm = if a.dm.is_some() { self.dmg.mods } else { None };
        if r.on && r.why.is_empty() && dm.is_some_and(|d| d.recon_k == 0.0) {
            r.why = "OBC FAIL".into(); // the sensor bays shot up or no power
        }
        if let Some(d) = dm {
            r.swath *= if crate::truthy(d.recon_k) { d.recon_k } else { 1.0 };
        }
        r.ok = r.on && r.why.is_empty();
    }
    /// `P.reconStatus()`: the cameras' line.
    pub fn recon_status(&self) -> String {
        let r = &self.recon;
        if !r.on {
            "CAMERAS OFF (K)".into()
        } else if r.ok {
            format!(
                "CAMERAS RUNNING  ·  STRIP {} KM  ·  {} TARGETS THIS PASS",
                to_fixed(r.swath * 2.0 / 1000.0, 1),
                r.pass.as_ref().map_or(0, |p| p.found.len())
            )
        } else {
            format!("CAMERAS ON  ·  NOT RUNNING: {}", r.why)
        }
    }
    fn recon_step(&mut self, w: &mut dyn Sr71World, dt: f64) {
        self.recon_state();
        let (ax, az, ay) = (self.a.pos.x, self.a.pos.z, self.a.on_ground);
        let time = self.time;
        let r = &mut self.recon;
        // the track, for the maps (a point every 2 s, the last ~30 min)
        if !ay && (r.trail.is_empty() || time - r.trail.last().unwrap().t > 2.0) {
            r.trail.push(TrailPt { x: ax, z: az, t: time, on: r.ok });
            if r.trail.len() > 900 {
                r.trail.remove(0);
            }
        }
        if !r.ok {
            if r.pass.is_some() && time - r.last > 4.0 {
                self.end_pass(w);
            }
            return;
        }
        r.last = time;
        r.frames += dt * 2.0; // the OBC cycles about 2 frames a second
        r.film += dt * 0.6; // film used (ft, notional)
        if r.pass.is_none() {
            r.pass = Some(Pass { t0: time, found: vec![], seen: vec![], x0: ax, z0: az });
            r.strips.push(Strip { x0: ax, z0: az, x1: ax, z1: az, w: r.swath, t: time });
            r.cur = Some(r.strips.len() - 1);
        }
        let ci = r.cur.unwrap();
        r.strips[ci].x1 = ax;
        r.strips[ci].z1 = az;
        r.strips[ci].w = r.swath;
        let list = w.recon_targets().unwrap_or_default();
        let r = &mut self.recon;
        for t in list {
            let dx = t.x - ax;
            let dz = t.z - az;
            let d = m::hypot2(dx, dz);
            let pass = r.pass.as_mut().unwrap();
            if d > r.swath || pass.seen.contains(&t.u) {
                continue;
            }
            pass.seen.push(t.u);
            if !r.seen.contains(&t.u) {
                r.seen.push(t.u);
            }
            pass.found.push(t.clone());
            // the photo: where it was and when (each target once per pass; a later pass refreshes it)
            let mk = Mark { x: t.x, z: t.z, kind: t.kind.clone(), name: t.name.clone(), u: t.u, t: time };
            match r.marks.iter().position(|mm| mm.u == t.u) {
                Some(k) => r.marks[k] = mk,
                None => r.marks.push(mk),
            }
        }
    }
    fn end_pass(&mut self, w: &mut dyn Sr71World) {
        let Some(p) = self.recon.pass.take() else { return };
        let n = p.found.len();
        let info = PassInfo {
            from: [p.x0, p.z0],
            to: [self.a.pos.x, self.a.pos.z],
            swath: self.recon.swath,
            t: self.time - p.t0,
        };
        w.on_recon(&p.found, &info);
        // kinds in first-seen order (an object's keys: insertion order for non-integer keys)
        let mut kinds: Vec<(String, usize)> = vec![];
        for t in &p.found {
            match kinds.iter_mut().find(|k| k.0 == t.kind) {
                Some(k) => k.1 += 1,
                None => kinds.push((t.kind.clone(), 1)),
            }
        }
        self.recon.passes += 1.0;
        if n > 0 {
            let list: Vec<String> = kinds.iter().map(|(k, v)| format!("{v} {}", k.to_uppercase())).collect();
            w.feed(&format!("RECON PASS COMPLETE: {n} TARGETS PHOTOGRAPHED  -  {}", list.join(", ")), "good");
        } else {
            w.feed("RECON PASS COMPLETE: NOTHING ON THE FILM", "info");
        }
    }
    /// `P.reconSources()`: the strip being photographed now (sight sources for the host's fog of war).
    pub fn recon_sources(&self) -> Option<Vec<[f64; 3]>> {
        let r = &self.recon;
        if !r.ok {
            return None;
        }
        let mut f = self.a.forward();
        f.y = 0.0;
        f = f.normalize();
        Some(
            (-1..=1)
                .map(|i| [self.a.pos.x + f.x * i as f64 * r.swath, self.a.pos.z + f.z * i as f64 * r.swath, r.swath])
                .collect(),
        )
    }

    // ------------------------------------------------------------------------------------------ the SAM threat
    /// `P.samSoon()`
    pub fn sam_soon(&mut self) {
        self.sam_cd = 2.0;
    }
    fn threats(&mut self, w: &mut dyn Sr71World, dt: f64) {
        self.sam_cd -= dt;
        if self.sam_cd <= 0.0 && !self.a.on_ground && self.sams.len() < 2 {
            // `H.samSites &&`: a host without the hook never launches (the cooldown is not reset either)
            if let Some(sites) = w.sam_sites() {
                self.sam_cd = 8.0;
                for s in sites {
                    let dx = self.a.pos.x - s.x;
                    let dz = self.a.pos.z - s.z;
                    let d = m::hypot2(dx, dz);
                    if d > (if self.def { cfg::RANGE_DEF } else { cfg::SAM_RANGE }) || self.a.pos.y > cfg::sam_ceiling()
                    {
                        continue; // DEF: burn-through range
                    }
                    // the site fires when the target is coming at it and in reach of the missile's climb
                    let f = self.a.forward();
                    let closing = -(f.x * dx + f.z * dz) / (if crate::truthy(d) { d } else { 1.0 });
                    if closing < 0.2 && d > 12000.0 {
                        continue;
                    }
                    let l = w.sam_launch(&s, self.a.pos, cfg::SAM_BOOST, cfg::SAM_BOOST + 22.0);
                    let (p, v) = match l {
                        Launch::Refused => continue,
                        Launch::Fired { p, dir } => (p, dir.multiply_scalar(cfg::SAM_SPEED0)),
                        Launch::NoHook => (
                            Vector3::new(s.x, (if crate::truthy(s.y) { s.y } else { 0.0 }) + 5.0, s.z),
                            Vector3::new(0.0, cfg::SAM_SPEED0, 0.0),
                        ),
                    };
                    let name = if s.name.is_empty() { "SITE".to_string() } else { s.name.clone() };
                    self.sam_seq += 1;
                    self.sams.push(Sam {
                        p,
                        v,
                        t: 0.0,
                        site: s,
                        miss: 1e9,
                        doomed: false,
                        hawk: false,
                        hawk_t: None,
                        id: self.sam_seq,
                    });
                    self.sam_cd = 30.0;
                    self.rwr = 2.0;
                    w.feed(&format!("SAM LAUNCH  -  {name}  {} KM", js_num_str(m::round(d / 1000.0))), "bad");
                    w.say("SAM LAUNCH  -  ACCELERATE AND CLIMB", 2.0);
                    break;
                }
            }
        }
        self.rwr = if self.sams.is_empty() { 0.0 } else { 2.0 };
        let mut i = self.sams.len();
        while i > 0 {
            i -= 1;
            let a = &self.a;
            let mm = &mut self.sams[i];
            mm.t += dt;
            let sp = mm.v.length();
            let boost = mm.t < cfg::SAM_BOOST;
            let v_t = if boost {
                min(cfg::SAM_VMAX, sp + cfg::SAM_ACCEL * dt)
            } else {
                sp - (0.02 * sp + 9.8 * max(0.0, mm.v.y / (if crate::truthy(sp) { sp } else { 1.0 }))) * dt
            };
            // proportional navigation on the lead point, the turn limited by the speed
            let c = a
                .pos
                .add_scaled_vector(a.vel, clamp(mm.p.distance_to(a.pos) / max(sp, 50.0), 0.0, 30.0))
                .sub(mm.p)
                .normalize();
            let mut v = mm.v.normalize();
            let turn = cfg::SAM_TURN * clamp(sp / cfg::SAM_VMAX, 0.2, 1.0) * dt / max(sp, 1.0);
            v = v.lerp(c, clamp(turn * 8.0, 0.0, 1.0)).normalize();
            mm.v = v.multiply_scalar(max(0.0, v_t));
            mm.p = mm.p.add_scaled_vector(mm.v, dt);
            let d = mm.p.distance_to(a.pos);
            mm.miss = min(mm.miss, d);
            if d < cfg::SAM_KILL && !mm.doomed {
                let mm = self.sams.remove(i);
                let ecm = if self.def { cfg::ECM } else { 0.0 };
                if w.rnd() > ecm {
                    let dir = mm.p.sub(self.a.pos).apply_quaternion(self.a.q.invert()).normalize();
                    let hits = self.dmg.burst(
                        &[dir.x, dir.y, dir.z],
                        1.2 - d / cfg::SAM_KILL * 0.5,
                        Some(&mut self.a),
                        &mut WDice(w),
                    );
                    let mut uniq: Vec<String> = vec![];
                    for h in hits {
                        if !uniq.contains(&h) {
                            uniq.push(h);
                        }
                    }
                    let names: Vec<&str> =
                        uniq.iter().map(|id| self.part_names[self.dmg.c.index(id).expect("a part")]).collect();
                    w.feed(&format!("SAM DETONATION  -  SR-71 HIT: {}", names.join(", ")), "bad");
                    if self.a.damage >= 1.0 {
                        self.lose(w, "SHOT DOWN BY A SAM");
                    }
                } else {
                    w.feed("SAM DETONATED  -  DEF SYSTEMS (ECM) DEFEATED IT", "good");
                }
                continue;
            }
            if mm.t > cfg::SAM_LIFE || v_t < 60.0 || (mm.t > cfg::SAM_BOOST + 4.0 && d > mm.miss + 3000.0) {
                let mm = self.sams.remove(i);
                w.feed(&format!("SAM FELL SHORT  -  MISS {} KM", to_fixed(mm.miss / 1000.0, 1)), "good");
            }
        }
    }
    /// `P.clearSams()`.
    pub fn clear_sams(&mut self) {
        self.sams.clear();
    }
    /// `P.hurt(amount, why, at)`: a hit from the war (`at`: a model-frame point if known); the part hit.
    pub fn hurt(
        &mut self,
        w: &mut dyn Sr71World,
        amount: f64,
        why: Option<&str>,
        at: Option<[f64; 3]>,
    ) -> Option<String> {
        if !self.alive {
            return None;
        }
        let part = match at {
            Some(p) => HitAt::Point(p),
            None => HitAt::Weight,
        };
        let id = self.dmg.hit(amount, part, Some(&mut self.a), &mut WDice(w));
        if self.a.damage >= 1.0 {
            self.lose(w, why.filter(|s| !s.is_empty()).unwrap_or("SHOT DOWN"));
        }
        Some(id)
    }
    /// `P.lose(why)`.
    pub fn lose(&mut self, w: &mut dyn Sr71World, why: &str) {
        if !self.alive {
            return;
        }
        self.alive = false;
        w.feed(&format!("SR-71 LOST  -  {why}"), "bad");
        w.on_lost_at(why, self.a.pos);
    }

    /// `cautions()`: the annunciator words for the HUD.
    fn cautions_step(&mut self) {
        let a = &self.a;
        let mut c: Vec<String> = vec![];
        if crate::truthy(a.eng[0].unstart) {
            c.push("L UNSTART".into());
        }
        if crate::truthy(a.eng[1].unstart) {
            c.push("R UNSTART".into());
        }
        if a.cit > S71::CIT_MAX {
            c.push(format!("CIT {} C", js_num_str(m::round(a.cit))));
        }
        if a.keas > S71::KEAS_MAX {
            c.push("KEAS".into());
        }
        if a.fuel * LB < S71::RTB_FUEL * LB {
            c.push("FUEL LOW".into());
        }
        if a.eng.iter().any(|e| crate::truthy(e.damaged)) {
            c.push("ENGINE DAMAGE".into());
        }
        if !a.on_ground && a.gear > 0.02 && a.keas > S71::V_GEAR {
            c.push("GEAR".into());
        }
        if self.rwr == 2.0 {
            c.push("SAM".into());
        }
        if a.leak > 0.0 {
            c.push("FUEL LEAK (COLD)".into());
        }
        for l in self.dmg.cautions() {
            if l != "FUEL QTY LOW" {
                c.push(l.into());
            }
        }
        if self.dmg.leak.is_some_and(|l| l > 0.0) {
            c.push("FUEL LEAK".into());
        }
        self.caution = !c.is_empty();
        let unst = a.eng.iter().any(|e| crate::truthy(e.unstart));
        self.warn = if unst || self.dmg.warning {
            2.0
        } else if !c.is_empty() {
            1.0
        } else {
            0.0
        };
        self.cautions = c;
    }

    // ------------------------------------------------------------------------------------------ the frame
    /// `P.update(dt, o)`: one frame (time compression: several flight-model steps).
    pub fn update(&mut self, w: &mut dyn Sr71World, dt: f64, inp: &Sr71Input) {
        if let Some(c) = self.frame_controls(w, dt, inp) {
            self.frame_run(w, dt, inp, c);
        }
    }
    /// The first half of `P.update`, up to `P.override(c)`: the controls read (`None`: `!P.exists`, nothing done).
    /// A host with an override (basesr71.js: the way home) edits them and hands them to [`Sr71Play::frame_run`].
    pub fn frame_controls(&mut self, w: &mut dyn Sr71World, dt: f64, inp: &Sr71Input) -> Option<Ctl> {
        if !self.exists {
            return None;
        }
        self.time += dt;
        let active = !inp.inactive;
        let mut c = if active && self.alive {
            self.read_controls(w, dt, inp)
        } else {
            // JS defect carried: both throttles follow the LEFT engine's run state here
            let t = if self.a.eng[0].run { self.thr } else { 0.0 };
            self.ctl.throttle = Some([t, t]);
            self.ctl.pitch = 0.0;
            self.ctl.roll = 0.0;
            self.ctl.yaw = 0.0;
            let b = if self.a.on_ground { 1.0 } else { 0.0 };
            self.ctl.brake_l = b;
            self.ctl.brake_r = b;
            self.ctl
        };
        if let Some(o) = inp.override_ctl {
            c = o; // (tests / a scripted pilot: edits the controls after the inputs are read)
        }
        Some(c)
    }
    /// The rest of `P.update` after `P.override(c)`: the RSO's seat, the start, time compression, the flight model's
    /// steps with the damage model and their messages, the cameras, the SAMs, the caution words.
    pub fn frame_run(&mut self, w: &mut dyn Sr71World, dt: f64, inp: &Sr71Input, mut c: Ctl) {
        let active = !inp.inactive;
        if self.seat == 1 && active {
            c.pitch = 0.0;
            c.roll = 0.0;
            c.yaw = 0.0;
        }
        self.ctl = c;
        self.starting(w, dt);
        let k = cfg::TIME_K.get(self.time_k).copied().unwrap_or(1.0);
        if k > 1.0 && (self.a.on_ground || self.a.alt_ft < 20000.0 || !self.sams.is_empty()) {
            self.time_k = 0;
        }
        let steps = cfg::TIME_K.get(self.time_k).copied().unwrap_or(1.0);
        let mut i = 0.0;
        while i < steps && self.alive {
            i += 1.0;
            let evs: Vec<Event> = {
                let gy = |x: f64, z: f64| w.ground_y(x, z);
                let wa = |x: f64, z: f64| w.water(x, z);
                let env = Env { ground_y: &gy, water: Some(&wa) };
                self.a.step(dt, &c, &env).to_vec()
            };
            let devs = self.dmg.update(dt, &mut self.a, &mut WDice(w));
            for e in devs {
                match e {
                    Sr71DmgEvent::Fire(k) => {
                        let side = if k == 1 { "RIGHT" } else { "LEFT" };
                        w.feed(&format!("{side} ENGINE FIRE"), "bad");
                        w.say(&format!("{side} FIRE  -  THROTTLE OFF, F: EMERGENCY FUEL SHUTOFF"), 2.5);
                    }
                    Sr71DmgEvent::FireOut(k) => {
                        w.feed(&format!("{} FIRE OUT", if k == 1 { "RIGHT" } else { "LEFT" }), "good")
                    }
                    Sr71DmgEvent::Flameout(k, shutoff) => {
                        let side = if k == 1 { "RIGHT" } else { "LEFT" };
                        w.feed(&format!("{side} J58 {}", if shutoff { "SHUT DOWN" } else { "FAILED" }), "bad");
                        if !shutoff {
                            w.say(&format!("{side} ENGINE FAILED  -  RUDDER INTO THE GOOD ENGINE"), 2.0);
                        }
                    }
                    Sr71DmgEvent::ApOff => w.say("AUTOPILOT DISENGAGED", 1.5),
                    Sr71DmgEvent::AnsFail => w.say("ANS FAILED  -  AUTOPILOT HEADING HOLD LOST", 1.8),
                    _ => {}
                }
            }
            for e in &evs {
                let side = |e: &Event| if e.k.is_some_and(|k| k != 0) { "RIGHT" } else { "LEFT" };
                match e.e {
                    "unstart" => {
                        w.say(&format!("{} INLET UNSTART", side(e)), 1.5);
                        w.on_event(e);
                    }
                    "restarted" => {
                        if e.k == Some(1) {
                            w.say("INLETS RESTARTED", 1.0);
                        }
                    }
                    "running" => w.say(&format!("{} J58 RUNNING", side(e)), 1.2),
                    "chuteFail" => w.say("DRAG CHUTE FAILED", 1.5),
                    "overstress" => w.feed(&format!("OVERSTRESS  {} G", to_fixed(e.val.unwrap_or(f64::NAN), 1)), "bad"),
                    "overspeed" => w.say("KEAS LIMIT  -  450", 1.2),
                    "engineDamage" => w.feed(&format!("{} ENGINE DAMAGED  -  CIT OVER 427 C", side(e)), "bad"),
                    "crash" | "ditch" => self.lose(w, if e.e == "ditch" { "DITCHED" } else { "CRASHED" }),
                    "touchdown" if active => {
                        w.say(&format!("TOUCHDOWN  {} KIAS", js_num_str(m::round(e.val3.unwrap_or(f64::NAN)))), 1.2);
                    }
                    _ => {}
                }
            }
            if self.a.damage >= 1.0 {
                let why = if self.dmg.fire[0] || self.dmg.fire[1] { "FIRE  -  THE WING FAILED" } else { "BROKE UP" };
                self.lose(w, why);
            }
            if !self.alive {
                break;
            }
        }
        if self.alive {
            self.recon_step(w, dt * steps);
            self.threats(w, dt * steps);
            self.cautions_step();
        }
    }

    /// `render`'s data for the cockpit's update (the Nav Map's track, strips and photos are `recon`'s).
    pub fn extra(&self) -> Sr71Extra {
        let a = &self.a;
        let (mut brg, mut nm, mut rel) = (0.0, 0.0, None);
        let dm = if a.dm.is_some() { self.dmg.mods } else { None };
        if let Some(w) = self.wpt
            && !dm.is_some_and(|d| d.nav_err.is_none())
        {
            let dx = w[0] - a.pos.x;
            let dz = w[1] - a.pos.z;
            // ANS error / failure
            brg = m::atan2(-dx, -dz) - a.heading() + dm.map_or(0.0, |d| d.nav_err.unwrap_or(f64::NAN));
            nm = m::hypot2(dx, dz) * 2.0 / 1852.0;
            rel = Some([dx, dz]);
        }
        let r = &self.recon;
        let gsp = m::hypot2(a.vel.x, a.vel.z);
        Sr71Extra {
            brg,
            wpt_nm: nm,
            wpt_rel: rel,
            time: self.time,
            sched: sr71::spike_sched(a.mach),
            recon: r.on,
            recon_ok: r.ok,
            film: m::round(r.frames),
            film_remain: max(0.0, 2000.0 - m::round(r.frames / 3.5)),
            caution: self.caution,
            map_x: a.pos.x,
            map_z: a.pos.z,
            map_bound: self.bound,
            map_range: if a.on_ground || gsp < 60.0 { 3000.0 } else { clamp(gsp * 40.0, 6000.0, 30000.0) },
            swath: r.swath,
        }
    }
}

//! A wheeled vehicle as the player's craft: the simulation of `game/js/units/wheeled/wheeledcraft.js`
//! (`createWheeledCraft`) and of `cabin.js`'s switches, everything that is not drawing, sound or a camera's object:
//! the seats and getting in and out, the controls (keyboard with steering that narrows with speed, a pad, a racing
//! wheel through wheelinput.rs, the HOTAS), the start-up, the gearbox modes, the fixed 1/60 s steps through driver.rs
//! and vehiclefm.rs on wheeledenv.rs's world, deck riding (platform.js through the ground host), the events and what
//! they say, sleeping when parked, damage from the war (bullets through vehicledamage.js's ray, blasts), the mounted
//! gun (vehicleguns.rs), the footprint the ground host collides with, the camera's anchor as numbers, the HUD lines.
//! Expression by expression; not golden-tested (see findings/native-ground.md, second pass): the layers under it are.
//!
//! The JS's craft object `V` is [`WheeledPlay`]; its `ctx` is a [`WheeledHost`] (the world of wheeledenv.rs plus the
//! messages, the effects the sim's events start, the crew's wounds); the shared pieces it borrows each frame (the
//! ground host, the world env's caches, the gun rounds) are a [`PlayCtx`]. Not here (renderer, sound, DOM): the
//! models, interiors, cab hit boxes and legs, figures, far LOD, dust / spray / exhaust / fire particles, wipers and
//! lamps' sprites, `sfx` beyond the thump / boom calls, the WORLD traffic and test autopilot (`V.traffic`, `V.auto`).

use crate::root::ground::{GBox, GroundHost, GroundWorld};
use crate::root::platform::Rider;
use crate::wheeled::driver::{Driver, Input, Mode};
use crate::wheeled::index::{WheeledOpts, create_wheeled_sim};
use crate::wheeled::spec::{Front, Spec};
use crate::wheeled::vehiclefm::{Ctl, EvVal, Event, Range, ResetOpts, Rnd, VehicleSim};
use crate::wheeled::vehicleguns::{GunRounds, GunSpec, M2, M60, MountedGun};
use crate::wheeled::wheeledenv::{VehWorld, VehicleEnv, WheeledWorld, WorldEnv};
use crate::wheeled::wheelinput::WheelRead;
use ngc_core::jsmath;
use ngc_core::jsutil::to_fixed;
use ngc_core::three::{Euler, Order, Quaternion, Vector3};
use std::rc::Rc;

const STEP: f64 = 1.0 / 60.0;
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}

/// `TYPES[type].gun`: the mount.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GunMount {
    pub seat: &'static str,
    pub spec: GunSpec,
    pub pivot: [f64; 3],
    /// the M35's ring mount (the gun swings on `arm` round it)
    pub ring: Option<[f64; 3]>,
    pub arm: [f64; 3],
    pub muzzle: [f64; 3],
    pub eye: [f64; 3],
    pub elev: [f64; 2],
    pub stand: [f64; 3],
}
/// `TYPES[type]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WType {
    pub label: &'static str,
    pub mil: bool,
    pub civ: bool,
    pub cost: f64,
    pub troops: &'static [&'static str],
    pub gun: Option<GunMount>,
}
/// `TYPES[type]`.
pub fn wtype(t: &str) -> WType {
    match t {
        "m151" => WType {
            label: "M151A2 MUTT",
            mil: true,
            civ: false,
            cost: 10.0,
            troops: &[],
            gun: Some(GunMount {
                seat: "gunner",
                spec: M60,
                pivot: [0.0, 1.40, 0.62],
                ring: None,
                arm: [0.0, 0.0, 0.0],
                muzzle: [0.0, 0.04, -1.02],
                eye: [0.06, 0.34, 0.78],
                elev: [-0.28, 0.75],
                stand: [0.0, 0.45, 1.05],
            }),
        },
        "m35" => WType {
            label: "M35A2",
            mil: true,
            civ: false,
            cost: 20.0,
            troops: &["troop0", "troop3", "troop6", "troop8", "troop11", "troop14"],
            gun: Some(GunMount {
                seat: "ring",
                spec: M2,
                pivot: [0.0, 0.0, 0.0],
                ring: Some([0.48, 2.62, -0.95]),
                arm: [0.0, 0.12, -0.52],
                muzzle: [0.0, 0.07, -1.45],
                eye: [0.0, 0.55, 1.1],
                elev: [-0.22, 1.0],
                stand: [0.48, 1.42, -0.42],
            }),
        },
        "landrover" => WType { label: "LAND ROVER 109", mil: false, civ: true, cost: 0.0, troops: &[], gun: None },
        "hilux" => WType { label: "TOYOTA HILUX", mil: false, civ: true, cost: 0.0, troops: &[], gun: None },
        "beetle" => WType { label: "VW BEETLE", mil: false, civ: true, cost: 0.0, troops: &[], gun: None },
        "lada" => WType { label: "LADA 2101", mil: false, civ: true, cost: 0.0, troops: &[], gun: None },
        _ => panic!("wheeled type {t}"),
    }
}
fn seat_label(id: &str) -> Option<&'static str> {
    Some(match id {
        "driver" => "DRIVER",
        "front" => "FRONT SEAT",
        "mid" => "MIDDLE SEAT",
        "rearL" | "rearR" => "REAR SEAT",
        "bed" => "IN THE BED",
        "gunner" => "M60 GUNNER (PEDESTAL)",
        "ring" => "M2 GUNNER (RING MOUNT)",
        _ => return None,
    })
}

/// A craft seat (FOUNDATION form): local frame x right, y up, -z forward.
#[derive(Clone, Debug, PartialEq)]
pub struct CraftSeat {
    pub id: String,
    pub label: String,
    /// 'driver' | 'passenger' | 'gunner' | ...
    pub role: &'static str,
    pub eye: [f64; 3],
    pub at: [f64; 3],
    pub face: f64,
    pub door: [f64; 3],
    pub exit: [f64; 3],
    pub reach: f64,
}

/// `craftSeats(type, spec)`.
pub fn craft_seats(ty: &str, spec: &Spec) -> Vec<CraftSeat> {
    let t = wtype(ty);
    let hw = spec.dims.w / 2.0;
    let back = spec.hull.iter().map(|p| p[2]).fold(f64::NEG_INFINITY, jsmath::max);
    spec.seats
        .iter()
        .filter(|s| s.role != "troop" || t.troops.contains(&s.id.as_str()))
        .filter(|s| s.role != "gunner" || t.gun.is_some_and(|g| g.seat == s.id))
        .map(|s| {
            let side = {
                let v = jsmath::sign(s.at[0]);
                if v.is_nan() || v == 0.0 { 0.0 } else { v }
            };
            let (door, exit);
            if s.role == "troop" {
                let k = jsmath::sign(s.at[0]);
                door = [k * 0.45, 1.25, back + 0.35];
                exit = [k * 0.55, 0.0, back + 1.25];
            } else if side == 0.0 && s.at[2] > 0.3 {
                door = [0.0, s.at[1] + 0.3, back + 0.4];
                exit = [0.0, 0.0, back + 1.15];
            } else {
                let k = if side == 0.0 { 1.0 } else { side };
                door = [k * (hw + 0.35), s.at[1] + 0.3, s.at[2]];
                exit = [k * (hw + 0.95), 0.0, s.at[2]];
            }
            let label = if s.role == "troop" {
                let tn = t.troops.iter().position(|q| *q == s.id).unwrap();
                format!(
                    "BENCH {} {}",
                    if s.at[0] < 0.0 { "LEFT" } else { "RIGHT" },
                    ["FRONT", "MIDDLE", "REAR"][tn % 3]
                )
            } else {
                seat_label(&s.id).map_or_else(|| s.id.to_uppercase(), String::from)
            };
            CraftSeat {
                id: s.id.clone(),
                label,
                role: if s.role == "troop" { "passenger" } else { s.role },
                eye: s.eye,
                at: s.at,
                face: s.face.unwrap_or(0.0),
                door,
                exit,
                reach: 2.4,
            }
        })
        .collect()
}

/// What `ctx` gives the craft beyond the world (wheeledenv.rs's [`WheeledWorld`]): messages, effects, the crew.
pub trait WheeledHost: WheeledWorld {
    /// `say(text, secs)`
    fn say(&mut self, _text: &str, _secs: f64) {}
    /// `ctx.feed(text, kind)`
    fn feed(&mut self, _text: &str, _kind: &str) {}
    /// `crafts.active === V`
    fn is_active(&self) -> bool;
    /// `ctx.onEvent(V, e)` (the sounds, the HUD)
    fn on_event(&mut self, _e: &Event) {}
    /// `ctx.crewHit(V, e)`: the player's seat was hit
    fn crew_hit(&mut self, _e: &Event) {}
    /// `ctx.sfx.thump(v)` / `ctx.sfx.boom(v)`
    fn thump(&mut self, _v: f64) {}
    fn boom(&mut self, _v: f64) {}
    /// `fx.explode(...)` and `fx.burn(...)` for a wreck
    fn wreck_fx(&mut self, _p: [f64; 3], _scale: f64, _mil: bool) {}
    /// `ctx.unitLost(V, cause, me)` (COMMANDER: the fleet's loss; military vehicles only)
    fn unit_lost(&mut self, _cause: &str, _me: bool) {}
    /// `ctx.onFire(V, n)`: rounds fired this frame
    fn on_fire(&mut self, _n: u32) {}
    /// we ran into another wheeled vehicle (`bump(e)`): the host pushes it by `j` at `at` (half our momentum along the
    /// contact normal, computed with the lighter of the two masses, which only the host knows)
    fn bump(&mut self, _other: u64, _at: [f64; 3], _n: [f64; 3], _speed: f64, _my_mass: f64) {}
    /// `ctx.medLine()`: the Marine's wounds on the HUD line
    fn med_line(&self) -> String {
        String::new()
    }
    /// `ctx.hover()`: the cab switch under the pointer
    fn hover(&self) -> Option<String> {
        None
    }
    /// `ctx.getInOut()`, `crafts.cycleSeat(d)`: the host's
    fn get_in_out(&mut self) {}
    fn cycle_seat(&mut self, _d: i32) {}
    /// `ctx.key(V, code)`: a key the host takes
    fn key(&mut self, _code: &str) -> bool {
        false
    }
    /// `ctx.onEnter(V, from)` / `ctx.onExit(V)`: the fleet's glue (motorpool.js)
    fn on_enter(&mut self) {}
    fn on_exit(&mut self) {}
    /// `ctx.rideTick(dt, V)`: the end of the player's frame (the Marines riding along)
    fn ride_tick(&mut self, _dt: f64) {}
    /// `ctx.hintExtra(V)`: more keys on the driver's hint line
    fn hint_extra(&self) -> String {
        String::new()
    }
}

/// The shared pieces a frame borrows: the ground host, the world env's caches, the vehicle guns' rounds.
pub struct PlayCtx<'a> {
    pub gr: &'a GroundHost,
    pub we: &'a mut WorldEnv,
    pub guns: &'a mut GunRounds,
}

/// The keys the craft reads (`keyDown(...)`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheeledKeys {
    /// `KeyW` / `ArrowUp`
    pub up: bool,
    /// `KeyS` / `ArrowDown`
    pub down: bool,
    /// `KeyA` / `ArrowLeft`
    pub left: bool,
    /// `KeyD` / `ArrowRight`
    pub right: bool,
    /// `Space`: handbrake
    pub space: bool,
    /// `KeyH`: horn
    pub horn: bool,
    /// `KeyC`: clutch
    pub clutch: bool,
    /// `ArrowUp` / `ArrowDown` / `ArrowLeft` / `ArrowRight` alone (the gunner)
    pub arrow_up: bool,
    pub arrow_down: bool,
    pub arrow_left: bool,
    pub arrow_right: bool,
}
impl WheeledKeys {
    pub fn from_codes(held: &[&str]) -> WheeledKeys {
        let k = |c: &[&str]| c.iter().any(|x| held.contains(x));
        WheeledKeys {
            up: k(&["KeyW", "ArrowUp"]),
            down: k(&["KeyS", "ArrowDown"]),
            left: k(&["KeyA", "ArrowLeft"]),
            right: k(&["KeyD", "ArrowRight"]),
            space: k(&["Space"]),
            horn: k(&["KeyH"]),
            clutch: k(&["KeyC"]),
            arrow_up: k(&["ArrowUp"]),
            arrow_down: k(&["ArrowDown"]),
            arrow_left: k(&["ArrowLeft"]),
            arrow_right: k(&["ArrowRight"]),
        }
    }
}
/// A standard gamepad (`input.pad`, not a racing wheel): axes and buttons (pressed, value).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PadIn {
    pub axes: Vec<f64>,
    pub buttons: Vec<(bool, f64)>,
    /// `pad.xr`: an XR controller (the stick's Y is gas / brake)
    pub xr: bool,
}
/// What the craft reads of the HOTAS (`CTL.state`, hotas.js) when its source is not 'NONE'.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HotasIn {
    pub stick: Option<[f64; 2]>,
    pub has_pedals: bool,
    pub rudder: f64,
    pub throttle: Option<f64>,
    pub brake_l: f64,
    pub brake_r: f64,
    /// `st.pressed`: this frame's button edges
    pub pickle: bool,
    pub view: bool,
    pub gear: bool,
    pub eject: bool,
    pub flaps: bool,
    pub wheelbrake: bool,
    /// `st.actions.fire` held
    pub fire: bool,
}
/// One frame's input (`input` and what `keyDown`, `CTL`, `hwOn` and the wheel answer).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WheeledInput {
    pub keys: WheeledKeys,
    pub pad: Option<PadIn>,
    /// the racing wheel's reading this frame (`WHEEL.read(...)`; none: no wheel or `input.keyboardOnly`)
    pub wheel: Option<WheelRead>,
    /// `ctx.CTL.state` with a source; none = no HOTAS
    pub hotas: Option<HotasIn>,
    /// `ctx.hwOn()`
    pub hw_on: bool,
    /// `input.fire` (the mouse button)
    pub fire: bool,
}

/// `cabin.js`'s switches and jobs (the part that is not drawing).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cabin {
    pub lights: usize,
    pub panel: bool,
    pub wiper: bool,
    pub park: bool,
    pub ext: f64,
    pub spare: f64,
    pub horn_t: f64,
    /// `C.wheelJob`: (seconds left, wheel)
    pub wheel_job: Option<(f64, usize)>,
}
const MIL_LIGHTS: [&str; 4] = ["OFF", "BO MARKER", "BO DRIVE", "SERVICE DRIVE"];
const CIV_LIGHTS: [&str; 3] = ["OFF", "SIDE LIGHTS", "HEADLIGHTS"];

/// The first-person / gunner / chase camera, as numbers (`V.camera(cam, dt, view)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CamPose {
    pub pos: Vector3,
    /// first person and the gunner's view: the camera's orientation
    pub quat: Option<Quaternion>,
    /// the chase view: the point the camera looks at
    pub look_at: Option<Vector3>,
}

/// `V.hud()`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WheeledHud {
    pub line: String,
    pub hint: String,
    pub weap: String,
    pub fuel: f64,
    pub fuel_label: String,
}

/// `createWheeledCraft(ctx, type, o)`: the craft `V`.
pub struct WheeledPlay {
    pub id: String,
    pub ty: &'static str,
    pub t: WType,
    pub sim: VehicleSim,
    pub spec: Rc<Spec>,
    pub driver: Driver,
    pub seats: Vec<CraftSeat>,
    pub seat: usize,
    pub exists: bool,
    /// 'first' | 'chase'
    pub view: &'static str,
    pub head: [f64; 2],
    pub orbit: [f64; 2],
    pub acc: f64,
    pub asleep: bool,
    pub sleep_t: f64,
    /// `V._rest`: (x, y, z, t) where it stood still
    pub rest: Option<[f64; 4]>,
    pub wrecked: bool,
    pub gun: Option<MountedGun>,
    /// `V.aim` (yaw, pitch)
    pub aim: [f64; 2],
    pub crank: f64,
    pub deck_v: [f64; 3],
    /// `V.P`: platform-relative motion
    pub p: Rider,
    /// what wheeledenv.rs keeps on `V`
    pub vw: VehWorld,
    pub troops: usize,
    /// 'near' | 'far'
    pub lod: &'static str,
    pub steer: f64,
    pub thr: f64,
    pub brk: f64,
    pub clu: f64,
    pub mode: Mode,
    pub inp: Input,
    pub cabin: Cabin,
    pub trigger: bool,
    pub shake: f64,
    pub hw_thr: bool,
    /// the HOTAS throttle lever's last value (`thrLast`, the closure's)
    pub thr_last: Option<f64>,
    pub wheel_clutch: f64,
    pub wheel_dev: Option<String>,
    /// the pad's buttons last frame (`padPrev`)
    pub pad_prev: [bool; 12],
    /// `V._hotasFire`
    pub hotas_fire: bool,
    /// the seat the player occupies in the damage model (`occ`)
    pub occ: Option<String>,
    /// `V._dt` (the last frame's dt; `|| 0.016` before the first)
    pub dt_last: f64,
    /// `V._chase`: the chase camera's smoothed position
    pub chase: Option<Vector3>,
    pub head_hold: bool,
    pub burning: bool,
    zc: f64,
    hl: f64,
    hw: f64,
    ht: f64,
    /// `V.slung`: under a helicopter / in a landing craft (delivery.js places it)
    pub slung: bool,
}

/// `{ ...PARK, ignition: !!running, clutch: running ? 1 : PARK.clutch }` (PARK.clutch is 1 too).
fn park_ctl(running: bool) -> Ctl {
    Ctl {
        throttle: 0.0,
        brake: 0.0,
        clutch: Some(1.0),
        steer: 0.0,
        handbrake: 1.0,
        gear: 0.0,
        range: None,
        ignition: running,
        starter: false,
        ..Ctl::default()
    }
}

impl WheeledPlay {
    /// `createWheeledCraft(ctx, type, { id })`; `rnd` = `Math.random` for the sim and its damage model.
    pub fn new(ty: &str, id: &str, self_id: u64, rnd: Rnd) -> WheeledPlay {
        let t = wtype(ty);
        let w = create_wheeled_sim(ty, &WheeledOpts { mode: Some(Mode::Auto), ..Default::default() }, rnd);
        let spec = w.spec.clone();
        let zs: Vec<f64> = spec.hull.iter().map(|p| p[2]).collect();
        let zmin = zs.iter().copied().fold(f64::INFINITY, jsmath::min);
        let zmax = zs.iter().copied().fold(f64::NEG_INFINITY, jsmath::max);
        let seats = craft_seats(ty, &spec);
        let ty: &'static str = crate::wheeled::spec::WHEELED_IDS.iter().find(|i| **i == ty).unwrap();
        WheeledPlay {
            id: id.into(),
            ty,
            t,
            hl: (zmax - zmin) / 2.0 + 0.05,
            hw: spec.dims.w / 2.0,
            ht: spec.dims.h,
            zc: (zmin + zmax) / 2.0,
            sim: w.sim,
            driver: w.driver,
            spec,
            seats,
            seat: 0,
            exists: false,
            view: "first",
            head: [0.0, 0.0],
            orbit: [0.0, 0.2],
            acc: 0.0,
            asleep: false,
            sleep_t: 0.0,
            rest: None,
            wrecked: false,
            gun: t.gun.map(|g| MountedGun::new(g.spec)),
            aim: [0.0, 0.0],
            crank: 0.0,
            deck_v: [0.0; 3],
            p: Rider::default(),
            vw: VehWorld::new(Some(self_id)),
            troops: 0,
            lod: "near",
            steer: 0.0,
            thr: 0.0,
            brk: 0.0,
            clu: 0.0,
            mode: Mode::Auto,
            inp: Input {
                steer_abs: true,
                handbrake: 1.0,
                ignition: Some(true),
                starter: Some(false),
                horn: Some(false),
                fwd: Some(false),
                range: Some(Range::H),
                lock: Some(false),
                kit: Some(false),
                ..Input::default()
            },
            cabin: Cabin { ext: if t.mil { 2.0 } else { 0.0 }, spare: 1.0, ..Cabin::default() },
            trigger: false,
            shake: 0.0,
            hw_thr: false,
            thr_last: None,
            wheel_clutch: 0.0,
            wheel_dev: None,
            pad_prev: [false; 12],
            hotas_fire: false,
            occ: None,
            dt_last: 0.016,
            chase: None,
            head_hold: false,
            burning: false,
            slung: false,
        }
    }
    fn seat_of(&self, i: usize) -> &CraftSeat {
        self.seats.get(i).unwrap_or(&self.seats[0])
    }
    pub fn is_driver(&self) -> bool {
        self.seat_of(self.seat).role == "driver"
    }
    pub fn is_gunner(&self) -> bool {
        match (&self.gun, self.t.gun) {
            (Some(_), Some(g)) => self.seat_of(self.seat).id == g.seat,
            _ => false,
        }
    }
    fn occupy(&mut self, sid: Option<String>) {
        if let Some(o) = self.occ.take() {
            self.sim.with_dmg(|d, _| d.set_occupant(&o, false));
        }
        if let Some(s) = &sid {
            self.sim.with_dmg(|d, _| d.set_occupant(s, true));
        }
        self.occ = sid;
    }
    fn wframe(&mut self, c: &mut PlayCtx, w: &mut dyn WheeledHost) {
        c.we.frame(c.gr, w, &mut self.vw, self.sim.pos, self.sim.vel, self.spec.dims.l);
    }

    /// `V.spawnAt({ x, y?, z, yaw, plat }, { running, fuel, launch })`.
    pub fn spawn_at(
        &mut self,
        c: &mut PlayCtx,
        w: &mut dyn WheeledHost,
        x: f64,
        y: Option<f64>,
        z: f64,
        yaw: f64,
        plat: Option<u64>,
        running: bool,
        fuel: Option<f64>,
        launch: Option<(f64, f64)>,
    ) {
        let y = match y {
            Some(y) => y,
            None => c.gr.floor(w, x, z, 1e4, 1e5, 1.8),
        };
        self.sim.reset([x, y, z], yaw, &ResetOpts { running: Some(running), fuel, ..ResetOpts::default() });
        self.p.plat = plat;
        self.p.loc = None;
        self.vw.deck_level = if plat.is_some() { Some(y) } else { None };
        self.wframe(c, w);
        {
            let y0 = self.sim.pos[1];
            let mut env = VehicleEnv { we: c.we, gr: c.gr, w, v: &mut self.vw, y: y0 };
            self.sim.place_on_ground(&mut env);
        }
        self.driver.reset(&self.sim);
        if let Some(air) = &self.spec.brakes.air {
            self.sim.air_psi = air.max;
        }
        self.sim.with_dmg(|d, s| d.repair(s, "all"));
        self.wrecked = false;
        self.exists = true;
        self.acc = 0.0;
        self.asleep = false;
        self.sleep_t = 0.0;
        self.crank = 0.0;
        self.burning = false;
        let c0 = park_ctl(running);
        for _ in 0..30 {
            self.sim_step(c, w, STEP, &c0);
        }
        self.inp.ignition = Some(running);
        self.inp.handbrake = if launch.is_some() { 0.0 } else { 1.0 };
        self.sync_p();
        c.gr.settle(w, &mut self.p, true);
        if let Some((v, gear)) = launch {
            self.sim.launch(v, gear);
            self.driver.reset(&self.sim);
        }
    }
    fn sim_step(&mut self, c: &mut PlayCtx, w: &mut dyn WheeledHost, dt: f64, ctl: &Ctl) -> Vec<Event> {
        let y0 = self.sim.pos[1];
        let mut env = VehicleEnv { we: c.we, gr: c.gr, w, v: &mut self.vw, y: y0 };
        self.sim.step(dt, ctl, &mut env).to_vec()
    }
    /// `V.stow()`.
    pub fn stow(&mut self) {
        self.exists = false;
    }

    // ---------------------------------------------------------------- seats, getting in and out
    /// `V.enter(seat)`.
    pub fn enter(&mut self, w: &mut dyn WheeledHost, seat: usize) -> bool {
        if !self.exists {
            return false;
        }
        let l = self.t.label;
        if self.wrecked {
            w.say(&format!("THE {l} IS A BURNT-OUT WRECK"), 1.6);
            return false;
        }
        if self.slung {
            w.say(&format!("THE {l} IS STILL ON ITS WAY"), 1.6);
            return false;
        }
        if self.sim.depth > self.spec.dims.h * 0.8 {
            w.say(&format!("THE {l} IS UNDER WATER"), 1.5);
            return false;
        }
        self.wake();
        self.seat = seat;
        self.head = [0.0, 0.0];
        self.orbit[0] = 0.0;
        self.view = "first";
        let sid = self.seat_of(seat).id.clone();
        self.occupy(Some(sid));
        if self.is_driver() && !self.sim.eng.running {
            let how = if self.t.mil {
                if self.ty == "m35" {
                    "ENGINE SWITCH ON, START BUTTON (CLICK THEM)"
                } else {
                    "IGNITION ON, THEN START (CLICK THE SWITCH)"
                }
            } else {
                "TURN THE KEY (CLICK IT)"
            };
            w.say(&format!("{l}  -  {how}  ·  OR I: START  ·  Y GET OUT"), 3.0);
        } else if self.is_gunner() {
            w.say(
                &format!("{l}  -  {}  ·  MOUSE AIMS  ·  CLICK / F FIRES  ·  R RELOAD", self.seat_of(seat).label),
                2.4,
            );
        }
        w.on_enter();
        true
    }
    /// `V.setSeat(i)`.
    pub fn set_seat(&mut self, i: usize) -> bool {
        if i >= self.seats.len() {
            return false;
        }
        self.seat = i;
        self.head = [0.0, 0.0];
        let sid = self.seat_of(i).id.clone();
        self.occupy(Some(sid));
        true
    }
    /// `V.canExit()`: '' or why not.
    pub fn can_exit(&self) -> String {
        if self.sim.speed.abs() > 2.2 && !self.wrecked && self.sim.depth < 1.0 {
            format!("STOP FIRST  -  {} km/h", jsmath::round(self.sim.kmh.abs()))
        } else {
            String::new()
        }
    }
    /// `V.exit()`.
    pub fn exit(&mut self, w: &mut dyn WheeledHost) {
        self.occupy(None);
        self.inp.throttle = 0.0;
        self.inp.brake = 0.0;
        self.inp.steer = 0.0;
        self.inp.handbrake = 1.0;
        self.inp.starter = Some(false);
        self.crank = 0.0;
        if self.sim.speed.abs() < 2.5 {
            self.inp.ignition = Some(false);
        }
        self.view = "first";
        w.on_exit();
    }
    /// `crafts.toWorld(V, local)` (craft.js `host.toWorld` over `V.frame`): a point of the vehicle's frame in the
    /// world, turned by the heading only (`V.frame`'s yaw = -heading; pitch and roll are not applied).
    pub fn to_world(&self, p: &[f64; 3]) -> Vector3 {
        let (fx, fy, fz, fyaw) = (self.sim.pos[0], self.sim.pos[1], self.sim.pos[2], -self.sim.heading);
        let c = jsmath::cos(fyaw);
        let s = jsmath::sin(fyaw);
        Vector3::new(fx + p[0] * c + p[2] * s, fy + p[1], fz - p[0] * s + p[2] * c)
    }
    /// `V.exitSpots()`: where the Marine can stand when he gets out, his own door first; last, the roof.
    pub fn exit_spots(&self) -> Vec<[f64; 4]> {
        let mut order = vec![self.seat];
        order.extend((0..self.seats.len()).filter(|&i| i != self.seat));
        let mut out = Vec::new();
        for i in order {
            let s = &self.seats[i];
            let p = self.to_world(&s.exit);
            out.push([p.x, self.sim.pos[1] + 0.2, p.z, -self.sim.heading]);
        }
        out.push([self.sim.pos[0], self.sim.pos[1] + self.ht, self.sim.pos[2], -self.sim.heading]);
        out
    }

    // ---------------------------------------------------------------- controls
    fn steer_limit(&self, v: f64) -> f64 {
        let vv = jsmath::max(4.0, v.abs());
        clamp(jsmath::atan(self.spec.dims.wheelbase * 0.42 * 9.81 / (vv * vv)) / self.spec.steer_max, 0.12, 1.0)
    }
    fn read_driver(&mut self, dt: f64, i: &WheeledInput) {
        let k = &i.keys;
        let ks = (if k.right { 1.0 } else { 0.0 }) - (if k.left { 1.0 } else { 0.0 });
        self.thr = if k.up { jsmath::min(1.0, self.thr + dt * 2.5) } else { jsmath::max(0.0, self.thr - dt * 5.0) };
        self.brk = if k.down { jsmath::min(1.0, self.brk + dt * 3.5) } else { jsmath::max(0.0, self.brk - dt * 6.0) };
        let (mut thr, mut brk) = (self.thr, self.brk);
        let mut steer_t = ks * self.steer_limit(self.sim.speed);
        let mut analog = false;
        let mut hand = if k.space { 1.0 } else { 0.0 };
        if let Some(pad) = &i.pad {
            let a0 = pad.axes.first().copied().unwrap_or(0.0);
            let ax = if a0.abs() > 0.1 { a0 } else { 0.0 };
            if ax != 0.0 {
                steer_t = ax * (0.35 + 0.65 * self.steer_limit(self.sim.speed));
                analog = true;
            }
            let a1 = pad.axes.get(1).copied().unwrap_or(0.0);
            let rt = if pad.xr { jsmath::max(0.0, -a1) } else { pad.buttons.get(7).map_or(0.0, |b| b.1) };
            let lt = if pad.xr { jsmath::max(0.0, a1) } else { pad.buttons.get(6).map_or(0.0, |b| b.1) };
            if rt > 0.04 {
                thr = jsmath::max(thr, rt);
            }
            if lt > 0.04 {
                brk = jsmath::max(brk, lt);
            }
            if pad.buttons.first().is_some_and(|b| b.0) {
                hand = 1.0;
            }
        }
        if let Some(wh) = &i.wheel {
            steer_t = wh.steer;
            analog = true;
            self.wheel_dev = Some(wh.id.clone());
            if wh.gas > 0.02 {
                thr = jsmath::max(thr, wh.gas);
            }
            if wh.brake > 0.02 {
                brk = jsmath::max(brk, wh.brake);
            }
            self.wheel_clutch = wh.clutch;
            if wh.handbrake {
                hand = 1.0;
            }
        } else {
            self.wheel_clutch = 0.0;
        }
        if i.wheel.is_none() && i.hw_on {
            if let Some(st) = &i.hotas {
                if let Some(s) = st.stick {
                    if s[0].abs() > 0.05 {
                        steer_t = s[0];
                        analog = true;
                    }
                }
                if st.has_pedals && st.rudder.abs() > 0.05 {
                    steer_t = st.rudder;
                    analog = true;
                }
                if let Some(t) = st.throttle {
                    if self.thr_last.is_none() {
                        self.thr_last = Some(t);
                    }
                    if (t - self.thr_last.unwrap()).abs() > 0.03 || self.hw_thr {
                        self.hw_thr = true;
                        self.thr_last = Some(t);
                        thr = jsmath::max(thr, t);
                    }
                }
                let sy = st.stick.map_or(0.0, |s| if s[1] > 0.5 { (s[1] - 0.5) * 2.0 } else { 0.0 });
                let br = jsmath::max(jsmath::max(st.brake_l, st.brake_r), sy);
                if br > 0.05 {
                    brk = jsmath::max(brk, br);
                }
            }
        }
        if analog {
            self.steer = clamp(steer_t, -1.0, 1.0);
        } else {
            let st = jsmath::sign(steer_t);
            let sv = jsmath::sign(self.steer);
            let rate = (if steer_t.abs() > 0.01 { 2.2 } else { 3.2 })
                * (if st != sv && self.steer != 0.0 { 1.6 } else { 1.0 });
            self.steer += clamp(steer_t - self.steer, -rate * dt, rate * dt);
        }
        if self.cabin.park {
            hand = 1.0;
        }
        if thr < 0.05 && brk < 0.05 && self.sim.speed.abs() < 0.3 {
            hand = 1.0;
        }
        self.inp.throttle = thr;
        self.inp.brake = brk;
        self.inp.steer = self.steer;
        self.inp.handbrake = hand;
        self.inp.horn = Some(k.horn || self.inp.horn == Some(true));
        let want = jsmath::max(if k.clutch { 1.0 } else { 0.0 }, self.wheel_clutch);
        self.clu += clamp(want - self.clu, -dt * 2.5, dt * 6.0);
        self.inp.clutch = if self.wheel_clutch != 0.0 { want } else { self.clu };
        if self.crank > 0.0 {
            self.inp.ignition = Some(true);
            self.inp.starter = Some(!self.sim.eng.running);
            self.crank -= dt;
            if self.sim.eng.running || self.crank <= 0.0 {
                self.crank = 0.0;
                self.inp.starter = Some(false);
            }
        } else {
            self.inp.starter = Some(false);
        }
    }
    fn read_gunner(&mut self, dt: f64, i: &WheeledInput) {
        let g = self.t.gun.unwrap();
        let k = &i.keys;
        let ky = (if k.arrow_up { 1.0 } else { 0.0 }) - (if k.arrow_down { 1.0 } else { 0.0 });
        let kx = (if k.arrow_left { 1.0 } else { 0.0 }) - (if k.arrow_right { 1.0 } else { 0.0 });
        self.aim[0] += kx * dt * 1.2;
        self.aim[1] = clamp(self.aim[1] + ky * dt * 0.8, g.elev[0], g.elev[1]);
        if let Some(pad) = &i.pad {
            let a = |n: usize| {
                let v = pad.axes.get(n).copied().unwrap_or(0.0);
                if v.abs() > 0.12 { v } else { 0.0 }
            };
            let (rx, ry) = (a(2), a(3));
            self.aim[0] -= rx * dt * 1.6;
            self.aim[1] = clamp(self.aim[1] - ry * dt * 1.1, g.elev[0], g.elev[1]);
        }
        self.trigger =
            i.fire || i.pad.as_ref().is_some_and(|p| p.buttons.get(7).is_some_and(|b| b.1 > 0.3)) || self.hotas_fire;
    }
    fn buttons(&mut self, w: &mut dyn WheeledHost, i: &WheeledInput) {
        self.inp.horn = Some(self.cabin.horn_t > 0.0);
        if let Some(pad) = &i.pad {
            let b = |n: usize| pad.buttons.get(n).is_some_and(|x| x.0);
            let prev = self.pad_prev;
            let edge = |n: usize| b(n) && !prev[n];
            if edge(2) {
                let code = if self.is_gunner() { "KeyR" } else { "KeyI" };
                self.key(w, code);
            }
            if edge(3) {
                self.key(w, "KeyV");
            }
            if edge(4) {
                w.cycle_seat(-1);
            }
            if edge(5) {
                w.cycle_seat(1);
            }
            if edge(8) {
                w.get_in_out();
            }
            if b(1) && self.is_driver() {
                self.inp.horn = Some(true);
            }
            for n in 0..12 {
                self.pad_prev[n] = b(n);
            }
        }
        let wh = if self.is_driver() { i.wheel.clone() } else { None };
        if let Some(wh) = &wh {
            if wh.up {
                self.key(w, "KeyE");
            }
            if wh.down {
                self.key(w, "KeyQ");
            }
            if wh.engine {
                self.key(w, "KeyI");
            }
            if wh.view {
                self.key(w, "KeyV");
            }
            if wh.seat_next {
                w.cycle_seat(1);
            }
            if wh.seat_prev {
                w.cycle_seat(-1);
            }
            if wh.horn {
                self.inp.horn = Some(true);
            }
        }
        if wh.is_none() && i.hw_on {
            if let Some(st) = &i.hotas {
                if st.pickle {
                    self.key(w, "KeyI");
                }
                if st.view {
                    self.key(w, "KeyV");
                }
                if st.gear {
                    w.cycle_seat(1);
                }
                if st.eject {
                    w.get_in_out();
                }
                if st.flaps {
                    self.click(w, "lights");
                }
                if st.wheelbrake {
                    self.click(w, "park");
                }
                if st.fire && self.is_driver() {
                    self.inp.horn = Some(true);
                }
                self.hotas_fire = st.fire && self.is_gunner();
            }
        }
    }
    /// `V.update(dt, input)`: the player's frame.
    pub fn update(
        &mut self,
        c: &mut PlayCtx,
        w: &mut dyn WheeledHost,
        dt: f64,
        i: &WheeledInput,
        rnd: &mut dyn FnMut() -> f64,
    ) {
        self.wake();
        self.buttons(w, i);
        if self.wrecked {
            self.inp.throttle = 0.0;
            self.inp.brake = 1.0;
            self.inp.handbrake = 1.0;
        } else if self.is_driver() {
            self.read_driver(dt, i);
        } else {
            self.inp.throttle = 0.0;
            self.inp.brake = 0.0;
            self.inp.steer *= 0.9;
            self.inp.handbrake = if self.sim.speed.abs() < 0.5 { 1.0 } else { self.inp.handbrake };
            self.inp.starter = Some(false);
        }
        if self.is_gunner() && !self.wrecked {
            self.read_gunner(dt, i);
        } else {
            self.trigger = false;
        }
        self.physics(c, w, dt);
        self.gun_step(c, w, dt, rnd);
        w.ride_tick(dt);
    }
    /// `V.idle(dt)`: a parked vehicle nobody drives (no traffic, no autopilot here).
    pub fn idle(&mut self, c: &mut PlayCtx, w: &mut dyn WheeledHost, dt: f64) {
        if !self.exists || self.slung {
            return;
        }
        if self.occ.is_some() && !w.is_active() {
            self.occupy(None);
        }
        self.trigger = false;
        self.inp.throttle = 0.0;
        self.inp.brake = if self.sim.speed.abs() > 0.3 { 0.6 } else { 0.0 };
        self.inp.handbrake = 1.0;
        self.inp.starter = Some(false);
        if self.asleep {
            self.carry_only(c, w);
            return;
        }
        self.physics(c, w, dt);
        let fire = self.sim.dmg.as_ref().is_some_and(|d| d.state.fire > 0.0);
        let s = &self.sim;
        let still = !s.eng.running
            && s.speed.abs() < 0.05
            && jsmath::hypot3(s.w[0], s.w[1], s.w[2]) < 0.03
            && s.on_ground
            && !fire;
        self.sleep_t = if still { self.sleep_t + dt } else { 0.0 };
        let parked = !s.eng.running && s.on_ground && !fire;
        let r = self.rest.get_or_insert([0.0; 4]);
        if !parked || (s.pos[0] - r[0]).abs() + (s.pos[1] - r[1]).abs() + (s.pos[2] - r[2]).abs() > 0.15 {
            *r = [s.pos[0], s.pos[1], s.pos[2], 0.0];
        } else {
            r[3] += dt;
        }
        if self.sleep_t > 1.2 || r[3] > 2.5 {
            self.asleep = true;
            r[3] = 0.0;
            for wh in self.sim.wheels.iter_mut() {
                wh.omega = 0.0;
            }
        }
    }
    /// `V.wake()`.
    pub fn wake(&mut self) {
        if self.asleep {
            self.asleep = false;
            self.acc = 0.0;
        }
        self.sleep_t = 0.0;
    }

    // ---------------------------------------------------------------- physics: deck carry, fixed steps, events
    fn sync_p(&mut self) {
        self.p.x = self.sim.pos[0];
        self.p.y = self.sim.pos[1];
        self.p.z = self.sim.pos[2];
        self.p.yaw = -self.sim.heading;
    }
    fn carry(&mut self, c: &mut PlayCtx, w: &mut dyn WheeledHost, dt: f64) {
        if self.p.plat.is_none() {
            self.deck_v = [0.0; 3];
            return;
        }
        self.sync_p();
        c.gr.carry(w, &mut self.p);
        if let Some(cr) = self.p.carried {
            self.sim.transport(cr.dx, cr.dy, cr.dz, cr.dyaw);
            let k = 1.0 / jsmath::max(1e-3, dt);
            self.deck_v = [cr.dx * k, cr.dy * k, cr.dz * k];
        }
    }
    fn settle(&mut self, c: &mut PlayCtx, w: &mut dyn WheeledHost) {
        self.sync_p();
        let on = self.sim.on_ground;
        c.gr.settle(w, &mut self.p, on);
    }
    fn carry_only(&mut self, c: &mut PlayCtx, w: &mut dyn WheeledHost) {
        if self.p.plat.is_some() {
            let dt = self.dt_last;
            self.carry(c, w, dt);
            self.settle(c, w);
        }
    }
    /// `V.afterWar()`: the ships moved after the vehicle: carry it again.
    pub fn after_war(&mut self, c: &mut PlayCtx, w: &mut dyn WheeledHost) {
        self.carry_only(c, w);
    }
    fn physics(&mut self, c: &mut PlayCtx, w: &mut dyn WheeledHost, dt: f64) {
        self.dt_last = dt;
        self.carry(c, w, dt);
        self.wframe(c, w);
        self.acc += dt;
        let mut n = 0;
        let step = if self.lod == "far" { STEP * 2.0 } else { STEP };
        while self.acc >= step && n < 15 {
            self.acc -= step;
            n += 1;
            let mut ctl = self.driver.update(&self.sim, &self.inp, step).clone();
            ctl.fwd = self.inp.fwd == Some(true);
            ctl.range = self.inp.range;
            ctl.lock = self.inp.lock == Some(true);
            ctl.ignition = self.inp.ignition != Some(false);
            ctl.starter = self.inp.starter == Some(true);
            ctl.horn = self.inp.horn == Some(true);
            ctl.kit = self.inp.kit == Some(true);
            if self.mode != Mode::Auto {
                self.inp.shift_up = false;
                self.inp.shift_down = false;
            }
            let evs = self.sim_step(c, w, step, &ctl);
            for e in &evs {
                self.on_event(w, e);
            }
        }
        if n >= 15 {
            self.acc = 0.0;
        }
        self.settle(c, w);
    }
    fn on_event(&mut self, w: &mut dyn WheeledHost, e: &Event) {
        let me = w.is_active();
        w.on_event(e);
        let num = |k: &str| e.num(k).unwrap_or(f64::NAN);
        let wheel_id = |e: &Event, spec: &Spec| spec.wheels[e.num("wheel").unwrap_or(0.0) as usize].id.to_string();
        match e.e {
            "crewHit" => {
                let seat = ev_str(e, "seat");
                if me && seat.is_some() && seat == self.occ {
                    if let Some(d) = self.sim.dmg.as_mut() {
                        if let Some(s) = d.state.seats.iter_mut().find(|q| Some(&q.id) == seat.as_ref()) {
                            s.hp = 1.0;
                            s.dead = false;
                        }
                    }
                    w.crew_hit(e);
                }
            }
            "crewKilled" => {
                let seat = ev_str(e, "seat");
                if seat.is_some() && seat == self.occ {
                    if let Some(d) = self.sim.dmg.as_mut() {
                        if let Some(s) = d.state.seats.iter_mut().find(|q| Some(&q.id) == seat.as_ref()) {
                            s.hp = 1.0;
                            s.dead = false;
                        }
                    }
                }
            }
            "wrecked" => {
                let cause = ev_str(e, "cause").unwrap_or_default();
                self.wreck(w, &cause);
            }
            "fire" if me => w.say(&format!("FIRE  -  {} IS BURNING  -  GET OUT (Y)", self.t.label), 3.0),
            "puncture" if me => w.say(&format!("PUNCTURE  -  {} TYRE", wheel_id(e, &self.spec)), 1.6),
            "blowout" if me => w.say(&format!("BLOWOUT  -  {} TYRE", wheel_id(e, &self.spec)), 1.8),
            "flat" if me => w.say(&format!("{} TYRE FLAT", wheel_id(e, &self.spec)), 1.6),
            "drowned" if me => w.say("ENGINE DROWNED  -  THE IGNITION IS UNDER WATER", 2.2),
            "hydrolock" if me => w.say("HYDROLOCKED  -  WATER IN THE INTAKE  -  THE ENGINE IS GONE", 2.6),
            "deepWater" if me => {
                let ford = if self.sim.kit { self.spec.water.kit_ford } else { self.spec.water.ford };
                w.say(&format!("TOO DEEP  -  {} m (FORDING {} m)", to_fixed(num("depth"), 2), to_fixed(ford, 2)), 1.6)
            }
            "stall" if me && self.is_driver() => w.say("STALLED  -  I TO RESTART", 1.4),
            "outOfFuel" if me => w.say("OUT OF FUEL", 2.0),
            "seized" if me => w.say("ENGINE SEIZED", 2.0),
            "rollover" => {
                if me {
                    w.say("ROLLED OVER", 2.0);
                }
                w.thump(1.0);
            }
            "impact" => {
                let speed = num("speed");
                if me {
                    self.shake = jsmath::min(2.0, self.shake + speed / 8.0);
                }
                if speed > 3.0 {
                    w.thump(jsmath::min(1.0, speed / 12.0));
                }
                // `e.id.sim && e.id !== V`: another wheeled vehicle (wheeledenv.rs names it "def:<id>")
                if let Some(other) =
                    ev_str(e, "id").and_then(|s| s.strip_prefix("def:").and_then(|n| n.parse::<u64>().ok()))
                {
                    if Some(other) != self.vw.self_id {
                        let at = ev_vec(e, "at").unwrap_or([0.0; 3]);
                        let n = ev_vec(e, "n").unwrap_or([0.0; 3]);
                        w.bump(other, at, n, speed, self.sim.mass_now);
                    }
                }
            }
            "overheat" if me => w.say("OVERHEATING  -  WATER TEMPERATURE HIGH", 1.8),
            "lowAir" if me => w.say("LOW AIR  -  BRAKES", 1.2),
            _ => {}
        }
    }
    fn wreck(&mut self, w: &mut dyn WheeledHost, cause: &str) {
        if self.wrecked {
            return;
        }
        self.wrecked = true;
        let me = w.is_active();
        if self.t.mil {
            w.unit_lost(cause, me);
        }
        let p = self.sim.pos;
        w.wreck_fx([p[0], p[1] + 1.0, p[2]], if cause == "blast" { 1.4 } else { 0.9 }, self.t.mil);
        w.boom(0.8);
        self.burning = true;
        if me {
            let why = if cause == "fire" { "BURNT OUT".to_string() } else { cause.to_uppercase() };
            w.say(&format!("{} DESTROYED  -  {why}  -  GET OUT (Y)", self.t.label), 3.0);
        } else {
            w.feed(&format!("{} DESTROYED", self.t.label), "bad");
        }
    }

    // ---------------------------------------------------------------- the gun
    fn body_q(&self) -> Quaternion {
        Quaternion::new(self.sim.q[0], self.sim.q[1], self.sim.q[2], self.sim.q[3])
    }
    /// `gunPivot()`: the gun's pivot in the model frame.
    pub fn gun_pivot(&self) -> Vector3 {
        let g = self.t.gun.unwrap();
        if let Some(ring) = g.ring {
            let v =
                Vector3::new(g.arm[0], g.arm[1], g.arm[2]).apply_axis_angle(Vector3::new(0.0, 1.0, 0.0), self.aim[0]);
            return Vector3::new(ring[0] + v.x, ring[1] + v.y, ring[2] + v.z);
        }
        Vector3::new(g.pivot[0], g.pivot[1], g.pivot[2])
    }
    fn gun_q(&self) -> Quaternion {
        Quaternion::from_euler(Euler::new(self.aim[1], self.aim[0], 0.0, Order::YXZ))
    }
    /// `V.aimAt(x, y, z)`: lay the gun on a world point.
    pub fn aim_at(&mut self, x: f64, y: f64, z: f64) -> bool {
        let Some(g) = self.t.gun else { return false };
        if self.gun.is_none() {
            return false;
        }
        let q2 = self.body_q().invert();
        let p = self.gun_pivot();
        let s = self.sim.pos;
        let v = Vector3::new(x - s[0], y - s[1], z - s[2]).apply_quaternion(q2).sub(p);
        self.aim[0] = jsmath::atan2(-v.x, -v.z);
        let p = self.gun_pivot();
        let v = Vector3::new(x - s[0], y - s[1], z - s[2]).apply_quaternion(q2).sub(p);
        self.aim[1] = clamp(jsmath::atan2(v.y, jsmath::hypot2(v.x, v.z)), g.elev[0], g.elev[1]);
        true
    }
    fn gun_step(&mut self, c: &mut PlayCtx, w: &mut dyn WheeledHost, dt: f64, rnd: &mut dyn FnMut() -> f64) {
        let Some(gm) = self.t.gun else { return };
        let Some(mut gun) = self.gun.take() else { return };
        let (mut muz, mut dir, mut cv) = ([0.0; 3], [0.0; 3], [0.0; 3]);
        if !self.trigger && !(gun.reload_t > 0.0) {
            gun.update(dt, false, &muz, &dir, &cv, c.guns, rnd);
            self.gun = Some(gun);
            return;
        }
        let q = self.body_q();
        let q2 = self.gun_q();
        let p = self.gun_pivot();
        let m = gm.muzzle;
        let v = Vector3::new(m[0], m[1], m[2]).apply_quaternion(q2).add(p).apply_quaternion(q);
        muz = [v.x + self.sim.pos[0], v.y + self.sim.pos[1], v.z + self.sim.pos[2]];
        let d = Vector3::new(0.0, 0.0, -1.0).apply_quaternion(q2).apply_quaternion(q);
        dir = [d.x, d.y, d.z];
        cv = [self.sim.vel[0] + self.deck_v[0], self.sim.vel[1], self.sim.vel[2] + self.deck_v[2]];
        let n = gun.update(dt, self.trigger, &muz, &dir, &cv, c.guns, rnd);
        self.gun = Some(gun);
        if n > 0 {
            w.on_fire(n);
        }
    }

    // ---------------------------------------------------------------- damage from the war
    /// `V.damage(power, why)`.
    pub fn damage(&mut self, power: f64) {
        self.wake();
        self.sim.with_dmg(|d, s| d.blast(s, &[0.0, 0.8, 0.0], 5.0, power));
    }
    /// `V.hurt(amount, why, at, dirW, kind)`: a round (`kind` 'b' / 'ciws' / 'jb') along its path through the
    /// vehicle, anything else a blast at `at` (or a random point, three dice).
    pub fn hurt(
        &mut self,
        w: &mut dyn WheeledHost,
        amount: f64,
        why: &str,
        at: Option<[f64; 3]>,
        dir_w: Option<[f64; 3]>,
        kind: &str,
        rnd: &mut dyn FnMut() -> f64,
    ) {
        let me = w.is_active();
        let bullet = kind == "b" || kind == "ciws" || kind == "jb";
        if me {
            self.shake = jsmath::min(1.5, self.shake + if bullet { 0.4 } else { 1.0 });
        }
        self.wake();
        let inv = self.body_q().invert();
        let s = self.sim.pos;
        let to_local_p = |p: [f64; 3]| Vector3::new(p[0] - s[0], p[1] - s[1], p[2] - s[2]).apply_quaternion(inv);
        if let (true, Some(at_p)) = (bullet, at) {
            let d = match dir_w {
                Some(d) => Vector3::new(d[0], d[1], d[2]).apply_quaternion(inv).normalize(),
                None => Vector3::new(0.0, -0.2, 1.0).normalize(),
            };
            let p = to_local_p(at_p);
            let entry = [p.x - d.x * 4.0, p.y - d.y * 4.0, p.z - d.z * 4.0];
            let k = if kind == "b" { "hmg" } else { "cannon" };
            let hits = self.sim.with_dmg(|dm, sm| dm.hit(sm, &entry, &[d.x, d.y, d.z], k)).unwrap_or_default();
            if me && !hits.is_empty() {
                let mut names: Vec<String> = Vec::new();
                for h in hits {
                    let n = if h.starts_with("tyre") {
                        "TYRE".to_string()
                    } else if h.starts_with("seat") {
                        "CREW".to_string()
                    } else {
                        h.to_uppercase()
                    };
                    if !names.contains(&n) {
                        names.push(n);
                    }
                }
                w.say(&format!("HIT  -  {}", names.join(", ")), 1.2);
            }
        } else {
            let p = match at {
                Some(a) => to_local_p(a),
                None => {
                    let a = (rnd() - 0.5) * 2.0;
                    let b = (rnd() - 0.5) * 3.0;
                    Vector3::new(a, 0.5, b)
                }
            };
            let pw = clamp(amount * 3.5, 0.15, 2.5);
            self.sim.with_dmg(|dm, sm| dm.blast(sm, &[p.x, p.y, p.z], 5.0, pw));
            if me {
                w.say(&format!("{why}  -  {} HIT", self.t.label), 1.2);
            }
        }
    }

    // ---------------------------------------------------------------- what war.js sees, the footprint
    /// `V.pl.hitR`.
    pub fn hit_r(&self) -> f64 {
        jsmath::max(1.6, jsmath::min(3.0, self.hl * 0.7))
    }
    /// `V.pl.detect()`.
    pub fn detect(&self) -> f64 {
        (if self.sim.eng.running { 0.8 } else { 0.55 })
            + (if self.gun.as_ref().is_some_and(|g| g.flash > 0.0) { 0.2 } else { 0.0 })
    }
    /// `V.pl.landed()`.
    pub fn landed(&self) -> bool {
        self.sim.on_ground && self.sim.speed.abs() < 1.0
    }
    /// `V.avatar(Z)`: the point, velocity and facing the war's AI aims at.
    pub fn avatar(&self) -> ([f64; 3], [f64; 3], [f64; 2]) {
        let s = &self.sim;
        let k = self.ht * 0.45;
        let pos = [s.pos[0] + s.up[0] * k, s.pos[1] + s.up[1] * k, s.pos[2] + s.up[2] * k];
        let vel = [s.vel[0] + self.deck_v[0], s.vel[1] + self.deck_v[1], s.vel[2] + self.deck_v[2]];
        let (fx, fz) = (s.fwdv[0], s.fwdv[2]);
        let l2 = fx * fx + fz * fz;
        let facing = if l2 < 1e-6 {
            [0.0, -1.0]
        } else {
            let l = l2.sqrt();
            [fx / l, fz / l]
        };
        (pos, vel, facing)
    }
    /// `V.bounds()`: the footprint the ground host pushes others out of (none when stowed or slung).
    pub fn bounds(&self, id: u64) -> Option<GBox> {
        if !self.exists || self.slung {
            return None;
        }
        let s = &self.sim;
        let cx = s.pos[0] + s.fwdv[0] * -self.zc;
        let cz = s.pos[2] + s.fwdv[2] * -self.zc;
        Some(GBox {
            x: cx,
            z: cz,
            yaw: -s.heading,
            hl: self.hl,
            hw: self.hw,
            y0: s.pos[1] - 0.2,
            y1: s.pos[1] + self.ht,
            id: Some(id),
        })
    }

    // ---------------------------------------------------------------- keys, mouse, the cab's switches
    /// `V.key(code)`: true when the craft took the key.
    pub fn key(&mut self, w: &mut dyn WheeledHost, code: &str) -> bool {
        if code == "KeyV" {
            self.view = if self.view == "first" { "chase" } else { "first" };
            let t = if self.view == "first" {
                format!("{}'S VIEW", self.seat_of(self.seat).label)
            } else {
                "CHASE VIEW".into()
            };
            w.say(&t, 1.0);
            return true;
        }
        let s = &self.sim;
        let spec = self.spec.clone();
        if self.is_driver() {
            match code {
                "KeyI" => {
                    if s.eng.running {
                        self.inp.ignition = Some(false);
                        self.crank = 0.0;
                        w.say("IGNITION OFF", 1.2);
                    } else {
                        self.inp.ignition = Some(true);
                        self.crank = 2.5;
                        let m = if s.depth > 0.6 {
                            "CRANKING  -  (DROWNED?)"
                        } else if s.battery < 0.15 {
                            "CRANKING  -  THE BATTERY IS FLAT"
                        } else if spec.engine.diesel && s.eng.temp < 30.0 {
                            "STARTER  -  COLD MULTIFUEL, GIVE IT A MOMENT"
                        } else {
                            "STARTER"
                        };
                        w.say(m, 1.2);
                    }
                    return true;
                }
                "KeyU" if spec.transfer.front == Front::PartTime => {
                    let f = self.inp.fwd != Some(true);
                    self.inp.fwd = Some(f);
                    w.say(if f { "FRONT DRIVE ENGAGED (4x4)" } else { "FRONT DRIVE OFF (4x2)" }, 1.4);
                    return true;
                }
                "KeyL" if spec.transfer.low.is_some() => {
                    let r = if self.inp.range == Some(Range::H) { Range::L } else { Range::H };
                    self.inp.range = Some(r);
                    w.say(
                        &format!(
                            "TRANSFER {} RANGE{}",
                            if r == Range::L { "LOW" } else { "HIGH" },
                            if s.speed.abs() > 1.5 { "  (STOP TO SHIFT)" } else { "" }
                        ),
                        1.4,
                    );
                    return true;
                }
                "KeyG" if spec.water.kit => {
                    if s.speed.abs() > 0.5 {
                        w.say("STOP TO FIT THE FORDING KIT", 1.3);
                        return true;
                    }
                    let k = self.inp.kit != Some(true);
                    self.inp.kit = Some(k);
                    w.say(
                        &if k {
                            format!("DEEP-WATER FORDING KIT FITTED  -  {} m", to_fixed(spec.water.kit_ford, 2))
                        } else {
                            format!("FORDING KIT OFF  -  {} m", to_fixed(spec.water.ford, 2))
                        },
                        1.8,
                    );
                    return true;
                }
                "KeyO" => {
                    self.click(w, "lights");
                    return true;
                }
                "KeyT" => {
                    self.change_wheel(w);
                    return true;
                }
                "KeyN" => {
                    let m = [Mode::Auto, Mode::Semi, Mode::Manual];
                    let i = (m.iter().position(|x| *x == self.driver.mode).unwrap() + 1) % 3;
                    self.driver.mode = m[i];
                    self.mode = m[i];
                    let name = ["auto", "semi", "manual"][i];
                    let extra = if i != 0 {
                        format!("  -  E / Q CHANGE GEAR{}", if i == 2 { "  ·  C CLUTCH" } else { "" })
                    } else {
                        String::new()
                    };
                    w.say(&format!("GEARBOX: {}{extra}", name.to_uppercase()), 2.0);
                    return true;
                }
                "KeyE" if self.driver.mode != Mode::Auto => {
                    self.inp.shift_up = true;
                    return true;
                }
                "KeyQ" if self.driver.mode != Mode::Auto => {
                    self.inp.shift_down = true;
                    return true;
                }
                _ => {}
            }
        }
        if code == "KeyX" && !self.is_gunner() {
            self.extinguish(w);
            return true;
        }
        if self.is_gunner() && code == "KeyR" {
            let g = self.gun.as_mut().unwrap();
            if g.reload() {
                w.say(&format!("{}  -  RELOADING", g.spec.name), 1.2);
            } else if g.boxes <= 0.0 {
                w.say(&format!("{}  -  NO MORE AMMUNITION", g.spec.name), 1.0);
            } else {
                w.say(&format!("{}  -  BELT FULL", g.spec.name), 1.0);
            }
            return true;
        }
        if w.key(code) {
            return true;
        }
        [
            "KeyO", "KeyU", "KeyL", "KeyN", "KeyG", "KeyB", "KeyR", "KeyQ", "KeyE", "KeyH", "KeyI", "Home", "PageUp",
            "PageDown", "KeyF", "KeyX", "KeyC", "KeyZ", "Tab",
        ]
        .contains(&code)
    }
    /// `V.look(dx, dy)`: the mouse.
    pub fn look(&mut self, dx: f64, dy: f64) {
        const SENS: f64 = 0.0025;
        if self.is_gunner() && self.view == "first" {
            let g = self.t.gun.unwrap();
            self.aim[0] -= dx * SENS * 0.7;
            self.aim[1] = clamp(self.aim[1] - dy * SENS * 0.7, g.elev[0], g.elev[1]);
            return;
        }
        if self.view == "first" {
            self.head[0] = clamp(self.head[0] - dx * SENS, -2.4, 2.4);
            self.head[1] = clamp(self.head[1] - dy * SENS, -1.0, 0.9);
        } else {
            self.orbit[0] -= dx * SENS;
            self.orbit[1] = clamp(self.orbit[1] + dy * SENS, -0.1, 1.2);
        }
    }
    /// `V.fov(ck)`.
    pub fn fov(&self, ck: f64) -> f64 {
        if self.is_gunner() && self.view == "first" { jsmath::min(ck, 62.0) } else { ck }
    }
    fn lights_names(&self) -> &'static [&'static str] {
        if self.t.mil { &MIL_LIGHTS } else { &CIV_LIGHTS }
    }
    /// `C.labelOf(id)`: a cab switch's label.
    pub fn label_of(&self, id: &str) -> String {
        let s = &self.sim;
        let ign = self.inp.ignition == Some(true);
        let mil = self.t.mil;
        match id {
            "ign" => {
                if mil && self.ty == "m151" {
                    format!(
                        "IGNITION  ({})",
                        if ign { if s.eng.running { "ON" } else { "ON  -  CLICK AGAIN: START" } } else { "OFF" }
                    )
                } else if mil {
                    format!("ENGINE SWITCH  ({})", if ign { "ON" } else { "OFF" })
                } else {
                    format!(
                        "KEY  ({})",
                        if ign { if s.eng.running { "ON" } else { "ON  -  CLICK AGAIN: START" } } else { "OFF" }
                    )
                }
            }
            "start" => "START BUTTON".into(),
            "lights" => format!(
                "{}  ({})",
                if mil { "MAIN LIGHT SWITCH" } else { "LIGHTS" },
                self.lights_names()[self.cabin.lights]
            ),
            "panel" => format!("PANEL LIGHT  ({})", if self.cabin.panel { "ON" } else { "OFF" }),
            "wiper" => format!("WIPERS  ({})", if self.cabin.wiper { "ON" } else { "OFF" }),
            "horn" => "HORN".into(),
            "park" => format!("PARKING BRAKE  ({})", if self.cabin.park { "SET" } else { "OFF" }),
            "fwd" => format!(
                "FRONT-WHEEL DRIVE LEVER  ({})",
                if self.inp.fwd == Some(true) { "ENGAGED" } else { "DISENGAGED" }
            ),
            "range" => format!(
                "TRANSFER LEVER  ({})",
                match self.inp.range {
                    Some(Range::L) => "LOW",
                    Some(Range::N) => "NEUTRAL",
                    _ => "HIGH",
                }
            ),
            "ext" => format!("FIRE EXTINGUISHER  ({} LEFT)", self.cabin.ext),
            _ => id.to_uppercase(),
        }
    }
    /// `C.click(id)`: a cab switch clicked.
    pub fn click(&mut self, w: &mut dyn WheeledHost, id: &str) {
        let mil = self.t.mil;
        match id {
            "ign" => {
                if self.inp.ignition != Some(true) {
                    self.inp.ignition = Some(true);
                    w.say(if mil { "IGNITION ON  -  LAMPS TEST" } else { "KEY ON" }, 1.0);
                } else if !self.sim.eng.running && (self.ty == "m151" || !mil) {
                    self.crank = 1.6;
                    w.say("START", 0.8);
                } else {
                    self.inp.ignition = Some(false);
                    self.crank = 0.0;
                    w.say(if mil { "ENGINE OFF" } else { "KEY OFF" }, 1.0);
                }
            }
            "start" => {
                if self.inp.ignition != Some(true) {
                    w.say("ENGINE SWITCH FIRST", 1.2);
                } else if !self.sim.eng.running {
                    self.crank = 1.6;
                    w.say("START", 0.8);
                }
            }
            "lights" => {
                self.cabin.lights = (self.cabin.lights + 1) % self.lights_names().len();
                w.say(&format!("LIGHTS  -  {}", self.lights_names()[self.cabin.lights]), 1.2);
            }
            "panel" => self.cabin.panel = !self.cabin.panel,
            "wiper" => {
                self.cabin.wiper = !self.cabin.wiper;
                w.say(if self.cabin.wiper { "WIPERS ON" } else { "WIPERS OFF" }, 0.8);
            }
            "horn" => self.cabin.horn_t = 0.5,
            "park" => {
                self.cabin.park = !self.cabin.park;
                w.say(if self.cabin.park { "PARKING BRAKE SET" } else { "PARKING BRAKE OFF" }, 1.0);
            }
            "fwd" | "range" | "ext" => {
                // `V.key('KeyU')`, `V.key('KeyL')`, `C.extinguish()` (the keys need no shared pieces)
                if id == "ext" {
                    self.extinguish(w);
                } else {
                    self.key(w, if id == "fwd" { "KeyU" } else { "KeyL" });
                }
            }
            _ => {}
        }
    }
    /// `C.extinguish()`: one of the cab's extinguishers on a fire.
    pub fn extinguish(&mut self, w: &mut dyn WheeledHost) -> bool {
        let mil = self.t.mil;
        if self.cabin.ext <= 0.0 {
            w.say(if mil { "THE EXTINGUISHER IS EMPTY" } else { "NO EXTINGUISHER IN THIS CAR" }, 1.4);
            return false;
        }
        if !self.sim.dmg.as_ref().is_some_and(|d| d.state.fire > 0.0) {
            w.say("NO FIRE", 1.0);
            return false;
        }
        self.cabin.ext -= 1.0;
        let ok = self.sim.with_dmg(|d, s| d.extinguish(s)).unwrap_or(false);
        let e = self.cabin.ext;
        w.say(
            &if ok {
                "FIRE OUT".to_string()
            } else {
                format!("STILL BURNING  -  {e} EXTINGUISHER{} LEFT", if e == 1.0 { "" } else { "S" })
            },
            1.8,
        );
        ok
    }
    /// `C.changeWheel()`: the spare for the worst flat (stopped; 25 s).
    pub fn change_wheel(&mut self, w: &mut dyn WheeledHost) -> bool {
        if self.cabin.spare <= 0.0 {
            w.say("NO SPARE LEFT", 1.4);
            return false;
        }
        if self.sim.speed.abs() > 0.3 {
            w.say("STOP FIRST", 1.0);
            return false;
        }
        let mut worst: i64 = -1;
        let mut wp = 2.0;
        if let Some(d) = &self.sim.dmg {
            for (i, t) in d.state.tyres.iter().enumerate() {
                if t.pressure < wp {
                    wp = t.pressure;
                    worst = i as i64;
                }
            }
        }
        if worst < 0 || wp > 0.8 {
            w.say("NO FLAT TO CHANGE", 1.2);
            return false;
        }
        self.cabin.wheel_job = Some((25.0, worst as usize));
        w.say(
            &format!(
                "CHANGING THE {} WHEEL FOR THE SPARE  -  JACK, LUG NUTS (25 s)",
                self.spec.wheels[worst as usize].id
            ),
            2.5,
        );
        true
    }
    /// What `V.render(dt)` does for a near vehicle that is not drawing: the cab's `C.update(dt)` (the horn's half
    /// second, the lamps into the sim, the wheel change). The program calls it once a frame after `update` / `idle`
    /// for every vehicle within 260 m of the camera (and the player's own).
    pub fn render_tick(&mut self, w: &mut dyn WheeledHost, dt: f64) {
        self.cabin_update(w, dt);
    }
    /// `C.update(dt)`: the horn's half second, the lamps, the wheel change.
    fn cabin_update(&mut self, w: &mut dyn WheeledHost, dt: f64) {
        if self.cabin.horn_t > 0.0 {
            self.cabin.horn_t -= dt;
        }
        self.sim.lights = self.cabin.lights > 0;
        if let Some((t, i)) = self.cabin.wheel_job {
            let t = t - dt;
            self.inp.throttle = 0.0;
            if self.sim.speed.abs() > 0.5 {
                self.cabin.wheel_job = None;
                w.say("WHEEL CHANGE ABANDONED", 1.2);
            } else if t <= 0.0 {
                if let Some(d) = self.sim.dmg.as_mut() {
                    let ty = &mut d.state.tyres[i];
                    ty.pressure = 1.0;
                    ty.leak = 0.0;
                    ty.blown = false;
                    ty.flat_ev = false;
                }
                self.cabin.spare -= 1.0;
                self.cabin.wheel_job = None;
                w.say("SPARE ON  -  TYRE GOOD", 1.6);
            } else {
                self.cabin.wheel_job = Some((t, i));
            }
        }
    }

    // ---------------------------------------------------------------- the camera's anchor
    /// `V.camera(cam, dt, view)`: where the camera goes. `locked`: `view.locked`; `rnd`: the first person's shake.
    pub fn camera(
        &mut self,
        gr: &GroundHost,
        w: &mut dyn GroundWorld,
        dt: f64,
        locked: bool,
        rnd: &mut dyn FnMut() -> f64,
    ) -> CamPose {
        self.dt_last = dt;
        let q = self.body_q();
        let s = self.sim.pos;
        if self.view == "first" && self.is_gunner() {
            let q2 = self.gun_q();
            let p = self.gun_pivot();
            let e = self.t.gun.unwrap().eye;
            let v = Vector3::new(e[0], e[1], e[2]).apply_quaternion(q2).add(p).apply_quaternion(q);
            // `_e.set(-0.06, 0, 0)`: the shared Euler keeps the order gunQ gave it (YXZ)
            let quat = q.multiply(q2).multiply(Quaternion::from_euler(Euler::new(-0.06, 0.0, 0.0, Order::YXZ)));
            return CamPose { pos: Vector3::new(s[0] + v.x, s[1] + v.y, s[2] + v.z), quat: Some(quat), look_at: None };
        }
        if self.view == "first" {
            let st = self.seat_of(self.seat).clone();
            let e = st.eye;
            let base = if st.face != 0.0 { -st.face * std::f64::consts::PI / 2.0 } else { 0.0 };
            let v = Vector3::new(e[0], e[1], e[2]).apply_quaternion(q);
            let mut pos = Vector3::new(s[0] + v.x, s[1] + v.y, s[2] + v.z);
            if !locked && !self.head_hold {
                let k = jsmath::exp(-4.0 * dt);
                self.head[0] *= k;
                self.head[1] *= k;
            }
            let down = if st.role == "driver" {
                if self.t.civ {
                    0.16
                } else if self.ty == "m35" {
                    0.24
                } else {
                    0.3
                }
            } else {
                0.08
            };
            let quat = q.multiply(Quaternion::from_euler(Euler::new(
                self.head[1] - down,
                base + self.head[0],
                0.0,
                Order::YXZ,
            )));
            let ds = self.sim.dmg.as_ref().map(|d| d.state.engine).unwrap_or(1.0);
            let rough = if self.sim.eng.running { (1.0 - ds) * 0.004 + self.sim.eng.misfire * 0.004 } else { 0.0 };
            let surf = self.sim.wheels[0].surf;
            let sh = jsmath::min(0.015, self.sim.speed.abs() * 0.001)
                * (if surf <= 1 || surf == 6 { 0.3 } else { 1.0 })
                + rough
                + self.shake * 0.05;
            pos.x += (rnd() - 0.5) * sh;
            pos.y += (rnd() - 0.5) * sh;
            self.shake = jsmath::max(0.0, self.shake - dt * 2.5);
            return CamPose { pos, quat: Some(quat), look_at: None };
        }
        // chase: behind and above, swinging round with the vehicle; the mouse orbits
        let yaw = -self.sim.heading + self.orbit[0];
        let d = 6.5 + self.hl * 1.4;
        let up = 1.5 + d * jsmath::sin(self.orbit[1]);
        let mut cp = Vector3::new(
            s[0] + jsmath::sin(yaw) * d * jsmath::cos(self.orbit[1]),
            s[1] + up,
            s[2] + jsmath::cos(yaw) * d * jsmath::cos(self.orbit[1]),
        );
        let g = gr.floor(w, cp.x, cp.z, cp.y + 20.0, 50.0, 1.8);
        if g != f64::INFINITY && cp.y < g + 1.5 {
            cp.y = g + 1.5;
        }
        let ch = match self.chase {
            None => cp,
            Some(c) => c.lerp(cp, 1.0 - jsmath::exp(-6.0 * dt)),
        };
        let ch = if ch.distance_to(cp) > 30.0 { cp } else { ch };
        self.chase = Some(ch);
        let mut p = [ch.x, ch.y, ch.z];
        gr.clear_view(w, s[0], s[1] + 1.4, s[2], &mut p, self.vw.self_id);
        let g = gr.floor(w, p[0], p[2], p[1], 50.0, 1.8);
        if g != f64::INFINITY && p[1] < g + 0.8 {
            p[1] = g + 0.8;
        }
        if !locked {
            self.orbit[0] *= jsmath::exp(-1.5 * dt);
        }
        CamPose { pos: Vector3::new(p[0], p[1], p[2]), quat: None, look_at: Some(Vector3::new(s[0], s[1] + 1.2, s[2])) }
    }

    // ---------------------------------------------------------------- the HUD
    /// `V.hud()`.
    pub fn hud(&self, w: &dyn WheeledHost) -> WheeledHud {
        let s = self.seat_of(self.seat);
        let sim = &self.sim;
        let spec = &self.spec;
        let ds = &sim.dmg.as_ref().expect("the damage model").state;
        let kmh = sim.kmh.abs();
        let mut warn: Vec<String> = Vec::new();
        if ds.fire > 0.0 {
            warn.push("FIRE".into());
        }
        if ds.fuel_leak > 0.0 {
            warn.push("FUEL LEAK".into());
        }
        if ds.cool_leak > 0.0 {
            warn.push("COOLANT LEAK".into());
        }
        if ds.oil_leak > 0.0 {
            warn.push("OIL LEAK".into());
        }
        if ds.steering < 0.6 {
            warn.push("STEERING".into());
        }
        if ds.brakes < 0.5 {
            warn.push(if ds.brakes < 0.15 { "NO BRAKES" } else { "BRAKES" }.into());
        }
        if ds.gearbox < 0.3 {
            warn.push("GEARBOX".into());
        }
        for (i, t) in ds.tyres.iter().enumerate() {
            if t.pressure < 0.5 {
                warn.push(format!("{} FLAT", spec.wheels[i].id));
            } else if t.leak > 0.0 {
                warn.push(format!("{} LEAKING", spec.wheels[i].id));
            }
        }
        if sim.eng.hydrolock {
            warn.push("HYDROLOCKED".into());
        } else if sim.eng.seized {
            warn.push("ENGINE SEIZED".into());
        } else if ds.engine < 0.6 {
            warn.push(format!("ENGINE {}%", jsmath::round(ds.engine * 100.0)));
        }
        let surf = ["TARMAC", "WET", "DIRT", "GRASS", "SAND", "MUD", "DECK", "ROCK", "SNOW"]
            .get(sim.wheels[0].surf)
            .copied()
            .unwrap_or("");
        let drive = if spec.transfer.front == Front::PartTime {
            if self.inp.fwd == Some(true) { "4x4" } else { "4x2" }
        } else if spec.transfer.front == Front::None
            || !spec.axles.iter().any(|a| a.driven == Some(crate::wheeled::spec::Driven::F))
        {
            ""
        } else {
            "6x6"
        };
        let ford_m = if sim.kit { spec.water.kit_ford } else { spec.water.ford };
        let ford = if sim.depth > 0.05 {
            format!("  ·  WADING {} / {} m", to_fixed(sim.depth, 2), to_fixed(ford_m, 2))
        } else {
            String::new()
        };
        let gear = if sim.gear < 0 {
            "R".to_string()
        } else if sim.gear == 0 {
            "N".to_string()
        } else {
            sim.gear.to_string()
        };
        let eng = if sim.eng.running {
            format!(
                "{gear}{}  {} RPM",
                if spec.transfer.low.is_some() && sim.range == Range::L { " LOW" } else { "" },
                jsmath::round(sim.eng.rpm)
            )
        } else if self.crank > 0.0 {
            "CRANKING".into()
        } else {
            "ENGINE OFF".into()
        };
        let line = format!(
            "{}  ·  {}  ·  {} km/h  ·  {eng}{}  ·  {surf}{}{ford}  ·  {}°C  {} PSI{}{}",
            self.t.label,
            s.label,
            to_fixed(kmh, 0),
            if drive.is_empty() { String::new() } else { format!("  ·  {drive}") },
            if self.vw.on_bridge.is_some() { " (BRIDGE)" } else { "" },
            jsmath::round(sim.eng.temp),
            jsmath::round(sim.eng.oil_p),
            if warn.is_empty() { String::new() } else { format!("  ·  {}", warn.join("  ")) },
            w.med_line()
        );
        let fuel = sim.fuel_l / spec.fuel_capacity * 100.0;
        let fuel_label = format!("FUEL {} L", jsmath::round(sim.fuel_l));
        if let Some(hv) = w.hover() {
            return WheeledHud {
                line,
                hint: format!("{}  -  CLICK", self.label_of(&hv)),
                weap: String::new(),
                fuel,
                fuel_label,
            };
        }
        let hint = if self.wrecked {
            "WRECKED  -  Y TO GET OUT".to_string()
        } else if sim.depth > spec.dims.h * 0.7 {
            "UNDER WATER  -  Y TO GET OUT AND SWIM".into()
        } else if self.is_gunner() {
            "MOUSE / ARROWS AIM  ·  CLICK / F FIRE  ·  R RELOAD  ·  V VIEW  ·  [ ] SEAT  ·  Y GET OUT".into()
        } else if !self.is_driver() {
            "RIDING  -  [ ] CHANGE SEAT  ·  V VIEW  ·  Y GET OUT".into()
        } else if !sim.eng.running {
            if self.crank > 0.0 {
                "STARTING...".into()
            } else if sim.eng.hydrolock || sim.eng.seized {
                "THE ENGINE IS GONE  -  Y GET OUT".into()
            } else {
                "I: START THE ENGINE  ·  Y GET OUT".into()
            }
        } else {
            format!(
                "W / S DRIVE (HOLD S STOPPED: REVERSE)  ·  A / D STEER  ·  SPACE HANDBRAKE  ·  {}{}{}{}I ENGINE  ·  H HORN  ·  N GEARBOX  ·  V VIEW  ·  [ ] SEAT  ·  Y GET OUT",
                if spec.transfer.front == Front::PartTime { "U 4x4  ·  " } else { "" },
                if spec.transfer.low.is_some() { "L LOW  ·  " } else { "" },
                if spec.water.kit { "G FORDING KIT  ·  " } else { "" },
                w.hint_extra()
            )
        };
        let weap = match &self.gun {
            Some(g) => format!(
                "{}  {}  ·  {} {}{}",
                g.spec.name,
                if g.reload_t > 0.0 { "RELOADING".to_string() } else { format!("{} / {}", g.belt, g.spec.belt) },
                g.boxes,
                if self.ty == "m35" { "CANS" } else { "BOXES" },
                if self.troops > 0 { format!("  ·  {} MARINES ABOARD", self.troops) } else { String::new() }
            ),
            None if self.troops > 0 => format!("{} MARINES ABOARD", self.troops),
            None => String::new(),
        };
        WheeledHud { line, hint, weap, fuel, fuel_label }
    }
    /// `V.menuNote()`.
    pub fn menu_note(&self) -> String {
        format!("{}  ·  FUEL {} L", self.t.label, jsmath::round(self.sim.fuel_l))
    }
}

fn ev_str(e: &Event, k: &str) -> Option<String> {
    e.x.iter().find(|p| p.0 == k).and_then(|p| match &p.1 {
        EvVal::Str(s) => Some(s.clone()),
        _ => None,
    })
}
fn ev_vec(e: &Event, k: &str) -> Option<[f64; 3]> {
    e.x.iter().find(|p| p.0 == k).and_then(|p| match &p.1 {
        EvVal::Vec3(v) => Some(*v),
        _ => None,
    })
}

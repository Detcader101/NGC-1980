//! The controller: the soldier's state and its fixed step (SOLDIER.md "The controller").
//!
//! One call, [`Soldier::step`], advances him by one tick of 1/360 s from one [`Input`]; one call, [`Soldier::view`],
//! gives everything a renderer or an arena session reads. Nothing in here knows the frame rate: the same inputs give
//! the same state, bit for bit, however the ticks are grouped into frames (`step.rs` groups them).
//!
//! The Golden Rules (Ubisoft's 3Cs, findings 2c) as this code keeps them: every input is answered in the tick it
//! arrives except during a vault and a stance drop (to or from prone); the weapon is never more than 0.25 s from
//! firing after anything else he does (a reload is cancelled by the trigger, a sprint ends on it); nothing but sway and
//! recoil moves the aim ray, and the camera moves only as he moves (bob ≤ 1-3 cm, none in the sights; the lean's roll;
//! a landing's dip ≤ 1°).

use crate::data::{self, TICK};
use crate::gun::{Gun, GunEvent, Mode, Profile};
use crate::input::{Buttons, Input, Settings};
use crate::phys::{Body, BodyEvent, Effort, Rates};
use crate::world::{Capsule, SoldierWorld, Surface, prone_capsule, upright};
use ngc_core::jsmath as m;
use ngc_core::rng::Mulberry32;
use std::f64::consts::{PI, TAU};

/// The three stances.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Stance {
    #[default]
    Stand = 0,
    Crouch = 1,
    Prone = 2,
}

impl Stance {
    pub fn name(self) -> &'static str {
        match self {
            Stance::Stand => "stand",
            Stance::Crouch => "crouch",
            Stance::Prone => "prone",
        }
    }
    fn i(self) -> usize {
        self as usize
    }
}

/// The medical model's effect on the body (the source's `mods`; filled by job 10 from `ngc_infantry::medical`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mods {
    /// Leg and arm injury 0..1, pain (after morphine), blood loss, shock.
    pub leg: f64,
    pub arm: f64,
    pub pain: f64,
    pub blood: f64,
    pub shock: f64,
}

/// A vault in progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vault {
    pub t: f64,
    pub dur: f64,
    pub from: [f64; 3],
    pub land: [f64; 3],
    pub top: f64,
    pub height: f64,
    pub over: bool,
    /// The Hermite tangents of the path (entry and exit speed × duration / distance).
    m0: f64,
    m1: f64,
    exit_speed: f64,
}

/// What happened in a tick (for the sound, the viewmodel, the war, the arena's log).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Footstep {
        side: u8,
        speed: f64,
        surface: Surface,
        stance: Stance,
    },
    /// Left the ground (a drop deeper than a step).
    Fall,
    Land {
        speed: f64,
        height: f64,
    },
    Stance {
        from: Stance,
        to: Stance,
        dur: f64,
    },
    StanceDone(Stance),
    /// A stance he asked for has no room (headroom, or the prone body's length).
    StanceBlocked(Stance),
    SprintStart,
    SprintEnd,
    /// The sprint ended because the reserve ran out.
    Blown,
    WalkMode(bool),
    VaultStart {
        height: f64,
        dur: f64,
        over: bool,
    },
    VaultEnd,
    /// The vault key found no edge (the answer to the key).
    NoVault,
    /// A round left along the aim ray (the first of a string goes exactly where he aimed).
    Shot {
        origin: [f64; 3],
        dir: [f64; 3],
        string: u32,
    },
    Gun(GunEvent),
    Body(BodyEvent),
}

/// One volume he can be hit in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitVolume {
    pub part: Part,
    pub cap: Capsule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Head,
    Torso,
    Legs,
}

/// Everything a renderer or an arena session reads, after a tick (or between two: [`View::lerp`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub tick: u64,
    /// The feet (the root: prone, the pelvis's ground point) and the velocity.
    pub pos: [f64; 3],
    pub vel: [f64; 3],
    pub on_ground: bool,
    /// The body's heading and the look's pitch (before sway and recoil).
    pub yaw: f64,
    pub pitch: f64,
    pub stance: Stance,
    pub stance_to: Stance,
    /// 1 when no stance change is under way.
    pub stance_progress: f64,
    /// -1 full left .. 1 full right.
    pub lean: f64,
    /// The camera: the eye point and its orientation (yaw + left, pitch + up, roll + left side down).
    pub eye: [f64; 3],
    pub cam_yaw: f64,
    pub cam_pitch: f64,
    pub cam_roll: f64,
    /// The aim ray: where a round leaves along. In the sights the camera looks exactly along it.
    pub aim_yaw: f64,
    pub aim_pitch: f64,
    pub aim_dir: [f64; 3],
    /// The sights' progress, the precision it gives (the class's curve), the weapon's carriage (0 lowered, 1 up).
    pub ads: f64,
    pub precision: f64,
    pub raise: f64,
    pub sprinting: bool,
    pub walking: bool,
    /// The vault's progress (`None`: not vaulting).
    pub vault: Option<f64>,
    pub hit: [HitVolume; 3],
    pub rounds: u32,
    pub mode: Mode,
    /// The reload's progress (`None`: not reloading).
    pub reload: Option<f64>,
    pub hr: f64,
    pub breath_phase: f64,
    pub breath_depth: f64,
    pub breath_rate: f64,
    pub holding_breath: bool,
    pub stamina: f64,
    pub exertion: f64,
    /// The water's depth where he stands (m): deeper than 1.35 the source swims (job 6).
    pub water: f64,
    // ---- soldier2: the eye's height over the feet as the stance puts it (no bob, lean or step), continuous through
    // a stance change and its reversal: the skeleton's pose blends its stances by it (pose.rs).
    pub eye_h: f64,
    // ---- end soldier2
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn wrap(a: f64) -> f64 {
    ((a + PI) % TAU + TAU) % TAU - PI
}
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Smootherstep: zero speed and acceleration at both ends (the stance's eye path).
fn smoother(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

impl View {
    /// Between two ticks (`t` 0 = `a`, 1 = `b`): the positions and the lean blended; the view's angles are `b`'s
    /// (the look is drawn as it is after the last tick, never behind the mouse), the rest `b`'s.
    pub fn lerp(a: &View, b: &View, t: f64) -> View {
        let l3 = |x: [f64; 3], y: [f64; 3]| [lerp(x[0], y[0], t), lerp(x[1], y[1], t), lerp(x[2], y[2], t)];
        let mut v = *b;
        v.pos = l3(a.pos, b.pos);
        v.eye = l3(a.eye, b.eye);
        v.cam_roll = lerp(a.cam_roll, b.cam_roll, t);
        v.lean = lerp(a.lean, b.lean, t);
        v.ads = lerp(a.ads, b.ads, t);
        v.raise = lerp(a.raise, b.raise, t);
        v.eye_h = lerp(a.eye_h, b.eye_h, t); // soldier2
        v
    }
}

/// The unit vector of a heading and a pitch (yaw 0 = -Z).
pub fn dir_of(yaw: f64, pitch: f64) -> [f64; 3] {
    let cp = m::cos(pitch);
    [-m::sin(yaw) * cp, m::sin(pitch), -m::cos(yaw) * cp]
}

/// The tick's constant factors (exponentials computed once).
#[derive(Clone, Copy, Debug)]
struct K {
    mv: f64,
    sprint: f64,
    lean_e: f64,
    step_e: f64,
    kick_e: f64,
    dip_e: f64,
    ou_a: f64,
    ou_s: f64,
    hold: f64,
}

impl Default for K {
    fn default() -> Self {
        let dt = TICK;
        let ou_a = m::exp(-dt / data::SWAY_OU_TAU);
        Self {
            mv: 1.0 - m::exp(-dt / data::MOVE_TAU),
            sprint: 1.0 - m::exp(-dt / data::SPRINT_TAU),
            lean_e: m::exp(-data::LEAN_W * dt),
            step_e: m::exp(-data::STEP_SMOOTH_W * dt),
            kick_e: m::exp(-data::KICK_W * dt),
            dip_e: m::exp(-data::DIP_W * dt),
            ou_a,
            ou_s: (1.0 - ou_a * ou_a).sqrt(),
            hold: 1.0 - m::exp(-dt * data::HOLD_FADE),
        }
    }
}

/// One exact step of a critically damped spring toward `target` (dt-independent form, findings 1c).
#[inline]
fn spring(x: &mut f64, v: &mut f64, target: f64, w: f64, e: f64) {
    let x0 = *x - target;
    let j = *v + w * x0;
    *x = target + (x0 + j * TICK) * e;
    *v = (*v - w * j * TICK) * e;
}

/// The soldier.
#[derive(Clone, Debug)]
pub struct Soldier {
    pub settings: Settings,
    pub tick: u64,
    pub pos: [f64; 3],
    pub vel: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub on_ground: bool,
    pub fall_from: f64,
    /// The deck's velocity under him (kept when he leaves it).
    pub deck_v: [f64; 3],
    pub stance: Stance,
    pub stance_to: Stance,
    pub stance_from: Stance,
    pub stance_t: f64,
    pub stance_dur: f64,
    eye_from: f64,
    ahead_from: f64,
    pub eye_h: f64,
    /// The prone eye's distance ahead of the root (eased with the stance).
    pub ahead: f64,
    /// The eye's lag behind a step up or down (m) and its rate.
    pub step_off: f64,
    step_v: f64,
    pub walk_mode: bool,
    pub sprinting: bool,
    pub lean: f64,
    lean_v: f64,
    lean_latch: f64,
    aim_latch: bool,
    pub ads: f64,
    pub raise: f64,
    pub vault: Option<Vault>,
    pub gait_phase: f64,
    step_dist: f64,
    foot_side: u8,
    pub grade: f64,
    pub water: f64,
    pub surface: Surface,
    pub body: Body,
    rates: Rates,
    pub mods: Mods,
    pub rested: bool,
    /// Sway (yaw, pitch) now, the drift's state, the tremor's phase, the breath's share (1 free, 0 held).
    pub sway: [f64; 2],
    ou: [f64; 2],
    trem_phase: f64,
    breath_share: f64,
    /// The recoil's transient offset (yaw, pitch) and its rate.
    pub rec: [f64; 2],
    rec_v: [f64; 2],
    /// The landing's dip (pitch, rad) and a hit's flinch (yaw, pitch).
    pub dip: f64,
    dip_v: f64,
    pub flinch: [f64; 2],
    flinch_v: [f64; 2],
    pub gun: Gun,
    /// The weapon is handled outside (the program's stopgap: the old Marine's rifleman fires; its shots come in through
    /// [`Soldier::external_shot`]); the trigger then does not fire [`Gun`].
    pub external_weapon: bool,
    pub rng: Mulberry32,
    prev: Buttons,
    k: K,
    /// This tick's events.
    pub events: Vec<Event>,
    gun_ev: Vec<GunEvent>,
    body_ev: Vec<BodyEvent>,
}

impl Soldier {
    /// A soldier standing at `pos` facing `yaw`, carrying the weapon `weapon` (a key of the weapons data; the M16A1 if
    /// the data has no such key), his random stream seeded with `seed`.
    pub fn new(pos: [f64; 3], yaw: f64, weapon: &'static str, seed: u32) -> Self {
        let p = Profile::of(weapon).or_else(|| Profile::of("M16A1")).expect("the M16A1 is in the weapons data");
        let body = Body::default();
        Self {
            settings: Settings::default(),
            tick: 0,
            pos,
            vel: [0.0; 3],
            yaw,
            pitch: 0.0,
            on_ground: true,
            fall_from: pos[1],
            deck_v: [0.0; 3],
            stance: Stance::Stand,
            stance_to: Stance::Stand,
            stance_from: Stance::Stand,
            stance_t: 1.0,
            stance_dur: 0.0,
            eye_from: data::EYE[0],
            ahead_from: 0.0,
            eye_h: data::EYE[0],
            ahead: 0.0,
            step_off: 0.0,
            step_v: 0.0,
            walk_mode: false,
            sprinting: false,
            lean: 0.0,
            lean_v: 0.0,
            lean_latch: 0.0,
            aim_latch: false,
            ads: 0.0,
            raise: 1.0,
            vault: None,
            gait_phase: 0.0,
            step_dist: 0.0,
            foot_side: 0,
            grade: 0.0,
            water: 0.0,
            surface: Surface::Grass,
            body,
            rates: Rates::default(),
            mods: Mods::default(),
            rested: false,
            sway: [0.0; 2],
            ou: [0.0; 2],
            trem_phase: 0.0,
            breath_share: 1.0,
            rec: [0.0; 2],
            rec_v: [0.0; 2],
            dip: 0.0,
            dip_v: 0.0,
            flinch: [0.0; 2],
            flinch_v: [0.0; 2],
            gun: Gun::new(p),
            external_weapon: false,
            rng: Mulberry32::new(seed),
            prev: Buttons::NONE,
            k: K::default(),
            events: Vec::with_capacity(16),
            gun_ev: Vec::with_capacity(8),
            body_ev: Vec::with_capacity(4),
        }
    }

    /// Puts him at `pos` facing `yaw`, standing still (a spawn, a teleport: the camera's continuity starts over).
    pub fn place(&mut self, pos: [f64; 3], yaw: f64, stance: Stance) {
        self.pos = pos;
        self.vel = [0.0; 3];
        self.deck_v = [0.0; 3];
        self.yaw = yaw;
        self.pitch = 0.0;
        self.on_ground = true;
        self.fall_from = pos[1];
        self.stance = stance;
        self.stance_to = stance;
        self.stance_from = stance;
        self.stance_t = 1.0;
        self.eye_h = data::EYE[stance.i()];
        self.ahead = if stance == Stance::Prone { data::PRONE_EYE_AHEAD } else { 0.0 };
        self.step_off = 0.0;
        self.step_v = 0.0;
        self.vault = None;
        self.sprinting = false;
        self.lean = 0.0;
        self.lean_v = 0.0;
    }

    /// The fighting load (kg): changes top speed, sprint endurance and stance times, never the response.
    pub fn set_load(&mut self, kg: f64) {
        self.body.load = kg;
    }

    /// A hit's flinch: the view kicked by up to 3° toward `(yaw, pitch)` (rad; clamped), returning by itself.
    pub fn flinch(&mut self, yaw: f64, pitch: f64) {
        let l = m::hypot2(yaw, pitch);
        let k = if l > data::FLINCH_MAX { data::FLINCH_MAX / l } else { 1.0 };
        // an impulse whose peak (v / (ω e)) is the asked offset
        let s = data::DIP_W * std::f64::consts::E;
        self.flinch_v[0] += yaw * k * s;
        self.flinch_v[1] += pitch * k * s;
    }

    /// A stance change is under way.
    pub fn transitioning(&self) -> bool {
        self.stance_t < 1.0
    }
    /// The stance change under way goes to or from prone: the one locked action besides the vault.
    pub fn stance_drop(&self) -> bool {
        self.transitioning() && (self.stance_to == Stance::Prone || self.stance_from == Stance::Prone)
    }
    /// Inputs other than the look are locked (a vault or a stance drop).
    pub fn locked(&self) -> bool {
        self.vault.is_some() || self.stance_drop()
    }
    /// The stance that counts now (the one being entered during a change).
    fn st(&self) -> Stance {
        if self.transitioning() { self.stance_to } else { self.stance }
    }
    fn stance_e(&self) -> f64 {
        smoother(self.stance_t)
    }
    /// The sights' precision now: the class's curve of the sights' progress, never ahead of the weapon's carriage.
    pub fn precision(&self) -> f64 {
        self.gun.p.curve.at(self.ads.min(self.raise))
    }
    fn ads_vis(&self) -> f64 {
        smooth(self.ads.min(self.raise))
    }
    fn load_factor_stance(&self) -> f64 {
        (1.0 + self.body.load / data::STANCE_LOAD) / (1.0 + data::LOAD_REF / data::STANCE_LOAD)
    }
    fn fwd(&self) -> [f64; 2] {
        [-m::sin(self.yaw), -m::cos(self.yaw)]
    }
    fn right(&self) -> [f64; 2] {
        [m::cos(self.yaw), -m::sin(self.yaw)]
    }
    /// The collision body now.
    pub fn capsule(&self) -> Capsule {
        if self.stance == Stance::Prone && !self.transitioning() {
            prone_capsule(self.pos, self.yaw)
        } else {
            let h = (self.eye_h + 0.18).max(data::HEIGHT[1]);
            upright(self.pos, if self.stance_to == Stance::Prone { data::HEIGHT[1] } else { h })
        }
    }

    fn request<W: SoldierWorld + ?Sized>(&mut self, to: Stance, w: &mut W) {
        let cur = self.st();
        if to == cur {
            return;
        }
        let room = w.headroom(self.pos[0], self.pos[1], self.pos[2], data::HEIGHT[0]);
        let fits = room >= data::HEIGHT[to.i()] - 1e-9
            && (to != Stance::Prone || w.push_out(&prone_capsule(self.pos, self.yaw)).is_none());
        if !fits {
            self.events.push(Event::StanceBlocked(to));
            return;
        }
        // from where the eye is now (a change reversed half-way takes the time of the way back)
        let from = if self.transitioning() {
            if self.eye_h > data::EYE[1] {
                Stance::Stand
            } else if self.eye_h > data::EYE[2] + 0.2 {
                Stance::Crouch
            } else {
                Stance::Prone
            }
        } else {
            self.stance
        };
        let base_from = if from == to { cur } else { from };
        let full = (data::EYE[to.i()] - data::EYE[base_from.i()]).abs();
        let left = (data::EYE[to.i()] - self.eye_h).abs();
        let share = if full > 1e-9 { (left / full).clamp(0.25, 1.0) } else { 1.0 };
        let base = data::STANCE_T[base_from.i()][to.i()];
        self.stance_dur = base * share * self.load_factor_stance() * (1.0 + 0.6 * self.mods.leg);
        self.body.stance_cost(data::EYE[to.i()] - self.eye_h);
        self.stance_from = if self.transitioning() { cur } else { self.stance };
        self.stance_to = to;
        self.stance_t = 0.0;
        self.eye_from = self.eye_h;
        self.ahead_from = self.ahead;
        if self.sprinting && to != Stance::Stand {
            self.sprinting = false;
            self.events.push(Event::SprintEnd);
        }
        self.events.push(Event::Stance { from, to, dur: self.stance_dur });
    }

    /// The eye point now (the camera's position).
    pub fn eye(&self) -> [f64; 3] {
        let [fx, fz] = self.fwd();
        let [rx, rz] = self.right();
        let ads_hide = 1.0 - self.ads_vis();
        let speed = m::hypot2(self.vel[0], self.vel[2]);
        let bob_a = if self.st() == Stance::Prone || !self.on_ground || self.vault.is_some() {
            0.0
        } else if speed <= data::WALK {
            data::BOB[0] * speed / data::WALK
        } else if speed <= data::RUN {
            lerp(data::BOB[0], data::BOB[1], (speed - data::WALK) / (data::RUN - data::WALK))
        } else {
            lerp(data::BOB[1], data::BOB[2], ((speed - data::RUN) / (data::SPRINT - data::RUN)).min(1.0))
        } * ads_hide;
        let bob_y = bob_a * (0.5 - m::sin(self.gait_phase).abs());
        let bob_x = bob_a * data::BOB_SIDE * 0.5 * m::sin(self.gait_phase);
        let lean_d = self.lean_amount() * self.lean;
        let side = lean_d + bob_x;
        let tuck = self.vault.map_or(0.0, |v| -0.45 * m::sin(PI * (v.t / v.dur)));
        [
            self.pos[0] + fx * self.ahead + rx * side,
            self.pos[1] + self.eye_h - self.lean.abs() * data::LEAN_DROP + self.step_off + bob_y + tuck,
            self.pos[2] + fz * self.ahead + rz * side,
        ]
    }
    fn lean_amount(&self) -> f64 {
        lerp(data::LEAN[self.stance_from_i()], data::LEAN[self.stance_to.i()], self.stance_e())
    }
    fn lean_roll(&self) -> f64 {
        lerp(data::LEAN_ROLL[self.stance_from_i()], data::LEAN_ROLL[self.stance_to.i()], self.stance_e())
    }
    fn stance_from_i(&self) -> usize {
        if self.transitioning() { self.stance_from.i() } else { self.stance.i() }
    }
    fn aim_angles(&self) -> (f64, f64) {
        (wrap(self.yaw + self.rec[0] + self.sway[0]), self.pitch + self.rec[1] + self.sway[1])
    }

    /// One tick.
    pub fn step<W: SoldierWorld + ?Sized>(&mut self, inp: &Input, w: &mut W) {
        let dt = TICK;
        self.events.clear();
        self.tick += 1;
        let prev = self.prev;
        let press = |b: Buttons| inp.press(prev, b);

        // ---- the look: always answered, in the tick it arrives
        self.yaw = wrap(self.yaw + inp.look_yaw);
        let (lo, hi) = if self.st() == Stance::Prone {
            (data::PRONE_PITCH[0], data::PRONE_PITCH[1])
        } else {
            (-data::PITCH_LIMIT, data::PITCH_LIMIT)
        };
        self.pitch = (self.pitch + inp.look_pitch).clamp(lo, hi);

        // ---- toggles (answered whatever else goes on)
        if press(Buttons::WALK) {
            self.walk_mode = !self.walk_mode;
            self.events.push(Event::WalkMode(self.walk_mode));
        }
        if self.settings.aim_toggle && press(Buttons::AIM) {
            self.aim_latch = !self.aim_latch;
        }
        if self.settings.lean_toggle {
            if press(Buttons::LEAN_LEFT) {
                self.lean_latch = if self.lean_latch < 0.0 { 0.0 } else { -1.0 };
            }
            if press(Buttons::LEAN_RIGHT) {
                self.lean_latch = if self.lean_latch > 0.0 { 0.0 } else { 1.0 };
            }
        }
        if press(Buttons::SELECTOR) {
            self.gun.cycle(&mut self.gun_ev);
        }

        // ---- the vault: the one prompted action
        if press(Buttons::VAULT) && self.vault.is_none() {
            if self.on_ground && self.st() != Stance::Prone && !self.stance_drop() {
                match w.vault_edge(self.pos, self.yaw) {
                    Some(e) => {
                        let dur = data::VAULT_T[0] + data::VAULT_T[1] * e.height;
                        let dist = m::hypot2(e.land[0] - self.pos[0], e.land[2] - self.pos[2]).max(0.1);
                        let [fx, fz] = self.fwd();
                        let v_in = (self.vel[0] * fx + self.vel[2] * fz).max(0.0);
                        let exit_speed = v_in.min(data::RUN);
                        self.vault = Some(Vault {
                            t: 0.0,
                            dur,
                            from: self.pos,
                            land: e.land,
                            top: e.top,
                            height: e.height,
                            over: e.over,
                            m0: (v_in * dur / dist).min(1.5),
                            m1: (exit_speed * dur / dist).min(1.5),
                            exit_speed,
                        });
                        self.gun.cancel_reload(&mut self.gun_ev);
                        if self.sprinting {
                            self.sprinting = false;
                            self.events.push(Event::SprintEnd);
                        }
                        // a crouched man vaults from his crouch and lands standing when there is room
                        if self.st() == Stance::Crouch {
                            self.request(Stance::Stand, w);
                        }
                        self.events.push(Event::VaultStart { height: e.height, dur, over: e.over });
                    }
                    None => self.events.push(Event::NoVault),
                }
            } else {
                self.events.push(Event::NoVault);
            }
        }

        // ---- stances (not during a vault; a stance drop under way takes a new request: it is reversible)
        if self.vault.is_none() {
            let cur = self.st();
            if press(Buttons::CROUCH) {
                self.request(if cur == Stance::Crouch { Stance::Stand } else { Stance::Crouch }, w);
            }
            if press(Buttons::PRONE) {
                self.request(if cur == Stance::Prone { Stance::Stand } else { Stance::Prone }, w);
            }
        }
        let mx0 = inp.move_x.clamp(-1.0, 1.0);
        let my0 = inp.move_y.clamp(-1.0, 1.0);
        let ml0 = m::hypot2(mx0, my0);
        let (mx, my) = if ml0 > 1.0 { (mx0 / ml0, my0 / ml0) } else { (mx0, my0) };
        let ml = ml0.min(1.0);
        let moving = ml > data::MOVE_DEAD;
        // the source's rule: sprinting from a crouch stands him up
        if press(Buttons::SPRINT) && moving && my > data::SPRINT_FORWARD && self.st() == Stance::Crouch {
            self.request(Stance::Stand, w);
        }
        if self.transitioning() {
            self.stance_t = (self.stance_t + dt / self.stance_dur.max(1e-6)).min(1.0);
            let e = self.stance_e();
            self.eye_h = lerp(self.eye_from, data::EYE[self.stance_to.i()], e);
            let ahead_to = if self.stance_to == Stance::Prone { data::PRONE_EYE_AHEAD } else { 0.0 };
            self.ahead = lerp(self.ahead_from, ahead_to, e);
            if self.stance_t >= 1.0 {
                self.stance = self.stance_to;
                self.stance_from = self.stance;
                self.events.push(Event::StanceDone(self.stance));
            }
        }
        let locked = self.locked();

        // ---- the lean target (the lean itself is stepped after the move)
        let lean_in = if self.settings.lean_toggle {
            self.lean_latch
        } else {
            (inp.held.has(Buttons::LEAN_RIGHT) as i32 - inp.held.has(Buttons::LEAN_LEFT) as i32) as f64
        };

        // ---- sprint
        let aim_wanted = if self.settings.aim_toggle { self.aim_latch } else { inp.held.has(Buttons::AIM) };
        let fire = inp.held.has(Buttons::FIRE);
        let want_sprint = inp.held.has(Buttons::SPRINT)
            && moving
            && my > data::SPRINT_FORWARD
            && self.st() == Stance::Stand
            && !self.transitioning()
            && !aim_wanted
            && !fire
            && lean_in == 0.0
            && self.vault.is_none()
            && self.on_ground;
        let can_start = self.body.reserve > data::SPRINT_START_RESERVE * self.body.maod
            && self.body.load < data::SPRINT_LOAD_MAX
            && self.mods.leg < 0.6
            && self.mods.pain < 0.8
            && self.water < data::SWIM_DEPTH;
        let keep = self.body.reserve > data::SPRINT_KEEP_RESERVE * self.body.maod;
        if want_sprint && (self.sprinting || can_start) && keep {
            if !self.sprinting {
                self.sprinting = true;
                self.gun.cancel_reload(&mut self.gun_ev);
                self.events.push(Event::SprintStart);
            }
        } else if self.sprinting {
            self.sprinting = false;
            self.events.push(if want_sprint && !keep { Event::Blown } else { Event::SprintEnd });
        }
        if aim_wanted && self.settings.aim_toggle && self.sprinting {
            self.aim_latch = false;
        }

        // ---- the weapon's carriage and the sights
        let raise_to = if self.sprinting || locked {
            0.0
        } else if self.gun.reloading.is_some() {
            data::RELOAD_CARRY
        } else {
            1.0
        };
        if self.raise < raise_to {
            self.raise = (self.raise + dt / data::RAISE_T).min(raise_to);
        } else {
            self.raise = (self.raise - dt / data::LOWER_T).max(raise_to);
        }
        let ads_on = aim_wanted && !self.sprinting && !locked;
        let ads_time = self.gun.p.ads_time * (1.0 + 0.8 * self.mods.arm) * (1.0 + 0.2 * self.body.fatigue);
        self.ads = if ads_on {
            let slow = if self.raise < 1.0 { data::ADS_FROM_LOWERED } else { 1.0 };
            (self.ads + dt / (ads_time * slow)).min(1.0)
        } else {
            (self.ads - data::ADS_OUT * dt / ads_time).max(0.0)
        };
        let prec = self.precision();

        // ---- the move
        let st = self.st();
        self.water = w.water_depth(self.pos[0], self.pos[2]);
        let mut slope = 0.0;
        if let Some(v) = self.vault {
            self.step_vault(v);
        } else {
            let mut vmax = match st {
                Stance::Prone => data::PRONE,
                Stance::Crouch => {
                    if self.walk_mode {
                        data::CROUCH_WALK
                    } else {
                        data::CROUCH
                    }
                }
                Stance::Stand => {
                    if self.sprinting {
                        data::SPRINT * (data::SPRINT_STAMINA[0] + data::SPRINT_STAMINA[1] * self.body.stamina())
                    } else if self.walk_mode {
                        data::WALK
                    } else {
                        data::RUN
                    }
                }
            };
            if ads_on || prec > 0.5 {
                vmax = vmax.min(match st {
                    Stance::Prone => data::ADS_MOVE_PRONE,
                    Stance::Crouch => data::ADS_MOVE_CROUCH,
                    Stance::Stand => data::ADS_MOVE,
                });
            }
            let load_f = (1.0 - data::LOAD_SLOPE * (self.body.load - data::LOAD_REF)).clamp(0.55, 1.05);
            if vmax > data::WALK {
                vmax = data::WALK + (vmax - data::WALK) * load_f;
            }
            if self.body.load > data::LOAD_LIMIT {
                vmax = vmax.min(data::WALK * 0.8);
            }
            vmax *= (1.0 - 0.45 * self.mods.leg)
                * (1.0 - 0.15 * self.body.fatigue)
                * (1.0 - 0.4 * self.mods.blood)
                * (1.0 - 0.3 * self.mods.shock);
            if self.body.reserve < data::SPRINT_KEEP_RESERVE * self.body.maod && vmax > data::WALK {
                vmax = data::WALK * 1.1;
            }
            if my < -0.1 {
                vmax *= data::BACKWARDS;
            } else if vmax > data::WALK && moving {
                vmax *= 1.0 - data::SIDEWAYS * mx.abs() / ml.max(0.01);
            }
            let [fx, fz] = self.fwd();
            let [rx, rz] = self.right();
            let (mut wx, mut wz) = (fx * my + rx * mx, fz * my + rz * mx);
            let wl = m::hypot2(wx, wz);
            if wl > 1e-6 {
                wx /= wl;
                wz /= wl;
            }
            if moving && self.on_ground {
                // the grade over two half-lengths: a kerb or a stair is one steep half beside a flat one, and is walked,
                // not slowed for (Tobler is for slopes)
                let half = data::GRADE_PROBE * 0.5;
                let (x, y, z) = (self.pos[0], self.pos[1], self.pos[2]);
                let h0 = w.floor(x, z, y, data::STEP_UP);
                let h1 = w.floor(x + wx * half, z + wz * half, y, data::STEP_UP);
                let h2 = w.floor(x + wx * data::GRADE_PROBE, z + wz * data::GRADE_PROBE, y, data::STEP_UP);
                if h0.is_finite() && h1.is_finite() && h2.is_finite() {
                    let (s1, s2) = ((h1 - h0) / half, (h2 - h1) / half);
                    slope = if (s1 - s2).abs() > data::STEP_GRADE {
                        if s1.abs() < s2.abs() { s1 } else { s2 }
                    } else {
                        (s1 + s2) * 0.5
                    };
                }
                vmax *= ngc_infantry::soldier::tobler(slope).clamp(data::TOBLER_CLAMP[0], data::TOBLER_CLAMP[1])
                    * if slope > data::SLOPE_MAX { 0.0 } else { 1.0 };
            }
            if self.water > data::WADE[0] {
                vmax *= 1.0 - data::WADE[2] * ((self.water - data::WADE[0]) / data::WADE[1]).clamp(0.0, 1.0);
            }
            let target = if moving && !locked { vmax * ml } else { 0.0 };
            let (tx, tz) = (wx * target, wz * target);
            if self.on_ground {
                let speed_now = m::hypot2(self.vel[0], self.vel[2]);
                let k = if self.sprinting && target > data::RUN && speed_now >= data::RUN * 0.9 && target > speed_now {
                    self.k.sprint
                } else {
                    self.k.mv
                };
                self.vel[0] += (tx - self.vel[0]) * k;
                self.vel[2] += (tz - self.vel[2]) * k;
            }
            self.step_move(w);
        }
        self.grade = slope;

        // ---- the lean (free in every stance, moving or still, aimed or not; held back by a wall at the head)
        let mut lean_t = if self.sprinting || self.vault.is_some() { 0.0 } else { lean_in };
        if lean_t != 0.0 {
            let mut tries = 0;
            while tries < 3 && self.head_blocked(lean_t, w) {
                lean_t *= 0.5;
                tries += 1;
            }
            if tries == 3 {
                lean_t = 0.0;
            }
        }
        spring(&mut self.lean, &mut self.lean_v, lean_t, data::LEAN_W, self.k.lean_e);
        // the step's smoothing
        spring(&mut self.step_off, &mut self.step_v, 0.0, data::STEP_SMOOTH_W, self.k.step_e);

        // ---- the gait: phase and footsteps
        let speed = m::hypot2(self.vel[0], self.vel[2]);
        if self.on_ground && self.vault.is_none() {
            let step_len = ngc_infantry::locomotion::step_length(speed, st.name());
            self.step_dist += speed * dt;
            self.gait_phase = (self.gait_phase + speed * dt / (2.0 * step_len) * TAU) % TAU;
            if self.step_dist >= step_len {
                self.step_dist -= step_len;
                self.foot_side ^= 1;
                self.surface = if self.water > 0.05 { Surface::Water } else { w.surface(self.pos[0], self.pos[2]) };
                self.events.push(Event::Footstep { side: self.foot_side, speed, surface: self.surface, stance: st });
            }
        }

        // ---- the body
        let heavy = self.gun.p.mass > 8.0 && st != Stance::Prone;
        let effort = Effort {
            w: self.body.mass,
            l: self.body.load,
            v: speed,
            g: slope * 100.0,
            eta: self.surface.eta(),
            crouch: st == Stance::Crouch,
            crawl: st == Stance::Prone && speed > 0.05,
            sprint: self.sprinting && speed > 3.0,
        };
        let want_hold = inp.held.has(Buttons::BREATH) && self.ads > 0.6;
        self.body.step(
            &self.rates,
            &effort,
            2.5 * self.ads * if heavy { 1.0 } else { 0.2 },
            want_hold,
            &mut self.body_ev,
        );
        self.rested = self.ads > 0.3 && w.rest_at(self.eye(), self.yaw);

        // ---- sway
        self.step_sway(st, speed);

        // ---- the weapon: the trigger cancels a reload (G2), the reload key starts one
        if press(Buttons::FIRE) && self.gun.reloading.is_some() {
            self.gun.cancel_reload(&mut self.gun_ev);
        }
        if press(Buttons::RELOAD) && !locked && self.gun.start_reload(&mut self.gun_ev) && self.sprinting {
            self.sprinting = false;
            self.events.push(Event::SprintEnd);
        }
        let ready = self.raise >= data::RAISED && !locked;
        let (aim_yaw, aim_pitch) = self.aim_angles();
        if self.gun.step(fire && !self.external_weapon, ready, &mut self.gun_ev) {
            let string = self.gun.string - 1;
            let origin = self.eye();
            self.events.push(Event::Shot { origin, dir: dir_of(aim_yaw, aim_pitch), string });
            self.kick(string, st, prec);
        }

        // ---- the recoil's transient, the landing's dip, the flinch
        spring(&mut self.rec[0], &mut self.rec_v[0], 0.0, data::KICK_W, self.k.kick_e);
        spring(&mut self.rec[1], &mut self.rec_v[1], 0.0, data::KICK_W, self.k.kick_e);
        spring(&mut self.dip, &mut self.dip_v, 0.0, data::DIP_W, self.k.dip_e);
        spring(&mut self.flinch[0], &mut self.flinch_v[0], 0.0, data::DIP_W, self.k.dip_e);
        spring(&mut self.flinch[1], &mut self.flinch_v[1], 0.0, data::DIP_W, self.k.dip_e);

        for e in self.gun_ev.drain(..) {
            self.events.push(Event::Gun(e));
        }
        for e in self.body_ev.drain(..) {
            self.events.push(Event::Body(e));
        }
        self.prev = inp.held;
    }

    /// The head's sphere at lean `l` is inside something.
    fn head_blocked<W: SoldierWorld + ?Sized>(&self, l: f64, w: &mut W) -> bool {
        let [rx, rz] = self.right();
        let [fx, fz] = self.fwd();
        let d = self.lean_amount() * l;
        let c = [
            self.pos[0] + fx * self.ahead + rx * d,
            self.pos[1] + self.eye_h - l.abs() * data::LEAN_DROP,
            self.pos[2] + fz * self.ahead + rz * d,
        ];
        w.push_out(&Capsule { a: c, b: c, r: data::HEAD_R }).is_some()
    }

    /// The horizontal move, the walls, the floor, the fall and the landing.
    fn step_move<W: SoldierWorld + ?Sized>(&mut self, w: &mut W) {
        let dt = TICK;
        // a deck carries him (its velocity at his feet and its turn)
        if self.on_ground {
            match w.carrier(self.pos[0], self.pos[1], self.pos[2]) {
                Some(c) => {
                    self.pos[0] += c.v[0] * dt;
                    self.pos[1] += c.v[1] * dt;
                    self.pos[2] += c.v[2] * dt;
                    self.yaw = wrap(self.yaw + c.yaw_rate * dt);
                    self.deck_v = c.v;
                }
                None => self.deck_v = [0.0; 3],
            }
        }
        let (x0, z0, y) = (self.pos[0], self.pos[2], self.pos[1]);
        let (mut nx, mut nz) = (x0 + self.vel[0] * dt, z0 + self.vel[2] * dt);
        if self.on_ground && w.floor(nx, nz, y, data::STEP_UP) == f64::INFINITY {
            // a rise taller than a step: slide along it, axis by axis
            if w.floor(nx, z0, y, data::STEP_UP) != f64::INFINITY {
                nz = z0;
                self.vel[2] = 0.0;
            } else if w.floor(x0, nz, y, data::STEP_UP) != f64::INFINITY {
                nx = x0;
                self.vel[0] = 0.0;
            } else {
                nx = x0;
                nz = z0;
                self.vel[0] = 0.0;
                self.vel[2] = 0.0;
            }
        }
        self.pos[0] = nx;
        self.pos[2] = nz;
        // walls: out of every penetration, the velocity into the wall removed (slides, never sticks)
        for _ in 0..4 {
            let Some(c) = w.push_out(&self.capsule()) else { break };
            self.pos[0] += c.normal[0] * (c.depth + 1e-4);
            self.pos[2] += c.normal[1] * (c.depth + 1e-4);
            let vn = self.vel[0] * c.normal[0] + self.vel[2] * c.normal[1];
            if vn < 0.0 {
                self.vel[0] -= c.normal[0] * vn;
                self.vel[2] -= c.normal[1] * vn;
            }
        }
        if self.on_ground {
            let f = w.floor(self.pos[0], self.pos[2], y, data::STEP_UP);
            if f.is_finite() && f >= y - data::STEP_DOWN {
                let dy = f - y;
                if dy.abs() > data::STEP_SMOOTH_MIN {
                    self.step_off -= dy;
                }
                self.pos[1] = f;
            } else if f == f64::INFINITY {
                // pushed into a rise: back to where he stood
                self.pos[0] = x0;
                self.pos[2] = z0;
            } else {
                self.on_ground = false;
                self.fall_from = y;
                self.vel[0] += self.deck_v[0];
                self.vel[1] = self.deck_v[1].max(0.0);
                self.vel[2] += self.deck_v[2];
                self.events.push(Event::Fall);
            }
        } else {
            self.vel[1] -= data::GRAVITY * dt;
            let y1 = y + self.vel[1] * dt;
            let f = w.floor(self.pos[0], self.pos[2], y, 0.02);
            if f.is_finite() && y1 <= f {
                let v = -self.vel[1];
                self.pos[1] = f;
                self.vel[1] = 0.0;
                self.on_ground = true;
                self.land(v, self.fall_from - f);
            } else {
                self.pos[1] = y1;
            }
        }
    }

    fn land(&mut self, speed: f64, height: f64) {
        let dip = (speed * data::DIP_PER_MS).min(data::DIP_MAX);
        // an impulse whose peak is the dip (peak of v t e^(-ωt) is v / (ω e)), downward
        self.dip_v -= dip * data::DIP_W * std::f64::consts::E;
        self.vel[0] *= if speed > data::FALL_HURT { 0.5 } else { 1.0 };
        self.vel[2] *= if speed > data::FALL_HURT { 0.5 } else { 1.0 };
        self.events.push(Event::Land { speed, height });
    }

    fn step_vault(&mut self, mut v: Vault) {
        v.t += TICK;
        let t = (v.t / v.dur).min(1.0);
        let (t2, t3) = (t * t, t * t * t);
        let s = (-2.0 * t3 + 3.0 * t2) + (t3 - 2.0 * t2 + t) * v.m0 + (t3 - t2) * v.m1;
        let ta = if v.over { 0.45 } else { 0.6 };
        let apex = v.top + data::VAULT_CLEAR;
        let y = if t < ta {
            v.from[1] + (apex - v.from[1]) * smooth(t / ta)
        } else {
            apex + (v.land[1] - apex) * smooth((t - ta) / (1.0 - ta))
        };
        let prev = self.pos;
        self.pos = [lerp(v.from[0], v.land[0], s), y, lerp(v.from[2], v.land[2], s)];
        for i in 0..3 {
            self.vel[i] = (self.pos[i] - prev[i]) / TICK;
        }
        if t >= 1.0 {
            self.vault = None;
            self.on_ground = true;
            let [fx, fz] = self.fwd();
            self.vel = [fx * v.exit_speed, 0.0, fz * v.exit_speed];
            let drop = (apex - v.land[1]).max(0.0);
            self.events.push(Event::VaultEnd);
            self.land((2.0 * data::GRAVITY * drop).sqrt() * 0.5, drop);
        } else {
            self.vault = Some(v);
        }
    }

    /// The source's sway (breathing figure-8, slow drift, pulse, tremor, the gait's shake) at the calm scale.
    fn step_sway(&mut self, st: Stance, speed: f64) {
        let dt = TICK;
        let prec = self.precision();
        let mut base = data::SWAY_MOA[st.i()]
            * data::MOA
            * if self.transitioning() { data::SWAY_TRANSITION } else { 1.0 }
            * if self.rested { data::RESTED } else { 1.0 };
        base *= match self.gun.p.class {
            crate::gun::Class::Mg => {
                if st == Stance::Prone {
                    1.4
                } else {
                    1.9
                }
            }
            crate::gun::Class::Pistol => 1.6,
            _ => 1.0,
        };
        base *= (1.0 + 1.5 * self.mods.arm) * (1.0 + self.body.fatigue) * (1.0 + self.mods.blood);
        let ex = self.body.exertion();
        let hip = 1.0 + data::HIP_SWAY * (1.0 - prec);
        let hold_to = if self.body.holding { 0.0 } else { 1.0 };
        self.breath_share += (hold_to - self.breath_share) * self.k.hold;
        let over = self.body.over_hold();
        let ba = base
            * data::SWAY_BREATH
            * (0.4 + 1.6 * self.body.breath_depth)
            * (1.0 + 2.5 * ex).min(data::SWAY_EXERTION_MAX)
            * self.breath_share;
        let bp = ba * m::sin(self.body.breath_phase);
        let by = ba * 0.35 * m::sin(2.0 * self.body.breath_phase);
        let drift = lerp(data::HOLD_DRIFT, 1.0, self.breath_share);
        let sig = base * data::SWAY_DRIFT * (1.0 + 2.0 * ex).min(data::SWAY_EXERTION_MAX) * drift * (1.0 + 2.0 * over);
        let sd = sig * self.k.ou_s;
        let g1 = self.gauss();
        let g2 = self.gauss();
        self.ou[0] = self.ou[0] * self.k.ou_a + sd * g1;
        self.ou[1] = self.ou[1] * self.k.ou_a + sd * g2;
        let pulse = base * data::SWAY_PULSE * (1.0 + ex) * m::pow(m::max(0.0, m::sin(self.body.pulse_phase)), 8.0);
        let jitter = self.rng.next_f64();
        self.trem_phase = (self.trem_phase + dt * TAU * (8.5 + jitter)) % TAU;
        let trem = (self.mods.pain * 2.5 + if over > 0.0 { 1.5 } else { 0.0 }) * data::MOA * (1.0 + self.mods.arm);
        let mv = speed
            * if st == Stance::Prone { data::SWAY_MOVE[1] } else { data::SWAY_MOVE[0] }
            * data::MOA
            * if prec > 0.5 { 1.0 } else { 1.5 };
        self.sway[1] =
            (bp + self.ou[1] + pulse + trem * m::sin(self.trem_phase) + mv * m::sin(self.gait_phase * 2.0)) * hip;
        self.sway[0] =
            (by + self.ou[0] + trem * 0.7 * m::cos(self.trem_phase * 1.13) + mv * 0.6 * m::sin(self.gait_phase)) * hip;
    }

    /// A standard normal from the soldier's stream (Box-Muller).
    fn gauss(&mut self) -> f64 {
        let u = self.rng.next_f64().max(1e-12);
        let v = self.rng.next_f64();
        (-2.0 * m::log(u)).sqrt() * m::cos(TAU * v)
    }

    /// Shot `n`'s kick: the pattern's step stays in the view (he pulls it down); the transient kicks and recovers.
    fn kick(&mut self, n: u32, st: Stance, prec: f64) {
        let p = &self.gun.p;
        let k = data::RECOIL_STANCE[st.i()]
            * if self.rested { data::RECOIL_RESTED } else { 1.0 }
            * (1.0 + data::RECOIL_HIP * (1.0 - prec))
            * (1.0 + 0.2 * self.body.fatigue)
            * (1.0 + 0.6 * self.mods.arm);
        let (pv, ph) = p.pattern(n);
        let (ip, iy) = (p.impulse * p.rise, p.impulse * p.rise_yaw);
        let j1 = (self.rng.next_f64() * 2.0 - 1.0) * data::RECOIL_JITTER;
        let j2 = (self.rng.next_f64() * 2.0 - 1.0) * data::RECOIL_JITTER;
        let (up, left) = (ip * k * pv * (1.0 + j1), iy * k * ph * (1.0 + j2));
        let (lo, hi) = if st == Stance::Prone {
            (data::PRONE_PITCH[0], data::PRONE_PITCH[1])
        } else {
            (-data::PITCH_LIMIT, data::PITCH_LIMIT)
        };
        self.pitch = (self.pitch + up * data::CLIMB).clamp(lo, hi);
        self.yaw = wrap(self.yaw + left * data::CLIMB);
        self.rec_v[1] += up;
        self.rec_v[0] += left;
    }

    /// A round fired by a weapon handled outside ([`Soldier::external_weapon`]): the recoil pattern's next step kicks
    /// the view. Returns the aim ray it left along (origin, direction), taken before the kick.
    pub fn external_shot(&mut self) -> ([f64; 3], [f64; 3]) {
        let (y, p) = self.aim_angles();
        let out = (self.eye(), dir_of(y, p));
        let n = self.gun.string;
        self.gun.string += 1;
        self.gun.since_shot = 0.0;
        let (st, prec) = (self.st(), self.precision());
        self.kick(n, st, prec);
        out
    }

    /// Everything a renderer or an arena session reads.
    pub fn view(&self) -> View {
        let ads_vis = self.ads_vis();
        let free = 1.0 - ads_vis;
        let eye = self.eye();
        let (aim_yaw, aim_pitch) = self.aim_angles();
        let cam_yaw = wrap(self.yaw + self.rec[0] + self.sway[0] * ads_vis + self.flinch[0] * free);
        let cam_pitch = self.pitch + self.rec[1] + self.sway[1] * ads_vis + (self.dip + self.flinch[1]) * free;
        View {
            tick: self.tick,
            pos: self.pos,
            vel: self.vel,
            on_ground: self.on_ground,
            yaw: self.yaw,
            pitch: self.pitch,
            stance: self.stance,
            stance_to: self.stance_to,
            stance_progress: self.stance_t,
            lean: self.lean,
            eye,
            cam_yaw,
            cam_pitch,
            cam_roll: -self.lean_roll() * self.lean,
            aim_yaw,
            aim_pitch,
            aim_dir: dir_of(aim_yaw, aim_pitch),
            ads: self.ads,
            precision: self.precision(),
            raise: self.raise,
            sprinting: self.sprinting,
            walking: self.walk_mode,
            vault: self.vault.map(|v| v.t / v.dur),
            hit: self.hit_volumes(eye),
            rounds: self.gun.rounds(),
            mode: self.gun.mode(),
            reload: self.gun.reloading.map(|r| r.t / r.plan.dur),
            hr: self.body.hr,
            breath_phase: self.body.breath_phase,
            breath_depth: self.body.breath_depth,
            breath_rate: self.body.breath_rate,
            holding_breath: self.body.holding,
            stamina: self.body.stamina(),
            exertion: self.body.exertion(),
            water: self.water,
            eye_h: self.eye_h, // soldier2
        }
    }

    /// Head, torso and legs as capsules where the body is (the lean moves the head and the torso: exposure is real for
    /// both sides, ARENA F5). Job 2's skeleton replaces them with volumes per bone.
    pub fn hit_volumes(&self, eye: [f64; 3]) -> [HitVolume; 3] {
        let [fx, fz] = self.fwd();
        let [rx, rz] = self.right();
        let p = self.pos;
        let head_c = [eye[0] - fx * 0.05, eye[1] + 0.03, eye[2] - fz * 0.05];
        let head = HitVolume { part: Part::Head, cap: Capsule { a: head_c, b: head_c, r: 0.12 } };
        let prone = (self.stance == Stance::Prone && !self.transitioning())
            || (self.stance_to == Stance::Prone && self.stance_t > 0.5);
        if prone {
            let side = self.lean_amount() * self.lean * 0.5;
            let at = |d: f64, h: f64| [p[0] + fx * d + rx * side, p[1] + h, p[2] + fz * d + rz * side];
            return [
                head,
                HitVolume { part: Part::Torso, cap: Capsule { a: at(0.45, 0.2), b: at(-0.15, 0.2), r: 0.17 } },
                HitVolume { part: Part::Legs, cap: Capsule { a: at(-0.15, 0.12), b: at(-0.95, 0.12), r: 0.12 } },
            ];
        }
        // upright: the lean is a rotation about the feet, so each point moves with its height
        let h = self.eye_h;
        let lean_d = self.lean_amount() * self.lean;
        let at = |y: f64| {
            let s = lean_d * (y / h.max(0.3));
            [p[0] + rx * s, p[1] + y, p[2] + rz * s]
        };
        let hip = h * 0.53;
        [
            head,
            HitVolume { part: Part::Torso, cap: Capsule { a: at(hip + 0.1), b: at(h * 0.84), r: 0.17 } },
            HitVolume { part: Part::Legs, cap: Capsule { a: at(0.12), b: at(hip), r: 0.14 } },
        ]
    }
}

//! What the player's jets ([`crate::jetplay`]: the HORNET, [`crate::tomcatplay`]: the TOMCAT) take from their host:
//! the keys as `keyDown(...)` answers ([`JetKeys`]), the hostile units, missiles and radar-warning threats the radar
//! and the RWR see, and the host itself ([`PlayWorld`]: main.js's `ctx` and `war` in one trait, a method exactly where
//! the JS calls one). Engine-free: the native program implements [`PlayWorld`] over its world, war and effects.

use crate::SurfVel;
use crate::airframe::{Airframe, Carrier, DECKOPS, Env, Mods, land_frame};
use crate::cmdisp::DropCm;
use crate::pilot::{Contact, PilotEnv, Point, Ship, Shot};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;

/// What `keyDown(...)` answers for each key combination the jet layers read (the DOM `code` names).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct JetKeys {
    /// `KeyD` / `ArrowRight`: stick right
    pub right: bool,
    /// `KeyA` / `ArrowLeft`
    pub left: bool,
    /// `KeyS` / `ArrowDown`: stick aft
    pub back: bool,
    /// `KeyW` / `ArrowUp`
    pub fwd: bool,
    /// `KeyE`: right rudder
    pub rud_r: bool,
    /// `KeyQ`
    pub rud_l: bool,
    /// `ShiftLeft` / `ShiftRight` / `Space` / `PageUp` / `NumpadAdd`: throttle up
    pub thr_up: bool,
    /// `ControlLeft` / `KeyZ` / `PageDown` / `NumpadSubtract`: throttle down
    pub thr_dn: bool,
    /// `ShiftLeft` / `ShiftRight` / `Space` (the TOMCAT's RIO: speed up)
    pub spd_up: bool,
    /// `ControlLeft` / `KeyZ` (the RIO: slow down)
    pub spd_dn: bool,
    /// `Period`: wheel brakes
    pub wheelbrake: bool,
    /// `Backspace`: eject (held a second)
    pub eject: bool,
    /// `Equal`: wing sweep forward (TOMCAT)
    pub sweep_fwd: bool,
    /// `Minus`: wing sweep aft (TOMCAT)
    pub sweep_aft: bool,
    /// `Quote`: nose-up trim (TOMCAT)
    pub trim_up: bool,
    /// `Semicolon`: nose-down trim (TOMCAT)
    pub trim_dn: bool,
}

impl JetKeys {
    /// The combinations from a set of held key codes (what the JS's `keyDown(...codes)` answers).
    pub fn from_codes(held: &[&str]) -> JetKeys {
        let k = |codes: &[&str]| codes.iter().any(|c| held.contains(c));
        JetKeys {
            right: k(&["KeyD", "ArrowRight"]),
            left: k(&["KeyA", "ArrowLeft"]),
            back: k(&["KeyS", "ArrowDown"]),
            fwd: k(&["KeyW", "ArrowUp"]),
            rud_r: k(&["KeyE"]),
            rud_l: k(&["KeyQ"]),
            thr_up: k(&["ShiftLeft", "ShiftRight", "Space", "PageUp", "NumpadAdd"]),
            thr_dn: k(&["ControlLeft", "KeyZ", "PageDown", "NumpadSubtract"]),
            spd_up: k(&["ShiftLeft", "ShiftRight", "Space"]),
            spd_dn: k(&["ControlLeft", "KeyZ"]),
            wheelbrake: k(&["Period"]),
            eject: k(&["Backspace"]),
            sweep_fwd: k(&["Equal"]),
            sweep_aft: k(&["Minus"]),
            trim_up: k(&["Quote"]),
            trim_dn: k(&["Semicolon"]),
        }
    }
}

/// A unit of the war as the radar and the RWR read it (`war.units[i]`). `id` stands for the JS object's identity.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayUnit {
    pub id: u64,
    pub side: i32,
    pub dead: bool,
    pub dying: bool,
    pub gone: bool,
    /// `u.sinking !== undefined`
    pub sinking: bool,
    pub p: Vector3,
    /// `u.v` (absent for some units)
    pub v: Option<Vector3>,
    /// `!!u.dims`: a ship
    pub dims: bool,
    /// `u.type`
    pub kind: String,
    pub name: Option<String>,
    /// `u.ai && u.ai.tgt && u.ai.tgt.player`: it has the player locked
    pub ai_tgt_player: bool,
}

/// A projectile of the war (`war.proj[i]`) as the TOMCAT's RWR reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayProj {
    /// `b.kind === 'aam'`
    pub aam: bool,
    pub side: i32,
    pub p: Vector3,
    pub v: Vector3,
}

/// One threat of the ground air defence's radar-warning picture (cm.js `RWR.threats[i]`).
#[derive(Clone, Debug, PartialEq)]
pub struct RwrThreat {
    pub brg: f64,
    pub d: f64,
    pub kind: String,
    pub locked: bool,
}

/// The host: main.js's `ctx` and `war` as the jet layers call them. The pure world queries take `&self`; everything
/// that answers once per call (the dice, the fleet's fuel, the catapult) or records something takes `&mut self`.
pub trait PlayWorld {
    /// `ctx.groundY(x, z)` (land, sea floor at the surface, or the carrier's deck)
    fn ground_y(&self, x: f64, z: f64) -> f64;
    /// `ctx.waterAt(x, z)`
    fn water_at(&self, x: f64, z: f64) -> bool;
    /// `war.surfVel(x, z)`: the moving deck under (x, z)
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel>;
    /// `env.carrier()` (from `war.carrier`, `CARRIER.DECK`, `war.deckAt`): `None` without a carrier or while it sinks
    fn carrier(&self) -> Option<Carrier<'_>>;
    /// `!!ctx.onCarrier(x, z)`
    fn on_carrier(&self, x: f64, z: f64) -> bool;
    /// `war.units`
    fn units(&self) -> &[PlayUnit];
    /// `war.proj`
    fn proj(&self) -> &[PlayProj] {
        &[]
    }
    /// cm.js `RWR.t` and `RWR.threats`: the ground air defence's radar-warning picture
    fn rwr(&self) -> (f64, &[RwrThreat]) {
        (0.0, &[])
    }
    /// `Math.random()`
    fn rnd(&mut self) -> f64;
    /// `ctx.catClear()`
    fn cat_clear(&mut self) -> bool;
    /// `ctx.takeFuel(units)`: what the fleet's stores give (a full tank is 100 units)
    fn take_fuel(&mut self, units: f64) -> f64;
    /// `ctx.deckSpot(A, env, who)`: deck operations put the jet on the cat ('cat'), in the queue or bump it; `None`
    /// when the host has none (the JS's `ctx.deckSpot` undefined: the jet attaches to the cat itself)
    fn deck_spot(&mut self, _a: &mut Airframe, _who: &str) -> Option<String> {
        None
    }
    /// `ctx.deckStatus(A)`
    fn deck_status(&mut self, _a: &Airframe) -> String {
        String::new()
    }
    /// `say(text, seconds)`
    fn say(&mut self, text: &str, secs: f64);
    /// `feed(text, kind)`
    fn feed(&mut self, text: &str, kind: &str);
    /// The effects (`fx`): `kind` is 'explode' [x, y, z, size, fire, debris, color, crater], 'flash' [x, y, z, s],
    /// 'trail' [x, y, z, s], 'add.spawn' / 'mix.spawn' (the particle pools' 16 numbers, as the JS passes them).
    fn fx(&mut self, kind: &str, args: &[f64]);
    /// `war.fireMissile(p, v, target)` (`target`: a unit id)
    fn fire_missile(&mut self, p: Vector3, v: Vector3, tgt: Option<u64>);
    /// `war.fireJetGun(p, v)`
    fn fire_jet_gun(&mut self, p: Vector3, v: Vector3);
    /// `war.dropBomb(p, v)`: returns the bomb's id
    fn drop_bomb(&mut self, p: Vector3, v: Vector3) -> u64;
    /// cm.js `dropFlare` / `dropChaff`
    fn drop_cm(&mut self, d: DropCm);
    /// `ctx.addScore(n)`
    fn add_score(&mut self, n: f64);
    /// `ctx.onLost(why, ejected)`
    fn on_lost(&mut self, why: &str, ejected: bool);
    /// `ctx.onEject()`
    fn on_eject(&mut self);
    /// `ctx.toggleView()`
    fn toggle_view(&mut self);
    /// `sfx.betty(msg, every)`: the voice alert system (sound: the default does nothing)
    fn voice(&mut self, _msg: &str, _every: f64) {}
    /// The TOMCAT model's wingtip (side -1 / 1) in the world as the effects read it: `model.wingTipLocal(side)`
    /// through the model group's world matrix (the pose the last render gave it). The model's, not the layer's.
    fn wing_tip_world(&mut self, _side: f64) -> Vector3 {
        Vector3::ZERO
    }
    /// `ctx.selectedIsland()`: the island picked on the map (its name and pad), the HUD's waypoint; read by
    /// `hudState` only.
    fn selected_island(&self) -> Option<Island> {
        None
    }
    /// The unit with id `id` as it is now. The JS layers hold the unit object itself (`P.tgt.u`, `P.seek.u`) and read
    /// its live `p` / `v` when the HUD is drawn, after the war's update moved it, and still after the war removed it
    /// from `war.units`: a host that removes units must keep answering for the one the layer still holds.
    fn unit(&self, id: u64) -> Option<&PlayUnit> {
        self.units().iter().find(|u| u.id == id)
    }
}

// ------------------------------------------------------------------------------------------------ the HUD's data
/// `ctx.selectedIsland()`: `{ name, pad: { x, z } }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Island {
    pub name: String,
    pub x: f64,
    pub z: f64,
}

/// `carrierInfo()`'s ICLS needles (degrees off: `gs` + above the glide slope, `loc` + right of the centreline).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Icls {
    pub gs: f64,
    pub loc: f64,
}

/// `carrierInfo()`: TACAN and ICLS for the HUD / HSI / HSD / VDI: the aim point on the angled deck (`pos`), its slant
/// range (`dist`), its bearing from north (`brg`), the ICLS needles inside 20 .. 3000 m on the approach and within
/// 0.4 R of the centreline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarrierInfo {
    pub pos: Vector3,
    pub dist: f64,
    pub brg: f64,
    pub icls: Option<Icls>,
}

/// `st.seeker`: the Sidewinder seeker's look direction (world, unit length) and whether it has locked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudSeeker {
    pub dir: Vector3,
    pub locked: bool,
}

/// `st.wpt`: the selected island's bearing (from north) and ground range.
#[derive(Clone, Debug, PartialEq)]
pub struct Wpt {
    pub name: String,
    pub brg: f64,
    pub dist: f64,
}

/// jetplay.js / tomcatplay.js `carrierInfo()` for an aircraft at `ap` whose hook tip is `hook_z` aft of its
/// reference (`HOOK_TIP[2]`) and whose glide slope is flown `eye` m above the deck (2.3 the HORNET, 2.4 the TOMCAT):
/// `landFrame(env.carrier(), _lfI)` with airframe.js's `DECKOPS` (the host's carrier carries no `landAng`).
pub fn carrier_info(w: &dyn PlayWorld, ap: Vector3, hook_z: f64, eye: f64) -> Option<CarrierInfo> {
    let c = land_frame(w.carrier()?, &DECKOPS);
    let co = m::cos(c.yaw);
    let si = m::sin(c.yaw);
    let aim_z = 41.0 - hook_z;
    let pos = Vector3::new(c.x + DECKOPS.land_x * co + aim_z * si, c.deck, c.z - DECKOPS.land_x * si + aim_z * co);
    let dx = pos.x - ap.x;
    let dz = pos.z - ap.z;
    let dist = m::hypot3(dx, dz, pos.y - ap.y);
    let lx = (ap.x - c.x) * co - (ap.z - c.z) * si;
    let lz = (ap.x - c.x) * si + (ap.z - c.z) * co;
    let r = lz - aim_z;
    let icls = if r > 20.0 && r < 3000.0 && (lx - DECKOPS.land_x).abs() < r * 0.4 {
        Some(Icls { gs: deg(m::atan2(ap.y - c.deck - eye, r)) - 3.5, loc: deg(m::atan2(lx - DECKOPS.land_x, r)) })
    } else {
        None
    };
    Some(CarrierInfo { pos, dist, brg: m::atan2(dx, -dz), icls })
}

/// `st.wpt` of both jets' `hudState`: `ctx.selectedIsland()` seen from `ap`.
pub fn wpt(w: &dyn PlayWorld, ap: Vector3) -> Option<Wpt> {
    let i = w.selected_island()?;
    Some(Wpt { brg: m::atan2(i.x - ap.x, -(i.z - ap.z)), dist: m::hypot2(i.x - ap.x, i.z - ap.z), name: i.name })
}

/// The gun pipper of both jets (`gunPipper()`): the rounds fired now from the muzzle `p0` along the nose `f` at
/// 520 m/s plus the jet's velocity `vel`, where they are after flying `R` (the target's range inside 1200 m, else
/// 450 m), dropped by the game's 9 m/s^2 (`4.5 t^2`), less the target's own motion over that time (`lead`, the
/// target's velocity, when it has a range inside 1200 m and a velocity).
pub(crate) fn gun_pipper(
    p0: Vector3,
    f: Vector3,
    vel: Vector3,
    tgt_range: Option<f64>,
    lead: Option<Vector3>,
) -> Vector3 {
    let near = tgt_range.filter(|&r| r < 1200.0);
    let r = near.unwrap_or(450.0);
    let v = f.multiply_scalar(520.0).add(vel);
    let t = r / v.length();
    let mut out = p0.add_scaled_vector(v, t);
    out.y -= 4.5 * t * t;
    if near.is_some()
        && let Some(uv) = lead
    {
        out = out.add_scaled_vector(uv, -t);
    }
    out
}

/// (scale1) [`gun_pipper`] on the rounds' profile: `Source` is the JS's; `Real` flies the M56 (1,030 m/s
/// with the aircraft's velocity, drag, standard gravity) out to the same range along the gun line.
pub(crate) fn gun_pipper_on(
    scale: crate::rounds::Scale,
    p0: Vector3,
    f: Vector3,
    vel: Vector3,
    tgt_range: Option<f64>,
    lead: Option<Vector3>,
) -> Vector3 {
    if !scale.real() {
        return gun_pipper(p0, f, vel, tgt_range, lead);
    }
    let near = tgt_range.filter(|&r| r < 1200.0);
    let r = near.unwrap_or(450.0);
    let s = crate::rounds::spec(crate::rounds::Ball::M56);
    let Some((mut out, t)) = crate::rounds::impact_at(s, p0, f, vel, r) else {
        return gun_pipper(p0, f, vel, tgt_range, lead);
    };
    if near.is_some()
        && let Some(uv) = lead
    {
        out = out.add_scaled_vector(uv, -t);
    }
    out
}

/// The jet's `env` (`{ groundY, water, surfVel, carrier, mods }`) over the host.
pub(crate) fn with_env<R>(w: &dyn PlayWorld, mods: Option<Mods>, f: impl FnOnce(&Env) -> R) -> R {
    let gy = |x: f64, z: f64| w.ground_y(x, z);
    let wa = |x: f64, z: f64| w.water_at(x, z);
    let sv = |x: f64, z: f64| w.surf_vel(x, z);
    let car = || w.carrier();
    f(&Env { ground_y: &gy, water: Some(&wa), surf_vel: Some(&sv), carrier: Some(&car), mods })
}

/// `rnd(a, b)` of the jet layers: `b === undefined ? Math.random() * a : a + Math.random() * (b - a)`.
#[inline]
pub(crate) fn rnd2(w: &mut dyn PlayWorld, a: f64, b: f64) -> f64 {
    a + w.rnd() * (b - a)
}

/// `deg(r)`: `r * 180 / Math.PI`.
#[inline]
pub(crate) fn deg(r: f64) -> f64 {
    r * 180.0 / std::f64::consts::PI
}

/// `String(n).padStart(w, '0')` for the radar's altitude and track labels.
pub(crate) fn pad0(n: f64, w: usize) -> String {
    let s = ngc_core::jsutil::js_num_str(n);
    if s.chars().count() >= w { s } else { format!("{}{s}", "0".repeat(w - s.chars().count())) }
}

/// `Object.assign(_wenv, env, aiEnv)` for `P.wingman`: the AI pilot's world (`ai`: the war's wingman env) with the
/// jet's damage model as the airframe's `env.mods`. The host's `ai.with_air` gives the airframe the ground, water,
/// moving deck and carrier the jet flies over; only `mods` is the layer's.
pub struct WingEnv<'a> {
    pub ai: &'a mut dyn PilotEnv,
    pub mods: Mods,
}
impl PilotEnv for WingEnv<'_> {
    fn with_air(&self, f: &mut dyn FnMut(&Env)) {
        let mods = self.mods.clone();
        self.ai.with_air(&mut |env| {
            let e = Env {
                ground_y: env.ground_y,
                water: env.water,
                surf_vel: env.surf_vel,
                carrier: env.carrier,
                mods: Some(mods.clone()),
            };
            f(&e)
        });
    }
    fn has_terrain(&self) -> bool {
        self.ai.has_terrain()
    }
    fn terrain(&self, x: f64, z: f64) -> f64 {
        self.ai.terrain(x, z)
    }
    fn foes(&self, side: i32) -> Option<Vec<Contact>> {
        self.ai.foes(side)
    }
    fn missiles(&self, side: i32) -> Option<Vec<Contact>> {
        self.ai.missiles(side)
    }
    fn contact(&self, id: usize) -> Contact {
        self.ai.contact(id)
    }
    fn in_flight(&self, tgt: usize) -> Option<f64> {
        self.ai.in_flight(tgt)
    }
    fn can_fire(&self) -> bool {
        self.ai.can_fire()
    }
    fn fire(&mut self, kind: &'static str, a: &Airframe, store: Option<usize>, tgt: usize, w: Shot) {
        self.ai.fire(kind, a, store, tgt, w)
    }
    fn carrier(&self) -> Option<Ship> {
        self.ai.carrier()
    }
    fn anchor(&self) -> Option<Point> {
        self.ai.anchor()
    }
    fn has_want_deck(&self) -> bool {
        self.ai.has_want_deck()
    }
    fn want_deck(&mut self) {
        self.ai.want_deck()
    }
    fn deck_clear(&self) -> String {
        self.ai.deck_clear()
    }
}

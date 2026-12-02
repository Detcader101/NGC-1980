//! units/defence/brain.js: how the air-defence units behave. search -> track -> fire -> (pause / reload / cool):
//! the radar picks the nearest foe it can SEE (terrain line of sight), the turret slews at capped rates and a lock
//! builds over `lock` s, then guns lead the target (tracer close in, airburst rounds further out), missiles fly at a
//! capped turn rate while the launcher still sees the target, the LANCE charges, burns after a dwell and cools.
//! Countermeasures ([`super::cm`]) decoy missiles, jam radars and block sight.
//!
//! The model's moving parts are a `three::Graph` per unit (the host's parent: a ship's hull or the islands' group;
//! the model's root; the translation chain to the yaw node; on to the pitch node), so every world position and
//! direction is formed as three forms it. The meshes, sounds, beams, flames and particles are the renderer's and the
//! program's: what of them the simulation reads (the bench's tells: radar, barrels, lamp, cell covers, beam, radiator
//! colour) is kept as state, and every die they draw is drawn here in the JS order.
//!
//! The SA-2 battery's own logic (sam_sa2.js: `seatSite`, `samReady`, `samLaunch`, `samAnimate`) is [`super::sa2`].

use ngc_core::jsmath::{acos, asin, atan2, cos, hypot3, max, min, sin};
use ngc_core::three::{Euler, Graph, ObjId, Order, Quaternion, Vector3};

use super::cm::{self, Cm, FxEnv};
use super::rig::{Rig, rig};
use super::sa2::Site;
use super::samfx::SamVis;
use super::tune::{self, Def, def};
use crate::dice::{Dice, rnd, rnd2};
use crate::orders::ang_diff;

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}

/// `keyOf(f)`: the player, the flying ALBATROSS's aim point (a proxy with no hp), or a unit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoeKey {
    Player,
    Sky,
    Unit(u64),
}

/// A foe handed to `update` (`{ p, v, player?, vis?, hp?, r?, dead?, dying?, gone? }`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foe {
    pub key: FoeKey,
    pub p: Vector3,
    pub v: Vector3,
    /// `f.hp` (`None`: the proxies).
    pub hp: Option<f64>,
    pub r: Option<f64>,
    /// `f.vis`: how visible (the player: `pl.detect`).
    pub vis: Option<f64>,
    pub dead: bool,
    pub dying: bool,
    pub gone: bool,
}

impl Foe {
    pub fn is_player(&self) -> bool {
        self.key == FoeKey::Player
    }
}

/// `env.player()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerView {
    pub pos: Vector3,
    pub vel: Vector3,
    pub alive: bool,
    pub in_cave: bool,
    pub hit_r: Option<f64>,
}

impl PlayerView {
    /// `pl.hitR || 2.6`.
    pub fn hit_r(&self) -> f64 {
        match self.hit_r {
            Some(r) if r != 0.0 && !r.is_nan() => r,
            _ => 2.6,
        }
    }
}

/// What `env.hitTest` found (`env.damage` takes it back).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Foe(FoeKey),
    /// anything else the host can hit (a structure, a ship's gun), by the host's own handle
    Other(u64),
}

/// The host (war.js, or the dev sandbox): `createDefence(env)`.
pub trait DefenceEnv {
    /// `env.time()`.
    fn time(&self) -> f64;
    /// `env.terrainH(x, z)` (raw: under 0 is sea).
    fn terrain_h(&self, x: f64, z: f64) -> f64;
    /// `env.player ? env.player() : null`.
    fn player(&self) -> Option<PlayerView>;
    /// `env.shoot(kind, side, x, y, z, vx, vy, vz, life)`.
    #[allow(clippy::too_many_arguments)]
    fn shoot(&mut self, kind: &str, side: u8, x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, life: f64);
    /// (scale1, `Scale::Real`) A round on real ballistics (the war tags it: `War::shoot_ball`). Default: [`shoot`]
    /// with the ball's lifetime.
    ///
    /// [`shoot`]: DefenceEnv::shoot
    fn shoot_ball(&mut self, kind: &str, side: u8, p: Vector3, v: Vector3, ball: ngc_air::rounds::Ball) {
        self.shoot(kind, side, p.x, p.y, p.z, v.x, v.y, v.z, ngc_air::rounds::life(ball));
    }
    /// `env.damage(target, dmg, side)`.
    fn damage(&mut self, t: Hit, dmg: f64, side: u8);
    /// (sim5, the kill table) What the next [`damage`] is from (`"sam"`, `"laser"`): the host may name it to the war
    /// ([`crate::war::War::cause`]). Default: nothing. No result reads it.
    ///
    /// [`damage`]: DefenceEnv::damage
    fn set_cause(&mut self, _cause: &'static str) {}
    /// `env.hurtPlayer(amount, why)` (absent: nothing).
    fn hurt_player(&mut self, a: f64, why: &str);
    /// Whether the host has `env.hitTest`.
    fn has_hit_test(&self) -> bool;
    /// `env.hitTest(x, y, z, side, rad)`.
    fn hit_test(&mut self, x: f64, y: f64, z: f64, side: u8, rad: f64) -> Option<Hit>;
    /// `env.feed(text, kind)`.
    fn feed(&mut self, _text: &str, _kind: &str) {}
    /// `env.fx`: whether there are effects (their dice are drawn) and their wind.
    fn fx(&self) -> Option<FxEnv>;
    /// `env.allow(side, key)` (`None`: no tech gate).
    fn allow(&self, _side: u8, _key: &str) -> Option<bool> {
        None
    }
    /// The live position and velocity of what a missile is guided at (`m.tp`, `m.tv` are the foe's own vectors);
    /// `None`: gone from the host (the JS's object keeps its last values).
    fn track(&self, key: FoeKey) -> Option<(Vector3, Vector3)>;
    /// Whether a unit a missile is after is dead, dying or gone (`None`: the host no longer has it).
    fn down(&self, key: FoeKey) -> Option<bool>;
    /// `smokeAlong(a, dir, L)`: the summed opacity of the effects' smoke puffs along a ray and where it gets thick
    /// (the renderer's particle pool; none: 0 and L, as SIM MODE's).
    fn smoke_along(&self, _a: Vector3, _dir: Vector3, l: f64) -> (f64, f64) {
        (0.0, l)
    }
}

/// `D.mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Search,
    Track,
    Cool,
}

/// `B.st`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeamSt {
    Idle,
    Charge,
    On,
    Cool,
}

/// `D.beam` (`makeBeam()`): the LANCE's state and what of its look the bench reads.
#[derive(Clone, Debug, PartialEq)]
pub struct BeamState {
    pub st: BeamSt,
    pub t: f64,
    pub dwell: f64,
    pub dmg_acc: f64,
    pub end: Vector3,
    pub len: f64,
    /// `''`, `'ground'`, `'smoke'`, `'target'`
    pub blocked: &'static str,
    pub smoke: Option<f64>,
    pub line_visible: bool,
    pub g_visible: bool,
    pub spot_visible: bool,
}

impl BeamState {
    pub fn new() -> BeamState {
        BeamState {
            st: BeamSt::Idle,
            t: 0.0,
            dwell: 0.0,
            dmg_acc: 0.0,
            end: Vector3::default(),
            len: 0.0,
            blocked: "",
            smoke: None,
            line_visible: false,
            g_visible: false,
            spot_visible: false,
        }
    }
}

impl Default for BeamState {
    fn default() -> Self {
        Self::new()
    }
}

/// A muzzle flash's look (`ud.flashes[i]`): shown, its roll, its size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flash {
    pub visible: bool,
    pub rz: f64,
    pub scale: f64,
}

/// `o.def` with the parts of `o` and its model the brain moves.
#[derive(Clone, Debug)]
pub struct DefUnit {
    /// The host's id for the object (an island structure, a ship's gun mount).
    pub id: u64,
    pub ty: &'static str,
    pub t: &'static Def,
    pub rig: &'static Rig,
    pub side: u8,
    /// `o.dead`, `!o.mesh.parent` (the host's), `o.ship.sinking !== undefined`.
    pub dead: bool,
    pub attached: bool,
    pub on_ship: bool,
    pub ship_sinking: bool,
    /// the transform tree: [the host's parent] -> root -> ... -> yaw -> ... -> pitch
    pub g: Graph,
    pub parent: ObjId,
    pub root: ObjId,
    pub yaw_node: ObjId,
    pub pitch_node: ObjId,
    // ---- D
    pub mode: Mode,
    pub has_tgt: bool,
    pub key: Option<FoeKey>,
    pub lock_t: f64,
    pub scan_t: f64,
    pub los_t: f64,
    pub los: bool,
    pub lost_t: f64,
    pub d: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub burst_t: f64,
    pub pause_t: f64,
    pub round_t: f64,
    pub flak_t: f64,
    pub msl_cd: f64,
    pub salvo: f64,
    pub salvo_t: f64,
    pub cell: u64,
    pub spin: f64,
    pub spin_was: f64,
    pub radar_a: f64,
    pub blink: f64,
    pub flash_t: f64,
    pub heat: f64,
    pub beam: Option<BeamState>,
    pub last_upd: Option<f64>,
    pub los_was: Option<bool>,
    pub jam_t: Option<f64>,
    pub dwell: Option<f64>,
    pub aim: Option<Vector3>,
    pub wy: Option<f64>,
    pub wp: Option<f64>,
    pub err: Option<f64>,
    pub cells_spent: Option<f64>,
    pub salvo_wait: Option<f64>,
    pub sr_t: Option<f64>,
    pub sr_see: Option<bool>,
    // ---- the model's moving parts (the tells)
    pub radar_ry: f64,
    pub dish_rx: f64,
    pub dish_rz: f64,
    pub spin_rz: Vec<f64>,
    pub flashes: Vec<Flash>,
    pub lamp_visible: bool,
    pub covers: Vec<bool>,
    /// the LANCE's seam glow and radiator colours (linear RGB)
    pub glow: [f64; 3],
    pub fin: [f64; 3],
    /// the SA-2 battery's launchers and loader
    pub site: Option<Site>,
}

/// Where the brain's tracks point a missile (`m.tp`): a foe's own position vector, or a decoy (`m.decoy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    Foe(FoeKey),
    Flare(u64),
    Chaff(u64),
}

/// A missile in flight (`missiles` entries).
#[derive(Clone, Debug, PartialEq)]
pub struct Missile {
    pub p: Vector3,
    pub dir: Vector3,
    pub spd: f64,
    pub age: f64,
    /// `m.M`: the launcher type's missile (`DEF[type].msl`).
    pub ty: &'static str,
    pub side: u8,
    /// `m.launcher`: the launching unit's id.
    pub launcher: u64,
    pub key: Option<FoeKey>,
    /// `m.tgt`: the unit it is after (`None`: the player, a proxy, a decoy).
    pub tgt: Option<FoeKey>,
    pub player: bool,
    pub track: Track,
    /// `m.tp`, `m.tv` as last read (the live vectors; a decoy's `tv` is a fixed copy).
    pub tp: Vector3,
    pub tv: Vector3,
    pub guided: bool,
    pub los_t: f64,
    pub smoke_t: f64,
    pub decoy: bool,
    /// `m.cmTried`: the decoys that had their roll.
    pub tried: Vec<u64>,
    /// `m.vis` (samfx.js), else the generic mesh with its flame (`fl.visible`).
    pub vis: Option<SamVis>,
    pub flame_visible: bool,
}

impl Missile {
    pub fn m(&self) -> &'static tune::Msl {
        def(self.ty).msl.as_ref().unwrap()
    }
}

/// An island as `pick` reads it: its name, its kind, and its structures as (kind, dead, a LANCE).
pub type IslandGuns<'a> = (&'a str, &'a str, &'a [(String, bool, bool)]);

/// `createDefence(env)`'s state.
#[derive(Clone, Debug, Default)]
pub struct Defence {
    /// `units` (a Set: insertion order; a unit leaves when its mesh is taken off the scene)
    pub units: Vec<DefUnit>,
    pub missiles: Vec<Missile>,
    /// spent visuals still dropping a booster
    pub fading: Vec<SamVis>,
    /// units gone from `units` that a missile still names as its launcher
    pub detached: Vec<DefUnit>,
    pub cm: Cm,
    pub warn_mode: f64,
    pub warn_p: f64,
    pub laser_st: f64,
    pub laser_p: f64,
    pub laser_k: f64,
    pub launch_feed_t: f64,
    pub decoy_feed_t: f64,
    /// (scale1, a native option) The rounds' profile the units are built with ([`super::realdef::def_on`]): on `Scale::Real`
    /// the VADS fires the M56 on real ballistics and lays its gun by the round's own fire-control solution.
    pub scale: ngc_air::rounds::Scale,
}

/// The rig and graph of a new unit of `ty` under a parent at `parent_p` / `parent_q`, its root at `root_p` /
/// `root_q`.
pub fn build_graph(ty: &str, parent_p: Vector3, parent_q: Quaternion) -> (Graph, ObjId, ObjId, ObjId, ObjId) {
    let r = rig(ty);
    let mut g = Graph::new();
    let parent = g.create();
    g[parent].position = parent_p;
    g[parent].set_quaternion(parent_q);
    let root = g.create();
    g.add(parent, root);
    let mut at = root;
    for p in r.to_yaw {
        let n = g.create();
        g[n].position = Vector3::new(p[0], p[1], p[2]);
        g.add(at, n);
        at = n;
    }
    let yaw = at;
    for p in r.to_pitch {
        let n = g.create();
        g[n].position = Vector3::new(p[0], p[1], p[2]);
        g.add(at, n);
        at = n;
    }
    (g, parent, root, yaw, at)
}

impl DefUnit {
    /// A unit of `ty` as `attach` leaves it before the dice (the model at rest).
    pub fn new(id: u64, ty: &'static str, side: u8) -> DefUnit {
        let t = def(ty);
        let r = rig(ty);
        let (mut g, parent, root, yaw_node, pitch_node) = build_graph(ty, Vector3::default(), Quaternion::default());
        let site = if ty == "sa2" {
            let fan_root = g[yaw_node].parent().expect("the FAN SONG trailer");
            Some(Site::build(&mut g, root, fan_root))
        } else {
            None
        };
        DefUnit {
            id,
            ty: t.key,
            t,
            rig: r,
            side,
            dead: false,
            attached: true,
            on_ship: false,
            ship_sinking: false,
            g,
            parent,
            root,
            yaw_node,
            pitch_node,
            mode: Mode::Search,
            has_tgt: false,
            key: None,
            lock_t: 0.0,
            scan_t: 0.0,
            los_t: 0.0,
            los: false,
            lost_t: 0.0,
            d: 1e9,
            yaw: 0.0,
            pitch: 0.15,
            burst_t: 0.0,
            pause_t: 0.0,
            round_t: 0.0,
            flak_t: 0.0,
            msl_cd: 0.0,
            salvo: 0.0,
            salvo_t: 0.0,
            cell: 0,
            spin: 0.0,
            spin_was: 0.0,
            radar_a: 0.0,
            blink: 0.0,
            flash_t: 0.0,
            heat: 0.0,
            beam: t.beam.map(|_| BeamState::new()),
            last_upd: None,
            los_was: None,
            jam_t: None,
            dwell: None,
            aim: None,
            wy: None,
            wp: None,
            err: None,
            cells_spent: None,
            salvo_wait: None,
            sr_t: None,
            sr_see: None,
            radar_ry: 0.0,
            dish_rx: 0.0,
            dish_rz: 0.0,
            spin_rz: vec![0.0; r.spin],
            flashes: vec![Flash { visible: false, rz: 0.0, scale: 1.0 }; r.flashes],
            lamp_visible: true,
            covers: vec![true; r.cells.len()],
            glow: [0.0; 3],
            fin: [0.0; 3],
            site,
        }
    }

    /// The pitch node's world position (`eyeOf(o)`).
    pub fn eye(&mut self) -> Vector3 {
        self.g.get_world_position(self.pitch_node)
    }
    /// `toTurret(o, dir, D)`: a world direction as the turret's local yaw and pitch.
    fn turret_angles(&mut self, dir: Vector3) -> (f64, f64) {
        let yp = self.g[self.yaw_node].parent().expect("the yaw node's parent");
        let q = self.g.get_world_quaternion(yp).invert();
        let e = dir.apply_quaternion(q);
        (atan2(-e.x, -e.z), asin(clamp(e.y, -1.0, 1.0)))
    }
    /// `barrelDir(o)`: where the barrel points in the world.
    pub fn barrel_dir(&mut self) -> Vector3 {
        let q = self.g.get_world_quaternion(self.pitch_node);
        Vector3::new(0.0, 0.0, -1.0).apply_quaternion(q)
    }
    /// `ud.yaw.rotation.y = a` (its x and z stay as the model has them: 0).
    pub fn set_yaw_node(&mut self, a: f64) {
        let e = self.g[self.yaw_node].rotation();
        self.g[self.yaw_node].set_rotation(Euler::new(e.x, a, e.z, e.order));
    }
    /// `ud.pitch.rotation.x = a`.
    pub fn set_pitch_node(&mut self, a: f64) {
        let e = self.g[self.pitch_node].rotation();
        self.g[self.pitch_node].set_rotation(Euler::new(a, e.y, e.z, e.order));
    }
    /// `ud.pitch.localToWorld(v)`.
    pub fn pitch_to_world(&mut self, v: [f64; 3]) -> Vector3 {
        self.g.local_to_world(self.pitch_node, Vector3::new(v[0], v[1], v[2]))
    }
    /// The parent's pose (a ship's hull, as placeShip sets it).
    pub fn set_parent(&mut self, p: Vector3, q: Quaternion) {
        self.g[self.parent].position = p;
        self.g[self.parent].set_quaternion(q);
    }
    /// The root's local pose.
    pub fn set_root(&mut self, p: Vector3, q: Quaternion) {
        self.g[self.root].position = p;
        self.g[self.root].set_quaternion(q);
    }
    pub fn lock_full(&self) -> f64 {
        self.t.lock + self.t.msl.map_or(0.0, |m| m.lock_extra)
    }
}

impl Defence {
    pub fn new() -> Defence {
        Defence { launch_feed_t: -99.0, decoy_feed_t: -99.0, ..Default::default() }
    }

    pub fn unit(&self, id: u64) -> Option<&DefUnit> {
        self.units.iter().find(|u| u.id == id)
    }
    pub fn unit_mut(&mut self, id: u64) -> Option<&mut DefUnit> {
        self.units.iter_mut().find(|u| u.id == id)
    }

    /// `pick(side, I, initial)`: which unit goes where. `isl`: the island's name, kind and its structures as
    /// `(kind, dead, lance)` (`None`: no island).
    pub fn pick(env: &dyn DefenceEnv, side: u8, isl: Option<IslandGuns<'_>>, initial: bool) -> &'static str {
        if side == 1 {
            return if initial { "shilka" } else { "vads" };
        }
        let Some((name, kind, structs)) = isl else { return "talon" };
        let lances = structs.iter().filter(|s| !s.1 && s.2).count();
        let want = if name == "IRONHOLD" {
            2
        } else if kind == "hq" || kind == "fortress" {
            1
        } else {
            0
        };
        let guns = structs.iter().filter(|s| s.0 == "aa" && !s.1).count();
        if lances < want && guns % 2 == 0 && (initial || env.allow(side, "lance").unwrap_or(true)) {
            "lance"
        } else {
            "talon"
        }
    }

    /// `attach(o, { terrain })`: a unit's state, its dice (search phase, flak and missile timers, radar angle) and,
    /// for an island unit with a terrain, `seat` (two more dice on an island with a pad). `pad`: the island's pad
    /// (x, z); `at`: the structure's x, z. Returns the unit's (hp, r, h).
    #[allow(clippy::too_many_arguments)]
    pub fn attach(
        &mut self,
        env: &dyn DefenceEnv,
        mut u: DefUnit,
        ship: bool,
        terrain: bool,
        at: (f64, f64),
        pad: Option<(f64, f64)>,
        d: &mut dyn Dice,
    ) -> (f64, f64, f64) {
        if self.scale.real() {
            u.t = super::realdef::def_on(self.scale, u.ty);
        }
        let t = u.t;
        u.scan_t = rnd(d, t.scan, None);
        u.flak_t = rnd(d, 0.5, None);
        u.msl_cd = rnd2(d, 1.0, 3.0);
        u.radar_a = rnd(d, 6.28, None);
        u.on_ship = ship;
        if !ship && terrain {
            if u.site.is_some() {
                // (ngc/look-sams) a battery seats each vehicle
                super::sa2::seat_site(&mut u, &|x, z| env.terrain_h(x, z));
            } else {
                Self::seat(env, &mut u, at, pad, d);
            }
        }
        let r = (t.hp, t.r, t.h);
        self.units.push(u);
        r
    }

    /// `seat(o)`: parked along the ring of gun slots, tilted to the slope.
    fn seat(env: &dyn DefenceEnv, u: &mut DefUnit, at: (f64, f64), pad: Option<(f64, f64)>, d: &mut dyn Dice) {
        let (x, z) = at;
        let pi = std::f64::consts::PI;
        let yaw = match pad {
            Some((px, pz)) => {
                let s = if d.random() < 0.5 { 1.0 } else { -1.0 };
                atan2(-(x - px), -(z - pz)) + s * pi / 2.0 + rnd2(d, -0.25, 0.25)
            }
            None => rnd(d, 6.28, None),
        };
        let h = |x: f64, z: f64| env.terrain_h(x, z);
        let dx = (h(x + 2.0, z) - h(x - 2.0, z)) / 4.0;
        let dz = (h(x, z + 2.0) - h(x, z - 2.0)) / 4.0;
        let tx = clamp(ngc_core::jsmath::atan(dz), -0.25, 0.25);
        let tz = clamp(-ngc_core::jsmath::atan(dx), -0.25, 0.25);
        let q = Quaternion::from_euler(Euler::new(tx, 0.0, tz, Order::XYZ))
            .multiply(Quaternion::from_axis_angle(Vector3::new(0.0, 1.0, 0.0), yaw));
        u.g[u.root].set_rotation(Euler::default());
        u.g[u.root].set_quaternion(q);
        u.g[u.root].position.y = max(h(x, z), 0.0) - 0.05;
    }

    // ------------------------------------------------------------------ sight
    /// `H(x, z)`: the ground (sea 0).
    fn hh(env: &dyn DefenceEnv, x: f64, z: f64) -> f64 {
        max(env.terrain_h(x, z), 0.0)
    }
    /// `los(a, b)`: terrain samples along the line (and the M18 smoke).
    pub fn los(&self, env: &dyn DefenceEnv, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64) -> bool {
        let l = hypot3(bx - ax, by - ay, bz - az);
        let n = clamp((l / tune::LOS_STEP).ceil(), 3.0, 50.0);
        let mut k = 1.0;
        while k < n {
            let t = k / n;
            let x = ax + (bx - ax) * t;
            let y = ay + (by - ay) * t;
            let z = az + (bz - az) * t;
            if Self::hh(env, x, z) > y - tune::LOS_CLEAR {
                return false;
            }
            k += 1.0;
        }
        !self.cm.smoke_blocks(ax, ay, az, bx, by, bz)
    }
    /// `rayGround(a, dir, maxL)`: where a ray first meets the ground.
    fn ray_ground(env: &dyn DefenceEnv, a: Vector3, dir: Vector3, max_l: f64) -> f64 {
        let mut prev = 0.0;
        let mut s = 2.0;
        while s <= max_l {
            let y = a.y + dir.y * s;
            let x = a.x + dir.x * s;
            let z = a.z + dir.z * s;
            if Self::hh(env, x, z) > y {
                let (mut lo, mut hi) = (prev, s);
                for _ in 0..6 {
                    let m = (lo + hi) / 2.0;
                    if Self::hh(env, a.x + dir.x * m, a.z + dir.z * m) > a.y + dir.y * m {
                        hi = m;
                    } else {
                        lo = m;
                    }
                }
                return hi;
            }
            prev = s;
            s += 2.5;
        }
        max_l
    }

    fn key_of(f: &Foe) -> FoeKey {
        if f.is_player() {
            FoeKey::Player
        } else if f.hp.is_none() {
            FoeKey::Sky
        } else {
            f.key
        }
    }
    fn valid(env: &dyn DefenceEnv, f: &Foe) -> bool {
        if f.is_player() {
            return env.player().is_some_and(|p| p.alive && !p.in_cave);
        }
        !(f.dead || f.dying || f.gone)
    }

    // ------------------------------------------------------------------ per-unit update
    /// `update(o, dt, foes)`: one unit's frame. `ui`: its index in `units`.
    pub fn update(&mut self, env: &mut dyn DefenceEnv, ui: usize, dt: f64, foes: &[Foe], d: &mut dyn Dice) {
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        let t = env.time();
        let tt = self.units[ui].t;
        self.units[ui].last_upd = Some(t);
        let eye = self.units[ui].eye();
        // ---- search: the nearest foe we can see (the current one is kept unless another is much closer)
        let u = &mut self.units[ui];
        u.scan_t -= dt;
        if u.scan_t <= 0.0 {
            u.scan_t = tt.scan;
            let r = tt.max_range();
            let mut best: Option<usize> = None;
            let mut bd = r;
            for (fi, f) in foes.iter().enumerate() {
                let dd = hypot3(f.p.x - eye.x, f.p.y - eye.y, f.p.z - eye.z);
                if dd > r || f.p.y < eye.y - 4.0 {
                    continue;
                }
                if let Some(ma) = tt.min_alt
                    && ma != 0.0
                    && f.p.y - Self::hh(env, f.p.x, f.p.z) < ma
                {
                    continue;
                }
                let u = &self.units[ui];
                let cur = u.has_tgt && Some(Self::key_of(f)) == u.key;
                let score = if cur { dd * 0.6 } else { dd };
                if score < bd && self.los(env, eye.x, eye.y, eye.z, f.p.x, f.p.y, f.p.z) {
                    bd = score;
                    best = Some(fi);
                }
            }
            if let Some(bi) = best {
                let u = &mut self.units[ui];
                let k = Self::key_of(&foes[bi]);
                if Some(k) != u.key {
                    u.key = Some(k);
                    u.lock_t = 0.0;
                    u.dwell = Some(0.0);
                }
                u.has_tgt = true;
                u.lost_t = 0.0;
                if u.mode == Mode::Search {
                    u.mode = Mode::Track;
                }
            }
        }
        // refresh the target (the player / sky proxies are rebuilt every frame by the host)
        let mut f: Option<Foe> = None;
        {
            let u = &self.units[ui];
            if u.has_tgt {
                let k = u.key;
                f = foes.iter().find(|x| Some(Self::key_of(x)) == k).copied();
                if f.is_none_or(|x| !Self::valid(env, &x)) {
                    f = None;
                    let u = &mut self.units[ui];
                    u.has_tgt = false;
                    u.key = None;
                    u.mode = Mode::Search;
                    u.lock_t = 0.0;
                }
            }
        }
        let mut want_yaw = self.units[ui].yaw;
        let mut want_pitch = 0.15;
        let mut err = 9.0;
        if let Some(f) = &f {
            let dd = hypot3(f.p.x - eye.x, f.p.y - eye.y, f.p.z - eye.z);
            self.units[ui].d = dd;
            self.units[ui].los_t -= dt;
            if self.units[ui].los_t <= 0.0 {
                self.units[ui].los_t = 0.15;
                let ok = dd < tt.max_range() * 1.15
                    && self.los(env, eye.x, eye.y, eye.z, f.p.x, f.p.y, f.p.z)
                    && !(tt.min_alt.is_some_and(|m| m != 0.0)
                        && f.p.y - Self::hh(env, f.p.x, f.p.z) < tt.min_alt.unwrap() * 0.7);
                self.units[ui].los = ok;
            }
            let u = &mut self.units[ui];
            let was_los = u.los_was;
            u.los_was = Some(u.los);
            if u.jam_t.is_some_and(|j| j > 0.0) {
                u.jam_t = Some(u.jam_t.unwrap() - dt);
            }
            if u.los && u.jam_t.is_some_and(|j| j > 0.0) && f.is_player() {
                u.lock_t = min(u.lock_t, tt.lock * cm::chaff::KEEP);
                u.lost_t = 0.0;
            } else if u.los {
                u.lock_t = min(u.lock_t + dt, tt.lock + tt.msl.map_or(0.0, |m| m.lock_extra) + 0.5);
                u.lost_t = 0.0;
            } else {
                if was_los == Some(true) {
                    u.lock_t = min(u.lock_t, tt.lock * tt.lock_keep.unwrap_or(1.0));
                }
                u.lock_t = max(0.0, u.lock_t - dt * 2.0);
                u.lost_t += dt;
                if u.lost_t > 2.5 {
                    u.has_tgt = false;
                    u.key = None;
                    u.mode = Mode::Search;
                }
            }
            // lead: gun rounds a linear prediction iterated once; missiles and the beam straight at it
            let sp = tt.gun.map_or(0.0, |g| g.speed);
            let (mut ax, mut ay, mut az) = (f.p.x, f.p.y, f.p.z);
            let real = super::realdef::ball_of(self.scale, tt.key)
                .and_then(|b| ngc_air::rounds::aim(ngc_air::rounds::spec(b), eye, Vector3::default(), f.p, f.v));
            if let Some((dir, _)) = real {
                // (scale1) the lead and the drop for the round as it flies
                let l = hypot3(f.p.x - eye.x, f.p.y - eye.y, f.p.z - eye.z);
                ax = eye.x + dir.x * l;
                ay = eye.y + dir.y * l;
                az = eye.z + dir.z * l;
            } else if sp != 0.0 {
                let mut tf = u.d / sp;
                for _ in 0..2 {
                    ax = f.p.x + f.v.x * tf;
                    ay = f.p.y + f.v.y * tf;
                    az = f.p.z + f.v.z * tf;
                    tf = hypot3(ax - eye.x, ay - eye.y, az - eye.z) / sp;
                }
            }
            u.aim = Some(Vector3::new(ax, ay, az));
            let dir = Vector3::new(ax - eye.x, ay - eye.y, az - eye.z).normalize();
            let (wy, wp) = u.turret_angles(dir);
            u.wy = Some(wy);
            u.wp = Some(wp);
            want_yaw = wy;
            want_pitch = wp;
        } else if self.units[ui].mode != Mode::Cool {
            // searching: the turret drifts through a sector, the barrels at a ready elevation
            let u = &mut self.units[ui];
            want_yaw = u.yaw + sin(t * 0.25 + u.radar_a) * 0.4 * dt * 4.0;
            want_pitch = 0.25;
            u.lock_t = max(0.0, u.lock_t - dt);
        }
        // ---- slew at the capped rates
        let u = &mut self.units[ui];
        want_pitch = clamp(want_pitch, tt.pitch_min, tt.pitch_max);
        let dy = ang_diff(u.yaw, want_yaw);
        let dp = want_pitch - u.pitch;
        u.yaw += clamp(dy, -tt.yaw_rate * dt, tt.yaw_rate * dt);
        u.pitch += clamp(dp, -tt.pitch_rate * dt, tt.pitch_rate * dt);
        let (y, p) = (u.yaw, u.pitch);
        u.set_yaw_node(y);
        u.set_pitch_node(p);
        if f.is_some() {
            err = ang_diff(u.yaw, want_yaw).abs() * cos(u.pitch) + (want_pitch - u.pitch).abs();
        }
        u.err = Some(err);
        // ---- weapons
        let locked = f.is_some() && u.los && u.lock_t >= tt.lock;
        let mut firing = false;
        if tt.gun.is_some() {
            firing = self.gun(env, ui, f.as_ref(), locked, err, dt, t, d) || firing;
        }
        if tt.msl.is_some() {
            self.missile_launcher(env, ui, f.as_ref(), dt, d);
        }
        if tt.beam.is_some() {
            firing = self.lance(env, ui, f.as_ref(), locked, err, dt, d) || firing;
        }
        // ---- tells and animation
        self.animate(env, ui, f.as_ref(), firing, dt, t, d);
        // CM: the radar warning picture: every unit that sees and tracks the player
        let u = &self.units[ui];
        if let Some(f) = &f
            && f.is_player()
            && u.los
            && u.d < tt.max_range() * 1.15
        {
            let pp = env.player().expect("a player foe").pos;
            let l = u.lock_full();
            let kind = tt.rwr.unwrap_or(match u.ty {
                "talon" => "T",
                "lance" => "L",
                _ => "A",
            });
            let fire = firing || u.beam.as_ref().is_some_and(|b| b.st == BeamSt::Charge) || u.salvo > 0.0;
            let (brg, dd, lk, lkd) =
                (atan2(eye.x - pp.x, -(eye.z - pp.z)), u.d, clamp(u.lock_t / l, 0.0, 1.0), u.lock_t >= tt.lock);
            self.cm.rwr_add(kind, brg, dd, lk, lkd, fire);
        } else if let Some(sr) = tt.search_r
            && sr != 0.0
        {
            // (ngc/look-sams) the search radar (SPOON REST) paints the player: a search strobe, no lock
            // (`env.player`: always there in the war; the bench's returns null)
            let pl = env.player();
            let srt = self.units[ui].sr_t.unwrap_or(0.0) - dt;
            self.units[ui].sr_t = Some(srt);
            if srt <= 0.0 {
                self.units[ui].sr_t = Some(0.6);
                let see = pl.is_some_and(|pl| {
                    pl.alive
                        && !pl.in_cave
                        && pl.pos.distance_to(eye) < sr
                        && pl.pos.y - Self::hh(env, pl.pos.x, pl.pos.z) > 8.0
                        && self.los(env, eye.x, eye.y + 4.0, eye.z, pl.pos.x, pl.pos.y, pl.pos.z)
                });
                self.units[ui].sr_see = Some(see);
            }
            if self.units[ui].sr_see == Some(true)
                && let Some(pl) = pl
                && pl.alive
            {
                self.cm.rwr_add(
                    "S",
                    atan2(eye.x - pl.pos.x, -(eye.z - pl.pos.z)),
                    pl.pos.distance_to(eye),
                    0.0,
                    false,
                    false,
                );
            }
        }
        // cockpit warning: the strongest lock on the player this frame
        let u = &self.units[ui];
        if let Some(f) = &f
            && f.is_player()
            && u.los
            && u.d < tt.tone_range.filter(|&r| r != 0.0).unwrap_or(tune::LOCK_TONE_RANGE)
        {
            let l = u.lock_full();
            let p = clamp(u.lock_t / l, 0.0, 1.0);
            let m = if u.lock_t >= l { 2.0 } else { 1.0 };
            if m > self.warn_mode || (m == self.warn_mode && p > self.warn_p) {
                self.warn_mode = m;
                self.warn_p = p;
            }
        }
    }

    /// `muzzleFx(p, dir, s)`: the flash and a puff of smoke (half the time): their dice.
    fn muzzle_fx(fx: bool, d: &mut dyn Dice) {
        if !fx {
            return;
        }
        if d.random() < 0.5 {
            for _ in 0..4 {
                d.random();
            }
        }
    }

    /// `gun(o, D, T, f, locked, err, dt, t)`: tracer bursts up close, airburst rounds further out.
    #[allow(clippy::too_many_arguments)]
    fn gun(
        &mut self,
        env: &mut dyn DefenceEnv,
        ui: usize,
        f: Option<&Foe>,
        locked: bool,
        err: f64,
        dt: f64,
        t: f64,
        d: &mut dyn Dice,
    ) -> bool {
        let fx = env.fx().is_some();
        let u = &mut self.units[ui];
        let tt = u.t;
        let g = tt.gun.unwrap();
        u.pause_t -= dt;
        u.flak_t -= dt;
        if !locked || u.d > g.range || err > tt.tol || u.mode == Mode::Cool {
            u.burst_t = 0.0;
            return false;
        }
        let fl = g.flak_rate.is_some_and(|r| r != 0.0) && u.d > g.near;
        if !fl {
            if u.pause_t > 0.0 {
                return false;
            }
            if tt.spins() && u.spin < 0.7 {
                return false;
            }
            if u.burst_t <= 0.0 {
                u.burst_t = g.burst;
                u.round_t = 0.0;
                // (burstSound: the program's)
            }
            u.burst_t -= dt;
            u.round_t -= dt;
            let mut shots = 0;
            while self.units[ui].round_t <= 0.0 && shots < 6 {
                let u = &mut self.units[ui];
                u.round_t += g.rate;
                shots += 1;
                let mz = u.rig.muzzles[(u.cell as usize) % u.rig.muzzles.len()];
                u.cell += 1;
                let m = u.pitch_to_world(mz);
                let mut n = u.barrel_dir();
                let e = g.spread;
                n.x += rnd2(d, -e, e);
                n.y += rnd2(d, -e, e);
                n.z += rnd2(d, -e, e);
                n = n.normalize();
                let life = min(g.range + 15.0, u.d + 25.0) / g.speed;
                let side = u.side;
                if let Some(b) = super::realdef::ball_of(self.scale, tt.key) {
                    env.shoot_ball("ciws", side, m, n.multiply_scalar(g.speed), b);
                } else {
                    env.shoot("ciws", side, m.x, m.y, m.z, n.x * g.speed, n.y * g.speed, n.z * g.speed, life);
                }
                Self::muzzle_fx(fx, d);
            }
            let u = &mut self.units[ui];
            if u.burst_t <= 0.0 {
                u.pause_t = g.pause;
            }
            u.flash_t = 0.05;
            return true;
        }
        // airburst rounds at range
        if u.flak_t > 0.0 {
            return false;
        }
        u.flak_t =
            g.flak_rate.unwrap() + rnd(d, g.flak_jit.unwrap_or(0.0), None) - min(g.ramp.unwrap_or(0.0), t / 900.0);
        let fe = if f.is_some_and(|f| f.is_player()) { g.flak_err_player.or(g.flak_err) } else { g.flak_err };
        let err2 = fe.unwrap_or(f64::NAN) * (u.d / 100.0);
        let mz = u.rig.muzzles[(u.cell as usize) % u.rig.muzzles.len()];
        u.cell += 1;
        let m = u.pitch_to_world(mz);
        let aim = u.aim.unwrap();
        let bx = aim.x + rnd2(d, -err2, err2);
        let by = aim.y + rnd2(d, -err2, err2);
        let bz = aim.z + rnd2(d, -err2, err2);
        let d2 = cm::or1(hypot3(bx - m.x, by - m.y, bz - m.z));
        let sp = 90.0;
        let side = u.side;
        env.shoot(
            "flak",
            side,
            m.x,
            m.y,
            m.z,
            (bx - m.x) / d2 * sp,
            (by - m.y) / d2 * sp,
            (bz - m.z) / d2 * sp,
            d2 / sp,
        );
        let _n = self.units[ui].barrel_dir();
        Self::muzzle_fx(fx, d);
        self.units[ui].flash_t = 0.07;
        true
    }

    // ------------------------------------------------------------------ missiles
    fn missile_launcher(&mut self, env: &mut dyn DefenceEnv, ui: usize, f: Option<&Foe>, dt: f64, d: &mut dyn Dice) {
        let u = &mut self.units[ui];
        let tt = u.t;
        let m = tt.msl.unwrap();
        u.msl_cd -= dt;
        // a salvo cooldown is not a new bank: the spent covers stay open until the ordinary cooldown replenishes them
        if u.msl_cd <= 0.0 && !u.covers.is_empty() && u.cells_spent.unwrap_or(f64::NAN) >= u.covers.len() as f64 {
            u.covers.fill(true);
            u.cells_spent = Some(0.0);
        }
        if u.salvo > 0.0 {
            u.salvo_t -= dt;
            if u.salvo_t <= 0.0
                && let Some(f) = f
                && u.los
            {
                u.salvo -= 1.0;
                u.salvo_t = m.gap;
                if !self.launch(env, ui, f, d) {
                    let u = &mut self.units[ui];
                    u.salvo += 1.0;
                    u.salvo_t = 0.25;
                    u.salvo_wait = Some(u.salvo_wait.unwrap_or(0.0) + 0.25);
                    if u.salvo_wait.unwrap() > 8.0 {
                        u.salvo = 0.0;
                    }
                } else {
                    self.units[ui].salvo_wait = Some(0.0);
                }
            } else if f.is_none() || !u.los {
                u.salvo = 0.0;
            }
            return;
        }
        if f.is_none() || !u.los || u.msl_cd > 0.0 || u.mode == Mode::Cool {
            return;
        }
        if u.d < m.min || u.d > m.range || u.lock_t < tt.lock + m.lock_extra || u.err.unwrap() > tt.tol * 2.5 {
            return;
        }
        if let Some(site) = &u.site
            && !site.ready()
        {
            return;
        }
        u.salvo = m.salvo;
        u.salvo_t = 0.0;
        u.msl_cd = m.reload;
    }

    /// `launch(o, D, T, f)`: a round off a cell (or, for a battery, off the rail laid on the intercept).
    fn launch(&mut self, env: &mut dyn DefenceEnv, ui: usize, f: &Foe, d: &mut dyn Dice) -> bool {
        let fx = env.fx().is_some();
        let u = &mut self.units[ui];
        let tt = u.t;
        let mm = tt.msl.unwrap();
        let key = u.key;
        let tgt = if f.is_player() || f.hp.is_none() { None } else { Some(f.key) };
        if u.site.is_some() {
            let Some((p, dir)) = super::sa2::sam_launch(u) else { return false };
            let mut vis = SamVis::new(mm.vis.unwrap_or("sa2"), true, None);
            vis.launch(fx, d);
            self.missiles.push(Missile {
                p,
                dir,
                spd: mm.speed0,
                age: 0.0,
                ty: tt.key,
                side: u.side,
                launcher: u.id,
                key,
                tgt,
                player: f.is_player(),
                track: Track::Foe(f.key),
                tp: f.p,
                tv: f.v,
                guided: true,
                los_t: 0.0,
                smoke_t: 0.0,
                decoy: false,
                tried: Vec::new(),
                vis: Some(vis),
                flame_visible: true,
            });
            if f.is_player() {
                let t = env.time();
                if t - self.launch_feed_t > tune::LAUNCH_FEED_EVERY {
                    self.launch_feed_t = t;
                    env.feed("MISSILE LAUNCH  -  SA-2  -  CHAFF, GO LOW", "bad");
                }
            }
            return true;
        }
        let nc = u.covers.len();
        let spent = u.cells_spent.unwrap_or(0.0);
        let ci = (spent as usize) % nc;
        u.cells_spent = Some(spent + 1.0);
        u.covers[ci] = false;
        let m = u.pitch_to_world(u.rig.cells[ci]);
        let n = u.barrel_dir();
        let vis = if mm.vis == Some("talon") {
            // the round itself: booster, staging, the dart with its tracer (samfx.js)
            let mut v = SamVis::new("talon", true, None);
            v.launch(fx, d);
            Some(v)
        } else {
            None
        };
        self.missiles.push(Missile {
            p: m,
            dir: n,
            spd: mm.speed0,
            age: 0.0,
            ty: tt.key,
            side: u.side,
            launcher: u.id,
            key,
            tgt,
            player: f.is_player(),
            track: Track::Foe(f.key),
            tp: f.p,
            tv: f.v,
            guided: true,
            los_t: 0.0,
            smoke_t: 0.0,
            decoy: false,
            tried: Vec::new(),
            vis,
            flame_visible: true,
        });
        // the launch tell: a cloud of smoke round the launcher
        if fx {
            for _ in 0..14 {
                for _ in 0..9 {
                    d.random();
                }
            }
        }
        if f.is_player() {
            let t = env.time();
            if t - self.launch_feed_t > tune::LAUNCH_FEED_EVERY {
                self.launch_feed_t = t;
                env.feed("MISSILE LAUNCH  -  BREAK LINE OF SIGHT", "bad");
            }
        }
        true
    }

    /// The live point a missile homes on (`m.tp`, `m.tv`), refreshed from the host or the decoys.
    fn refresh_track(&self, env: &dyn DefenceEnv, mi: usize) -> (Vector3, Vector3) {
        let m = &self.missiles[mi];
        match m.track {
            Track::Foe(k) => match env.track(k) {
                Some(pv) => pv,
                None => (m.tp, m.tv),
            },
            Track::Flare(id) => {
                (self.cm.flares.iter().find(|f| f.id == id).map_or(m.tp, |f| Vector3::new(f.x, f.y, f.z)), m.tv)
            }
            Track::Chaff(id) => {
                (self.cm.chaff.iter().find(|c| c.id == id).map_or(m.tp, |c| Vector3::new(c.x, c.y, c.z)), m.tv)
            }
        }
    }

    fn update_missiles(&mut self, env: &mut dyn DefenceEnv, dt: f64, d: &mut dyn Dice) {
        let fx = env.fx().is_some();
        let pl = env.player();
        let mut warn_launch = false;
        let mut i = self.missiles.len();
        while i > 0 {
            i -= 1;
            let (tp, tv) = self.refresh_track(env, i);
            self.missiles[i].tp = tp;
            self.missiles[i].tv = tv;
            let mm = *self.missiles[i].m();
            let m = &mut self.missiles[i];
            m.age += dt;
            m.spd = min(mm.speed, m.spd + mm.accel * dt);
            // still there? guided only while the launcher lives and sees it
            let alive = if m.player {
                pl.is_some_and(|p| p.alive && !p.in_cave)
            } else if let Some(k) = m.tgt {
                // (a unit the host no longer has left it dead or gone)
                env.down(k).is_some_and(|down| !down)
            } else {
                true
            };
            m.los_t -= dt;
            if m.guided && m.los_t <= 0.0 {
                m.los_t = 0.2;
                let lid = m.launcher;
                let (tp, age) = (m.tp, m.age);
                // (the launcher may have left the scene since: the JS's object is still there)
                let l = match self.units.iter().position(|u| u.id == lid) {
                    Some(li) => &mut self.units[li],
                    None => self.detached.iter_mut().find(|u| u.id == lid).expect("the launcher"),
                };
                let le = l.eye();
                let l: &DefUnit = l;
                let ok = alive
                    && !l.dead
                    && !(l.on_ship && l.ship_sinking)
                    && self.los(env, le.x, le.y, le.z, tp.x, tp.y, tp.z)
                    && age < mm.life;
                self.missiles[i].guided = ok;
            }
            if self.missiles[i].player && self.missiles[i].guided {
                self.decoy(env, i, pl, d);
            }
            let m = &self.missiles[i];
            if m.player
                && m.guided
                && let Some(pl) = pl
            {
                let (brg, dd) = (atan2(m.p.x - pl.pos.x, -(m.p.z - pl.pos.z)), m.p.distance_to(pl.pos));
                self.cm.rwr_add("M", brg, dd, 1.0, true, true);
            }
            let m = &mut self.missiles[i];
            let p0 = m.p;
            if m.guided && m.age > 0.25 {
                let dd = hypot3(m.tp.x - m.p.x, m.tp.y - m.p.y, m.tp.z - m.p.z);
                let tgo = min(2.5, dd / max(30.0, m.spd));
                let dv = Vector3::new(
                    m.tp.x + m.tv.x * tgo - m.p.x,
                    m.tp.y + m.tv.y * tgo - m.p.y,
                    m.tp.z + m.tv.z * tgo - m.p.z,
                )
                .normalize();
                let ang = acos(clamp(m.dir.dot(dv), -1.0, 1.0));
                let mx = mm.turn * dt;
                if ang > 1e-4 {
                    m.dir = m.dir.lerp(dv, min(1.0, mx / ang)).normalize();
                }
                if m.player {
                    warn_launch = true;
                }
            } else if !m.guided {
                m.dir.y -= 2.0 * dt / max(20.0, m.spd);
            }
            m.p = m.p.add_scaled_vector(m.dir, m.spd * dt);
            let (mp, mdir, mspd) = (m.p, m.dir, m.spd);
            if let Some(v) = &mut m.vis {
                let h = |x: f64, z: f64| max(env.terrain_h(x, z), 0.0);
                v.step(mp, mdir, mspd, dt, fx, &h, d);
            } else {
                // the generic round: its flame flickers (a die), visible while the motor burns
                d.random();
                m.flame_visible = m.age < mm.life * 0.85;
            }
            if fx && m.vis.is_none() {
                let n = min(4.0, (m.spd * dt / 1.2).ceil());
                let mut k = 0.0;
                while k < n {
                    for _ in 0..4 {
                        d.random();
                    }
                    k += 1.0;
                }
            }
            // fuse: the closest approach this step to the target point, then the ground, then the motor out
            let mut boom = false;
            let mut hit_tgt = false;
            {
                let (sx, sy, sz) = (m.p.x - p0.x, m.p.y - p0.y, m.p.z - p0.z);
                let l2 = cm::or1(sx * sx + sy * sy + sz * sz);
                let k = clamp(((m.tp.x - p0.x) * sx + (m.tp.y - p0.y) * sy + (m.tp.z - p0.z) * sz) / l2, 0.0, 1.0);
                let (cx, cy, cz) = (p0.x + sx * k, p0.y + sy * k, p0.z + sz * k);
                let dd = hypot3(cx - m.tp.x, cy - m.tp.y, cz - m.tp.z);
                let prox = mm.prox
                    + match pl {
                        Some(pl) if m.player => pl.hit_r() - 2.6,
                        _ => 0.0,
                    };
                if alive && dd < prox {
                    boom = true;
                    hit_tgt = true;
                    m.p = Vector3::new(cx, cy, cz);
                }
            }
            if !boom && m.p.y < Self::hh(env, m.p.x, m.p.z) + 0.3 {
                boom = true;
            }
            if !boom && m.age > mm.life + 1.5 {
                boom = true;
            }
            if boom {
                let Vector3 { x, y, z } = m.p;
                if hit_tgt {
                    if m.player {
                        env.hurt_player(mm.player_dmg, "MISSILE");
                    } else if let Some(k) = m.tgt {
                        env.set_cause("sam");
                        env.damage(Hit::Foe(k), mm.dmg, m.side);
                    } else if env.has_hit_test()
                        && let Some(h) = env.hit_test(x, y, z, m.side, 5.0)
                    {
                        env.set_cause("sam");
                        env.damage(h, mm.dmg * 0.5, m.side);
                    }
                }
                // a decoyed missile bursting on its flare close to the player still throws fragments at him
                if m.decoy
                    && let Some(pl) = pl
                    && pl.alive
                    && mm.player_dmg != 0.0
                    && m.p.distance_to(pl.pos) < 14.0
                {
                    env.hurt_player(mm.player_dmg * 0.35, "MISSILE FRAGMENTS");
                }
                if let Some(v) = &mut m.vis {
                    let hh = Self::hh(env, x, z);
                    let how = if hit_tgt || (y > hh + 3.0) { if hit_tgt { "hit" } else { "self" } } else { "ground" };
                    v.end(how, true, fx, d);
                    if !v.dead {
                        let v = v.clone();
                        self.fading.push(v);
                    }
                }
                self.missiles.swap_remove(i);
            }
        }
        if warn_launch {
            self.warn_mode = 3.0;
            self.warn_p = 1.0;
        }
    }

    /// `decoy(m, pl)`: flares (then chaff) in front of the nose get one roll each.
    fn decoy(&mut self, env: &mut dyn DefenceEnv, mi: usize, pl: Option<PlayerView>, d: &mut dyn Dice) {
        let mm = *self.missiles[mi].m();
        let mut best: Option<(bool, u64, Vector3, Vector3)> = None;
        let try_it = |m: &mut Missile, id: u64, x: f64, y: f64, z: f64, p: f64, d: &mut dyn Dice| -> bool {
            if m.tried.contains(&id) {
                return false;
            }
            let (dx, dy, dz) = (x - m.p.x, y - m.p.y, z - m.p.z);
            let dd = cm::or1(hypot3(dx, dy, dz));
            if dd > cm::flare::NEAR || (dx * m.dir.x + dy * m.dir.y + dz * m.dir.z) / dd < cm::flare::CONE {
                return false;
            }
            m.tried.push(id);
            let close = pl.is_some_and(|pl| m.p.distance_to(pl.pos) < cm::flare::CLOSE);
            d.random() < p * (if close { cm::flare::P_CLOSE / cm::flare::P } else { 1.0 })
        };
        if !mm.radar {
            for f in &self.cm.flares {
                if f.age >= 0.15 && try_it(&mut self.missiles[mi], f.id, f.x, f.y, f.z, cm::flare::P, d) {
                    best = Some((true, f.id, Vector3::new(f.x, f.y, f.z), Vector3::new(f.vx, f.vy, f.vz)));
                    break;
                }
            }
        }
        if best.is_none() {
            for c in &self.cm.chaff {
                if c.age >= cm::chaff::BLOOM
                    && try_it(&mut self.missiles[mi], c.id, c.x, c.y, c.z, mm.chaff_p.unwrap_or(cm::chaff::P), d)
                {
                    best = Some((false, c.id, Vector3::new(c.x, c.y, c.z), Vector3::new(c.vx, c.vy, c.vz)));
                    break;
                }
            }
        }
        let Some((flare, id, p, v)) = best else { return };
        let m = &mut self.missiles[mi];
        m.player = false;
        m.tgt = None;
        m.decoy = true;
        m.track = if flare { Track::Flare(id) } else { Track::Chaff(id) };
        m.tp = p;
        m.tv = v;
        self.cm.stats.decoyed += 1;
        let t = env.time();
        if t - self.decoy_feed_t > 3.0 {
            self.decoy_feed_t = t;
            env.feed(if flare { "MISSILE DECOYED  -  FLARE" } else { "MISSILE DECOYED  -  CHAFF" }, "good");
        }
    }

    /// `chaffBloom()`: chaff blooming near the player jams every RUNAWAY radar tracking him.
    fn chaff_bloom(&mut self, env: &dyn DefenceEnv) {
        let Some(pl) = env.player() else { return };
        for ci in 0..self.cm.chaff.len() {
            let c = &self.cm.chaff[ci];
            if c.bloomed || c.age < cm::chaff::BLOOM {
                continue;
            }
            self.cm.chaff[ci].bloomed = true;
            let c = &self.cm.chaff[ci];
            if hypot3(c.x - pl.pos.x, c.y - pl.pos.y, c.z - pl.pos.z) > 80.0 {
                continue;
            }
            for u in &mut self.units {
                if u.side != 2
                    || u.key != Some(FoeKey::Player)
                    || u.ty == "lance"
                    || u.d > u.t.chaff_range.filter(|&r| r != 0.0).unwrap_or(cm::chaff::RANGE)
                {
                    continue;
                }
                u.lock_t = min(u.lock_t, u.t.lock * cm::chaff::KEEP);
                u.jam_t = Some(cm::chaff::JAM);
                u.salvo = 0.0;
                self.cm.stats.jammed += 1;
            }
        }
    }

    // ------------------------------------------------------------------ the LANCE
    #[allow(clippy::too_many_arguments)]
    fn lance(
        &mut self,
        env: &mut dyn DefenceEnv,
        ui: usize,
        f: Option<&Foe>,
        locked: bool,
        err: f64,
        dt: f64,
        d: &mut dyn Dice,
    ) -> bool {
        let fx = env.fx().is_some();
        let u = &mut self.units[ui];
        let tt = u.t;
        let bt = tt.beam.unwrap();
        let b = u.beam.as_mut().unwrap();
        b.t -= dt;
        let lens_l = u.rig.lens.unwrap();
        let lens = u.g.local_to_world(u.pitch_node, Vector3::new(lens_l[0], lens_l[1], lens_l[2]));
        let n = u.barrel_dir();
        let b = u.beam.as_mut().unwrap();
        let mut firing = false;
        match b.st {
            BeamSt::Idle => {
                if locked && u.d <= bt.range && err < tt.tol * 4.0 {
                    b.st = BeamSt::Charge;
                    b.t = bt.charge;
                }
            }
            BeamSt::Charge => {
                if f.is_none() || !u.los {
                    b.st = BeamSt::Idle;
                } else if b.t <= 0.0 {
                    b.st = BeamSt::On;
                    b.t = bt.on;
                    b.dwell = 0.0;
                }
            }
            BeamSt::On => {
                firing = true;
                if b.t <= 0.0 || f.is_none() {
                    b.st = BeamSt::Cool;
                    b.t = bt.cool;
                    u.mode = Mode::Cool;
                    u.heat = 1.0;
                }
            }
            BeamSt::Cool => {
                if b.t <= 0.0 {
                    b.st = BeamSt::Idle;
                    u.mode = if f.is_some() { Mode::Track } else { Mode::Search };
                }
            }
        }
        // the beam: along the barrel, stopped by the ground, by smoke, or by the target
        let range = bt.range;
        let st = u.beam.as_ref().unwrap().st;
        let show_line = st == BeamSt::Charge;
        let show_beam = st == BeamSt::On;
        if show_line || show_beam {
            let mut l = Self::ray_ground(env, lens, n, range);
            let mut blocked = if l < range { "ground" } else { "" };
            let (sm, stop) = env.smoke_along(lens, n, l);
            if stop < l {
                l = stop;
                blocked = "smoke";
            }
            let s2 = self.cm.smoke_stop(lens.x, lens.y, lens.z, n.x, n.y, n.z, l);
            if s2 < l {
                l = s2;
                blocked = "smoke";
            }
            let mut on_t = false;
            if let Some(f) = f {
                let (dx, dy, dz) = (f.p.x - lens.x, f.p.y - lens.y, f.p.z - lens.z);
                let tt2 = dx * n.x + dy * n.y + dz * n.z;
                if tt2 > 0.0 && tt2 < l {
                    let (ex, ey, ez) = (dx - n.x * tt2, dy - n.y * tt2, dz - n.z * tt2);
                    let miss = (ex * ex + ey * ey + ez * ez).sqrt();
                    let r = if f.is_player() {
                        env.player().map_or(2.6, |p| p.hit_r()) * 0.9
                    } else {
                        // `(f.r || 4) * 0.9`
                        (match f.r {
                            Some(r) if r != 0.0 && !r.is_nan() => r,
                            _ => 4.0,
                        }) * 0.9
                    };
                    if miss < r {
                        on_t = true;
                        l = tt2;
                        blocked = "target";
                    }
                }
            }
            let u = &mut self.units[ui];
            let side = u.side;
            let b = u.beam.as_mut().unwrap();
            b.blocked = blocked;
            b.smoke = Some(sm);
            b.len = l;
            b.end = lens.add_scaled_vector(n, l);
            if show_beam {
                if on_t {
                    b.dwell += dt;
                    if b.dwell >= bt.dwell {
                        let k = if bt.full != 0.0 {
                            clamp(1.0 - (1.0 - bt.falloff) * (l - bt.full) / (bt.range - bt.full), bt.falloff, 1.0)
                        } else {
                            1.0
                        };
                        let f = f.unwrap();
                        if f.is_player() {
                            b.dmg_acc += bt.player_dps * k * dt;
                            if b.dmg_acc >= 0.08 {
                                let a = b.dmg_acc;
                                b.dmg_acc = 0.0;
                                env.hurt_player(a, "LASER");
                            }
                        } else if f.hp.is_some() {
                            b.dmg_acc += bt.dps * k * dt;
                            if b.dmg_acc >= 0.5 {
                                let a = b.dmg_acc;
                                b.dmg_acc = 0.0;
                                env.set_cause("laser");
                                env.damage(Hit::Foe(f.key), a, side);
                            }
                        } else if env.has_hit_test() {
                            b.dmg_acc += bt.dps * k * dt;
                            if b.dmg_acc >= 1.0 {
                                let (end, a) = (b.end, b.dmg_acc);
                                if let Some(h) = env.hit_test(end.x, end.y, end.z, side, 4.0) {
                                    env.set_cause("laser");
                                    env.damage(h, a, side);
                                }
                                self.units[ui].beam.as_mut().unwrap().dmg_acc = 0.0;
                            }
                        }
                    }
                } else {
                    b.dwell = max(0.0, b.dwell - dt * 2.0);
                }
            }
        }
        // the look: the aiming line while charging, the beam and its spot while on
        let u = &mut self.units[ui];
        let b = u.beam.as_mut().unwrap();
        b.line_visible = show_line;
        b.g_visible = show_beam;
        b.spot_visible = show_beam;
        if show_beam {
            d.random(); // the beam's width flickers
            d.random(); // its opacity
            d.random(); // the spot's size
            if fx {
                // heat shimmer and sparks along the beam, a burn where it lands
                for _ in 0..2 {
                    for _ in 0..4 {
                        d.random();
                    }
                }
                for _ in 0..4 {
                    d.random();
                }
                if b.blocked == "ground" && d.random() < 0.3 {
                    for _ in 0..4 {
                        d.random();
                    }
                    d.random(); // the scorch
                }
            }
        } else {
            b.dmg_acc = 0.0;
        }
        // (the sound and the cockpit's laser cue)
        let k = 0.0; // env.hear: the program's; the loudest LANCE drives the shared voice
        let st = if show_beam {
            2.0
        } else if show_line {
            1.0
        } else {
            0.0
        };
        if st != 0.0 && k > self.laser_k {
            self.laser_k = k;
            self.laser_st = st;
        }
        if f.is_some_and(|f| f.is_player()) && show_line && u.d < tune::LOCK_TONE_RANGE {
            self.warn_mode = max(self.warn_mode, 2.0);
        }
        firing
    }

    // ------------------------------------------------------------------ tells and moving parts
    #[allow(clippy::too_many_arguments)]
    fn animate(
        &mut self,
        env: &mut dyn DefenceEnv,
        ui: usize,
        f: Option<&Foe>,
        firing: bool,
        dt: f64,
        t: f64,
        d: &mut dyn Dice,
    ) {
        let fx = env.fx().is_some();
        if self.units[ui].site.is_some() {
            super::sa2::sam_animate(self, env, ui, f, dt, t);
        } else {
            let u = &mut self.units[ui];
            if u.rig.radar {
                if u.ty == "shilka" {
                    if f.is_some() {
                        u.radar_a += ang_diff(u.radar_a, 0.0) * min(1.0, 4.0 * dt);
                        u.dish_rx = u.pitch * 0.9 + sin(t * 9.0) * 0.02;
                    } else {
                        u.radar_a += dt * 2.4;
                        u.dish_rx += (0.15 - u.dish_rx) * min(1.0, 2.0 * dt);
                    }
                    u.radar_ry = u.radar_a;
                } else {
                    u.radar_a += dt * (if f.is_some() { 3.2 } else { 2.0 });
                    u.radar_ry = u.radar_a;
                }
            }
        }
        let u = &mut self.units[ui];
        let tt = u.t;
        if u.rig.dish && (u.ty == "talon" || u.ty == "talonm") {
            u.dish_rz = t * (if f.is_some() { 12.0 } else { 2.0 });
            u.dish_rx = if f.is_some() { sin(t * 12.0) * 0.05 } else { 0.0 };
        }
        // rotary barrels: spin up while locking, full speed while firing
        if tt.spins() {
            let want = if firing || (f.is_some() && u.lock_t > tt.lock * 0.4 && u.los) { 1.0 } else { 0.0 };
            u.spin += clamp(want - u.spin, -dt * 0.8, dt * 2.2);
            // (the whine as they spin up: the program's)
            u.spin_was = want;
            for s in &mut u.spin_rz {
                *s += dt * u.spin * 60.0;
            }
        }
        // muzzle flashes
        u.flash_t -= dt;
        for fl in &mut u.flashes {
            let on = u.flash_t > 0.0 && d.random() < 0.7;
            fl.visible = on;
            if on {
                fl.rz = d.random() * 6.28;
                fl.scale = 0.7 + d.random() * 0.6;
            }
        }
        // the lamp: slow blink searching, faster as the lock builds, steady when locked
        if u.rig.lamp {
            let l = u.lock_full();
            let on = if f.is_none() {
                (t % 2.0) < 0.12
            } else if u.lock_t >= l || firing {
                true
            } else {
                u.blink += dt * (1.5 + 9.0 * clamp(u.lock_t / l, 0.0, 1.0));
                (u.blink % 1.0) < 0.45
            };
            u.lamp_visible = on;
        }
        // LANCE: the seams brighten through the charge; the radiators glow red-hot after a shot and vent steam
        if let Some(bt) = tt.beam {
            let b = u.beam.as_ref().unwrap();
            let p = match b.st {
                BeamSt::Charge => 1.0 - max(0.0, b.t) / bt.charge,
                BeamSt::On => 1.0,
                _ => 0.0,
            };
            u.glow = [0.22 + 0.7 * p, 0.55 + 0.45 * p, 0.66 + 0.34 * p];
            if b.st == BeamSt::Cool {
                u.heat = max(0.0, b.t / bt.cool);
            } else if b.st != BeamSt::On {
                u.heat = max(0.0, u.heat - dt * 0.2);
            }
            let h = u.heat;
            u.fin = [0.022 + 0.9 * h, 0.024 + 0.12 * h * h, 0.028 + 0.01 * h];
            if fx && (h > 0.15 || p > 0.3) {
                if h > 0.15 && d.random() < h * 0.7 {
                    d.random(); // which vent
                    for _ in 0..4 {
                        d.random();
                    }
                }
                if d.random() < 0.6 {
                    for _ in 0..5 {
                        d.random();
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ the frame
    /// `tick(dt)`: the countermeasures, the missiles in flight, the falling boosters, idle batteries, the units whose
    /// meshes left the scene, the radar warning picture.
    pub fn tick(&mut self, env: &mut dyn DefenceEnv, dt: f64, d: &mut dyn Dice) {
        let dt = if dt > 0.0 { dt } else { 0.0 };
        let fx = env.fx();
        {
            let h = |x: f64, z: f64| max(env.terrain_h(x, z), 0.0);
            self.cm.step(dt, fx, Some(&h), d);
        }
        self.chaff_bloom(env);
        self.update_missiles(env, dt, d);
        let mut i = self.fading.len();
        while i > 0 {
            i -= 1;
            let h = |x: f64, z: f64| max(env.terrain_h(x, z), 0.0);
            if !self.fading[i].tick(dt, fx.is_some(), &h, d) {
                self.fading.swap_remove(i);
            }
        }
        // (ngc/look-sams) batteries the war does not update (peace): the SPOON REST turns, the PR-11 still reloads
        let t = env.time();
        for ui in 0..self.units.len() {
            let u = &self.units[ui];
            if u.site.is_some() && !u.dead && t - u.last_upd.unwrap_or(-1e9) > 0.5 {
                super::sa2::sam_animate(self, env, ui, None, dt, t);
            }
        }
        // beams of units that died mid-shot; units whose meshes left the scene
        for u in &mut self.units {
            let gone = u.dead || !u.attached;
            if gone && let Some(b) = &mut u.beam {
                b.g_visible = false;
                b.spot_visible = false;
                b.line_visible = false;
                b.st = BeamSt::Idle;
            }
        }
        // (a missile in flight may still name one as its launcher: kept aside while there are missiles)
        let mut k = 0;
        while k < self.units.len() {
            if self.units[k].attached {
                k += 1;
            } else {
                let u = self.units.remove(k);
                self.detached.push(u);
            }
        }
        if self.missiles.is_empty() {
            self.detached.clear();
        }
        self.cm.rwr_publish(self.warn_mode, self.warn_p, t);
        self.cm.rwr_begin();
        self.warn_mode = 0.0;
        self.warn_p = 0.0;
        self.laser_st = 0.0;
        self.laser_p = 0.0;
        self.laser_k = 0.0;
    }

    /// `reset()`: every missile, visual and unit gone; the countermeasures cleared.
    pub fn reset(&mut self) {
        self.detached.clear();
        self.missiles.clear();
        self.fading.clear();
        self.units.clear();
        self.cm.reset();
    }
}

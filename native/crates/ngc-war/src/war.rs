//! The island war: a port of `game/js/war.js` (Carrier Command meets Raid on Bungeling Bay), its state and its own
//! rules. Two sides each run a carrier and race to take the archipelago; islands produce for whoever holds them.
//!
//! Ported so far (each checked one call from states recorded in real headless wars, `tests/war.rs`): the tunables
//! (`COST`, `CAP_TIME`, `PROD`, `SIGHT`), the tech gate and mods, `spendable`, `aliveAA`, `updateEconomy`,
//! `updateCapture`, `pickExpansion`, the research tick, `visionSources`, `launchPoint`, `nearestLaunch`.
//!
//! war.js drives every other domain from inside its tick (rotary flight, the air war, the ground war, ships in a
//! seaway, deck operations, air defence, the effects): those calls are the [`WarHooks`] the owner of the war supplies.
//! The JS mutates entities shared by reference; here islands, structures and units live in the war and are named by
//! index (islands, structures) or by stable id (units).

use ngc_core::jsmath::{hypot2, max, min};
use ngc_core::three::{Quaternion, Vector3};

use crate::policy::ResearchPolicy;
use crate::techtree::{Econ, Situation, Tech, gate_msg, unit_allowed};

/// `COST`.
pub mod cost {
    pub const DRONE: f64 = 40.0;
    pub const AA: f64 = 30.0;
    pub const HELI: f64 = 60.0;
    pub const ESCORT: f64 = 30.0;
    pub const JET: f64 = 80.0;
    pub const SKY: f64 = 300.0;
}

/// The tunables a sweep may turn (`COST`, `CAP_TIME`, `PROD` are exported and mutable in the JS: SIM MODE's
/// `setTunable`). One per war.
#[derive(Clone, Debug, PartialEq)]
pub struct Tunables {
    pub cost: [(&'static str, f64); 6],
    /// `CAP_TIME`: heli, drone, transport.
    pub cap_time: [(&'static str, f64); 3],
    /// `PROD[kind]`: (fuel, mat) per island kind (absent = None).
    pub prod: [(&'static str, Option<f64>, Option<f64>); 5],
    /// `W.allow` replaced (a bench's `W.allow = (_, key) => key === 'gunship'`): only these keys are allowed, for
    /// both sides. None: the tech gate.
    pub allow_only: Option<Vec<String>>,
    /// (scale1, a native option) The rounds' profile, chosen when the war is built: `Scale::Source` (the JS, the
    /// default: every golden) or `Scale::Real` (findings/native-scale.md).
    pub scale: ngc_air::rounds::Scale,
}

impl Default for Tunables {
    fn default() -> Self {
        Tunables {
            cost: [
                ("drone", cost::DRONE),
                ("aa", cost::AA),
                ("heli", cost::HELI),
                ("escort", cost::ESCORT),
                ("jet", cost::JET),
                ("sky", cost::SKY),
            ],
            cap_time: [("heli", 6.0), ("drone", 9.0), ("transport", 10.0)],
            allow_only: None,
            scale: ngc_air::rounds::Scale::Source,
            prod: [
                ("fuel", Some(0.55), None),
                ("factory", None, Some(0.4)),
                ("radar", None, None),
                ("hq", Some(0.3), Some(0.3)),
                ("fortress", Some(0.6), None),
            ],
        }
    }
}

impl Tunables {
    pub fn cost(&self, k: &str) -> f64 {
        self.cost.iter().find(|e| e.0 == k).map(|e| e.1).unwrap_or(f64::NAN)
    }
    /// `CAP_TIME[type]` (undefined -> NaN, as the JS arithmetic reads it).
    pub fn cap_time(&self, k: &str) -> f64 {
        self.cap_time.iter().find(|e| e.0 == k).map(|e| e.1).unwrap_or(f64::NAN)
    }
    fn prod(&self, kind: &str) -> (Option<f64>, Option<f64>) {
        self.prod.iter().find(|e| e.0 == kind).map(|e| (e.1, e.2)).unwrap_or((None, None))
    }
}

/// `SIGHT`.
pub const SIGHT_HELI: f64 = 180.0;
pub const SIGHT_CARRIER: f64 = 230.0;
pub const SIGHT_DRONE: f64 = 100.0;
pub const SIGHT_ISLAND: f64 = 130.0;
pub const SIGHT_RADAR: f64 = 380.0;
/// ships.js `CARRIER.DECK`.
pub const CARRIER_DECK: f64 = 8.0;

/// `PROD_KIND`: the building an island's production needs.
fn prod_kind(kind: &str) -> Option<&'static str> {
    match kind {
        "fuel" => Some("fuel"),
        "factory" => Some("factory"),
        "radar" => Some("radar"),
        "fortress" => Some("fuel"),
        _ => None,
    }
}

/// JS truthiness of a number (`!!x`).
#[inline]
pub fn truthy(x: f64) -> bool {
    x != 0.0 && !x.is_nan()
}

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}

/// A side's store (`W.P` is main.js's G; `W.E` the enemy's).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Store {
    pub mat: f64,
    pub fuel: f64,
    /// `S.fuelMax` (the player's tank; absent for the enemy: `?? 1e9`).
    pub fuel_max: Option<f64>,
    /// `E.bship`: the LEVIATHAN's progress (the enemy's store only).
    pub bship: f64,
}

/// A building or a gun on an island (`I.structs` entries).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Structure {
    pub kind: String,
    pub side: u8,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub hp: f64,
    pub max: f64,
    pub dead: bool,
    pub r: f64,
    pub h: f64,
    pub rebuild: f64,
    /// Seconds until a gun is up (0: built).
    pub building: f64,
    /// `s.sam`: `'sa2'` for a battery (not one of the island's guns).
    pub sam: Option<String>,
    /// `s.cd` (drawn at addStruct; the old island gun's cooldown, unused by the defence units).
    pub cd: f64,
    /// The mesh's heading (`mesh.rotation.y`: the renderer's; a gun's own is its defence unit's).
    pub yaw: f64,
    /// A gun's (or a battery's) defence unit: its id in `War::defence`.
    pub def: Option<u64>,
    /// Its model shows its own ruin (`mesh.userData.setState`: the world's faction structures, the SA-2 battery);
    /// otherwise a flattened structure leaves rubble (`s.rubble`).
    pub set_state: bool,
    pub rubble: bool,
    /// A faction structure's own look (world/structures.js `ud.state`: style, condition, growth), which draws the war's
    /// dice while a RUNAWAY site grows (`ud.tick`). None for the guns and batteries.
    pub look: Option<Look>,
    /// `s.aimYaw`, `s.aimPitch`: where gunFire last laid a gun without a defence unit (the generic mount).
    pub aim: Option<(f64, f64)>,
}

/// A faction structure's look (world/structures.js `st`): the 1980 or RUNAWAY style, intact / damaged / destroyed,
/// how far a RUNAWAY site has grown out of the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// `st.style === 'rw'`
    pub rw: bool,
    /// `st.cond`: 0 intact, 1 damaged, 2 destroyed
    pub cond: u8,
    pub grow: f64,
    pub had_rw: bool,
    pub side: u8,
}

impl Look {
    /// A new structure's look (`st` with `side === 2` built in the RUNAWAY's style, fully grown).
    pub fn new(side: u8) -> Look {
        Look { rw: side == 2, cond: 0, grow: 1.0, had_rw: false, side }
    }
    /// `ud.setSide(side)`: the machines build over a ruin they take; a site taken back is a 1980 one with shards.
    pub fn set_side(&mut self, side: u8) {
        self.side = side;
        if side == 2 && !self.rw {
            self.rw = true;
            self.grow = 0.0;
            if self.cond == 2 {
                self.cond = 0;
            }
        } else if side != 2 && self.rw {
            self.rw = false;
            self.had_rw = true;
            self.cond = if self.cond == 2 { 2 } else { 0 };
        }
    }
    /// `ud.setState(state)`: 'destroyed' or back to 'intact' (a RUNAWAY site grows again).
    pub fn set_state(&mut self, destroyed: bool) {
        if destroyed {
            self.cond = 2;
        } else {
            self.cond = 0;
            if self.rw {
                self.grow = 0.0;
            }
        }
    }
    /// `ud.onHp(k)`: under half its hit points an intact structure shows its damage.
    pub fn on_hp(&mut self, k: f64) {
        if k < 0.5 && k > 0.0 && self.cond == 0 {
            self.cond = 1;
        }
    }
    /// `ud.tick(dt, t)`'s simulation: a RUNAWAY site standing (`rIntact.visible`) grows out of the ground in 9 s, its
    /// sparks drawing the war's dice (`Math.random() < dt * 14`, then three for the spark's place).
    pub fn tick(&mut self, dt: f64, d: &mut dyn crate::dice::Dice) {
        if self.rw && self.cond != 2 && self.grow < 1.0 {
            self.grow = min(1.0, self.grow + dt / 9.0);
            if d.random() < dt * 14.0 {
                d.random();
                d.random();
                d.random();
            }
        }
    }
}

/// `I.cap`: who is taking the pad and how far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cap {
    pub side: u8,
    pub t: f64,
}

/// An island's pad as the war reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IslandPad {
    pub x: f64,
    pub z: f64,
    pub h: f64,
    pub r: f64,
}

/// `W.islands` entries (ISLANDS with the war's state).
#[derive(Clone, Debug, PartialEq)]
pub struct Island {
    pub name: String,
    pub kind: String,
    pub owner: u8,
    pub owner0: u8,
    pub cave: bool,
    pub x: f64,
    pub z: f64,
    pub r: f64,
    pub pad: IslandPad,
    pub cap: Option<Cap>,
    pub cap_blocked: Option<f64>,
    pub seen: f64,
    pub last_hit: f64,
    /// `I.lostT` (undefined reads as -1e9 where it is used).
    pub lost_t: Option<f64>,
    /// `I.lostSK`: when a Sea Knight was lost going there (the TASK FORCE commander waits).
    pub lost_sk: Option<f64>,
    pub stock: f64,
    /// `I.yard`: the shipyard's index in `structs` (IRONHOLD).
    pub yard: Option<usize>,
    pub structs: Vec<Structure>,
}

/// What a unit is after (`u.target`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    None,
    Player,
    Island(usize),
    Struct(usize, usize),
    Unit(u64),
}

/// `W.units` entries: what the war's own rules read of a unit (each unit's module keeps the rest).
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub id: u64,
    pub ty: String,
    pub side: u8,
    pub p: Vector3,
    pub v: Vector3,
    pub hp: f64,
    pub hp_max: f64,
    pub dead: bool,
    pub dying: bool,
    pub gone: bool,
    pub landed: bool,
    pub target: Target,
    /// A squad's own capture time.
    pub cap_time: Option<f64>,
    /// `u.dims`: a ship.
    pub dims: bool,
    pub sinking: Option<f64>,
    pub last_hit: Option<f64>,
    pub no_hit: bool,
    pub ext: bool,
    /// A freighter's home island.
    pub from: Option<usize>,
    /// A gunship's guard point (`u.home`).
    pub home: Option<[f64; 2]>,
    /// A gunship's raid target (`u.raid`).
    pub raid: Target,
    /// A gunship's orbit phase (the JS keeps it in `u.id`).
    pub phase: Option<f64>,
    /// A ship's replanning timer and path.
    pub plan: Option<f64>,
    pub path: Vec<[f64; 2]>,
    /// A freighter's cargo and repath timer.
    pub cargo: Option<f64>,
    pub repath: Option<f64>,
    /// `u.air`: a fixed-wing aircraft of the air war.
    pub air: bool,
    /// The carrier's ordered goal.
    pub goal: Option<[f64; 2]>,
    /// The ALBATROSS's sky refit (`u.sky`: absent until W.upgradeCarrier).
    pub sky: Option<Sky>,
    /// A ship's heading (`u.yaw`, rad; -z forward).
    pub yaw: f64,
    /// A ship's length (`u.dims.L`, m; 0 for what is not a ship).
    pub dims_l: f64,
    /// The LEVIATHAN's railgun turrets (`u.turrets`).
    pub turrets: Vec<Turret>,
    /// A Sea Knight sent to reinforce one of our islands (`u.reinforce`, makeAir's extra).
    pub reinforce: bool,
    /// The hit radius of an aircraft (`u.r`; NaN when it has none).
    pub r: f64,
    /// An aircraft's decoys (`u.decoys`, `u.flares`: gameproj.js's rule).
    pub decoys: Option<f64>,
    pub flares: Option<f64>,
    /// A ship's beam and deck height (`u.dims.W`, `u.dims.DECK`) and the island's tower (`TOWER_X`, `TOWER_Z`,
    /// `TOWER_H`: the ALBATROSS's dims; none for a builder's own).
    pub dims_w: f64,
    pub dims_deck: f64,
    pub tower: Option<[f64; 3]>,
    /// A ship's gun mounts (`u.guns`).
    pub guns: Vec<ShipGun>,
    /// `u.rot`: a rotary unit (CH-46, MV-22, RW-3 and their squads), flown by units/air/rotary (`ROT.update`).
    pub rot: bool,
    /// `u.sim || u.drone`: flown by the air war's pilots (`W.air.update`).
    pub flown: bool,
    /// `u.stowed` (a helicopter below decks), `u.kind` (the rotary units' 'ch46', 'mv22', ...).
    pub stowed: bool,
    pub kind: Option<String>,
    /// `u.ground`: a squad proxy of the ground war (the AA guns do not engage it).
    pub ground: bool,
    /// The war's own aircraft (makeAir's legacy units): `u.ph` (NaN until set), `u.cd`, `u.state`, a gunship's
    /// `u.retarget`.
    pub ph: f64,
    pub cd: f64,
    pub state: Option<String>,
    pub retarget: Option<f64>,
    /// A ship's mesh pose (`placeShip`: position with the heave, rotation pitch / yaw / roll): its gun mounts' parent.
    pub pose: Option<(Vector3, Quaternion)>,
    /// A ground war squad proxy's `P.captured` (groundwar.js makeProxy: war.js setting `dead` on it marks it captured
    /// instead while it is not wiped out; its `dead` is `P.wiped`).
    pub captured: bool,
}

/// A ship's gun mount (`u.guns` entries): where it is this frame (`g.mesh.getWorldPosition`: the ship's pose,
/// the naval models'), its hit points and the rebuild clock.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShipGun {
    pub pos: Vector3,
    pub hp: f64,
    pub max: f64,
    pub dead: bool,
    pub rebuild: f64,
    /// Its defence unit (`g.def`: the unit's id in `War::defence`); None for a generic mount (gunFire).
    pub def: Option<u64>,
    /// The generic mount's cooldown and range, and where gunFire laid it (`g.aimYaw`, `g.aimPitch`).
    pub cd: f64,
    pub range: f64,
    pub aim: Option<(f64, f64)>,
}

/// `u.sky`: the sky carrier's levers, attitude and refit (war.js W.upgradeCarrier, flySky).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sky {
    pub refit: f64,
    pub up: bool,
    pub deploy: f64,
    pub spin: f64,
    pub tel: f64,
    pub helm_in: f64,
    pub lift: f64,
    pub tel_v: f64,
    pub helm_v: f64,
    pub lift_v: f64,
    pub yaw_rate: f64,
    pub vy: f64,
    pub pitch: f64,
    pub roll: f64,
    pub manual: bool,
    pub hold: f64,
    pub scrape_t: f64,
    /// `S.lastV`, `S.washT` (set as she flies), `S.falling`, `S.fallen` (shot down).
    pub last_v: Option<f64>,
    pub wash_t: Option<f64>,
    pub falling: bool,
    pub fallen: bool,
}

/// A railgun turret of the LEVIATHAN: its cooldown, where it stands along the hull (`mesh.position.z`) and where it
/// is trained (`mesh.rotation.y`, relative to the hull).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turret {
    pub cd: f64,
    pub z: f64,
    pub ry: f64,
}

/// A round in flight (`W.proj` entries: `shoot(kind, side, x, y, z, vx, vy, vz, life, extra)`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proj {
    /// A stable identity (the telemetry's `b._simSeen` marks the object): `War::shots` at `shoot`; 0 for a round
    /// that did not come from `shoot`.
    pub id: u64,
    pub kind: String,
    pub side: u8,
    pub p: Vector3,
    pub v: Vector3,
    pub life: f64,
    /// A missile's target (`b.tgt`: a unit or the player; None once it is lost) and its motor (`age`, `spd`), the decoy
    /// stage passed (`b.dc`).
    pub tgt: Option<Target>,
    pub age: f64,
    pub spd: f64,
    pub dc: Option<f64>,
    /// `b.boom`: fused this frame (the proximity fuse, the RW-7's point defence).
    pub boom: bool,
    /// `b.gwHit`: it hit a ground unit (the ground war moved it there); `b._gw`: the machines heard it.
    pub gw_hit: bool,
    pub gw: bool,
    /// (scale1) A round on real ballistics (`Scale::Real`): flown by `ngc_air::rounds::step` instead of the kind's
    /// arcade gravity, and tested along its whole path. None (always under `Scale::Source`): the JS's rules.
    pub ball: Option<ngc_air::rounds::Ball>,
    /// (scale1) Seconds since it left the muzzle (a rocket's motor burns on it).
    pub bt: f64,
}

impl Default for Unit {
    fn default() -> Self {
        Unit {
            id: 0,
            ty: String::new(),
            side: 0,
            p: Vector3::default(),
            v: Vector3::default(),
            hp: 0.0,
            hp_max: 0.0,
            dead: false,
            dying: false,
            gone: false,
            landed: false,
            target: Target::None,
            cap_time: None,
            dims: false,
            sinking: None,
            last_hit: None,
            no_hit: false,
            ext: false,
            from: None,
            home: None,
            raid: Target::None,
            phase: None,
            plan: None,
            path: Vec::new(),
            cargo: None,
            repath: None,
            air: false,
            goal: None,
            sky: None,
            yaw: 0.0,
            dims_l: 0.0,
            turrets: Vec::new(),
            reinforce: false,
            r: f64::NAN,
            decoys: None,
            flares: None,
            dims_w: 0.0,
            dims_deck: 0.0,
            tower: None,
            guns: Vec::new(),
            rot: false,
            flown: false,
            stowed: false,
            kind: None,
            ground: false,
            ph: f64::NAN,
            cd: 0.0,
            state: None,
            retarget: None,
            pose: None,
            captured: false,
        }
    }
}

/// The player as the war reads it (`PL`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Player {
    pub alive: bool,
    pub in_cave: bool,
    pub landed: bool,
    pub kind: String,
    pub cap_time: Option<f64>,
    pub pos: Vector3,
    pub sight: Option<f64>,
    pub sources: Option<Vec<VisionSource>>,
    pub detect: Option<f64>,
    /// `pl.vel` (an air target's lead) and `pl.hitR`.
    pub vel: Vector3,
    pub hit_r: Option<f64>,
}

/// A circle of sight on the fog map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisionSource {
    pub x: f64,
    pub z: f64,
    pub r: f64,
}

/// The calls war.js makes into other domains from the rules ported here.
pub trait WarHooks {
    /// `GW.presence(I, side)`: the ground war's able units of a side on an island.
    fn presence(&self, isl: usize, side: u8) -> f64;
    /// `W.setOwner(I, side, how)` (its effects: the burst, the guns, the score, the end; see `set_owner`).
    fn set_owner(&mut self, war: &mut War, isl: usize, side: u8, how: &str);
    /// `feed(text, kind)` (capture's ENEMY LANDING call; seventh pass: the port had dropped it)
    fn feed(&mut self, _text: &str, _kind: &str) {}
}

/// The war's state (`W`).
#[derive(Clone, Debug)]
pub struct War {
    pub time: f64,
    pub econ_t: f64,
    pub think_t: f64,
    pub raid_t: f64,
    pub trans_t: Option<f64>,
    pub freight_t: Option<f64>,
    /// `W.over`: (result, why).
    pub over: Option<(String, String)>,
    /// `W.P`, `W.E`.
    pub p: Store,
    pub e: Store,
    pub research_hold: [f64; 3],
    pub doctrine: [Option<String>; 3],
    /// `W.tech[1]`, `W.tech[2]` (index 0 unused).
    pub tech: [Option<Tech>; 3],
    pub research_policy: [ResearchPolicy; 3],
    pub islands: Vec<Island>,
    pub units: Vec<Unit>,
    /// Units gone from `units` that a unit still names as its `target` or `raid`: the JS's records are objects, and a
    /// WASP that was strafing a Sea Knight goes on reading the removed one's last place until its next retarget (up to
    /// 1 s). The war keeps the ones it removes itself (W.update); a host that takes a unit out of `units` (the air
    /// war's `deactivate`) hands it over here. Unreferenced ones are dropped at each removal.
    pub ghosts: Vec<Unit>,
    /// The units this step took out of `units` (`W.update` clears it first): the JS goes on holding the objects (casevac
    /// reads a Sea Knight's fate from its own after the war has dropped it).
    pub gone: Vec<Unit>,
    /// `W.proj`: rounds in flight.
    pub proj: Vec<Proj>,
    pub carrier: Option<u64>,
    pub enemy_carrier: Option<u64>,
    pub battleship: Option<u64>,
    pub tun: Tunables,
    /// `W.defence`: the air-defence units (the islands' guns and batteries, the ships' mounts) and their missiles.
    pub defence: crate::defence::brain::Defence,
    /// The next defence unit's id.
    pub next_def: u64,
    /// `ctx.carrierStart`: the ALBATROSS's starting spot and heading.
    pub carrier_start: [f64; 3],
    /// `ctx.enemyStart`: the KRAKEN's starting spot (where she runs to when hurt).
    pub enemy_start: [f64; 3],
    /// What the step did that a program shows and plays (the JS calls the renderer and the sound there: a muzzle flash,
    /// an impact's look, an explosion, a boom). A record for the host only: nothing in the war reads it, so it changes
    /// no result. `W.update` clears it first, like [`War::gone`].
    pub fx: Vec<WarFx>,
    /// Rounds fired so far (`shoot`): the next round's [`Proj::id`].
    pub shots: u64,
    /// (sim5) The air-to-air missiles `updateProj` took out of `W.proj` this step, as they last were (cleared as it
    /// begins): a pilot that holds one as its threat reads it so, as the JS's pilot reads the object it holds
    /// (`awwar`'s `AirState::held_aams`). Each with the index it had in `W.proj` as it left. A record for the air
    /// war's host: nothing else reads it.
    pub aams_gone: Vec<(usize, Proj)>,
    /// (sim5, the kill table) What the next [`War::damage`] is from, for its [`WarFx::Hit`]: a round's kind (`"b"`,
    /// `"ciws"`, `"jb"`, `"aam"`, `"rocket"`, `"bomb"`, `"shell"`, `"flak"`), `"sam"` and `"laser"` (a defence's missile
    /// and beam), `"ground"` (the ground war's), `"crash"` (a falling aircraft), `"player"` (a program's call). Set by
    /// the caller around its call and put back after; nothing of the war reads it (no result changes).
    pub cause: Option<&'static str>,
    /// (sim5, the modes' requests) Islands whose owner only `set_owner` from outside changes (R1: the war's own capture
    /// holds off), and each side's objective (R2: index 0 the TASK FORCE's, 1 the RUNAWAY's; its commander attacks or
    /// defends that island first). Empty and None: the JS's war.
    pub locked: std::collections::BTreeSet<usize>,
    pub objective: [Option<usize>; 2],
    /// (sim5, R4) The rounds a program's player fired (`Proj::id`): their cause is "player".
    pub player_proj: std::collections::BTreeSet<u64>,
}

/// One of the effects a step of the war spawns (see [`War::fx`]), where war.js hands it to the renderer or the sound.
#[derive(Clone, Debug, PartialEq)]
pub enum WarFx {
    /// `shoot(kind, side, ...)`: a round into `W.proj` (the muzzle flash; its tracer is the round itself: `id` is its
    /// [`Proj::id`]).
    Shot { id: u64, kind: String, side: u8, p: Vector3, v: Vector3 },
    /// A round's end in `updateProj` (the impact's look: a splash when `wet`, a puff on a hull or the ground; `hit`:
    /// what it struck of the war's, if anything). `id`: the round's.
    Impact { id: u64, kind: String, side: u8, p: Vector3, wet: bool, hit: Option<crate::tick::HitT> },
    /// `blast(x, y, z, r, dmg, side)`: an explosion.
    Blast { p: Vector3, r: f64, dmg: f64, side: u8 },
    /// `damage(t, dmg, side)` on something of the war's (the player's hurt is the host's `hurt_player`). `cause`:
    /// (sim5) what it is from ([`War::cause`]; None: not named).
    Hit { target: crate::tick::HitT, dmg: f64, side: u8, cause: Option<&'static str> },
    /// Destroyed by the war's rules: an aircraft starts to fall, a ship's gun mount or an island's structure is
    /// flattened, a ship starts to sink (the explosion, the fire, the boom).
    Destroyed { target: crate::tick::HitT },
}

impl War {
    pub fn unit(&self, id: u64) -> Option<&Unit> {
        self.units.iter().find(|u| u.id == id)
    }
    /// A unit by id, or the last record of one gone from `units` (the JS's object a target still holds).
    pub fn unit_or_ghost(&self, id: u64) -> Option<&Unit> {
        self.unit(id).or_else(|| self.ghosts.iter().find(|u| u.id == id))
    }
    /// The ghosts still named by a unit's `target` or `raid` (and not back in `units`) are kept, the rest dropped.
    pub fn prune_ghosts(&mut self) {
        let named = |id: u64, us: &[Unit]| {
            us.iter().any(|u| u.target == crate::war::Target::Unit(id) || u.raid == crate::war::Target::Unit(id))
        };
        let us = &self.units;
        self.ghosts.retain(|g| !us.iter().any(|u| u.id == g.id) && named(g.id, us));
    }
    pub fn unit_mut(&mut self, id: u64) -> Option<&mut Unit> {
        self.units.iter_mut().find(|u| u.id == id)
    }
    fn ship(&self, id: Option<u64>) -> Option<&Unit> {
        id.and_then(|i| self.unit(i))
    }
    /// `store(side)`.
    pub fn store(&mut self, side: u8) -> &mut Store {
        if side == 1 { &mut self.p } else { &mut self.e }
    }

    /// `W.allow(side, key)`: the TECH gate.
    pub fn allow(&self, side: u8, key: &str) -> bool {
        if let Some(a) = &self.tun.allow_only {
            return a.iter().any(|k| k == key);
        }
        unit_allowed(self.tech[side as usize].as_ref(), key)
    }
    /// `W.gateMsg(side, key)`.
    pub fn gate_msg(&self, side: u8, key: &str) -> String {
        gate_msg(self.tech[side as usize].as_ref(), key)
    }
    /// `W.techMod(side, key)`.
    pub fn tech_mod(&self, side: u8, key: &str) -> f64 {
        match self.tech.get(side as usize).and_then(|t| t.as_ref()) {
            Some(t) => t.mod_value(key),
            None => 1.0,
        }
    }
    /// `W.spendable(side)`: the store less the research budget held back.
    pub fn spendable(&self, side: u8) -> f64 {
        let s = if side == 1 { &self.p } else { &self.e };
        max(0.0, s.mat - self.research_hold[side as usize])
    }
    /// `W.aliveAA(I, side = I.owner)`: the island's guns that are up (an SA-2 battery is not one of them).
    pub fn alive_aa(&self, isl: usize, side: Option<u8>) -> usize {
        let i = &self.islands[isl];
        let side = side.unwrap_or(i.owner);
        i.structs
            .iter()
            .filter(|s| s.kind == "aa" && s.sam.is_none() && !s.dead && s.side == side && !truthy(s.building))
            .count()
    }

    /// `restoreStruct(s)`: the state part (the mesh, rubble, chimneys and colours are the renderer's; an SA-2
    /// battery stands its antennas up again).
    fn restore_struct(&mut self, isl: usize, k: usize) {
        let s = &mut self.islands[isl].structs[k];
        s.dead = false;
        s.hp = s.max;
        s.rubble = false;
        // (WORLD: setState('intact'), then recolor: setSide(s.side))
        if let Some(l) = s.look.as_mut() {
            l.set_state(false);
            l.set_side(s.side);
        }
        let sam = s.sam.is_some();
        if let Some(u) = self.def_unit(isl, k) {
            u.dead = false;
            if sam {
                crate::defence::sa2::set_state(u, false);
            }
        }
    }

    /// `updateEconomy(dt)`: once a second, what the islands produce, the LEVIATHAN's progress, rebuilds, the carriers'
    /// own repairs.
    pub fn update_economy(&mut self, dt: f64) {
        self.update_economy_fed(dt, &mut |_, _| {});
    }

    /// `updateEconomy(dt)` with the feed (a building of ours rebuilt).
    pub fn update_economy_fed(&mut self, dt: f64, feed: &mut dyn FnMut(&str, &str)) {
        self.econ_t += dt;
        if self.econ_t < 1.0 {
            return;
        }
        let k = self.econ_t;
        self.econ_t = 0.0;
        let bship_ok = self.allow(2, "battleship");
        let kb = k * self.tech_mod(2, "bship.rate");
        for ii in 0..self.islands.len() {
            let owner = self.islands[ii].owner;
            if owner == 0 {
                continue;
            }
            let i = &self.islands[ii];
            let pk = prod_kind(&i.kind);
            let prod_ok = pk.is_none_or(|pk| i.structs.iter().any(|s| s.kind == pk && !s.dead));
            let hq_ok = i.structs.iter().any(|s| s.kind == "hq" && !s.dead);
            let (pf, pm) = self.tun.prod(&i.kind);
            let kind = i.kind.clone();
            if prod_ok && hq_ok {
                let km = k * self.tech_mod(owner, "econ.mat");
                let kf = k * self.tech_mod(owner, "econ.fuel");
                if owner == 2 && kind != "hq" {
                    let i = &mut self.islands[ii];
                    i.stock = i.stock + pm.unwrap_or(0.0) * km + pf.unwrap_or(0.0) * 0.5 * kf;
                } else {
                    let s = self.store(owner);
                    if let Some(f) = pf
                        && f != 0.0
                    {
                        s.fuel = min(s.fuel_max.unwrap_or(1e9), s.fuel + f * kf);
                    }
                    if let Some(m) = pm
                        && m != 0.0
                    {
                        s.mat += m * km;
                    }
                }
            }
            if owner == 2 && kind == "factory" && prod_ok && bship_ok {
                self.e.bship += 0.08 * kb;
            }
            // rebuild flattened buildings when the owner can pay for it and nobody has hit the island for a while
            for sk in 0..self.islands[ii].structs.len() {
                let s = &self.islands[ii].structs[sk];
                if s.dead && s.kind != "aa" && s.side == owner {
                    self.islands[ii].structs[sk].rebuild -= k;
                    let last_hit = self.islands[ii].last_hit;
                    if self.islands[ii].structs[sk].rebuild <= 0.0
                        && self.time - last_hit > 30.0
                        && self.store(owner).mat >= 20.0
                    {
                        self.store(owner).mat -= 20.0;
                        self.restore_struct(ii, sk);
                        if owner == 1 {
                            let i = &self.islands[ii];
                            feed(&format!("{}: {} REBUILT", i.name, i.structs[sk].kind.to_uppercase()), "good");
                        }
                    }
                }
            }
        }
        if let Some(ih) = self.islands.iter().find(|i| i.name == "IRONHOLD")
            && let Some(y) = ih.yard
            && !ih.structs[y].dead
            && ih.owner == 2
            && bship_ok
        {
            self.e.bship += 0.06 * kb;
        }
        if self.battleship.is_some() {
            self.e.bship = min(self.e.bship, 99.0);
        }
        // carriers patch themselves up with materiel when nobody is shooting at them
        for cid in [self.carrier, self.enemy_carrier] {
            let Some(c) = self.ship(cid).cloned() else { continue };
            if c.sinking.is_none() && c.hp < c.hp_max && self.time - c.last_hit.unwrap_or(-99.0) > 15.0 {
                let rep = self.tech_mod(c.side, "ship.repair");
                let s_mat = self.store(c.side).mat;
                let fix = min(min(c.hp_max - c.hp, 3.0 * k * rep), s_mat * 4.0);
                self.unit_mut(c.id).unwrap().hp += fix;
                self.store(c.side).mat -= fix / 4.0;
            }
        }
    }

    /// `pickExpansion(fromX, fromZ)`: the island the enemy goes for next (the nearest, scaled by what guards it).
    pub fn pick_expansion(&self, from: Option<(f64, f64)>) -> Option<usize> {
        // (sim5, a mode's request R2) the RUNAWAY's objective first while it is not theirs (not the TASK FORCE's HQ,
        // which transports cannot take) and no landing party of theirs is on its way there
        if let Some(ii) = self.objective[1]
            && ii < self.islands.len()
            && self.islands[ii].owner != 2
            && self.islands[ii].kind != "hq"
            && !self.units.iter().any(|u| {
                (u.ty == "transport" || (u.ty == "squad" && u.side == 2)) && u.target == Target::Island(ii) && !u.dead
            })
        {
            return Some(ii);
        }
        let c = self.ship(self.enemy_carrier).filter(|c| c.sinking.is_none()).map(|c| c.p);
        let (ox, oz) = match from {
            Some(f) => f,
            None => match c {
                Some(p) => (p.x, p.z),
                None => (420.0, -400.0),
            },
        };
        let mut best = None;
        let mut bs = 1e9;
        for (ii, i) in self.islands.iter().enumerate() {
            if i.owner == 2 || i.kind == "hq" {
                continue;
            }
            if i.owner == 1 && self.alive_aa(ii, None) > 0 {
                continue; // guarded: needs a raid first
            }
            if self.units.iter().any(|u| {
                (u.ty == "transport" || (u.ty == "squad" && u.side == 2)) && u.target == Target::Island(ii) && !u.dead
            }) {
                continue; // a landing party there counts too
            }
            if self.time - i.lost_t.unwrap_or(-1e9) < 100.0 {
                continue; // lost a transport there recently
            }
            let mut danger = 0.0;
            for j in &self.islands {
                for g in &j.structs {
                    if g.kind == "aa" && !g.dead && g.side == 1 && hypot2(g.x - i.pad.x, g.z - i.pad.z) < 160.0 {
                        danger += 1.0;
                    }
                }
            }
            if let Some(cr) = self.ship(self.carrier)
                && cr.sinking.is_none()
                && hypot2(cr.p.x - i.pad.x, cr.p.z - i.pad.z) < 170.0
            {
                danger += 3.0;
            }
            let sc = hypot2(i.x - ox, i.z - oz)
                * (if i.owner == 1 { 0.8 } else { 1.0 })
                * (if i.kind == "factory" { 0.85 } else { 1.0 })
                * (1.0 + danger);
            if sc < bs {
                bs = sc;
                best = Some(ii);
            }
        }
        best
    }

    /// `research(side, pl)`: the side's research tick under its policy; the RUNAWAY holds its next programme's budget
    /// back from unit spending when it cannot start it yet.
    pub fn research_tick(&mut self, side: u8, pl: Option<&Player>, hooks: &dyn WarHooks) {
        let s = side as usize;
        self.research_hold[s] = 0.0;
        let Some(t) = &self.tech[s] else { return };
        let pol = self.research_policy[s].clone();
        if pol == ResearchPolicy::None || t.current.is_some() {
            return;
        }
        let foe = if side == 1 { 2 } else { 1 };
        let n = |f: &dyn Fn(&Unit) -> bool| {
            self.units.iter().filter(|u| u.side == foe && !u.dead && !u.dying && f(u)).count() as f64
        };
        let pl_air =
            if side == 2 && pl.is_some_and(|pl| pl.alive && !pl.in_cave && (pl.kind == "jet" || pl.kind == "tomcat")) {
                1.0
            } else {
                0.0
            };
        let foe_armour = self
            .islands
            .iter()
            .enumerate()
            .fold(0.0, |a, (ii, i)| a + if i.owner == side { hooks.presence(ii, foe) } else { 0.0 });
        let sit = Situation {
            time: self.time,
            reserve: None,
            foe_air: n(&|u| u.ty == "escort" || u.ty == "gunship" || u.ty == "shrike") + pl_air,
            foe_armour,
            foe_ships: n(&|u| u.ty == "battleship"),
            mine: self.islands.iter().filter(|i| i.owner == side).count() as f64,
        };
        let doctrine = self.doctrine[s].clone().unwrap_or_default();
        let st = if side == 1 { &self.p } else { &self.e };
        let econ = Econ { mat: st.mat, fuel: st.fuel };
        let id = pol.pick(t, &econ, &sit, &doctrine);
        if let Some(id) = id {
            // W.research(side, id): pays from the side's store
            let mut e = econ;
            let r = self.tech[s].as_mut().unwrap().research(id, Some(&mut e));
            if r.is_ok() {
                let st = self.store(side);
                st.mat = e.mat;
                st.fuel = e.fuel;
            }
        } else if side == 2 && pol.has_plan() {
            let t = self.tech[s].as_ref().unwrap();
            self.research_hold[s] = pol.plan(t, &sit, &doctrine).map(|p| p.mat).filter(|&m| m != 0.0).unwrap_or(0.0);
        }
    }

    /// `W.visionSources(pl)`: the circles of sight on the fog map.
    pub fn vision_sources(&self, pl: &Player) -> Vec<VisionSource> {
        let mut s = Vec::new();
        let sm = self.tech_mod(1, "sight");
        if pl.alive {
            let r = if pl.in_cave {
                60.0
            } else {
                match pl.sight {
                    Some(v) if v != 0.0 && !v.is_nan() => v,
                    _ => SIGHT_HELI,
                }
            };
            s.push(VisionSource { x: pl.pos.x, z: pl.pos.z, r });
        }
        if pl.alive
            && let Some(src) = &pl.sources
        {
            s.extend(src.iter().copied());
        }
        for u in &self.units {
            if u.side == 1 && !u.dead && !u.gone {
                let r = if u.dims { SIGHT_CARRIER * (1.0 + clamp(u.p.y / 120.0, 0.0, 0.8)) } else { SIGHT_DRONE };
                s.push(VisionSource { x: u.p.x, z: u.p.z, r });
            }
        }
        for i in &self.islands {
            if i.owner == 1 {
                let radar = i.kind == "radar" && i.structs.iter().any(|q| q.kind == "radar" && !q.dead);
                s.push(VisionSource { x: i.x, z: i.z, r: if radar { SIGHT_RADAR } else { SIGHT_ISLAND + i.r * 0.4 } });
            }
        }
        if sm == 1.0 { s } else { s.into_iter().map(|v| VisionSource { r: v.r * sm, ..v }).collect() }
    }

    /// `launchPoint(side)`: from the carrier's deck if she is afloat, else the side's HQ pad.
    pub fn launch_point(&self, side: u8) -> [f64; 3] {
        let c = self.ship(if side == 1 { self.carrier } else { self.enemy_carrier });
        // (!c.sinking && c.sinking === undefined)
        if let Some(c) = c
            && c.sinking.is_none()
        {
            return [c.p.x, CARRIER_DECK + 4.0 + max(0.0, c.p.y), c.p.z];
        }
        let hq = self.islands.iter().find(|i| i.kind == "hq" && i.owner0 == side).expect("a side's HQ island");
        [hq.pad.x, hq.pad.h + 4.0, hq.pad.z]
    }

    /// `nearestLaunch(x, z)`: the enemy's nearest launch point (its carrier or an island with a standing HQ).
    pub fn nearest_launch(&self, x: f64, z: f64) -> [f64; 3] {
        let mut best = self.launch_point(2);
        let mut bd = hypot2(best[0] - x, best[2] - z);
        for i in &self.islands {
            if i.owner == 2 && i.structs.iter().any(|s| s.kind == "hq" && !s.dead) {
                let d = hypot2(i.pad.x - x, i.pad.z - z);
                if d < bd {
                    bd = d;
                    best = [i.pad.x, i.pad.h + 4.0, i.pad.z];
                }
            }
        }
        best
    }

    /// `updateCapture(dt, pl)`: who is on each pad, how far they have taken it; a full capture calls
    /// `hooks.set_owner` and the landers there become the garrison.
    pub fn update_capture(&mut self, dt: f64, pl: &Player, hooks: &mut dyn WarHooks) {
        for ii in 0..self.islands.len() {
            let (p, owner, cave, kind) = {
                let i = &self.islands[ii];
                (i.pad, i.owner, i.cave, i.kind.clone())
            };
            let mut side = 0u8;
            let mut rate = 0.0;
            let mut who = String::new();
            if pl.alive
                && !pl.in_cave
                && pl.landed
                && hypot2(pl.pos.x - p.x, pl.pos.z - p.z) < p.r + 1.0
                && owner != 1
                && !cave
            {
                side = 1;
                let ct = match pl.cap_time {
                    Some(c) if c != 0.0 && !c.is_nan() => c,
                    _ => self.tun.cap_time("heli"),
                };
                rate = 1.0 / (ct * self.tech_mod(1, "cap.time"));
                who = if pl.kind == "foot" { "infantry".into() } else { "heli".into() };
            }
            for u in &self.units {
                if u.landed && u.target == Target::Island(ii) && !u.dead && !u.dying && u.side != owner {
                    if cave && u.side == 1 {
                        continue;
                    }
                    if kind == "hq" && u.side == 2 {
                        continue; // our HQ can't be taken by transports
                    }
                    if side == 0 || side == u.side {
                        side = u.side;
                        let ct = match u.cap_time {
                            Some(c) if c != 0.0 && !c.is_nan() => c,
                            _ => self.tun.cap_time(&u.ty),
                        };
                        rate += 1.0 / (ct * self.tech_mod(u.side, "cap.time"));
                        if who.is_empty() {
                            who = u.ty.clone();
                        }
                    }
                }
            }
            let guarded = self.alive_aa(ii, None) > 0;
            if side == 0 || guarded {
                let i = &mut self.islands[ii];
                if let Some(c) = &mut i.cap {
                    c.t = max(0.0, c.t - dt * 0.2);
                    if c.t <= 0.0 {
                        i.cap = None;
                    }
                }
                if side != 0 && guarded {
                    i.cap_blocked = Some(self.time);
                }
                continue;
            }
            // (sim5, a mode's request R1) a locked island's owner is the mode's: the war's own capture holds off
            if self.locked.contains(&ii) {
                continue;
            }
            let i = &mut self.islands[ii];
            if i.cap.is_none_or(|c| c.side != side) {
                i.cap = Some(Cap { side, t: 0.0 });
                if side == 2 {
                    let t = format!("ENEMY LANDING ON {}", i.name);
                    hooks.feed(&t, "bad");
                }
            }
            let c = i.cap.as_mut().unwrap();
            c.t += rate * dt;
            let full = c.t >= 1.0;
            if full {
                hooks.set_owner(self, ii, side, if who == "heli" { "BY HELICOPTER" } else { "" });
                for u in &mut self.units {
                    if u.target == Target::Island(ii) && u.landed {
                        if u.ty == "squad" && u.ext {
                            // (a ground war proxy's `dead` setter: captured, unless wiped out; `dead` stays `wiped`)
                            if !u.dead {
                                u.captured = true;
                            }
                        } else {
                            u.dead = true; // the lander stays as the garrison
                        }
                    }
                }
            }
        }
    }
}

impl War {
    /// A war on `ISLANDS` as they stand at the start (owners, pads from the zone), no buildings, no units, the
    /// stores empty, the trees as given. (W.reset's buildings, ships and garrisons come with the defence and naval
    /// ports.)
    pub fn on_islands(pads: &[crate::zone::Pad], tech: [Option<Tech>; 3]) -> War {
        let islands = ngc_world::sites::ISLANDS
            .iter()
            .map(|s| Island {
                name: s.name.into(),
                kind: match s.kind {
                    ngc_world::sites::SiteKind::Hq => "hq",
                    ngc_world::sites::SiteKind::Fortress => "fortress",
                    ngc_world::sites::SiteKind::Fuel => "fuel",
                    ngc_world::sites::SiteKind::Factory => "factory",
                    ngc_world::sites::SiteKind::Radar => "radar",
                }
                .into(),
                owner: s.owner,
                owner0: s.owner,
                cave: s.cave(),
                x: s.x,
                z: s.z,
                r: s.r,
                pad: IslandPad { x: pads[s.id].x, z: pads[s.id].z, h: pads[s.id].h, r: pads[s.id].r },
                cap: None,
                cap_blocked: None,
                seen: if s.owner == 1 { 1.0 } else { -1.0 },
                last_hit: -99.0,
                lost_t: Some(-1e9),
                lost_sk: None,
                stock: 0.0,
                yard: None,
                structs: Vec::new(),
            })
            .collect();
        War {
            time: 0.0,
            econ_t: 0.0,
            think_t: 3.0,
            raid_t: 150.0,
            trans_t: Some(20.0),
            freight_t: Some(30.0),
            over: None,
            p: Store::default(),
            e: Store { fuel: 200.0, mat: 50.0, ..Default::default() },
            research_hold: [0.0; 3],
            doctrine: [None, Some("balanced".into()), Some("balanced".into())],
            tech,
            research_policy: [ResearchPolicy::None, ResearchPolicy::None, ResearchPolicy::Default],
            islands,
            units: Vec::new(),
            ghosts: Vec::new(),
            gone: Vec::new(),
            proj: Vec::new(),
            carrier: None,
            enemy_carrier: None,
            battleship: None,
            tun: Tunables::default(),
            defence: crate::defence::brain::Defence::new(),
            next_def: 0,
            carrier_start: [0.0; 3],
            enemy_start: [0.0; 3],
            fx: Vec::new(),
            shots: 0,
            aams_gone: Vec::new(),
            cause: None,
            locked: Default::default(),
            objective: [None, None],
            player_proj: Default::default(),
        }
    }
}

impl War {
    /// (sim5, a mode's request R2) `v` with side `side`'s objective moved to the front (unchanged without one).
    pub fn objective_first(&self, side: u8, mut v: Vec<usize>) -> Vec<usize> {
        if let Some(o) = (side as usize).checked_sub(1).and_then(|k| self.objective.get(k).copied().flatten())
            && let Some(k) = v.iter().position(|&i| i == o)
        {
            let x = v.remove(k);
            v.insert(0, x);
        }
        v
    }
}

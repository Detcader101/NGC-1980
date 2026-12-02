//! The player in the war (milestone 3): what the program tells the war about him each frame beyond craft.js's `PL`
//! (what he fired, what of his is on the ALBATROSS's deck, his jets on approach) and what the war gives back (what
//! hurt him: [`crate::Events::hurt`]; what is aimed at him and who hunts him: [`Threats`]).
//!
//! main.js's frame: the sea's clock, the player's craft (it fires: the rounds go into `W.proj` at once), `W.update(dt,
//! PL, peace)`. [`crate::Sim::step`] applies [`Player::fired`] after the sea and before the war's update, in the
//! order given.
use ngc_core::jsmath::{cos, hypot2, sin};
use ngc_core::three::Vector3;
use ngc_war::update::DeckObstacle;
use ngc_war::war::{CARRIER_DECK, War};

use crate::view::{GunAim, RoundView, SamView, V3};

/// Something the player fired or dropped this frame (the crafts' calls into war.js and the countermeasures).
#[derive(Clone, Debug, PartialEq)]
pub enum PlayerShot {
    /// `W.fireBullet(p, v)`: a door gun's or a rifle's round ('b', 1.8 s): the Huey, the Marine on foot.
    Bullet {
        p: V3,
        v: V3,
    },
    /// `W.fireRocket(p, v)`: a Huey's rocket ('rocket', 3 s).
    Rocket {
        p: V3,
        v: V3,
    },
    /// `W.dropBomb(p, v)`: a Mk-82 ('bomb', 12 s).
    Bomb {
        p: V3,
        v: V3,
    },
    /// `W.fireJetGun(p, v)`: the jets' cannon ('jb', 1.3 s).
    JetGun {
        p: V3,
        v: V3,
    },
    /// `W.fireMissile(p, v, tgt)`: an AIM-9 ('aam', 7 s) at a unit of the war (`P.tgt.u` when locked) or unguided.
    Missile {
        p: V3,
        v: V3,
        target: Option<u64>,
    },
    /// units/defence/cm.js `dropFlare` / `dropChaff` (the dispenser's program: the craft's).
    Flare {
        p: V3,
        v: V3,
    },
    Chaff {
        p: V3,
        v: V3,
    },
}

/// What of the player's is on the ALBATROSS's flight deck (main.js `war.deckHooks.obstacles`).
#[derive(Clone, Debug, PartialEq)]
pub enum DeckPresence {
    /// His Sea Knight (`ch46C.present()`): its body's place.
    SeaKnight { pos: V3 },
    /// His Huey (`Z.alive && !G.heliStowed`): its place.
    Huey { pos: V3 },
    /// His jet parked on deck (`D.present() && D.park.on`), with the craft's label ('HORNET', 'TOMCAT').
    ParkedJet { pos: V3, label: String },
}

/// One of his jets (main.js `war.deckHooks.landing`: `jetC`, `tomcatC` when present).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerJet {
    pub pos: V3,
    pub on_ground: bool,
    /// `A.hookCmd`, `A.gearCmd`
    pub hook_down: bool,
    pub gear_down: bool,
    /// `D.park.on`
    pub parked: bool,
}

/// The player's part in the ALBATROSS's deck queue.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerDeck {
    pub on_deck: Vec<DeckPresence>,
    pub jets: Vec<PlayerJet>,
    /// `war.deckHooks.recovery`: his wingman needs the landing lane (`d.wing?.needsLane`): the ALBATROSS turns for it.
    pub needs_lane: bool,
}

fn to_local(c: &ngc_war::war::Unit, x: f64, z: f64) -> (f64, f64) {
    let dx = x - c.p.x;
    let dz = z - c.p.z;
    let cs = cos(c.yaw);
    let s = sin(c.yaw);
    (dx * cs - dz * s, dx * s + dz * cs)
}

/// main.js `war.deckHooks.obstacles(c, toL)` and `.landing(c)` for the war's `deckFrame` (called only while the
/// ALBATROSS is afloat and on the sea).
pub(crate) fn deck_player(w: &War, deck: &PlayerDeck) -> (Vec<DeckObstacle>, bool) {
    let Some(c) = w.carrier.and_then(|id| w.unit(id)) else { return (Vec::new(), false) };
    let mut out = Vec::new();
    for p in &deck.on_deck {
        match p {
            DeckPresence::SeaKnight { pos } => {
                let (lx, lz) = to_local(c, pos[0], pos[2]);
                let hy = pos[1] - c.p.y - CARRIER_DECK;
                if hy < 14.0 && lx.abs() < 16.0 && lz.abs() < 64.0 {
                    out.push(DeckObstacle { lx, lz, r: 12.0, why: "THE SEA KNIGHT IS ON THE DECK".into() });
                }
            }
            DeckPresence::Huey { pos } => {
                let (lx, lz) = to_local(c, pos[0], pos[2]);
                let hy = pos[1] - c.p.y - CARRIER_DECK;
                if hy < 12.0 && lx.abs() < 16.0 && lz.abs() < 64.0 {
                    out.push(DeckObstacle { lx, lz, r: 7.5, why: "THE HUEY IS ON THE DECK".into() });
                }
            }
            DeckPresence::ParkedJet { pos, label } => {
                let (lx, lz) = to_local(c, pos[0], pos[2]);
                if lx.abs() < 16.0 && lz.abs() < 64.0 {
                    out.push(DeckObstacle { lx, lz, r: 4.0, why: format!("THE {label} IS PARKED IN THE WAY") });
                }
            }
        }
    }
    let landing = deck.jets.iter().any(|a| {
        !a.parked
            && !a.on_ground
            && a.hook_down
            && a.gear_down
            && hypot2(a.pos[0] - c.p.x, a.pos[2] - c.p.z) < 3000.0
            && a.pos[1] < c.p.y + 400.0
    });
    (out, landing)
}

/// `shoot` and the countermeasures for one shot of the player's.
pub(crate) fn fire(w: &mut War, s: &PlayerShot) {
    let v3 = |a: &V3| Vector3::new(a[0], a[1], a[2]);
    match s {
        PlayerShot::Bullet { p, v } => w.fire_bullet(v3(p), v3(v)),
        PlayerShot::Rocket { p, v } => w.fire_rocket(v3(p), v3(v)),
        PlayerShot::Bomb { p, v } => w.drop_bomb(v3(p), v3(v)),
        PlayerShot::JetGun { p, v } => w.fire_jet_gun(v3(p), v3(v)),
        PlayerShot::Missile { p, v, target } => {
            w.fire_missile(v3(p), v3(v), target.map(ngc_war::war::Target::Unit));
        }
        PlayerShot::Flare { p, v } => {
            w.defence.cm.drop_flare(p[0], p[1], p[2], v[0], v[1], v[2]);
        }
        PlayerShot::Chaff { p, v } => {
            w.defence.cm.drop_chaff(p[0], p[1], p[2], v[0], v[1], v[2]);
        }
    }
}

/// A gun or SAM site tracking the player (the air defence's lock on him).
#[derive(Clone, Copy, Debug)]
pub struct Tracker {
    pub aim: GunAim,
    /// Where it stands (its mount's world place).
    pub pos: V3,
    /// How far the lock has come (s) and whether it is full.
    pub lock_t: f64,
    pub locked: bool,
}

/// What the war aims at the player and who hunts him, this frame.
#[derive(Clone, Debug)]
pub struct Threats<'a> {
    /// Air-to-air missiles homing on him (`W.proj`, kind 'aam', `tgt` the player).
    pub missiles: Vec<RoundView<'a>>,
    /// SAMs guided at him.
    pub sams: Vec<SamView>,
    /// The air-defence units that hold him as their target.
    pub trackers: Vec<Tracker>,
    /// The war's units after him (`u.target` the player: the WASP gunships' hunt) and the air war's pilots whose
    /// target he is (`PLAYER_FOE`).
    pub hunters: Vec<u64>,
    /// The radar warning picture (units/defence/cm.js `RWR`: mode 0 none / 1 search / 2 lock / 3 launch, the lock's
    /// progress, the threats' bearings and ranges) the cockpits draw.
    pub rwr: &'a ngc_war::defence::cm::Rwr,
    pub rwr_threats: &'a [ngc_war::defence::cm::Threat],
}

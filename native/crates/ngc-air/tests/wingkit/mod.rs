//! The wingman tape of the craft goldens (jetcraft.json, tomcatcraft.json): the pilot units/commander/wingman.js
//! `createWingman` made (ngc-war's `create_wingman`: taped, its state and the jet's after it), the pilot's world
//! (`wingmanEnv`: the sea, the ALBATROSS, no foes) and `recall`, as the program passes them from ngc-war.
//! Needs the test crate's `mod pilotkit;` and `common` / `play` at its root.
#![allow(dead_code)]

use crate::common;
use crate::pilotkit::{fd_load, fd_nums, pl_load, pl_nums};
use crate::play;
use ngc_air::SurfVel;
use ngc_air::airframe::{Airframe, Carrier, Env};
use ngc_air::pilot::{Contact, Pilot, PilotEnv, PilotOpts, Point, Ship, State, wingman_params};
use ngc_core::jsmath as m;
use ngc_golden::{Acc, Value, f64_of};
use play::Ground;

/// `wingmanEnv({ terrain: () => 0, carrier, deckAt: null, DECK: 8 })` over the record's world (the jet's own ground,
/// water and moving deck for the airframe, as `Object.assign(_wenv, env, aiEnv)` merges them).
pub struct Wenv {
    ground: Ground,
    /// the ALBATROSS: x, z, yaw, speed, w
    ship: Option<[f64; 5]>,
}
impl Wenv {
    /// From a record's `in` (`world`, `wenv`).
    pub fn of(i: &Value) -> Wenv {
        let s = &i["wenv"];
        Wenv {
            ground: Ground::of(&i["world"]),
            ship: s
                .is_object()
                .then(|| [f64_of(&s["x"]), f64_of(&s["z"]), f64_of(&s["yaw"]), f64_of(&s["speed"]), f64_of(&s["w"])]),
        }
    }
}
impl PilotEnv for Wenv {
    fn with_air(&self, f: &mut dyn FnMut(&Env)) {
        let g = self.ground;
        let gy = |x: f64, z: f64| match g {
            Ground::Flat { g, .. } => g,
            Ground::Ramp { z0, k, top } => {
                if z < z0 {
                    m::min(top, (z0 - z) * k)
                } else {
                    0.0
                }
            }
            Ground::Carrier { .. } => {
                if g.on_deck(x, z) {
                    8.0
                } else {
                    0.0
                }
            }
        };
        let wa = |x: f64, z: f64| match g {
            Ground::Flat { water, .. } => water,
            Ground::Ramp { .. } => false,
            Ground::Carrier { .. } => !g.on_deck(x, z),
        };
        let sv = |x: f64, z: f64| match g {
            Ground::Carrier { cx, cz, vx, vz, w, .. } if g.on_deck(x, z) => {
                Some(SurfVel { vx, vy: 0.0, vz, w, cx, cz })
            }
            _ => None,
        };
        let ship = self.ship;
        let car = || {
            ship.map(|s| Carrier { x: s[0], z: s[1], yaw: s[2], deck: 8.0, deck_at: None, att: None, land_ang: None })
        };
        f(&Env { ground_y: &gy, water: Some(&wa), surf_vel: Some(&sv), carrier: Some(&car), mods: None })
    }
    fn has_terrain(&self) -> bool {
        true
    }
    fn terrain(&self, _x: f64, _z: f64) -> f64 {
        0.0
    }
    fn foes(&self, _side: i32) -> Option<Vec<Contact>> {
        Some(Vec::new())
    }
    fn missiles(&self, _side: i32) -> Option<Vec<Contact>> {
        Some(Vec::new())
    }
    fn contact(&self, id: usize) -> Contact {
        panic!("the wingman sees no contact ({id})")
    }
    fn in_flight(&self, _tgt: usize) -> Option<f64> {
        Some(0.0)
    }
    fn can_fire(&self) -> bool {
        true
    }
    fn carrier(&self) -> Option<Ship> {
        self.ship.map(|s| Ship {
            x: s[0],
            z: s[1],
            yaw: s[2],
            deck: 8.0,
            vx: Some(-m::sin(s[2]) * s[3]),
            vz: Some(-m::cos(s[2]) * s[3]),
            speed: Some(s[3]),
            w: Some(s[4]),
            land_ang: None,
        })
    }
    fn anchor(&self) -> Option<Point> {
        self.ship.map(|s| Point { x: s[0], y: Some(8.0), z: s[1] })
    }
}

/// The wingman's pilot on the player's airframe `j` from its taped state (`{ pl, fd }`).
pub fn wing_load(j: &mut Airframe, kind: &str, s: &Value) -> Pilot {
    let mut p = Pilot::new_on(
        j,
        PilotOpts {
            params: Some(wingman_params(kind)),
            side: Some(1),
            name: Some(kind.into()),
            ..PilotOpts::default()
        },
    );
    fd_load(&mut p.fd, &s["fd"]);
    pl_load(&mut p, &s["pl"]);
    p
}
/// `ctx.createWingman(A, kind, name)` from the tape: the jet as `createWingman` left it, then its pilot.
pub fn wing_made(j: &mut Airframe, kind: &str, tape: &Value) -> Pilot {
    common::load(j, &tape["A"]);
    play::restore_negz(j, &tape["A"]["negz"]);
    wing_load(j, kind, tape)
}
/// `PL.recall()` (wingman.js; ngc-war's `recall`).
pub fn recall(p: &mut Pilot, a: &mut Airframe) {
    if matches!(p.state, State::Climb | State::Cap | State::Patrol | State::Fight) {
        p.with_airframe(a, |p| p.set(State::Rtb, "RECALLED"));
    }
}
/// The wingman's pilot (its numbers and flags, its FD) against the record's.
pub fn wing_cmp(acc: &mut Acc, got: &Pilot, j: &Airframe, kind: &str, want: &Value, at: &str) {
    let mut a = j.clone();
    let w = wing_load(&mut a, kind, want);
    let (gn, gf) = pl_nums(got);
    let (wn, wf) = pl_nums(&w);
    acc.eq(gf, wf, || format!("{at} wing flags"));
    acc.eq(gn.len(), wn.len(), || format!("{at} wing numbers"));
    for (x, y) in gn.iter().zip(&wn) {
        acc.num(*x, *y, || format!("{at} wing"));
    }
    for (x, y) in fd_nums(&got.fd).iter().zip(&fd_nums(&w.fd)) {
        acc.num(*x, *y, || format!("{at} wing FD"));
    }
}

//! units/commander/wingman.js: the AI pilot who takes a jet the commander leaves: the escorts' pilot (ngc-air's
//! `pilot.rs`) with the WINGMAN numbers ([`ngc_air::pilot::wingman_params`], ported with the pilot) on the player's
//! HORNET or TOMCAT, the state picked from what the jet is doing ([`create_wingman`]); [`recall`]. The pilot then flies
//! the jet through the player's layer (`JetPlay::wingman`, `TomcatPlay::wingman`) with [`WingmanEnv`] as its world.

use ngc_air::airframe::{Airframe, Env};
use ngc_air::pilot::{Contact, Pilot, PilotEnv, PilotOpts, Point, Ship, State, wingman_params};

/// `createWingman(A, kind, name)`: the pilot for the player's jet `a` (`kind` 'HORNET' | 'TOMCAT'), its state from the
/// jet's: on the catapult, on the deck (trapped, throttle closed), on the approach (hook and gear down: home), low or
/// with the gear down (climb out), else on CAP.
pub fn create_wingman(a: &mut Airframe, kind: &str, name: &str) -> Pilot {
    let mut pl = Pilot::new_on(
        a,
        PilotOpts { params: Some(wingman_params(kind)), side: Some(1), name: Some(name.into()), ..Default::default() },
    );
    // (`A.groundH ?? 0`: the airframes have no groundH: 0)
    let agl = a.pos.y - 0.0;
    let (cat, on_ground, hook, gear) = (a.cat.is_some(), a.on_ground, a.hook_cmd, a.gear_cmd);
    pl.with_airframe(a, |p| {
        if cat {
            p.set(State::Cat, "");
            p.fd.reset();
        } else if on_ground {
            p.set(State::Trapped, "");
            p.fd.reset();
            p.fd.thr = 0.0;
        } else if hook != 0.0 && gear != 0.0 {
            p.spawn_air(State::Rtb);
        } else if gear != 0.0 || agl < 120.0 {
            p.spawn_air(State::Climb);
        } else {
            p.spawn_air(State::Cap);
        }
    });
    pl
}

/// `PL.recall()`: home from the climb, the CAP, a patrol or a fight.
pub fn recall(p: &mut Pilot, a: &mut Airframe) {
    if matches!(p.state, State::Climb | State::Cap | State::Patrol | State::Fight) {
        p.with_airframe(a, |p| p.set(State::Rtb, "RECALLED"));
    }
}

/// `wingmanEnv({ terrain, carrier, deckAt, DECK, deckClear, wantDeck })`: the world the wingman flies in. The
/// airframe's own world (ground, water, the moving deck) is the player's layer's (`air`); the pilot sees the terrain,
/// the ALBATROSS (`carrier`: the ship with her deck height), the anchor over her, no foes, no missiles, nothing to
/// fire, the deck's landing area (`deck_clear`, `want_deck`).
/// The player's layer's airframe world: run the closure with it.
pub type AirWorld<'a> = &'a dyn Fn(&mut dyn FnMut(&Env));
pub struct WingmanEnv<'a> {
    pub air: AirWorld<'a>,
    pub terrain: &'a dyn Fn(f64, f64) -> f64,
    /// `carrier()` as the pilot reads it (None: no deck)
    pub carrier: &'a dyn Fn() -> Option<Ship>,
    pub deck_clear: Option<&'a dyn Fn() -> String>,
    pub want_deck: Option<&'a mut dyn FnMut()>,
}
impl PilotEnv for WingmanEnv<'_> {
    fn with_air(&self, f: &mut dyn FnMut(&Env)) {
        (self.air)(f)
    }
    fn has_terrain(&self) -> bool {
        true
    }
    fn terrain(&self, x: f64, z: f64) -> f64 {
        (self.terrain)(x, z)
    }
    // (foes and missiles: empty generators; inFlight 0; fire does nothing)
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
        (self.carrier)()
    }
    /// `anchor()`: over the ALBATROSS at her deck height
    fn anchor(&self) -> Option<Point> {
        (self.carrier)().map(|c| Point { x: c.x, y: Some(c.deck), z: c.z })
    }
    fn has_want_deck(&self) -> bool {
        self.want_deck.is_some()
    }
    fn want_deck(&mut self) {
        if let Some(f) = self.want_deck.as_mut() {
            f()
        }
    }
    fn deck_clear(&self) -> String {
        self.deck_clear.map_or(String::new(), |f| f())
    }
}

//! The LCM-8's places as data: **a native module with no JS source**, beside the ported model ([`crate::lcm8`], which
//! stays exactly as the JS builds it). The craft that carries the Marines from the ship to the beach is already a model:
//! what the game lacks is its use: who stands where (the coxswain, the two deckhands, a rifle squad in the well), so
//! that a player can be put in the coxswain's place and a squad can ride in the well and leave by the ramp.
//!
//! Frame: lcm8.rs's (x starboard, y up from the waterline, z aft, the bow ramp at -z). The crew's places are the ported
//! model's own figures (their group positions in lcm8.rs); the squad's places are laid out in the well deck the ported
//! model has (lcm8.rs `dims::WELL_*`), standing in ranks facing the ramp, and are marked "laid out" in their source.

use crate::lcm8::dims::*;

/// What a place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LcmPlace {
    /// the coxswain at the wheel, his head out of the pilothouse's roof hatch (he steers and works the throttles)
    Coxswain,
    /// a deckhand on a gunwale walkway (the ramp's winch, the lines, the kedge anchor)
    Deckhand,
    /// a rifleman of the squad standing in the well deck
    Troop,
}

/// A place: the feet, the eye, the facing (unit, horizontal), where it came from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub kind: LcmPlace,
    pub feet: [f64; 3],
    pub eye: [f64; 3],
    pub facing: [f64; 3],
    pub source: &'static str,
}

/// Standing eye height over the feet for the squad (the game's Marine: the scale table's 1.75 m man, eye 0.12 m under
/// the crown).
pub const EYE: f64 = 1.63;
/// The squad's ranks: 1.0 m apart across, 0.9 m fore and aft, the front rank 1.5 m behind the ramp's hinge.
pub const RANK_X: [f64; 4] = [-1.5, -0.5, 0.5, 1.5];
pub const RANK_Z0: f64 = WELL_Z0 + 1.5;
pub const RANK_DZ: f64 = 0.9;

/// The coxswain, the two deckhands and a rifle squad (13: three fire teams of four and the squad leader).
pub fn stations() -> Vec<Station> {
    let fwd = [0.0, 0.0, -1.0];
    let mut v = vec![Station {
        kind: LcmPlace::Coxswain,
        // the figure's group: the wheelhouse (0, STERN_DECK, PH_Z) + (0.35, 1.55, 0.35), its head 0.62 m up; the wheel
        // at (0.35, 1.9, -0.05) in the wheelhouse
        feet: [0.35, STERN_DECK + 0.70, PH_Z + 0.35],
        eye: [0.35, STERN_DECK + 1.55 + 0.62, PH_Z + 0.35 - 0.08],
        facing: fwd,
        source: "lcm8.rs coxswain figure (head 0.62 m over his group); feet estimated 0.85 m under his torso",
    }];
    // lcm8.rs: hand(-2.85, -7.6, 0.2) and hand(2.85, -5.8, -0.3) on the walkways (GUNWALE + 0.05), heads 1.38 m up
    for (x, z) in [(-2.85, -7.6), (2.85, -5.8)] {
        let s: f64 = if x < 0.0 { 1.0 } else { -1.0 };
        v.push(Station {
            kind: LcmPlace::Deckhand,
            feet: [x, GUNWALE + 0.05, z],
            eye: [x + s * 0.08, GUNWALE + 0.05 + 1.38, z],
            facing: [s, 0.0, 0.0],
            source: "lcm8.rs deckhand figures (feet on the walkway, head 1.38 m up), facing inboard",
        });
    }
    // the squad: three ranks of four and the squad leader behind them, on the well deck
    for r in 0..3 {
        for &x in &RANK_X {
            let z = RANK_Z0 + r as f64 * RANK_DZ;
            v.push(Station {
                kind: LcmPlace::Troop,
                feet: [x, WELL_Y, z],
                eye: [x, WELL_Y + EYE, z - 0.08],
                facing: fwd,
                source: "laid out in lcm8.rs's well deck (WELL_X, WELL_Y, WELL_Z0): ranks 1.0 x 0.9 m",
            });
        }
    }
    let z = RANK_Z0 + 3.0 * RANK_DZ;
    v.push(Station {
        kind: LcmPlace::Troop,
        feet: [0.0, WELL_Y, z],
        eye: [0.0, WELL_Y + EYE, z - 0.08],
        facing: fwd,
        source: "laid out: the squad leader behind his fire teams",
    });
    v
}

/// The well deck's room (for a platoon's lift): its floor area (m2) and how many men stand in it at the squad's
/// spacing (0.9 m2 each).
pub fn well_room() -> (f64, usize) {
    let area = 2.0 * WELL_X * (WELL_Z1 - WELL_Z0);
    let across = ((2.0 * WELL_X - 0.5) / 1.0).floor() as usize + 1;
    let along = ((WELL_Z1 - RANK_Z0) / RANK_DZ).floor() as usize + 1;
    (area, across * along)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcm8::lcm_deck;

    #[test]
    fn every_place_stands_on_the_craft() {
        let s = stations();
        assert_eq!(s.iter().filter(|x| x.kind == LcmPlace::Troop).count(), 13);
        assert_eq!(s.iter().filter(|x| x.kind == LcmPlace::Deckhand).count(), 2);
        let ramp_up = RAMP_UP;
        for x in &s {
            // the troops' and the deckhands' feet on the ported model's own deck (lcm_deck), the coxswain's inside the
            // pilothouse (under its roof)
            let d = lcm_deck(x.feet[0], x.feet[2], ramp_up);
            match x.kind {
                LcmPlace::Coxswain => assert!(x.feet[1] < STERN_DECK + PH_ROOF && x.eye[1] > STERN_DECK + PH_ROOF),
                _ => assert!((d - x.feet[1]).abs() < 0.06, "{x:?} on deck {d}"),
            }
            let f = x.facing;
            assert!((f[0] * f[0] + f[1] * f[1] + f[2] * f[2] - 1.0).abs() < 1e-12);
            // inside the well's walls for the squad
            if x.kind == LcmPlace::Troop {
                assert!(x.feet[0].abs() < WELL_X - 0.4 && x.feet[2] > WELL_Z0 && x.feet[2] < WELL_Z1, "{x:?}");
            }
        }
        let (area, men) = well_room();
        assert!((area - 58.5).abs() < 1e-9 && men >= 40, "{area} m2, {men} men");
    }
}

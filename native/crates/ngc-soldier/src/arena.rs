//! For the arena and the war (brief goal 7): the inputs as the arena's actions, the state as its observation.
//!
//! The arena's seat on foot gives an agent exactly what a person has (ARENA F2-F5): the actions are the control table's
//! (the same [`Input`] a person's devices make), the observation is what the first-person view and the HUD show. The
//! war's AI soldier feeds the same step: its orders become the same inputs (a heading to walk is a look and a move
//! axis; "take cover" is a crouch or a prone; "suppress" is aim and fire), so its sway, recoil, breath and fatigue are
//! the player's (F5).

use crate::input::{Buttons, Input};
use crate::soldier::View;

/// The arena's action names for the axes (the buttons are [`Buttons::ALL`]).
pub const AXES: [&str; 4] = ["move_x", "move_y", "look_yaw", "look_pitch"];

/// An action set as the arena gives it (names and values) into one tick's input. Unknown names are ignored.
pub fn input_of(actions: &[(&str, f64)]) -> Input {
    let mut i = Input::default();
    for (name, v) in actions {
        match *name {
            "move_x" => i.move_x = *v,
            "move_y" => i.move_y = *v,
            "look_yaw" => i.look_yaw = *v,
            "look_pitch" => i.look_pitch = *v,
            n => {
                if let Some((b, _)) = Buttons::ALL.iter().find(|(_, k)| *k == n) {
                    i.held.set(*b, *v != 0.0);
                }
            }
        }
    }
    i
}

/// The observation a seat on foot gives (what a person sees and reads of himself), as name and value. Positions
/// of others, what he hears and the perception filter are the arena's (F2, F3); this is his own body.
pub fn observe(v: &View) -> Vec<(&'static str, f64)> {
    let deg = 180.0 / std::f64::consts::PI;
    vec![
        ("stance", v.stance as u8 as f64),
        ("stance_to", v.stance_to as u8 as f64),
        ("stance_progress", v.stance_progress),
        ("heading_deg", (-v.cam_yaw * deg).rem_euclid(360.0)),
        ("pitch_deg", v.cam_pitch * deg),
        ("lean", v.lean),
        ("speed_ms", (v.vel[0] * v.vel[0] + v.vel[2] * v.vel[2]).sqrt()),
        ("sights", v.ads),
        ("weapon_up", v.raise),
        ("sprinting", v.sprinting as u8 as f64),
        ("vaulting", v.vault.is_some() as u8 as f64),
        ("rounds", v.rounds as f64),
        ("reloading", v.reload.unwrap_or(-1.0)),
        ("breath_held", v.holding_breath as u8 as f64),
        ("winded", 1.0 - v.stamina),
    ]
}

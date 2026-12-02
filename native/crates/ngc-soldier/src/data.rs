//! Every number of the controller, named, each with the sentence of where it comes from.
//!
//! Sources: `docs/ngc1980/SOLDIER.md` ("The controller": the acceptance column), `docs/ngc1980/findings/native-soldier.md`
//! part 2 (2a C1-C15, 2c the Siege targets and the "Ours" column), and the old crate `ngc-infantry` (soldier.js's
//! `soldier.data.json`, footsim.js, weapons.js) where the number is the source's and kept. "Ours" = a budget this crate
//! sets and says so (no public number exists for it).

use std::f64::consts::PI;

/// One fixed step: 360 a second (ARENA F6: "the server steps the session 360 times a second"; SOLDIER.md "Tick").
pub const HZ: u32 = 360;
/// The step's length in seconds.
pub const TICK: f64 = 1.0 / HZ as f64;

/// Degrees to radians.
pub const DEG: f64 = PI / 180.0;
/// One minute of angle in radians (sway and dispersion are given in MOA in the source and the targets).
pub const MOA: f64 = PI / 10800.0;

// ---- the body ------------------------------------------------------------------------------------------------------

/// Eye height standing, crouched, prone above the feet (m): the source's sim eye (soldier.data.json `BODY.eye`);
/// ANSUR 1988's 50th percentile gives ≈ 1.64 standing (findings 3c); the skeleton of soldier-body1 replaces it (B1).
pub const EYE: [f64; 3] = [1.62, 1.12, 0.36];
/// Body height for headroom (m): soldier.data.json `BODY.height` (the source's rule: a stance needs this much room).
pub const HEIGHT: [f64; 3] = [1.8, 1.3, 0.5];
/// The vertical capsule's radius (m): the source's walker cylinder r 0.30 (footsim.js `R`; findings 1a "Collision").
pub const RADIUS: f64 = 0.30;
/// The prone capsule (SOLDIER.md "Collision": "a horizontal capsule prone (1.8 m long)"; the first attempt's 0.6 m disc
/// was wrong, findings 1a): radius (m), and its segment's ends ahead of and behind the root (the pelvis) along the
/// body's heading, so that tip to tip it is 0.75 + 0.85 + 2 × 0.2 = 1.8 m (Ours: the split puts the pelvis at ≈ 45 %
/// of a 1.756 m stature from the head, ANSUR crotch / stature).
pub const PRONE_R: f64 = 0.20;
pub const PRONE_HEAD: f64 = 0.55;
pub const PRONE_FEET: f64 = 0.85;
/// The prone eye's distance ahead of the root (m): the head's end of the capsule less the head's half length (Ours).
pub const PRONE_EYE_AHEAD: f64 = 0.62;

/// Step-up: rises up to this are walked up (m): the source's `STEP 0.45` (findings 1a "Steps, slopes, falls").
pub const STEP_UP: f64 = 0.45;
/// Step-down: drops up to this are followed, more is a fall (m): the source's `DROP 0.55`.
pub const STEP_DOWN: f64 = 0.55;
/// A step-up is smoothed in the eye over ≈ 0.1 s (SOLDIER.md "Collision": "step-up ≤ 0.45 m smoothed over ≈ 0.1 s"):
/// a critically damped spring of this angular frequency (rad/s) reaches 95 % in 4.74 / ω = 0.105 s.
pub const STEP_SMOOTH_W: f64 = 45.0;
/// A change of the feet's height larger than this in one tick is smoothed (a step); smaller ones are a slope (m).
/// At 5.5 m/s a 1:2 slope moves the feet 7.6 mm a tick (Ours).
pub const STEP_SMOOTH_MIN: f64 = 0.03;
/// Gravity (m/s²): the source's walker.
pub const GRAVITY: f64 = 9.81;
/// A landing faster than this hurts (m/s): the source's walker `FALL_HURT 7` (the medical side is job 10; the event
/// carries the speed).
pub const FALL_HURT: f64 = 7.0;

// ---- moving --------------------------------------------------------------------------------------------------------

/// Speeds (m/s), SOLDIER.md "Move": walk 1.52 and run 2.74 (FM 22-5 quick time / double time, soldier.data.json),
/// sprint 5.5 (the walker's; × the source's stamina factor below), crouch 1.4, prone 0.5, ADS 1.5 (the drill's walk;
/// Siege normalises ADS movement, Y7S4 designer's notes, findings 2c).
pub const WALK: f64 = 1.52;
pub const RUN: f64 = 2.74;
pub const SPRINT: f64 = 5.5;
pub const CROUCH: f64 = 1.4;
/// Crouched with the walk toggle on: the source's `crouchWalk`.
pub const CROUCH_WALK: f64 = 1.0;
pub const PRONE: f64 = 0.5;
pub const ADS_MOVE: f64 = 1.5;
/// ADS caps crouched and prone (Ours, in the source's proportions: `adsWalk × 0.75` crouched; prone the crawl × 0.6).
pub const ADS_MOVE_CROUCH: f64 = 1.1;
pub const ADS_MOVE_PRONE: f64 = 0.3;
/// Sprint speed × (0.78 + 0.22 × stamina): the source's rule (soldier.js `vmax`): a spent man sprints slower.
pub const SPRINT_STAMINA: [f64; 2] = [0.78, 0.22];
/// Backwards × 0.6 (the source; SOLDIER.md "Move").
pub const BACKWARDS: f64 = 0.6;
/// Sideways at more than a walk × 0.8 at full deflection (the source's `1 - 0.2 |x|`; findings 2a: "full speed
/// sideways only at a walk; at a run sideways × 0.8").
pub const SIDEWAYS: f64 = 0.2;
/// Load lowers the speed above a walk: × clamp(1 - 0.007 (L - 20), 0.55, 1.05) (the source's `loadF`; Billing et al.
/// 2015: +0.8 to 1.1 %/kg; findings 1c). It never changes the response time.
pub const LOAD_SLOPE: f64 = 0.007;
pub const LOAD_REF: f64 = 20.0;
/// Over 60 kg he cannot go faster than 0.8 × walk (the source).
pub const LOAD_LIMIT: f64 = 60.0;
/// Sprint needs a load under 45 kg (the source's `canSprint`).
pub const SPRINT_LOAD_MAX: f64 = 45.0;
/// The response to the move keys, a first-order lag on the velocity (SOLDIER.md "Move": "90 % of target speed in
/// ≤ 0.15 s; stop in ≤ 0.15 s (≤ 0.3 m from a run, ≤ 0.8 m from a sprint)"): τ = 0.06 s gives 90 % in 2.303 τ =
/// 0.138 s, a stop to 10 % in 0.138 s, 0.164 m from a run and 0.33 m from a sprint. The same τ at every load
/// (findings 2c: load lowers the top speed and the endurance, "not responsiveness").
pub const MOVE_TAU: f64 = 0.06;
/// Speeding up into a sprint beyond the run (findings 2a C6: "into sprint ≤ 0.3 s"): τ 0.12 s, 90 % of the extra in
/// 0.28 s (Ours: a sprint is not entered as fast as a step).
pub const SPRINT_TAU: f64 = 0.12;
/// Slope: the source's Tobler factor (`soldier::tobler`), clamped as the source does, nothing up a grade over 0.9.
pub const TOBLER_CLAMP: [f64; 2] = [0.15, 1.05];
pub const SLOPE_MAX: f64 = 0.9;
/// The grade is read this far ahead in the direction of the wish (m): the source's 0.6 m.
pub const GRADE_PROBE: f64 = 0.6;
/// The two halves of the probe differing by more than this in grade is a step, not a slope: the flatter half counts
/// (Ours: the source slows a man to 0.26 m/s in front of a 30 cm kerb, reading it as a 1:2 slope).
pub const STEP_GRADE: f64 = 0.5;
/// Wading: deeper than 0.3 m slows by up to 55 % at 1.3 m (the source's rule; swimming is job 6).
pub const WADE: [f64; 3] = [0.3, 1.0, 0.55];
/// Deeper than this the source swims (job 6; this controller reports it and keeps wading).
pub const SWIM_DEPTH: f64 = 1.35;
/// A move axis below this is no input (the source's 0.05).
pub const MOVE_DEAD: f64 = 0.05;

// ---- stances -------------------------------------------------------------------------------------------------------

/// Stance times (s) for the reference fighting load of 20 kg (SOLDIER.md "Stances": stand↔crouch 0.25-0.3,
/// stand→prone 0.7-0.9, prone→stand 1.0-1.2; findings 2c "shortened for crispness" from the source's 0.45 / 0.5 / 1.1
/// / 1.6). Crouch↔prone are not in the table: the source's ratios (crouch>prone / stand>prone 0.77, prone>crouch /
/// prone>stand 0.66) applied to ours. Indexed [from][to] by `Stance as usize` (stand 0, crouch 1, prone 2).
pub const STANCE_T: [[f64; 3]; 3] = [[0.0, 0.28, 0.80], [0.28, 0.0, 0.62], [1.10, 0.73, 0.0]];
/// The load's factor on the stance times: (1 + L/60) (the source's rule), taken relative to the 20 kg the table is
/// for: × (1 + L/60) / (1 + 20/60). Read in "Native departures": the target's times hold at the default load.
pub const STANCE_LOAD: f64 = 60.0;

// ---- lean ----------------------------------------------------------------------------------------------------------

/// Lean: the head's offset (m) and the camera's roll (rad) at full lean, stand / crouch / prone (SOLDIER.md "Lean":
/// 0.32 / 0.25 / 0.20 m, 12° / 10° / 6°; Siege's free lean, findings 2c).
pub const LEAN: [f64; 3] = [0.32, 0.25, 0.20];
pub const LEAN_ROLL: [f64; 3] = [12.0 * DEG, 10.0 * DEG, 6.0 * DEG];
/// The eye drops by this × |lean| (m) as the body bends sideways (the source's 0.06).
pub const LEAN_DROP: f64 = 0.06;
/// Lean is a critically damped spring of this angular frequency (rad/s): 95 % in 4.74 / 28 = 0.169 s, 99 % in
/// 0.237 s (SOLDIER.md: "0.15-0.2 s to full").
pub const LEAN_W: f64 = 28.0;
/// The head's sphere for the lean's wall check (m): ANSUR head breadth 152 mm / 2 + a helmet (Ours).
pub const HEAD_R: f64 = 0.12;

// ---- sprint and the weapon's carriage -------------------------------------------------------------------------------

/// Sprint latches above 12 % of the anaerobic reserve and drops at 5 % (the source's `canSprint`).
pub const SPRINT_START_RESERVE: f64 = 0.12;
pub const SPRINT_KEEP_RESERVE: f64 = 0.05;
/// The forward axis needed for a sprint (the source's `my > 0.3`: forward only).
pub const SPRINT_FORWARD: f64 = 0.3;
/// The weapon goes down for a sprint in 0.25 s (the source's `lower` rate) and comes up in 0.2 s (SOLDIER.md
/// "Sprint": weapon up from sprint, hip ≤ 0.25 s).
pub const LOWER_T: f64 = 0.25;
pub const RAISE_T: f64 = 0.2;
/// The weapon fires when it is up this far (Ours: the last 5 % is the cheek settling).
pub const RAISED: f64 = 0.95;
/// While reloading the weapon is carried canted at this (it comes up from there when the reload is cancelled: G2).
pub const RELOAD_CARRY: f64 = 0.6;
/// ADS from a lowered weapon takes this × the weapon's ADS time (Siege Y9S1: "ADS speed from sprint reduced (same
/// proportion)"; 1.2 brings the M16A1 to the sights in 0.38 s ≤ SOLDIER.md's 0.4).
pub const ADS_FROM_LOWERED: f64 = 1.2;
/// Leaving the sights is this much faster than entering them (the source's 1.3).
pub const ADS_OUT: f64 = 1.3;

// ---- sway (the source's model at Siege's calm scale) ---------------------------------------------------------------

/// The sway's base half-amplitude (MOA) standing, crouched, prone. The source has 3.2 / 2.0 / 0.9; SOLDIER.md "Sway"
/// asks for a measured standing ADS sway ≤ 1.5 MOA, crouched 1.0, prone 0.4, "at a Siege-calm scale": the breathing
/// figure-8, the drift and the pulse together reach ≈ 3.2 × the base at their peaks over 20 s (measured: the trace's
/// "sway" table), so the base is the target / 3.2 less a tenth for the margin (the tests assert the targets).
pub const SWAY_MOA: [f64; 3] = [0.42, 0.28, 0.11];
/// From the hip the sway is × (1 + 1.6 × (1 - precision)) (the source's `hipF`).
pub const HIP_SWAY: f64 = 1.6;
/// Rested on a sill (the world's `rest_at`): ≈ 0 (SOLDIER.md "rested ≈ 0").
pub const RESTED: f64 = 0.05;
/// During a stance change × 2.5 (the source).
pub const SWAY_TRANSITION: f64 = 2.5;
/// Exertion raises it, capped at 3× (SOLDIER.md: "exertion ≤ 3×"; the source's 1 + 2.5 ex on the breath, 1 + 2 ex on
/// the drift, uncapped).
pub const SWAY_EXERTION_MAX: f64 = 3.0;
/// The drift's time constant (s): the source's Ornstein-Uhlenbeck τ 0.6.
pub const SWAY_OU_TAU: f64 = 0.6;
/// The source's weights: breath × 0.9 × (0.4 + 1.6 depth), drift σ × 0.6, pulse × 0.18.
pub const SWAY_BREATH: f64 = 0.9;
pub const SWAY_DRIFT: f64 = 0.6;
pub const SWAY_PULSE: f64 = 0.18;
/// Walking moves the sights by speed × 9 MOA (prone 30) in the source; at the calm scale × 0.25 (Ours).
pub const SWAY_MOVE: [f64; 2] = [9.0 * 0.25, 30.0 * 0.25];
/// Breath hold: the breath's part fades at 5 /s (the source) and the drift falls to 20 % (Ours: SOLDIER.md "breath
/// hold ≤ 8 s removes it"); held past its limit, a tremor grows and he gasps (the source).
pub const HOLD_FADE: f64 = 5.0;
pub const HOLD_DRIFT: f64 = 0.2;
/// The calm hold's limit is capped at 8 s (SOLDIER.md; the source's `8 (1 - 0.75 debt)(1 - 0.5 rel) + 1` reaches
/// 8.4 s rested).
pub const HOLD_MAX: f64 = 8.0;

// ---- recoil (Siege's pattern from the weapons' recoil data) --------------------------------------------------------

/// The part of each shot's kick that stays in the view, in seconds × the shot's angular impulse `J × rise` (the source's
/// `pitch += J rise k 0.012`): the climb the player pulls down. M16A1: 5.84 N·s × 0.055 × 0.012 = 0.22° a shot.
pub const CLIMB: f64 = 0.012;
/// The transient kick: an angular velocity `J × rise` into a critically damped spring (the source's impulse), whose ω
/// gives SOLDIER.md's "recovery to 10 % in 0.15-0.25 s": the impulse response t e^(-ωt) falls to 10 % of its peak at
/// ωt = 4.89, so ω = 24 recovers in 0.204 s (the source's k 120, ω 11, takes 0.45 s).
pub const KICK_W: f64 = 24.0;
/// A seeded jitter of at most 15 % on each step (SOLDIER.md "Recoil": "a seeded jitter ≤ 15 %").
pub const RECOIL_JITTER: f64 = 0.15;
/// The pattern starts over after this long without a shot (s): the recovery time (Ours).
pub const PATTERN_RESET: f64 = 0.25;
/// Stance's factor on the kick (the source's `RECOIL_STANCE`: stand 1, crouch 0.85, prone 0.6).
pub const RECOIL_STANCE: [f64; 3] = [1.0, 0.85, 0.6];
/// From the hip × (1 + 0.3 (1 - precision)) (the source), rested × 0.7 (the source).
pub const RECOIL_HIP: f64 = 0.3;
pub const RECOIL_RESTED: f64 = 0.7;
/// A semi-automatic trigger cannot be worked faster than this (s) (Ours: a fast finger, ≈ 11 shots a second).
pub const SEMI_MIN: f64 = 0.09;

// ---- the weapons' handling numbers that are not in the weapons data -------------------------------------------------

/// Time to the sights (s) (SOLDIER.md "Aim": M16A1 0.32 s linear, M60 0.50 s slow, M1911A1 0.22 s fast; Siege Y9S1's
/// curves by class). The weapons data has 0.28 / 0.5 / 0.22 (`ads`): the table's numbers win for these three, the
/// data's for the rest.
pub const ADS_TIME: [(&str, f64); 3] = [("M16A1", 0.32), ("M60", 0.50), ("M1911A1", 0.22)];

// ---- the camera ----------------------------------------------------------------------------------------------------

/// Head bob, peak to peak (m), at walk / run / sprint speed (SOLDIER.md "Camera": "bob ≤ 1 / 2 / 3 cm walk / run /
/// sprint, 0 in ADS"); between them by speed. Sideways × 0.4 of it (the source's ratio).
pub const BOB: [f64; 3] = [0.01, 0.02, 0.03];
pub const BOB_SIDE: f64 = 0.4;
/// A landing (a fall or a vault) dips the view by 0.12° per m/s of impact, at most 1°, settling in ≈ 0.3 s (SOLDIER.md:
// "a vault or a fall lands with ≤ 1° dip settling in 0.3 s"): an impulse into a critically damped spring of ω = 19,
/// whose response t e^(-ωt) peaks at 53 ms and is under 5 % of its peak by 0.3 s (ωt = 5.7).
pub const DIP_PER_MS: f64 = 0.12 * DEG;
pub const DIP_MAX: f64 = 1.0 * DEG;
pub const DIP_W: f64 = 19.0;
/// A hit flinches the view by at most 3° and it returns (SOLDIER.md "Camera"); the same spring.
pub const FLINCH_MAX: f64 = 3.0 * DEG;
/// Pitch limits standing and crouched, and prone (the source: ±85°; prone -25° .. +35°).
pub const PITCH_LIMIT: f64 = 85.0 * DEG;
pub const PRONE_PITCH: [f64; 2] = [-25.0 * DEG, 35.0 * DEG];

// ---- the vault -----------------------------------------------------------------------------------------------------

/// An edge up to 1.1 m high and 0.6 m deep (SOLDIER.md "Vault"), found within this reach of the body's front (m, Ours).
pub const VAULT_MAX_H: f64 = 1.1;
pub const VAULT_MAX_DEPTH: f64 = 0.6;
pub const VAULT_REACH: f64 = 0.5;
/// Its duration: 0.42 + 0.18 × height (s): 0.60 s over a 1.0 m wall, 0.53 s over 0.6 m (SOLDIER.md: "0.5-0.7 s over a
/// 1.0 m wall").
pub const VAULT_T: [f64; 2] = [0.42, 0.18];
/// The feet clear the top by this much (m, Ours) and the far side must drop by more than this to count as "over" (m).
pub const VAULT_CLEAR: f64 = 0.05;
pub const VAULT_DROP: f64 = 0.3;
/// He lands no lower than this below the top (m, Ours: a vault is not a jump off a cliff).
pub const VAULT_FALL_MAX: f64 = 1.5;

// ---- the body's physiology (the source's, typed: `phys.rs`) ---------------------------------------------------------

/// Body mass (kg), VO2max (ml/kg/min), MAOD (ml/kg O2 equivalent), heart rate at rest and at its maximum (the source's
/// defaults: soldier.data.json `defaults`).
pub const BODY_MASS: f64 = 80.0;
pub const VO2MAX: f64 = 50.0;
pub const MAOD: f64 = 65.0;
pub const HR_REST: f64 = 65.0;
pub const HR_MAX: f64 = 194.0;
/// The fighting load (kg) by default: the source's default `load`.
pub const LOAD: f64 = 20.0;
/// Surface factor η of the Pandolf equation (the source's `ETA`; grass 1.2).
pub const ETA_GRASS: f64 = 1.2;

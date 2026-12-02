// The prompt. Two cached blocks of system text, byte-identical on every call of a match:
//  1. the fixed part, the same for every match of a configuration (bare controls / inner loop): the task's rules, the
//     frame's key (feed schema v0 as ngc-arena writes it: findings native-arena.md "The seat", "The feed",
//     "PerceptionRules p0"), the answer's form, the seat's handling notes in plain words;
//  2. the match's brief: the server's own `brief` document, verbatim.
// Then the user message: optionally the model's last few decisions, then the newest frame as the server wrote it.
// There is no generated schema text in ngc-arena yet (`schema_text()` is requested): part 1 is written here from the
// crate's findings and checked against the brief's schema version (`v: 0`) at the start of every run.

import { INNER_VERSION } from './inner.mjs';

export const SCHEMA_V = 0;

const RULES = `You are the pilot of a UH-1H helicopter in a real-time flight simulation. The clock runs at one second a second whether you answer or not. You are shown the newest frame of what the pilot's seat lets a person perceive (the instruments as they read, what is in view through the windows, what is heard) and you answer with one action. A new frame is shown to you as soon as you answer; between your answers time goes on.

The task: lift off from the pad you stand on, fly to the destination pad named in the brief, and land on it: skids settled within the landing radius of its centre, sinking slower than the limit at touchdown, little ground speed, pitch and bank small, and sitting there settled for the time the brief gives. Then the match ends.

Scoring: delivered +1000; -1 for every second until delivered; up to +200 for landing on the centre; up to +100 for a soft touchdown; -100 for each excursion past a flight limit (torque, rotor rpm, EGT in the brief's \`limits\`); -300 for each hard landing; -500 if the helicopter is lost (crash, rotor strike, water). The time limit is in the brief (\`limit_s\`).

THE FRAME (YAML; keys always in this order; the unit is in the key's name):
- v: schema version. seq: the frame's number (the simulation's tick; 360 ticks a second). t: match clock, s. kind: full (every key) or delta (you are always shown a full frame). ack: the server's answer to the last action it received ({seq, ok} or {ok: false, err: why it was refused}).
- task: dest (the id of the destination pad), brg_deg and dist_m (where the destination was from the START pad, compass bearing and metres; fixed, they do not update as you fly), score (so far), state (running until the match ends).
- head: where your head points, yaw_deg (+ right of the nose) and pitch_deg (+ up). What is in view depends on it.
- hud (always shown): state (on-skids / flying / LOST), fuel_pct, nr_pct (rotor rpm %, normal 100), tq_psi (torque), n1_pct (gas producer), egt_c (exhaust temperature), spd_kt (GROUND speed, kt), vs_fpm (vertical speed, to 100 fpm), agl_m (height over the ground or sea, m), hdg_deg (compass heading of the nose), coll_pct (collective position %), assist (stability assist on/off), flags (when any), hint (a line of advice when there is one, e.g. while the engine is still coming up to speed), msg (a message for a few seconds).
- panel (the gauges that are inside your field of view; looking far up or sideways hides them): ias_kt (airspeed), att_deg [pitch + nose up, bank + right], alt_ft (altimeter), ralt_ft (radar altimeter), vsi_fpm (vertical speed to 50 fpm), turn_dps (turn rate deg/s), slip (the slip ball, -1..1, + = ball to the right), n2_rpm, fuel_lb, lamps (warning lamps that are lit).
- view (what is inside your field of view and large enough to see): id (isl-N an island, pad-N a landing pad), brg_deg (bearing FROM THE NOSE, + right), el_deg (elevation, + above the horizon), rng_m [estimate, band] (the true range lies within estimate +- band; the band is wide when the thing looks small), w_deg (an island's width). The destination pad is in view only when your head points near it; when it is not listed, you are not looking at it.
- ground (only below 60 m): drift_fwd_kt and drift_right_kt, your motion over the ground in the nose's axes, as you see the ground move.
- sound: rotor (off / low / normal / high), turbine (off / spooling / running), horn (low rotor rpm horn, when on), cues (short sounds since the last frame).
- controls: where your hands and feet are: cyclic [x + right, y + aft] each -1..1, collective 0..1, pedal -1..1 (+ right).
Bearings: brg_deg of a thing in view is relative to the nose; its compass bearing is hdg_deg + brg_deg. task.brg_deg is a COMPASS bearing (from the start pad), not relative to the nose: to look toward a compass bearing B, head yaw_deg = B - hdg_deg brought into -180..180 (B 36 with hdg_deg 330: yaw_deg 66). Once the destination pad is in view, its own brg_deg is already relative to the nose: use it directly.`;

const HANDLING = `HANDLING NOTES (this helicopter, with the stability assist on):
- Turn the stability assist on before anything else (press sas_on once). With it on, the cyclic commands an attitude: x tilts her right (full deflection is about 31 deg of bank), y aft raises the nose (full deflection is about 19 deg of pitch); y negative (forward) lowers the nose and she accelerates forward. Small numbers are enough: |0.1| to |0.3| for normal flying.
- The collective sets lift and torque: about 0.43 holds a hover in this air; more climbs, less descends. Torque rises with it: keep tq_psi under 50 (ease off above 46). Climbing with the collective at about 0.6 to 0.7 is normal.
- The pedals turn the nose: below about 15 m/s they command a yaw rate; at speed keep the slip ball in the middle with them (ball right: right pedal).
- She stops by raising the nose: to slow down, pitch up a little (cyclic y aft); she settles into a hover with the nose 4 to 8 deg up.
- The start: you sit on the start pad with the engine at flight idle and the throttle rolling on. Wait until nr_pct is about 100 and the hud hint no longer says the engine is coming up, then lift off: raise the collective smoothly until she leaves the ground, climb to a few metres, then fly.
- On the way: keep the destination pad in view by pointing your head at it (head yaw_deg = its brg_deg, pitch_deg a little below its el_deg); fly toward it low (10 to 60 m over the sea is fine), at a speed you can still stop from: slow down early, about 1 kt for each 10 m still to go when close.
- Nothing in the frame says how far you have come: the destination lies task.dist_m from the start along task.brg_deg, and at G kt you cover about G/2 m each second. Keep that count (when your last decisions are shown to you, carry it in your comment line, e.g. "# ~700 m to go, pad not in view yet"). If you have flown the distance and the pad is still not in view, slow to 20 kt or less and look for it (head yaw left and right, pitch down) instead of flying on.
- Close in, judge the distance from the angle: the pad's distance over the ground is about agl_m / tan(-el_deg) once el_deg is below -12 (rng_m is coarse). Come down as you close: a height of about 5 m plus 1 m for every 12 m still to go. Keep your head on the pad as it passes below: pitch_deg a few degrees above its el_deg (look further down as you close; the head goes down to -84). A pad that was close and is no longer listed is below or behind you: look down for it, hover, and never fly off on the start bearing again.
- Islands rise out of the sea and agl_m is the height over what is directly beneath you: pass beside an island, or climb well before it.
- The landing: arrive over the pad slow (under 5 kt over the ground: watch drift_fwd_kt and drift_right_kt), hover, then let down at 100 to 200 fpm; at touchdown sink under 300 fpm. Once hud.state is on-skids over the pad, lower the collective to 0 and keep the cyclic near the middle until the match ends.`;

const BARE_FORM = `YOUR ANSWER: one YAML document, ended by a line with three dots. It may begin with ONE comment line starting with "# " (at most 15 words: what you see and what you do; it is not applied); then only the action's keys at the start of their lines: no sentence before or after them, no braces around the whole answer, no code fence. For example:
# lifting off, pad not in view yet
set: {cyclic: [0, 0], collective: 0.5, pedal: 0}
press: [sas_on]
head: {yaw_deg: 66, pitch_deg: -5}
...
Every key is optional; give only what you change. Each control holds its value until you set it again, so a control you leave out stays where it is. Ranges: cyclic x and y -1..1, collective 0..1, pedal -1..1, head yaw_deg -180..180, pitch_deg -90..90. Buttons: sas (toggle the stability assist), sas_on, sas_off, force_trim, engine, hyd_boost, fire_ext, landing_light. An unknown key or a value out of range refuses the whole action.
Your answer is applied when its "..." line arrives; until then the controls stay where they were.`;

const INNER_FORM = `YOUR ANSWER: one YAML document, ended by a line with three dots. It may begin with ONE comment line starting with "# " (at most 15 words: what you see and what you do; it is not applied); then only the action's keys at the start of their lines: no sentence before or after them, no braces around the whole answer, no code fence. For example:
# pad in view 12 deg right, 800 m: on my way at 50 kt
hold: {gs_kt: 50, trk_rel_deg: 12, agl_m: 30}
head: {yaw_deg: 12, pitch_deg: -3}
...
Between your answers a small published inner loop (${INNER_VERSION}) moves the controls on every frame to hold what you last asked, as a pilot's hands hold what he decided. What you may ask it to hold (all optional; each holds until you change it):
- gs_kt (0..120): ground speed to hold, kt. 0 = hover over the spot.
- trk_rel_deg (-180..180): the direction to fly over the ground, relative to the nose in the frame you answer (use the destination pad's brg_deg to fly to it); or trk_deg (0..360), the same as a compass track. Give one or the other.
- agl_m (0..300): height over the ground to hold, m; or vs_fpm (-1500..1500): vertical speed to hold, fpm (+ climb). Give one or the other; the later one asked is held. On the skids, vs_fpm 0 or less lowers the collective to the bottom; a climb asked on the skids lifts her off.
- hdg_deg (0..360): a heading for the nose when slow. Without it the nose follows the track while moving.
The inner loop keeps torque under its limit, does not navigate and does not know where the pad is: you choose the speed, the direction and the height every time.
You may also give direct controls, which release the matching hold until you give a hold again: set: {cyclic: [x, y], collective: c, pedal: p} (cyclic -1..1 each, x + right, y + aft; collective 0..1; pedal -1..1). press: [buttons] (sas, sas_on, sas_off, force_trim, engine, hyd_boost, fire_ext, landing_light). head: {yaw_deg -180..180, pitch_deg -90..90}: where you look; it holds until you move it. The inner loop turns the stability assist on by itself.
An unknown key or a value out of range refuses the whole action. Your answer is applied when its "..." line arrives.
A good pattern, one answer per step: on the pad, while the engine comes up, look toward the destination (head yaw_deg from task.brg_deg as above); when nr_pct is 100 and the hint no longer says the engine is coming up, "hold: {vs_fpm: 300, gs_kt: 0}"; once a few metres up and the pad not yet in view, "hold: {trk_deg: (task.brg_deg), gs_kt: 40, agl_m: 30}"; once the pad is in view, "hold: {trk_rel_deg: (its brg_deg), gs_kt: (speed for the distance left), agl_m: (10 to 40)}" with head yaw_deg = its brg_deg; when close, slow down and come down so you arrive over it at under 5 kt and a few metres up; over it (within about 5 m) "hold: {gs_kt: 0, vs_fpm: -150}" until the skids touch (an agl_m hold keeps you up there); on the skids "hold: {vs_fpm: -500}".`;

/** The fixed part of the prompt (the same for every match of a configuration). */
export function fixedPrefix({ inner }) {
  return `${RULES}\n\n${inner ? INNER_FORM : BARE_FORM}\n\n${HANDLING}\n`;
}

/** The match's part: the server's brief, verbatim. */
export function briefBlock(briefText) {
  return `THE BRIEF FOR THIS MATCH (the server's own document; it does not change during the match):\n${briefText.trimEnd()}\n`;
}

/** The system blocks, both marked for caching (the second ends the cached prefix). */
export function systemBlocks(prefix, brief) {
  return [
    { type: 'text', text: prefix, cache_control: { type: 'ephemeral' } },
    { type: 'text', text: brief, cache_control: { type: 'ephemeral' } },
  ];
}

/** The user message: the last few decisions (when that variant is flown), then the newest frame. */
export function userMessage(frameText, last) {
  let s = '';
  if (last?.length) {
    s += 'YOUR LAST DECISIONS (oldest first; t is the match clock of the frame each answered; after it your own comment line):\n';
    for (const d of last) s += `- t ${d.t.toFixed(2)}: ${d.text}${d.note ? `  # ${d.note}` : ''}\n`;
    s += '\n';
  }
  return `${s}THE NEWEST FRAME:\n${frameText.trimEnd()}\n`;
}

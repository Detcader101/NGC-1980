//! `NGC_SOLDIER=new`: the player on foot on the new controller (`ngc-soldier`, docs/ngc1980/SOLDIER.md job 1). The
//! default stays the old path (`FootCraft` / `MarineSim`, foot.rs) until he says otherwise.
//!
//! What the new controller does here: the move, the stances, the lean, the sprint, the sights' progress, the sway, the
//! recoil's effect on the view, the vault and the camera (first person: the eye and its yaw, pitch and roll). It is
//! stepped at 360 Hz by `ngc_soldier::Stepper` from the frame's keys and mouse, on the program's ground and collision
//! ([`SoldierWorld`] on `FootGround`).
//!
//! **The stopgap (until jobs 2-3):** the weapon is still the old Marine's (`MarineSim`'s rifleman: the trigger, the
//! rounds, the reloads and malfunctions, the ballistics, the impacts, the sounds of the gun) and so is the first-person
//! viewmodel. Each frame the old Marine is put where the new one stands and aimed along the new aim ray before its
//! step (its own sway and recoil zeroed, its weapon lowered while the new one's is), its movement keys are withheld
//! (foot.rs's marked blocks), and after its step its shots kick the new controller's view (Siege's pattern) and its
//! state is set from the new one's for the viewmodel and the breath's sound. The steps, the landings and the stance
//! changes are heard through the old sound binding (events made in its form).
//!
//! The new soldier's keys are the binding table's `soldier_*` actions (binds.rs, marked block): lean Q / E (held;
//! `NGC_SOLDIER_LEAN=toggle` for press-to-toggle), crouch C, prone Z, vault Space, sprint Shift (breath hold: Shift
//! while aimed), walk toggle Left Ctrl: the Marine's own keys, so nothing moved; Space no longer jumps (the new soldier
//! has no jump: SOLDIER.md). W A S D (and the arrows) move as before; the mouse turns (0.0022 rad a count × `--sens`,
//! slowed in the sights as the old one is: ÷ (1 + 0.6 × sights) × the `--sens-ads` blend).
//!
//! `NGC_SOLDIER_SCRIPT="t:token,..."` (a scripted run for the pictures owed, findings native-soldier1.md): at time t
//! (s on foot) a token holds or lets go: `fwd back left right stop` (the move), `sprint crouch prone lean_l lean_r
//! lean_off aim aim_off vault walk breath` (the buttons: crouch, prone, vault and walk are pressed once; sprint, lean,
//! aim and breath held until their `_off` or `stop`), `turn:<deg>` (a turn of that many degrees spread over 0.5 s).

use crate::binds::{Act, Ctl};
use crate::footworld::FootGround;
use bevy::prelude::*;
use ngc_core::jsmath as m;
use ngc_ground::root::ground::{Circ, GroundWorld};
use ngc_infantry::footsim::WalkerWorld;
use ngc_soldier::soldier::Event;
use ngc_soldier::world::{Capsule, Carrier, Contact, SoldierWorld, Surface};
use ngc_soldier::{Buttons, FrameInput, Settings, Soldier, Stance, Stepper, View};
use serde_json::{Value, json};
use std::sync::{Mutex, OnceLock};

/// The new soldier is on: the default since 2026-11-23 (Jay Jay, after trying it: "the new controller feels fine");
/// `NGC_SOLDIER=old` brings the ported controller back.
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !std::env::var("NGC_SOLDIER").is_ok_and(|v| v == "old"))
}

/// The keys the old Marine is not handed while the new soldier is on (his move, stance, lean and jump keys; the
/// new soldier's bound keys are added each frame by [`read`]).
const MARINE_MOVE_KEYS: [KeyCode; 12] = [
    KeyCode::KeyW,
    KeyCode::KeyA,
    KeyCode::KeyS,
    KeyCode::KeyD,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::KeyX,
    KeyCode::Space,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
];

/// What [`read`] took from the devices this frame.
#[derive(Default)]
struct Read {
    held: Buttons,
    pressed: Buttons,
    sprint_or_breath: bool,
    breath: bool,
    mv: [f64; 2],
    swallow: Vec<KeyCode>,
}

static READ: Mutex<Option<Read>> = Mutex::new(None);

/// PreUpdate, after the binding table's read: the new soldier's actions and the move keys.
pub fn read(keys: Res<ButtonInput<KeyCode>>, ctl: Res<Ctl>, binds: Res<crate::binds::Binds>) {
    if !on() {
        return;
    }
    let mut r = Read::default();
    let map: [(Act, Buttons); 7] = [
        (Act::SoldierLeanLeft, Buttons::LEAN_LEFT),
        (Act::SoldierLeanRight, Buttons::LEAN_RIGHT),
        (Act::SoldierCrouch, Buttons::CROUCH),
        (Act::SoldierProne, Buttons::PRONE),
        (Act::SoldierVault, Buttons::VAULT),
        (Act::SoldierWalk, Buttons::WALK),
        (Act::SoldierSprint, Buttons::SPRINT),
    ];
    for (a, b) in map {
        r.held.set(b, ctl.held(a));
        r.pressed.set(b, ctl.pressed(a));
    }
    r.sprint_or_breath = ctl.held(Act::SoldierSprint);
    r.breath = ctl.held(Act::SoldierBreath);
    let k = |c: KeyCode| keys.pressed(c) as i32 as f64;
    if !ctl.blocked {
        r.mv = [
            (k(KeyCode::KeyD) - k(KeyCode::KeyA)).clamp(-1.0, 1.0),
            (k(KeyCode::KeyW) + k(KeyCode::ArrowUp) - k(KeyCode::KeyS) - k(KeyCode::ArrowDown)).clamp(-1.0, 1.0),
        ];
    }
    r.swallow = MARINE_MOVE_KEYS.to_vec();
    for (i, d) in crate::binds::DEFS.iter().enumerate() {
        if d.crafts & crate::binds::SOLDIER != 0 {
            for b in &binds.map[i] {
                if let crate::binds::Bind::Key(c) = b {
                    r.swallow.push(c.k);
                }
            }
        }
    }
    *READ.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
}

/// The old Marine is not handed this key (foot.rs, marked blocks): the new soldier moves.
pub fn swallow(k: KeyCode) -> bool {
    on() && READ.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|r| r.swallow.contains(&k))
}

/// [`swallow`] by the key's name as foot.rs hands it to the old Marine (`format!("{k:?}")`).
pub fn swallow_name(name: &str) -> bool {
    on() && READ
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|r| r.swallow.iter().any(|k| format!("{k:?}") == name))
}

/// The scripted run's held state.
#[derive(Default, Clone)]
struct Scripted {
    plan: Vec<(f64, String)>,
    next: usize,
    mv: [f64; 2],
    held: Buttons,
    turn: f64,
    turn_left: f64,
}

/// The new soldier on foot.
pub struct NewFoot {
    pub s: Soldier,
    pub st: Stepper,
    /// the drawn view of this frame
    pub view: View,
    placed: bool,
    weapon: String,
    clock: f64,
    script: Option<Scripted>,
    /// numbers for the summary
    pub frames: u64,
    pub sim_us: f64,
    pub kicks: u64,
    pub worst_eye_step: f64,
    last_eye: Option<[f64; 3]>,
}

impl Default for NewFoot {
    fn default() -> Self {
        let s = Soldier::new([0.0; 3], 0.0, "M16A1", 1980);
        let st = Stepper::new(&s);
        let view = st.cur;
        let script = std::env::var("NGC_SOLDIER_SCRIPT").ok().map(|v| Scripted {
            plan: v
                .split(',')
                .filter_map(|t| {
                    let (a, b) = t.trim().split_once(':')?;
                    Some((a.parse::<f64>().ok()?, b.to_string()))
                })
                .collect(),
            ..Scripted::default()
        });
        Self {
            s,
            st,
            view,
            placed: false,
            weapon: "M16A1".into(),
            clock: 0.0,
            script,
            frames: 0,
            sim_us: 0.0,
            kicks: 0,
            worst_eye_step: 0.0,
            last_eye: None,
        }
    }
}

fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}

impl NewFoot {
    /// Put the new soldier where the old Marine was just placed (a spawn: out of a craft, the start).
    pub fn spawned(&mut self, player: &crate::footplayer::Player) {
        let w = &player.ms.walker.state;
        self.s.place([n(w, "x"), n(w, "y"), n(w, "z")], n(w, "yaw"), Stance::Stand);
        self.s.settings = Settings {
            lean_toggle: std::env::var("NGC_SOLDIER_LEAN").is_ok_and(|v| v == "toggle"),
            aim_toggle: self.s.settings.aim_toggle,
        };
        self.st.reset(&self.s);
        self.view = self.st.cur;
        self.placed = true;
        self.last_eye = None;
    }

    /// One frame of the new soldier, before the old Marine's step: `look` the mouse's counts × sensitivity
    /// (dx right, dy down), `aim` the sights' button held (or toggled, `--ads-toggle`).
    pub fn step(&mut self, dt: f64, look: [f64; 2], aim: bool, w: &mut FootGround) {
        let t0 = std::time::Instant::now();
        self.clock += dt;
        let r = READ.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap_or_default();
        let k = 0.0022 / (1.0 + 0.6 * self.s.ads);
        let mut fi = FrameInput {
            move_x: r.mv[0],
            move_y: r.mv[1],
            look_yaw: -look[0] * k,
            look_pitch: -look[1] * k,
            held: r.held,
            pressed: r.pressed,
        };
        // the sights: the old Marine's right button as foot.rs reads it (held, or latched by `--ads-toggle`)
        fi.held.set(Buttons::AIM, aim);
        // Shift: sprint from the hip, breath hold in the sights (each its own binding; on the same key by default)
        let aimed = self.s.ads >= 0.5;
        fi.held.set(Buttons::SPRINT, r.sprint_or_breath && !(aimed && r.breath));
        fi.held.set(Buttons::BREATH, r.breath && aimed);
        if let Some(sc) = self.script.as_mut() {
            script_step(sc, self.clock, dt, &mut fi);
        }
        // (nothing to step before the first spawn)
        if !self.placed {
            return;
        }
        self.st.frame(dt, &fi, &mut self.s, w);
        self.view = self.st.drawn();
        self.frames += 1;
        self.sim_us += t0.elapsed().as_secs_f64() * 1e6;
        if let Some(e) = self.last_eye {
            let d = (0..3).map(|i| (self.view.eye[i] - e[i]).powi(2)).sum::<f64>().sqrt();
            self.worst_eye_step = self.worst_eye_step.max(d);
        }
        self.last_eye = Some(self.view.eye);
    }

    /// Before the old Marine's step: he stands where the new one stands, aims along the new aim ray, his own sway and
    /// recoil zeroed, his weapon down while the new one's is (so the old trigger fires only when the new soldier could).
    pub fn before_old(&mut self, player: &mut crate::footplayer::Player) {
        if !self.placed {
            return;
        }
        let v = &self.st.cur;
        let ms = &mut player.ms;
        let key = ms.rifleman.cur().and_then(|w| w.state["key"].as_str()).unwrap_or("M16A1").to_string();
        if key != self.weapon {
            self.s.gun = ngc_soldier::gun::Gun::new(
                ngc_soldier::gun::Profile::of(static_key(&key)).unwrap_or_else(|| self.s.gun.p.clone()),
            );
            self.weapon = key;
        }
        self.s.external_weapon = true;
        let w = &mut ms.walker.state;
        w["x"] = json!(v.pos[0]);
        w["y"] = json!(v.pos[1]);
        w["z"] = json!(v.pos[2]);
        w["vx"] = json!(0);
        w["vz"] = json!(0);
        w["yaw"] = json!(v.yaw);
        let s = &mut ms.rifleman.soldier.state;
        s["pos"] = json!({"x": v.pos[0], "y": v.pos[1], "z": v.pos[2]});
        s["eye"] = json!({"x": v.eye[0], "y": v.eye[1], "z": v.eye[2]});
        for k in ["yaw", "wYaw", "aimYaw"] {
            s[k] = json!(v.aim_yaw);
        }
        for k in ["pitch", "wPitch", "aimPitch"] {
            s[k] = json!(v.aim_pitch);
        }
        for k in ["wYawV", "wPitchV", "recYaw", "recPitch", "recYawV", "recPitchV", "headYaw", "headPitch"] {
            s[k] = json!(0);
        }
        s["swayScale"] = json!(0);
        s["lower"] = json!(1.0 - v.raise);
        let st = self.s.stance.name();
        s["stance"] = json!(st);
        s["stanceTo"] = json!(st);
        s["stanceFrom"] = json!(st);
        s["stanceT"] = json!(1);
    }

    /// After the old Marine's step: his shots kick the new view; his state shows the new one (the viewmodel and the
    /// breath's sound read it); the new soldier's steps, landings and stance changes are added to his events in the
    /// old form for the sound.
    pub fn after_old(&mut self, player: &mut crate::footplayer::Player) {
        if !self.placed {
            return;
        }
        let shots = player.events.as_array().map_or(0, |a| a.iter().filter(|e| e["e"] == "shot").count());
        for _ in 0..shots {
            self.s.external_shot();
            self.kicks += 1;
        }
        let v = self.s.view();
        let s = &mut player.ms.rifleman.soldier.state;
        s["ads"] = json!(v.ads);
        s["lower"] = json!(1.0 - v.raise);
        s["lean"] = json!(v.lean);
        s["speed"] = json!(v.vel[0].hypot(v.vel[2]));
        s["gaitPhase"] = json!(self.s.gait_phase);
        s["gait"] = json!(if !v.on_ground || v.vel[0].hypot(v.vel[2]) < 0.15 {
            "idle"
        } else if v.stance == Stance::Prone {
            "crawl"
        } else if v.sprinting {
            "sprint"
        } else if v.vel[0].hypot(v.vel[2]) > 2.0 {
            "run"
        } else {
            "walk"
        });
        s["sprinting"] = json!(v.sprinting);
        s["eyeH"] = json!(self.s.eye_h);
        s["camYaw"] = json!(v.cam_yaw);
        s["camPitch"] = json!(v.cam_pitch);
        s["camRoll"] = json!(v.cam_roll);
        s["breathPhase"] = json!(v.breath_phase);
        s["breathDepth"] = json!(v.breath_depth);
        s["breathRate"] = json!(v.breath_rate);
        s["holdBreath"] = json!(v.holding_breath);
        s["hr"] = json!(v.hr);
        let load = self.s.body.load;
        let mut add = Vec::new();
        for e in &self.st.events {
            match *e {
                Event::Footstep { speed, surface, stance, .. } => add.push(json!({"e":"body","ev":{
                    "e":"footstep","surface":surface_name(surface),"gait":if speed > 3.0 {"sprint"} else if speed > 2.0 {"run"} else {"walk"},
                    "load":load,"stance":stance.name(),"speed":speed}})),
                Event::Land { speed, .. } => add.push(json!({"e":"walker","ev":{"e":"land","v":speed,"surface":"grass"}})),
                Event::Stance { .. } => add.push(json!({"e":"body","ev":{"e":"stance"}})),
                Event::Body(ngc_soldier::phys::BodyEvent::Release { gasp: true }) => {
                    add.push(json!({"e":"body","ev":{"e":"breath","hold":false,"gasp":true}}))
                }
                _ => {}
            }
        }
        if let Some(a) = player.events.as_array_mut() {
            a.extend(add);
        }
    }

    /// The first-person camera: the drawn eye and its orientation.
    pub fn camera(&self) -> (Vec3, Quat) {
        let v = &self.view;
        (
            Vec3::new(v.eye[0] as f32, v.eye[1] as f32, v.eye[2] as f32),
            Quat::from_euler(EulerRot::YXZ, v.cam_yaw as f32, v.cam_pitch as f32, v.cam_roll as f32),
        )
    }

    /// A line for the summary.
    pub fn summary(&self) -> String {
        format!(
            "soldier (NGC_SOLDIER=new): {} frames, {} ticks, {:.1} µs a frame in the controller, {} kicks from the old \
             trigger, the eye's largest move in a frame {:.3} m\n",
            self.frames,
            self.st.ticks,
            self.sim_us / self.frames.max(1) as f64,
            self.kicks,
            self.worst_eye_step
        )
    }
}

fn static_key(k: &str) -> &'static str {
    match k {
        "M60" => "M60",
        "M1911A1" => "M1911A1",
        "M72A2" => "M72A2",
        "M203" => "M203",
        _ => "M16A1",
    }
}

fn surface_name(s: Surface) -> &'static str {
    match s {
        Surface::Grass => "grass",
        Surface::Dirt => "dirt",
        Surface::Sand => "sand",
        Surface::Mud => "mud",
        Surface::Rock => "rock",
        Surface::Concrete => "road",
        Surface::Metal => "deck",
        Surface::Wood => "wood",
        Surface::Water => "water",
    }
}

fn script_step(sc: &mut Scripted, clock: f64, dt: f64, fi: &mut FrameInput) {
    let mut pressed = Buttons::NONE;
    while sc.next < sc.plan.len() && sc.plan[sc.next].0 <= clock {
        let tok = sc.plan[sc.next].1.clone();
        sc.next += 1;
        match tok.as_str() {
            "fwd" => sc.mv = [0.0, 1.0],
            "back" => sc.mv = [0.0, -1.0],
            "left" => sc.mv = [-1.0, 0.0],
            "right" => sc.mv = [1.0, 0.0],
            "stop" => {
                sc.mv = [0.0; 2];
                sc.held = Buttons::NONE;
            }
            "sprint" => sc.held.set(Buttons::SPRINT, true),
            "lean_l" => {
                sc.held.set(Buttons::LEAN_LEFT, true);
                sc.held.set(Buttons::LEAN_RIGHT, false);
            }
            "lean_r" => {
                sc.held.set(Buttons::LEAN_RIGHT, true);
                sc.held.set(Buttons::LEAN_LEFT, false);
            }
            "lean_off" => {
                sc.held.set(Buttons::LEAN_LEFT, false);
                sc.held.set(Buttons::LEAN_RIGHT, false);
            }
            "aim" => sc.held.set(Buttons::AIM, true),
            "aim_off" => sc.held.set(Buttons::AIM, false),
            "breath" => sc.held.set(Buttons::BREATH, true),
            "crouch" => pressed = pressed.with(Buttons::CROUCH),
            "prone" => pressed = pressed.with(Buttons::PRONE),
            "vault" => pressed = pressed.with(Buttons::VAULT),
            "walk" => pressed = pressed.with(Buttons::WALK),
            t => {
                if let Some(deg) = t.strip_prefix("turn:").and_then(|d| d.parse::<f64>().ok()) {
                    sc.turn = deg.to_radians() / 0.5;
                    sc.turn_left = 0.5;
                }
            }
        }
    }
    if sc.mv != [0.0; 2] {
        fi.move_x = sc.mv[0];
        fi.move_y = sc.mv[1];
    }
    fi.held = fi.held | sc.held;
    fi.pressed = fi.pressed | pressed;
    if sc.turn_left > 0.0 {
        let h = dt.min(sc.turn_left);
        fi.look_yaw += sc.turn * h;
        sc.turn_left -= h;
    }
}

// ---- the program's world as the soldier asks it ---------------------------------------------------------------------

impl SoldierWorld for FootGround<'_> {
    fn floor(&mut self, x: f64, z: f64, y: f64, step: f64) -> f64 {
        let f = WalkerWorld::floor(self, x, z, y, step, Some(1.8));
        if f < -1e8 { f64::NEG_INFINITY } else { f }
    }
    fn push_out(&mut self, c: &Capsule) -> Option<Contact> {
        // the ground's collision is by vertical cylinders (crafts, buildings, trunks): a vertical capsule is one, a
        // prone one is three along its length, the head's sphere a short one
        let horizontal =
            (c.a[1] - c.b[1]).abs() < 1e-6 && ((c.a[0] - c.b[0]).abs() > 1e-6 || (c.a[2] - c.b[2]).abs() > 1e-6);
        let probes: &[f64] = if horizontal { &[0.0, 0.5, 1.0] } else { &[0.0] };
        let mut worst: Option<Contact> = None;
        for &t in probes {
            let (x, z) = (c.a[0] + (c.b[0] - c.a[0]) * t, c.a[2] + (c.b[2] - c.a[2]) * t);
            let (y0, y1) = (c.a[1].min(c.b[1]) - c.r, c.a[1].max(c.b[1]) + c.r);
            let mut circ = Circ::new(x, z, c.r, y0, y1);
            if self.gr.collide(&mut self.g, &mut circ, None) == 0 {
                continue;
            }
            let (dx, dz) = (circ.x - x, circ.z - z);
            let d = m::hypot2(dx, dz);
            if d > 1e-9 && worst.is_none_or(|w| d > w.depth) {
                worst = Some(Contact { normal: [dx / d, dz / d], depth: d });
            }
        }
        worst
    }
    fn headroom(&mut self, x: f64, y: f64, z: f64, max: f64) -> f64 {
        // a surface found above the feet within `max` is an overhang (a deck above, a roof)
        let f = WalkerWorld::floor(self, x, z, y + max, 0.0, Some(0.1));
        if f.is_finite() && f > y + 0.05 && f < y + max { f - y } else { max }
    }
    fn water_depth(&mut self, x: f64, z: f64) -> f64 {
        // the sea is at 0: its depth is the seabed's below it (the old walker's rule), none on a deck
        let t = self.g.terrain_h(x, z);
        let deck = self.gr.deck_h(&mut self.g, x, z, None);
        if deck > -1e8 && deck >= t { 0.0 } else { (-t).max(0.0) }
    }
    fn surface(&mut self, x: f64, z: f64) -> Surface {
        let s = self.gr.sample(&mut self.g, x, z);
        match s.surface {
            "road" => Surface::Concrete,
            "deck" => Surface::Metal,
            "rock" | "hole" => Surface::Rock,
            "sand" => Surface::Sand,
            "mud" => Surface::Mud,
            "dirt" => Surface::Dirt,
            "water" => Surface::Water,
            _ => Surface::Grass,
        }
    }
    fn carrier(&mut self, x: f64, y: f64, z: f64) -> Option<Carrier> {
        let deck = self.gr.deck_h(&mut self.g, x, z, Some(y + 0.1));
        if deck < -1e8 || deck < y - 0.2 {
            return None;
        }
        let sv = self.gr.plat_vel(&mut self.g, x, z)?;
        Some(Carrier { v: [sv.vx + sv.w * (z - sv.cz), sv.vy, sv.vz - sv.w * (x - sv.cx)], yaw_rate: sv.w })
    }
}

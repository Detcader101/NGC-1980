//! The sound board: one scenario played on the program's own context (`--soundtest <name>`, and the test menu's
//! list), the same scripts as the lab's (examples/lab.rs) so that what is heard is what was measured. Each repeats
//! for as long as it runs. With the native sound (`weight` given) the native voices and layers play; without, the
//! JS's ported modules alone.

use crate::armoraudio::{ArmorAudio, ArmorIn};
use crate::infantryaudio::{BodyIn, InfantryAudio, ShotIn};
use crate::onfoot::{FootCall, OnFoot};
use crate::rotor::{self, HeliIn, RotorVoice};
use crate::sfx::{HueyIn, Sfx};
use crate::weight::{self, Engine, Jet, Place, Weight};
use crate::wheeledaudio::{WheelIn, WheeledAudio, WheeledIn};

/// The board's list: name, what it plays.
pub const LIST: &[(&str, &str)] = &[
    ("rotor-hover-30m", "the UH-1H hovering 30 m away, in front and to the left, below the disc"),
    ("rotor-seat", "the UH-1H in the hover, from the pilot's seat"),
    ("rotor-pass", "the UH-1H passing at 55 m/s, 30 m to the side, 25 m up, every 12 s"),
    ("rotor-descend-turn", "from the seat: a hover, then a descending turn (25 m/s, sinking 3 m/s, 1.35 g): the slap"),
    ("rotor-start", "the UH-1H started from cold, 30 m away (50 s)"),
    ("ch46-pass", "a CH-46E passing (tandem: the two rotors beat)"),
    ("m16-open", "four M16A1 shots, your own, on open ground"),
    ("m16-town", "the same between buildings"),
    ("m16-deck", "the same on a steel deck"),
    ("m60-burst", "an M60 burst, your own"),
    ("war-rifle-300m", "a rifle 300 m away (late, dull, a thump and a tail)"),
    ("war-mg-150m", "a machine-gun burst 150 m away"),
    ("blast-40m", "an explosion 40 m away: pressure, body, debris"),
    ("blast-600m", "an explosion 600 m away: the ground wave, then a rolling boom"),
    ("tank-gun", "the M60A3's 105 mm, 10 m away"),
    ("m35-diesel", "the M35A2's diesel at idle, then pulling away"),
    ("hornet-cat", "the F/A-18A run up to afterburner on the catapult, then the stroke"),
    ("foot-walk-grass", "the man on foot walking on grass (8 s, then 2 s standing): footsteps, the gear, his breath"),
    ("foot-walk-deck", "the same on the ALBATROSS's steel deck (the boots ring)"),
    (
        "foot-mag",
        "on foot, open ground: an M16A1 magazine fired (18 rounds), the dry click, the reload (out, drop, in, bolt)",
    ),
];

enum Voice {
    None,
    Rotor(Box<RotorVoice>),
    Inf(Box<InfantryAudio>),
    Truck(Box<WheeledAudio>, Option<Engine>),
    Jet(Option<Jet>),
    Tank(Box<ArmorAudio>),
    Foot(Box<OnFoot>),
}

/// See the module's notes.
pub struct Board {
    pub name: &'static str,
    t: f64,
    v: Voice,
    next: f64,
}

fn ease(t: f64, a: f64, b: f64) -> f64 {
    let x = ((t - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Board {
    /// The scenario `name` (one of [`LIST`]), or `None`.
    pub fn new(name: &str) -> Option<Board> {
        let &(n, _) = LIST.iter().find(|(n, _)| *n == name)?;
        Some(Board { name: n, t: 0.0, v: Voice::None, next: 0.0 })
    }

    /// One frame of `dt` s. `weight`: the native layers (`None`: the JS's sound).
    pub fn step(&mut self, sfx: &mut Sfx, mut weight: Option<&mut Weight>, dt: f64) {
        let (Some(noise), Some(master)) = (sfx.noise, sfx.master) else { return };
        let native = weight.is_some();
        let t = self.t;
        self.t += dt;
        let name = self.name;
        if matches!(self.v, Voice::None) {
            let c = sfx.ctx.as_mut().unwrap();
            self.v = match name {
                n if n.starts_with("rotor") || n.starts_with("ch46") => {
                    if native {
                        let spec = if n.starts_with("ch46") { rotor::CH46E } else { rotor::UH1H };
                        let w = RotorVoice::waves(c, &spec);
                        Voice::Rotor(Box::new(RotorVoice::new(c, spec, noise, master, &w)))
                    } else {
                        Voice::None
                    }
                }
                n if n.starts_with("m16") || n.starts_with("m60") || n.starts_with("war") || n.starts_with("blast") => {
                    let mut a = InfantryAudio::new(Some(master));
                    a.init(c);
                    Voice::Inf(Box::new(a))
                }
                "m35-diesel" => {
                    let mut w = WheeledAudio::new(c, Some(master));
                    w.set_enabled(c, true);
                    let e = native.then(|| Engine::new(c, noise, master, weight::DIESEL_I6));
                    Voice::Truck(Box::new(w), e)
                }
                "hornet-cat" => Voice::Jet(native.then(|| Jet::new(c, noise, master, 2))),
                "tank-gun" => {
                    let mut a = ArmorAudio::new(Some(master));
                    a.init(c);
                    Voice::Tank(Box::new(a))
                }
                n if n.starts_with("foot") => Voice::Foot(Box::new(OnFoot::new(c, Some(master)))),
                _ => Voice::None,
            };
        }
        if let Voice::Foot(f) = &mut self.v {
            let calls = foot_script(name, t, dt);
            for call in &calls {
                f.play(sfx, weight.as_deref_mut(), call);
            }
            return;
        }
        // ---- the helicopters (the JS's: `Sfx::huey`, with no place but `inside` and `on`)
        if name.starts_with("rotor") || name.starts_with("ch46") {
            let mut o = HeliIn {
                nr: 1.0,
                n1: 0.97,
                torque: 0.68,
                load: 1.0,
                nz: 1.0,
                rel: [-18.0, -2.0, 23.5],
                on: 1.0,
                ..Default::default()
            };
            match name {
                "rotor-seat" => o.inside = true,
                "rotor-pass" | "ch46-pass" => {
                    let z = -330.0 + 55.0 * (t % 12.0);
                    o.rel = [-30.0, -25.0, -z];
                    o.vrel = [0.0, 0.0, 55.0];
                    o.tas = 55.0;
                    o.torque = 0.75;
                    o.pan = (-z / (z * z + 30.0f64 * 30.0 + 25.0 * 25.0).sqrt()).clamp(-1.0, 1.0);
                }
                "rotor-descend-turn" => {
                    let k = ease(t % 16.0, 6.0, 8.0);
                    o.inside = true;
                    o.tas = 25.0 * ease(t % 16.0, 2.0, 6.0);
                    o.vs = -3.0 * k;
                    o.nz = 1.0 + 0.35 * k;
                    o.load = 1.0 + 0.3 * k;
                    o.torque = 0.68 - 0.3 * k;
                }
                "rotor-start" => {
                    let s = t % 55.0;
                    o.n1 = 0.6 * ease(s, 1.0, 12.0) + 0.37 * ease(s, 14.0, 30.0);
                    o.nr = ease(s, 5.0, 40.0);
                    o.torque = 0.05 + 0.25 * o.nr;
                    o.load = 0.1 * o.nr * o.nr;
                }
                _ => {}
            }
            let d = (o.rel[0] * o.rel[0] + o.rel[1] * o.rel[1] + o.rel[2] * o.rel[2]).sqrt();
            match &mut self.v {
                Voice::Rotor(v) => v.update(sfx.ctx.as_mut().unwrap(), &o),
                _ => sfx.huey(&HueyIn {
                    nr: o.nr,
                    n1: o.n1,
                    load: o.load,
                    torque: o.torque * 50.0,
                    vib: 0.0,
                    horn: false,
                    inside: o.inside,
                    spd: o.tas,
                    on: if o.inside { 1.0 } else { (1.0 - d / 220.0).max(0.0) },
                }),
            }
            return;
        }
        let c = sfx.ctx.as_mut().unwrap();
        let mut w = weight;
        match (&mut self.v, name) {
            (Voice::Inf(a), _) if t >= self.next => {
                let (period, shots, gap, weapon, dist, place): (f64, usize, f64, &str, f64, Place) = match name {
                    "m16-open" => (4.0, 4, 0.7, "M16A1", 0.0, Place::Open),
                    "m16-town" => (4.0, 4, 0.7, "M16A1", 0.0, Place::Town),
                    "m16-deck" => (4.0, 4, 0.7, "M16A1", 0.0, Place::Deck),
                    "m60-burst" => (4.0, 9, 0.1, "M60", 0.0, Place::Open),
                    "war-rifle-300m" => (4.0, 2, 1.2, "M16A1", 300.0, Place::Open),
                    "war-mg-150m" => (4.0, 8, 0.1, "M60", 150.0, Place::Open),
                    "blast-40m" => (6.0, 1, 0.0, "", 40.0, Place::Open),
                    _ => (8.0, 1, 0.0, "", 600.0, Place::Open),
                };
                // the shots of one cycle are scheduled one frame at a time: `next` walks through them
                let k = ((t % period) / gap.max(1e-9)).floor() as usize;
                if weapon.is_empty() {
                    a.explosion(c, dist, 0.0, 1.0);
                    if let Some(w) = w.as_deref_mut() {
                        w.blast(c, dist, 1.0, 0.0);
                    }
                    self.next = t + period;
                } else if k < shots {
                    a.shot(c, &ShotIn { weapon, dist, pan: 0.0, crack: None, echo: true });
                    if let Some(w) = w.as_deref_mut() {
                        w.report(c, weapon, dist, 0.0, place);
                    }
                    self.next = t + gap;
                } else {
                    self.next = t + (period - t % period);
                }
            }
            (Voice::Truck(wa, eng), _) => {
                let s = t % 10.0;
                let (rpm, thr, kmh) =
                    (700.0 + 1800.0 * ease(s, 3.0, 6.0), 0.8 * ease(s, 3.0, 3.5), 25.0 * ease(s, 3.5, 9.0));
                let wheels: Vec<WheelIn> = (0..6)
                    .map(|_| WheelIn { contact: true, slide: 0.0, slip_v: 0.0, surf: 0.0, depth_w: 0.0, r: 0.56 })
                    .collect();
                let l = WheeledIn {
                    rpm,
                    running: true,
                    kmh,
                    horn: false,
                    id: "m35",
                    diesel: true,
                    aircooled: false,
                    ratios: &[6.4, 3.58, 2.09, 1.36, 1.0],
                    reverse: 6.4,
                    spec_wheels: true,
                    thr,
                    boost: f64::NAN,
                    starter: false,
                    w1: kmh / 3.6 / 0.56,
                    gear: if s > 3.0 { 2 } else { 0 },
                    range_l: false,
                    wheels: &wheels,
                    battery: 1.0,
                    events: &[],
                };
                wa.update(c, Some(&l), false, 8.0);
                if let Some(e) = eng {
                    e.update(c, rpm, thr, kmh / 3.6, 8.0, false);
                }
            }
            (Voice::Jet(j), "hornet-cat") => {
                let s = t % 12.0;
                let n = 0.7 + 0.3 * ease(s, 0.5, 3.0);
                let ab = if s > 3.5 { 1.0 } else { 0.0 };
                if let Some(j) = j {
                    j.update(c, &[n, n], &[ab, ab], 25.0, -0.6, 0.0, false, 1.0);
                }
                let fire = s >= 6.0 && s - dt < 6.0;
                if fire && let Some(j) = j {
                    j.cat(c, 25.0);
                }
                sfx.jet(n, ab, 0.0, false, 1.0);
                if fire {
                    sfx.cat_shot();
                }
            }
            _ => {}
        }
        if let Voice::Tank(a) = &mut self.v {
            let c = sfx.ctx.as_mut().unwrap();
            // the M60A3 idling, 10 m away; the gun every 5 s
            let idle = ArmorIn {
                w: 80.0,
                running: true,
                load: 0.1,
                starter: false,
                brake: 0.0,
                range: "H",
                spr: [0.0, 0.0],
                sprocket_r: 0.33,
                pitch: 0.16,
                load_t: [24000.0, 24000.0],
                mass: 52600.0,
                yaw_rate: 0.0,
                fwd: 0.0,
                speed: 0.0,
                depth: 0.0,
                pos: [0.0, 0.0, 0.0],
                hyd_p: Some(1.0),
                az_rate: 0.0,
                el_rate: 0.0,
                gyro: Some(1.0),
            };
            a.update(c, &idle, "m60a3", false, Some([8.0, 2.0, 6.0]));
            if t >= self.next {
                self.next = t + 5.0;
                a.main_gun(c);
                if let Some(w) = w {
                    w.report(c, "M68", 10.0, 0.0, Place::Open);
                }
            }
        }
    }
}

/// The man on foot's scenarios: the calls of the frame from `t` to `t + dt`, as the program's binding makes them
/// (onfoot.rs). The numbers are the simulation's: a quick-time walk at 1.5 m/s (locomotion.js `stepLength`: 0.755 m,
/// a footstep every 0.503 s), the rifleman's load; a magazine of 18 rounds (the rifleman's loadout); the M16A1's reload as weapons.js keys it (2.4 s: magRelease at
/// 0.1, dropMag 0.2, magIn 0.75, boltRelease 0.9 of it); the breath as the soldier's at a walk.
pub fn foot_script(name: &str, t: f64, dt: f64) -> Vec<FootCall> {
    let mut out = Vec::new();
    let crossed = |at: f64, period: f64| {
        let (a, b) = (t % period, (t + dt) % period);
        if b >= a { at >= a && at < b } else { at >= a || at < b }
    };
    // the breath at a walk, or getting back after the magazine
    let rate = if name == "foot-mag" { 20.0 } else { 16.0 };
    let phase = t * rate / 60.0 * std::f64::consts::TAU;
    out.push(FootCall::Body(BodyIn { phase, depth: 0.55, rate, held: false, hr: 95.0 }));
    match name {
        "foot-walk-grass" | "foot-walk-deck" => {
            let surface = if name.ends_with("deck") { "metal" } else { "grass" };
            let step = 0.755 / 1.5;
            let k = (8.0 / step) as usize;
            for i in 0..k {
                if crossed(i as f64 * step, 10.0) {
                    out.push(FootCall::Footstep {
                        surface: surface.into(),
                        gait: "walk".into(),
                        load: FOOT_LOAD,
                        stance: "stand".into(),
                    });
                }
            }
        }
        _ => {
            let mech = |n: &str| FootCall::Mech { name: n.into(), weapon: "M16A1".into() };
            // (rifleman.js's loadout loads 18 rounds in each 20-round magazine)
            for i in 0..18 {
                if crossed(0.5 + i as f64 * 0.35, 14.0) {
                    out.push(FootCall::Shot { weapon: "M16A1".into(), place: Place::Open });
                }
            }
            // the bolt locks back on the empty magazine (silent in the source: `boltLock` is not in MECH); the trigger
            // pressed once more: the dry click
            if crossed(7.6, 14.0) {
                out.push(mech("click"));
            }
            let r0 = 8.4;
            for (k, n) in [(0.1, "magOut"), (0.2, "drop"), (0.75, "magIn"), (0.9, "boltRelease")] {
                if crossed(r0 + k * 2.4, 14.0) {
                    out.push(mech(n));
                }
            }
        }
    }
    out
}

/// The rifleman's load in the scenarios (kg): what the scripted walk's footsteps carried (the program's report).
pub const FOOT_LOAD: f64 = 28.2;

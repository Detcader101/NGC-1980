//! The player on foot heard (a host for `infantryaudio`, not a port): marine.js's binding of the Marine's events to
//! the infantry module, as the infantry crate's owner wrote it down (the mailbox's CDX-20261114-034, its correction
//! -035 and the merged API in -043), with the program's departures on top.
//!
//! Two halves, so that what the program plays can be replayed offline (examples/lab.rs) and tested here:
//! - [`bind`]: one frame's events (`MarineSim::step`'s list, then `state.medEvents`) and the host's facts (his eye,
//!   what his boots stand on, where he stands) made into [`FootCall`]s, in the source's order: marine.js `handle(e)`
//!   for each event, then `medEvent(e)`. [`bind_effect`] does the same for what the input and the craft ask of the
//!   sound through `FootServices::effect` (the swim stroke from `MarineInput::prepare_frame`, before the step; the
//!   craft's `sfx.boom` / `sfx.hit` / `sfx.thump`).
//! - [`OnFoot`]: the infantry module built once on the sound's master and kept (marine.js `A()`), each call played,
//!   and once per rendered frame the body ([`FootCall::Body`]: the breath and the heart). It counts what it played
//!   (the report's proof: nobody can listen).
//!
//! **As the JS** (`native = false`, `NGC_SOUND=js` in the program): every call exactly as marine.js makes it (the pan 0,
//! no weight layer), so the module sounds as it does in the browser.
//!
//! **Native** (each a departure listed in docs/ngc1980/findings/native-footsound.md):
//! - his shots get the weight layer's report (`Weight::report`: the body, the chest thump, the place answering: open
//!   ground, between buildings, the steel deck: [`FootFacts::place`]);
//! - explosions get the weight layer's blast;
//! - on a road his steps are the road's (`ngc_world::solid`'s `surface`: paved is `concrete`, a track `dirt`): the JS
//!   leaves that provider out of the ground (main.js has `GR.addSurface(worldSolid.surface)` commented out), so a
//!   road sounds like the zone's grass there; the walker's own surface (and his speed) is left as it is;
//! - impacts and explosions are panned to where they are (marine.js passes 0: every impact in the middle of the head);
//! - when he leaves his feet (into a craft) the breath is let go silent ([`FootCall::Quiet`]; the JS leaves the breath
//!   voice at its last level, so it goes on breathing in the helicopter).

use crate::infantryaudio::{BodyIn, CRACK_MISS, DEFAULT_LOAD, InfantryAudio, ShotIn};
use crate::sfx::Sfx;
use crate::weight::{Place, Weight};
use crate::{AudioCtx, Node};
use ngc_core::jsmath as m;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// marine.js `MECH`: a weapon event's name to the module's mechanics (`safeTrigger` is the `click`). An event not in
/// it makes no sound (no generic click: CDX-034).
pub const MECH: &[(&str, &str)] = &[
    ("magOut", "magOut"),
    ("magIn", "magIn"),
    ("slap", "slap"),
    ("chargeBack", "chargeBack"),
    ("chargeFwd", "chargeFwd"),
    ("boltRelease", "boltRelease"),
    ("fa", "fa"),
    ("selector", "selector"),
    ("click", "click"),
    ("coverOpen", "coverOpen"),
    ("coverClose", "coverClose"),
    ("beltOn", "beltOn"),
    ("barrelLatch", "barrelLatch"),
    ("barrelOut", "barrelOut"),
    ("barrelIn", "barrelIn"),
    ("open", "open"),
    ("close", "close"),
    ("insert", "insert"),
    ("extend", "extend"),
    ("arm", "arm"),
    ("pin", "pin"),
    ("deadTrigger", "deadTrigger"),
    ("safeTrigger", "click"),
];

/// `MECH[name]`
pub fn mech_of(name: &str) -> Option<&'static str> {
    MECH.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
}

/// One call to the sound, as the binding makes it (owned: the program records the list for the lab).
#[derive(Clone, Debug)]
pub enum FootCall {
    /// `shot({ weapon, dist: 0 })`, and natively the weight layer's report in `place`
    Shot { weapon: String, place: Place },
    /// `impact(material, dist, pan, result)` (a figure hit: `'flesh'`, `'stop'`)
    Impact { material: String, dist: f64, pan: f64, result: String },
    /// `explosion(dist, pan, size)` (a dud: 0.2), and natively the weight layer's blast
    Explosion { dist: f64, pan: f64, size: f64 },
    /// `crack(miss)`
    Crack { miss: f64 },
    /// `mech(name, weapon)`
    Mech { name: String, weapon: String },
    /// `footstep(surface, gait, load, stance)` (the module adds the gear's rattle itself)
    Footstep { surface: String, gait: String, load: f64, stance: String },
    /// `rung()` (after its footstep)
    Rung,
    /// `swim(strong)`
    Swim { strong: f64 },
    /// `aid(kind)`
    Aid { kind: String },
    /// `gasp()`
    Gasp,
    /// audio.js `Sfx.thump(v)` (a landing, a splash)
    Thump { v: f64 },
    /// audio.js `Sfx.boom(big)` (the foot craft's death)
    Boom { big: f64 },
    /// audio.js `Sfx.hit()`
    Hit,
    /// `body(b)`, once per rendered frame
    Body(BodyIn),
    /// native: he left his feet (the breath let go silent)
    Quiet,
}

fn place_name(p: Place) -> &'static str {
    match p {
        Place::Open => "open",
        Place::Town => "town",
        Place::Deck => "deck",
    }
}

fn s(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}
fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(f64::NAN)
}

impl FootCall {
    /// The call's name (the module's method; `sfx.` for audio.js's).
    pub fn name(&self) -> &'static str {
        match self {
            FootCall::Shot { .. } => "shot",
            FootCall::Impact { .. } => "impact",
            FootCall::Explosion { .. } => "explosion",
            FootCall::Crack { .. } => "crack",
            FootCall::Mech { .. } => "mech",
            FootCall::Footstep { .. } => "footstep",
            FootCall::Rung => "rung",
            FootCall::Swim { .. } => "swim",
            FootCall::Aid { .. } => "aid",
            FootCall::Gasp => "gasp",
            FootCall::Thump { .. } => "sfx.thump",
            FootCall::Boom { .. } => "sfx.boom",
            FootCall::Hit => "sfx.hit",
            FootCall::Body(_) => "body",
            FootCall::Quiet => "quiet",
        }
    }

    /// As one JSON object (`{"call": name, ...its arguments}`), for the recorded list.
    pub fn to_json(&self) -> Value {
        let mut o = match self {
            FootCall::Shot { weapon, place } => json!({"weapon": weapon, "place": place_name(*place)}),
            FootCall::Impact { material, dist, pan, result } => {
                json!({"material": material, "dist": dist, "pan": pan, "result": result})
            }
            FootCall::Explosion { dist, pan, size } => json!({"dist": dist, "pan": pan, "size": size}),
            FootCall::Crack { miss } => json!({"miss": miss}),
            FootCall::Mech { name, weapon } => json!({"name": name, "weapon": weapon}),
            FootCall::Footstep { surface, gait, load, stance } => {
                json!({"surface": surface, "gait": gait, "load": load, "stance": stance})
            }
            FootCall::Swim { strong } => json!({"strong": strong}),
            FootCall::Aid { kind } => json!({"kind": kind}),
            FootCall::Thump { v } => json!({"v": v}),
            FootCall::Boom { big } => json!({"big": big}),
            FootCall::Body(b) => {
                json!({"phase": b.phase, "depth": b.depth, "rate": b.rate, "held": b.held, "hr": b.hr})
            }
            FootCall::Rung | FootCall::Gasp | FootCall::Hit | FootCall::Quiet => json!({}),
        };
        o["call"] = json!(self.name());
        o
    }

    /// From [`FootCall::to_json`]'s object.
    pub fn from_json(v: &Value) -> Option<FootCall> {
        Some(match v["call"].as_str()? {
            "shot" => FootCall::Shot {
                weapon: s(v, "weapon"),
                place: match v["place"].as_str() {
                    Some("town") => Place::Town,
                    Some("deck") => Place::Deck,
                    _ => Place::Open,
                },
            },
            "impact" => FootCall::Impact {
                material: s(v, "material"),
                dist: f(v, "dist"),
                pan: f(v, "pan"),
                result: s(v, "result"),
            },
            "explosion" => FootCall::Explosion { dist: f(v, "dist"), pan: f(v, "pan"), size: f(v, "size") },
            "crack" => FootCall::Crack { miss: f(v, "miss") },
            "mech" => FootCall::Mech { name: s(v, "name"), weapon: s(v, "weapon") },
            "footstep" => FootCall::Footstep {
                surface: s(v, "surface"),
                gait: s(v, "gait"),
                load: f(v, "load"),
                stance: s(v, "stance"),
            },
            "rung" => FootCall::Rung,
            "swim" => FootCall::Swim { strong: f(v, "strong") },
            "aid" => FootCall::Aid { kind: s(v, "kind") },
            "gasp" => FootCall::Gasp,
            "sfx.thump" => FootCall::Thump { v: f(v, "v") },
            "sfx.boom" => FootCall::Boom { big: f(v, "big") },
            "sfx.hit" => FootCall::Hit,
            "body" => FootCall::Body(BodyIn {
                phase: f(v, "phase"),
                depth: f(v, "depth"),
                rate: f(v, "rate"),
                held: v["held"] == true,
                hr: f(v, "hr"),
            }),
            "quiet" => FootCall::Quiet,
            _ => return None,
        })
    }
}

/// What the host knows of the man this frame, for the binding.
#[derive(Clone, Copy, Debug)]
pub struct FootFacts {
    /// `S.eye`: distances are measured from it
    pub eye: [f64; 3],
    /// the listener's right (the camera's): the native pan ([0, 0, 0] or the JS's sound: every pan 0)
    pub right: [f64; 3],
    /// the native departures (weight, pan) on
    pub native: bool,
    /// marine.js `floorSurface`'s inputs: `W.plat` truthy, `W.onGround`, `W.y`, `ctx.terrainH(W.x, W.z)`
    pub plat: bool,
    pub on_ground: bool,
    pub y: f64,
    pub terrain_h: f64,
    /// where he stands, for his shots' weight layer
    pub place: Place,
    /// native: the road under him (`Solid::surface`: `"road"` or `"dirt"`), `None` off the roads
    pub road: Option<&'static str>,
}

impl Default for FootFacts {
    fn default() -> Self {
        FootFacts {
            eye: [0.0; 3],
            right: [0.0; 3],
            native: false,
            plat: false,
            on_ground: true,
            y: 0.0,
            terrain_h: 0.0,
            place: Place::Open,
            road: None,
        }
    }
}

impl FootFacts {
    /// marine.js `floorSurface(s)`: a ship's deck rings (steel); a floor above the ground that is not a ship (a
    /// house, a porch, stairs) is boards (wood); else the ground host's surface.
    pub fn floor_surface<'a>(&self, s: &'a str) -> &'a str {
        if self.plat || s == "metal" {
            return "metal";
        }
        if self.on_ground && self.y > 0.3 && self.y > self.terrain_h + 0.2 {
            return "wood";
        }
        s
    }

    /// The footstep's surface: [`FootFacts::floor_surface`]; natively, on the ground (not her deck, not a raised floor,
    /// not in water) a road's own surface.
    pub fn step_surface<'a>(&self, s: &'a str) -> &'a str {
        let f = self.floor_surface(s);
        if !self.native || f == "metal" || f == "wood" || f == "water" {
            return f;
        }
        match self.road {
            Some("road") => "concrete",
            Some("dirt") => "dirt",
            _ => f,
        }
    }

    /// `Math.hypot(x - S.eye.x, y - S.eye.y, z - S.eye.z)`
    pub fn dist(&self, p: [f64; 3]) -> f64 {
        m::hypot3(p[0] - self.eye[0], p[1] - self.eye[1], p[2] - self.eye[2])
    }

    /// The pan of a sound at `p` (native: its direction on the listener's right; the JS: 0).
    pub fn pan(&self, p: [f64; 3]) -> f64 {
        if !self.native {
            return 0.0;
        }
        let d = [p[0] - self.eye[0], p[1] - self.eye[1], p[2] - self.eye[2]];
        let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if !(n > 0.5) {
            return 0.0;
        }
        let k = (d[0] * self.right[0] + d[1] * self.right[1] + d[2] * self.right[2]) / n;
        if k.is_finite() { k.clamp(-1.0, 1.0) } else { 0.0 }
    }
}

fn xyz(e: &Value) -> [f64; 3] {
    [f(e, "x"), f(e, "y"), f(e, "z")]
}

/// One frame's events, in marine.js's order: `for (const e of evs) handle(e)`, then `for (const e of MS.medEvents)
/// medEvent(e)`. Events with no sound in the source (text, effects, the voice engine) add nothing.
pub fn bind(events: &[Value], med: &[Value], ff: &FootFacts, out: &mut Vec<FootCall>) {
    for e in events {
        bind_event(e, ff, out);
    }
    for e in med {
        // medEvent: `if (e.type === 'treatStart') A()?.aid(e.action)`
        if e["type"] == "treatStart" {
            let kind = e["action"].as_str().unwrap_or("dress");
            out.push(FootCall::Aid { kind: kind.to_string() });
        }
    }
}

/// marine.js `handle(e)`'s sound calls for one event.
pub fn bind_event(e: &Value, ff: &FootFacts, out: &mut Vec<FootCall>) {
    match e["e"].as_str().unwrap_or("") {
        "shot" => out.push(FootCall::Shot { weapon: s(e, "weapon"), place: ff.place }),
        "impact" => {
            // (`e.material === 'soil' ? 'soil' : e.material`: the material unchanged; undefined: the dull thud)
            let p = xyz(e);
            let result = e["result"].as_str().unwrap_or("stop").to_string();
            out.push(FootCall::Impact { material: s(e, "material"), dist: ff.dist(p), pan: ff.pan(p), result });
        }
        "hit" => {
            let pt = &e["hit"]["point"];
            let p = [0, 1, 2].map(|i| pt[i].as_f64().unwrap_or(f64::NAN));
            out.push(FootCall::Impact {
                material: "flesh".into(),
                dist: ff.dist(p),
                pan: ff.pan(p),
                result: "stop".into(),
            });
        }
        "explode" => {
            let p = xyz(e);
            let dud = match &e["info"]["dud"] {
                Value::Bool(b) => *b,
                Value::Null => false,
                Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
                _ => true,
            };
            out.push(FootCall::Explosion { dist: ff.dist(p), pan: ff.pan(p), size: if dud { 0.2 } else { 1.0 } });
        }
        // `crack(e.miss)`: undefined takes the default 3 m
        "crack" => out.push(FootCall::Crack { miss: e["miss"].as_f64().unwrap_or(CRACK_MISS) }),
        // (the dropped magazine's pile is the world's; then `mech('drop')`, weapon by default)
        "drop" => out.push(FootCall::Mech { name: "drop".into(), weapon: "M16A1".into() }),
        "swap" => out.push(FootCall::Mech { name: "chargeFwd".into(), weapon: "M1911A1".into() }),
        "body" => {
            let b = &e["ev"];
            match b["e"].as_str().unwrap_or("") {
                "footstep" => {
                    let raw = b["surface"].as_str().unwrap_or("");
                    let mut surface = ff.step_surface(raw);
                    if surface.is_empty() {
                        surface = "grass"; // footstep(surface = 'grass')
                    }
                    out.push(FootCall::Footstep {
                        surface: surface.to_string(),
                        gait: b["gait"].as_str().unwrap_or("walk").to_string(),
                        load: b["load"].as_f64().unwrap_or(DEFAULT_LOAD),
                        stance: b["stance"].as_str().unwrap_or("stand").to_string(),
                    });
                }
                "stance" => out.push(FootCall::Mech { name: "stance".into(), weapon: "M16A1".into() }),
                "breath" if b["hold"] != true && b["gasp"] == true => out.push(FootCall::Gasp),
                "bipod" => out.push(FootCall::Mech { name: "bipod".into(), weapon: "M16A1".into() }),
                _ => {}
            }
        }
        "walker" => {
            let w = &e["ev"];
            match w["e"].as_str().unwrap_or("") {
                "splash" => out.push(FootCall::Thump { v: 0.25 }),
                "land" if f(w, "v") > 3.0 => out.push(FootCall::Thump { v: m::min(0.5, f(w, "v") * 0.04) }),
                "rung" => {
                    out.push(FootCall::Footstep {
                        surface: "metal".into(),
                        gait: "walk".into(),
                        load: 10.0,
                        stance: "stand".into(),
                    });
                    out.push(FootCall::Rung);
                }
                _ => {}
            }
        }
        "wpn" => {
            if let Some(mech) = e["ev"]["e"].as_str().and_then(mech_of) {
                // `mech(m, wk)`: an undefined weapon is the default M16A1
                let wk = e["weapon"].as_str().filter(|w| !w.is_empty()).unwrap_or("M16A1");
                out.push(FootCall::Mech { name: mech.into(), weapon: wk.into() });
            }
        }
        _ => {}
    }
}

/// What the input and the craft ask of the sound through `FootServices::effect`: `infantry.swim` (the stroke,
/// `MarineInput::prepare_frame`), audio.js's `sfx.thump` / `sfx.boom` / `sfx.hit`. Returns false for any other name
/// (not a sound of the man on foot, or not one this binding plays: the report counts them).
pub fn bind_effect(name: &str, args: &Value, out: &mut Vec<FootCall>) -> bool {
    let a0 = args[0].as_f64();
    match name {
        "infantry.swim" => out.push(FootCall::Swim { strong: a0.unwrap_or(1.0) }),
        "sfx.thump" => out.push(FootCall::Thump { v: a0.unwrap_or(0.5) }),
        "sfx.boom" => out.push(FootCall::Boom { big: a0.unwrap_or(f64::NAN) }),
        "sfx.hit" => out.push(FootCall::Hit),
        _ => return false,
    }
    true
}

/// The breath and the heart as they were heard (the report's).
#[derive(Clone, Copy, Debug, Default)]
pub struct BodyTally {
    /// `body` calls (rendered frames on foot)
    pub frames: u64,
    /// frames in which the breath was set audible (`max(0, depth - 0.35) > 0`, not held, the phase off zero)
    pub audible: u64,
    pub depth_max: f64,
    pub rate_max: f64,
    pub hr_max: f64,
    /// heartbeats played (two thumps each)
    pub beats: u64,
}

/// What was played (the report's proof).
#[derive(Clone, Debug, Default)]
pub struct Tally {
    /// each call by its name and what it was (`shot M16A1`, `impact soil`, `footstep concrete walk stand`, ...)
    pub calls: BTreeMap<String, u64>,
    /// every `mech` in order (the first 400)
    pub mech: Vec<String>,
    pub body: BodyTally,
    /// weight layers played (natively): reports, blasts
    pub weight: [u64; 2],
}

/// See the module's notes.
pub struct OnFoot {
    pub inf: InfantryAudio,
    pub tally: Tally,
}

impl OnFoot {
    /// marine.js `A()`: `new InfantryAudio(ctx, sfx.master); init()` once, kept across frames and lives.
    pub fn new(c: &mut AudioCtx, master: Option<Node>) -> OnFoot {
        let mut inf = InfantryAudio::new(master);
        inf.init(c);
        OnFoot { inf, tally: Tally::default() }
    }

    fn count(&mut self, key: String) {
        *self.tally.calls.entry(key).or_insert(0) += 1;
    }

    /// One call. `weight`: the native layers (`None`: the JS's sound).
    pub fn play(&mut self, sfx: &mut Sfx, weight: Option<&mut Weight>, call: &FootCall) {
        let key = match call {
            FootCall::Shot { weapon, place } => format!("shot {weapon} {}", place_name(*place)),
            FootCall::Impact { material, result, .. } => format!("impact {material} {result}"),
            FootCall::Mech { name, weapon } => format!("mech {name} {weapon}"),
            FootCall::Footstep { surface, gait, stance, .. } => format!("footstep {surface} {gait} {stance}"),
            FootCall::Aid { kind } => format!("aid {kind}"),
            FootCall::Body(_) => String::new(),
            c => c.name().to_string(),
        };
        if !key.is_empty() {
            self.count(key);
        }
        match call {
            FootCall::Thump { v } => {
                sfx.thump(*v);
                return;
            }
            FootCall::Boom { big } => {
                sfx.boom(*big);
                return;
            }
            FootCall::Hit => {
                sfx.hit();
                return;
            }
            _ => {}
        }
        let Some(c) = sfx.ctx.as_mut() else { return };
        let a = &mut self.inf;
        match call {
            FootCall::Shot { weapon, place } => {
                a.shot(c, &ShotIn { weapon, dist: 0.0, pan: 0.0, crack: None, echo: true });
                if let Some(w) = weight {
                    let wk = if weapon.is_empty() { "M16A1" } else { weapon.as_str() };
                    w.report(c, wk, 0.0, 0.0, *place);
                    self.tally.weight[0] += 1;
                }
            }
            FootCall::Impact { material, dist, pan, result } => a.impact(c, material, *dist, *pan, result),
            FootCall::Explosion { dist, pan, size } => {
                a.explosion(c, *dist, *pan, *size);
                if let Some(w) = weight {
                    w.blast(c, *dist, *size, *pan);
                    self.tally.weight[1] += 1;
                }
            }
            FootCall::Crack { miss } => a.crack(c, *miss, 0.0),
            FootCall::Mech { name, weapon } => {
                a.mech(c, name, weapon);
                if self.tally.mech.len() < 400 {
                    self.tally.mech.push(name.clone());
                }
            }
            FootCall::Footstep { surface, gait, load, stance } => a.footstep(c, surface, gait, *load, stance),
            FootCall::Rung => a.rung(c),
            FootCall::Swim { strong } => a.swim(c, *strong),
            FootCall::Aid { kind } => a.aid(c, kind),
            FootCall::Gasp => a.gasp(c),
            FootCall::Body(b) => {
                let before = a.last_heart;
                a.body(c, b);
                let t = &mut self.tally.body;
                t.frames += 1;
                if !b.held && b.depth > 0.35 && m::sin(b.phase) != 0.0 {
                    t.audible += 1;
                }
                t.depth_max = t.depth_max.max(b.depth);
                t.rate_max = t.rate_max.max(b.rate);
                t.hr_max = t.hr_max.max(b.hr);
                if a.last_heart != before {
                    t.beats += 1;
                }
            }
            FootCall::Quiet => {
                a.body(c, &BodyIn { phase: 0.0, depth: 0.0, rate: 0.0, held: true, hr: 0.0 });
            }
            FootCall::Thump { .. } | FootCall::Boom { .. } | FootCall::Hit => {}
        }
    }

    /// The report's lines: every call by kind, the mechanics in order, the breath.
    pub fn summary(&self) -> String {
        let t = &self.tally;
        let total =
            |p: &str| t.calls.iter().filter(|(k, _)| k.split(' ').next() == Some(p)).map(|(_, v)| v).sum::<u64>();
        let mut s = String::from("sound: on foot (InfantryAudio on the master, built once):");
        for name in [
            "shot",
            "impact",
            "crack",
            "explosion",
            "mech",
            "footstep",
            "rung",
            "swim",
            "aid",
            "gasp",
            "sfx.thump",
            "sfx.boom",
            "sfx.hit",
            "quiet",
        ] {
            s.push_str(&format!(" {name} {}", total(name)));
            s.push(if name == "quiet" { '\n' } else { ',' });
        }
        s.push_str("sound: on foot, each:");
        for (k, v) in &t.calls {
            s.push_str(&format!(" [{k}] {v};"));
        }
        s.push('\n');
        s.push_str(&format!("sound: on foot, the mechanics in order: {}\n", t.mech.join(", ")));
        let b = &t.body;
        s.push_str(&format!(
            "sound: on foot, the body: {} frames, breath audible in {} (depth max {:.2}, rate max {:.1} a minute), heart rate max {:.0}, heartbeats {}; weight layers: reports {}, blasts {}\n",
            b.frames, b.audible, b.depth_max, b.rate_max, b.hr_max, b.beats, t.weight[0], t.weight[1]
        ));
        s
    }
}

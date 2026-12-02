//! A whole step of the war against the JS: native/golden/war/update.json (tools/golden/war/update.mjs). Each case is
//! war.js's W.update called ONCE in a real headless war from the war's recorded state (every unit's war record, the
//! islands with their structures' looks, the rounds, the stores, the tech trees, the air defence's whole state). The
//! port computes its own parts (update.rs, tick.rs, war.rs, islands.rs, think.rs, orders.rs, the defence); the other
//! domains answer from the TAPE in the JS's order: each call must come with the JS's arguments and at the JS's dice
//! cursor; the war's state it reads must be the JS's then (the parts of the war the call changed are compared before
//! it and set to the JS's after it); every die the port draws itself is the JS's next die.
#![recursion_limit = "512"]
/// (eighth pass) ngc-air's loaders of the air war's state (airwar.mjs's snapshots) for the war's `AirState`.
mod airkit;
mod common;
/// ngc-naval's golden loaders (`sea_of`, `naval_of`: the exporters' `seaDump` / `shipSer` into the naval port's types).
#[path = "../../ngc-naval/tests/common/mod.rs"]
mod naval;
/// (eighth pass) ngc-air's loaders of the rotary module's state (rotaryhost.mjs's `unitSnap` into the port's
/// `UnitRec` / `RotUnit`, and back for the comparison).
#[allow(unused_imports)]
#[path = "../../ngc-air/tests/rothost/mod.rs"]
mod rothost;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;

use ngc_air::rotary::embark::{CrewMember, StickPt};
use ngc_air::rotary::host::{CrewRec, Kind, Landed, Pose, Rotary, ShipAtt, SquadId, SquadRec, Squads};
use ngc_air::rotary::transportai::Target as LzTarget;
use ngc_war::awwar::{self, AirEvent, AirState, AwHooks};
use ngc_war::rotwar::{self, RotEvent, RotHooks};

use common::Acc;
use common::defstate::{cm_of, compare as def_compare, def_unit_of, defence_of};
use common::groundsim::{
    T, THost, Tape, drop_taped_care, drop_taped_full, load as gs_load, state_json as gs_json, strip_log,
};
use common::gwwar::{CStick, WStick, figs_of, ground_json, load_ground};
use common::jsoncmp::{cmp, n};
use common::warstate::{player, proj_of, unit_of, war_of};
use ngc_core::dice::Dice;
use ngc_core::three::Vector3;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_naval::deckops::{DeckAircraft, DeckHooks, DeckOps, Entry, Launch, Obstacle, State, Tow};
use ngc_naval::navy::{NavalShip, Navy, NavyHost};
use ngc_war::SimZone;
use ngc_war::groundwar::groundsim::{GroundSim, GsIsland, RichOpt};
use ngc_war::groundwar::groundwar::Stick;
use ngc_war::groundwar::groundwar::{GroundWar, GwTransport, Lz, gw_t};
use ngc_war::groundwar::onwar::{OnWar, gw_call};
use ngc_war::islands::IslandHooks;
use ngc_war::squad::{Fig, FigSt, Squad, SquadPool};
use ngc_war::tick::TickHooks;
use ngc_war::update::{DeckObstacle, RedPlans, UpdateHooks};
use ngc_war::war::{Island, Player, Target, Unit, War};
use serde_json::json;

fn a3(p: Vector3) -> Value {
    json!([p.x, p.y, p.z])
}
fn tgt_json(t: Target) -> Value {
    match t {
        Target::None => Value::Null,
        Target::Player => json!({ "player": true }),
        Target::Island(i) => json!({ "isl": i }),
        Target::Struct(i, k) => json!({ "isl": i, "struct": k }),
        Target::Unit(id) => json!({ "unit": id }),
    }
}
fn on(x: Option<f64>) -> Value {
    x.map_or(Value::Null, n)
}

// ---------------------------------------------------------------- the port's state in the exporter's shape
fn unit_json(u: &Unit) -> Value {
    let sky = u.sky.as_ref().map(|s| {
        json!({ "refit": s.refit, "up": s.up, "deploy": s.deploy, "spin": s.spin, "tel": s.tel, "helmIn": s.helm_in,
            "lift": s.lift, "telV": s.tel_v, "helmV": s.helm_v, "liftV": s.lift_v, "yawRate": s.yaw_rate, "vy": s.vy,
            "pitch": s.pitch, "roll": s.roll, "manual": s.manual, "hold": s.hold, "scrapeT": s.scrape_t,
            "lastV": on(s.last_v), "washT": on(s.wash_t), "falling": s.falling, "fallen": s.fallen })
    });
    let d = u.dims;
    json!({
        "id": u.id, "type": u.ty, "side": u.side, "p": a3(u.p), "v": a3(u.v), "r": n(u.r), "hp": n(u.hp), "hpMax": n(u.hp_max),
        "dead": u.dead, "dying": u.dying, "gone": u.gone, "landed": u.landed, "target": tgt_json(u.target), "capTime": on(u.cap_time),
        "dims": d, "sinking": on(u.sinking), "lastHit": on(u.last_hit), "noHit": u.no_hit, "ext": u.ext, "ground": u.ground,
        "yaw": n(u.yaw), "decoys": on(u.decoys), "flares": on(u.flares), "cargo": on(u.cargo),
        "path": if d { json!(u.path) } else { Value::Null }, "from": u.from, "home": u.home, "raid": tgt_json(u.raid),
        "phase": on(u.phase), "plan": on(u.plan), "repath": on(u.repath), "goal": u.goal, "reinforce": u.reinforce,
        "rot": u.rot, "flown": u.flown, "stowed": u.stowed, "kind": u.kind, "ph": n(u.ph), "cd": n(u.cd), "state": u.state,
        "retarget": on(u.retarget),
        "dimsL": if d { json!(u.dims_l) } else { Value::Null }, "dimsW": if d { json!(u.dims_w) } else { Value::Null },
        "dimsDeck": if d { json!(u.dims_deck) } else { Value::Null }, "tower": u.tower, "sky": sky,
        "pose": u.pose.map(|(p, q)| json!({ "p": a3(p), "q": [q.x, q.y, q.z, q.w] })),
        "turrets": if u.turrets.is_empty() { Value::Null } else {
            json!(u.turrets.iter().map(|t| json!({ "cd": t.cd, "z": t.z, "ry": t.ry })).collect::<Vec<_>>()) },
        "guns": if d { json!(u.guns.iter().map(|g| json!({ "pos": a3(g.pos), "hp": g.hp, "max": g.max, "dead": g.dead,
            "rebuild": n(g.rebuild), "def": g.def.is_some(), "cd": n(g.cd), "range": n(g.range) })).collect::<Vec<_>>()) } else { Value::Null },
    })
}
/// The JS's unit record as the port can hold it (what the port does not model for that kind of unit set aside).
fn norm_unit(mut v: Value, got: &Value) -> Value {
    if !v["dims"].as_bool().unwrap_or(false) {
        v["path"] = Value::Null;
    }
    if v["v"].is_null() {
        v["v"] = got["v"].clone();
    }
    if !v["home"].is_array() {
        v["home"] = Value::Null;
    }
    if let Some(gs) = v["guns"].as_array_mut() {
        for g in gs {
            g["def"] = json!(!g["def"].is_null());
            // (the mount on the hull: what the test places the gun from)
            if let Some(o) = g.as_object_mut() {
                o.remove("lp");
                o.remove("onHull");
            }
        }
    }
    v
}
fn island_json(i: &Island) -> Value {
    json!({
        "name": i.name, "kind": i.kind, "owner": i.owner, "owner0": i.owner0, "cave": i.cave, "x": i.x, "z": i.z, "r": i.r,
        "pad": { "x": i.pad.x, "z": i.pad.z, "h": i.pad.h, "r": i.pad.r },
        "cap": i.cap.map(|c| json!({ "side": c.side, "t": c.t })), "capBlocked": on(i.cap_blocked), "seen": i.seen,
        "lastHit": n(i.last_hit), "lostT": on(i.lost_t), "lostSK": on(i.lost_sk), "stock": i.stock, "yard": i.yard,
        "structs": i.structs.iter().map(|s| json!({ "kind": s.kind, "side": s.side, "x": s.x, "y": s.y, "z": s.z, "hp": s.hp,
            "max": s.max, "dead": s.dead, "r": s.r, "h": s.h, "rebuild": s.rebuild, "building": s.building, "sam": s.sam,
            "setState": s.set_state, "rubble": s.rubble, "def": s.def.is_some(), "cd": n(s.cd),
            "look": s.look.map(|l| json!({ "style": if l.rw { "rw" } else { "human" },
                "cond": COND[l.cond as usize], "grow": l.grow, "hadRW": l.had_rw, "side": l.side })),
        })).collect::<Vec<_>>(),
    })
}
const COND: [&str; 3] = ["intact", "damaged", "destroyed"];
fn norm_island(mut v: Value) -> Value {
    if let Some(ss) = v["structs"].as_array_mut() {
        for s in ss {
            s["def"] = json!(!s["def"].is_null());
        }
    }
    v
}
fn proj_json(b: &ngc_war::war::Proj) -> Value {
    json!({ "kind": b.kind, "side": b.side, "p": a3(b.p), "v": a3(b.v), "life": b.life, "tgt": b.tgt.map(tgt_json),
        "age": n(b.age), "spd": n(b.spd), "dc": on(b.dc), "boom": b.boom, "gwHit": b.gw_hit, "gw": b.gw })
}
fn glob_json(w: &War, want_t: Option<f64>) -> Value {
    json!({ "time": w.time, "econT": w.econ_t, "thinkT": w.think_t, "raidT": w.raid_t, "transT": w.trans_t,
        "freightT": w.freight_t, "over": w.over.as_ref().map(|(r, y)| json!({ "result": r, "why": y })),
        "researchHold": w.research_hold, "carrier": w.carrier, "enemyCarrier": w.enemy_carrier,
        "battleship": w.battleship, "deckWantT": on(want_t) })
}
fn tech_json(w: &War) -> Value {
    json!(
        [1usize, 2]
            .iter()
            .map(|&s| w.tech[s].as_ref().map(|t| {
                let sn = t.snapshot();
                json!({ "mode": sn.mode.name(), "done": sn.done, "clock": sn.clock,
            "current": sn.current.map(|(id, t, time)| json!({ "id": id, "t": t, "time": time })) })
            }))
            .collect::<Vec<_>>()
    )
}

/// The trees' done sets compared as sets (the port keeps them sorted, the JS in the order they were done).
fn sorted_done(mut v: Value) -> Value {
    if let Some(a) = v.as_array_mut() {
        for t in a {
            if let Some(d) = t["done"].as_array_mut() {
                d.sort_by(|x, y| x.as_str().cmp(&y.as_str()));
            }
        }
    }
    v
}

/// One recorded unit, with what the war's update reads beyond the older goldens' loader.
fn unit_from(v: &Value) -> Unit {
    let mut u = unit_of(v);
    if v["yaw"].is_null() {
        u.yaw = f64::NAN;
    }
    if v["v"].is_null() {
        u.v = Vector3::default();
    }
    u
}
fn island_from(v: &Value) -> Island {
    let w = war_of(
        &json!({ "time": 0, "econT": 0, "thinkT": 0, "raidT": 0, "transT": null, "freightT": null, "over": null,
        "P": { "mat": 0, "fuel": 0 }, "E": { "mat": 0, "fuel": 0, "bship": 0 }, "researchHold": [0, 0, 0],
        "doctrine": [null, null, null], "tech": [null, null], "policy": [null, null], "islands": [v], "units": [] }),
    );
    w.islands.into_iter().next().unwrap()
}

// ---------------------------------------------------------------- the dice and the tape
struct Replay {
    v: Rc<Vec<f64>>,
    i: Rc<Cell<usize>>,
}
impl Dice for Replay {
    fn random(&mut self) -> f64 {
        let k = self.i.get();
        let x = *self.v.get(k).unwrap_or_else(|| panic!("a die past the {} the JS drew", self.v.len()));
        self.i.set(k + 1);
        x
    }
}

struct H<'a> {
    zone: &'a RefCell<SimZone>,
    tape: &'a [Value],
    k: usize,
    bad: Vec<String>,
    name: String,
    cur: Rc<Cell<usize>>,
    want_t: Option<f64>,
    /// (the port's value, the JS's, where) of what a taped call found when it was made
    pre: Vec<(Value, Value, String)>,
    marks: Vec<(String, usize, usize)>,
    calls: BTreeMap<String, usize>,
    /// the naval port: the ships' phase, the decks (None while the ships sail)
    navy: Option<Navy>,
    /// each ship's gun mounts on the hull (local position; whether the mount is the hull mesh's child)
    gun_lp: BTreeMap<u64, Vec<(Vector3, bool)>>,
    /// the ships' phase in progress: the war's feed inside it is not on the tape (the JS records only the top level)
    quiet: bool,
    /// deck queries answered by the naval port (and compared with the JS's)
    decks: usize,
    // ---- (seventh pass) the ground war: the port's own (groundsim, groundwar, casevac), loaded from the step's state
    gw: Option<GroundWar>,
    /// the Marines' domain's tape of the ground war call being made (and the landings' sticks)
    mt: T,
    pl: Player,
    /// the ids the JS gave the squad proxies the call makes (`W.units.push(P)`), in order
    new_ids: Vec<u64>,
    /// the rotary module's transports (the exporter's `trans`: their LZ and hot check as the step goes)
    trans: Vec<Value>,
    /// a nested `hotLZ`'s `chooseLZ` answers (the rotary module's own LZ choice, recorded inside it)
    nest_lz: Option<Vec<Value>>,
    /// ground war calls answered by the port, by name; the Marines' tape entries they replayed
    gw_calls: BTreeMap<String, usize>,
    mt_n: usize,
    /// the Marine AI's calls answered by the infantry port and checked (ninth pass)
    mt_ai: usize,
    /// field care's steps on the infantry port checked / replayed from the tape (ninth pass)
    mt_care: usize,
    mt_care_rep: usize,
    /// (seventh pass) deck updates made by ngc-naval's DeckOps, the queue entries they moved
    decks_ops: usize,
    deck_entries: usize,
    // ---- (eighth pass) the rotary module: ngc-air's `Rotary`, loaded from the step's state
    rot: Option<Rotary>,
    /// the ground war's `u.hotChecked` on the rotary module's transports
    hot: BTreeMap<u64, usize>,
    /// the tape of the rotary call being made (the people's squads, the deck crew, the models; the war's calls checked)
    rt: RefCell<Rt>,
    /// the ground war's entry points the JS's rotary call made inside it, made by the port as it reaches them
    gin: VecDeque<Value>,
    in_rot: bool,
    /// the war's queries answered by the ports directly (inside another domain's call: not on the tape)
    direct: usize,
    rot_calls: BTreeMap<String, usize>,
    // ---- (eighth pass) the air war: ngc-air's `AirWar`, loaded from the step's state
    air: Option<AirState>,
    /// the tape of the air war call being made (the models' builds, the sea lanes, the deck crew; the war's calls checked)
    at: RefCell<Rt>,
    /// the ids the JS gave the units the air war makes in the call, in order
    air_new: Vec<u64>,
    /// `W.proj` indices of the air-to-air rounds at the step's start and their ids
    aam: Vec<(usize, u64)>,
    /// the ids of the units waiting in AW.pending after the step
    pending_after: Vec<u64>,
    /// the sea lanes answered by ngc-world's nav
    sea_n: usize,
    // ---- (ninth pass) the people's squads on squad.rs (loaded from the step's state), the calls on them being checked
    people: Option<Rc<RefCell<SquadPool>>>,
    sq_open: RefCell<Vec<(Value, u64, usize, String)>>,
    sq_n: Cell<usize>,
    /// inside a ground war call: its ground queries (a stick's `groundY`) are not on the main tape
    in_gw: bool,
}

/// (eighth pass) The tape of one rotary call: `[name, args, answer, dice drawn inside]`.
#[derive(Default)]
struct Rt {
    e: Vec<Value>,
    pos: usize,
    at: String,
    bad: Vec<String>,
    /// entries answered from the tape (the other domains) and checked (the war's calls the port makes itself)
    replayed: usize,
    checked: usize,
}
/// The rotary tape's entries the port answers from the tape (the people, the deck crew, the models).
fn rt_taped(name: &str) -> bool {
    name.starts_with("q.") || name == "squad" || name.starts_with("crew.") || name == "model"
}

/// The ships' host for the naval port inside the step: the zone's ground, the war's checkShip.
struct NavalHost<'a, 'b> {
    h: &'a mut H<'b>,
}
impl NavyHost for NavalHost<'_, '_> {
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        self.h.zone.borrow_mut().terrain_h(x, z)
    }
    fn check_ship(&mut self, w: &mut War, id: u64, d: &mut dyn Dice) {
        w.check_ship(id, self.h, d);
    }
}

/// The naval half as the exporter's `shipSer` has it (what the port keeps of it).
fn naval_json(s: &NavalShip) -> Value {
    let lifts = s.parts.albatross_ref().map(|a| {
        json!(a.lifts.iter().map(|l| json!({ "y": l.y, "target": l.target, "moving": l.moving })).collect::<Vec<_>>())
    });
    let dmg = s.dmg.as_ref().map(|n| {
        json!({ "plants": n.plants, "steering": n.steering, "jamDir": n.jam_dir, "sunk": n.sunk,
        "speedK": n.speed_k, "steerK": n.steer_k, "jam": n.jam, "list": n.list, "trim": n.trim, "settle": n.settle })
    });
    let m = &s.mo;
    json!({ "w": s.w, "speed": s.speed, "max": s.max, "wakeT": s.wake_t, "launchT": s.launch_t,
        "att": { "heave": s.att.heave, "pitch": s.att.pitch, "roll": s.att.roll, "vHeave": s.att.v_heave, "vPitch": s.att.v_pitch, "vRoll": s.att.v_roll },
        "frameP": s.frame_p.map(a3), "mo": { "heave": m.heave, "pitch": m.pitch, "roll": m.roll, "vHeave": m.v_heave, "vPitch": m.v_pitch,
        "vRoll": m.v_roll, "heel": m.heel, "trim": m.trim, "t": m.t, "ph": m.ph }, "lifts": lifts.unwrap_or(Value::Null), "dmg": dmg })
}
fn naval_want(v: &Value) -> Value {
    let mut o = json!({});
    for k in ["w", "speed", "max", "wakeT", "launchT", "att", "frameP", "mo", "lifts"] {
        o[k] = v[k].clone();
    }
    o["dmg"] = if v["dmg"].is_null() {
        Value::Null
    } else {
        let d = &v["dmg"];
        json!({ "plants": d["plants"], "steering": d["steering"], "jamDir": d["jamDir"], "sunk": d["sunk"], "speedK": d["speedK"],
            "steerK": d["steerK"], "jam": d["jam"], "list": d["list"], "trim": d["trim"], "settle": d["settle"] })
    };
    o
}

/// Arguments equal: numbers within Tol::DEFAULT.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            x == y || (x - y).abs() <= 1e-12 || (x - y).abs() <= 1e-9 * x.abs().max(y.abs())
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q)))
        }
        (Value::Bool(x), Value::Number(y)) | (Value::Number(y), Value::Bool(x)) => {
            (*x as u8 as f64) == y.as_f64().unwrap()
        }
        _ => a == b,
    }
}

impl H<'_> {
    /// `placeShip`: each ship's mesh pose from the naval port, its gun mounts' world places on it.
    fn pose_ships(&self, w: &mut War) {
        let navy = self.navy.as_ref().unwrap();
        for u in w.units.iter_mut().filter(|u| u.dims) {
            let Some(s) = navy.ship(u.id) else { continue };
            let (p, e) = s.pose(u);
            let q = ngc_core::three::Quaternion::from_euler(e);
            u.pose = Some((p, q));
            if let Some(lp) = self.gun_lp.get(&u.id) {
                for (g, (l, on_hull)) in u.guns.iter_mut().zip(lp) {
                    if *on_hull {
                        g.pos = l.apply_quaternion(q).add(p);
                    }
                }
            }
        }
    }
    fn next(&mut self, f: &str, args: Value) -> Value {
        *self.calls.entry(f.to_string()).or_default() += 1;
        let Some(e) = self.tape.get(self.k).cloned() else {
            self.bad.push(format!("{}: {f}{args} past the tape's end", self.name));
            return Value::Null;
        };
        self.k += 1;
        if e["f"] != f || !same(&e["a"], &args) {
            self.bad.push(format!(
                "{}: tape #{}: the port called {f}{args}, the JS {}{}",
                self.name,
                self.k - 1,
                e["f"],
                e["a"]
            ));
        }
        e
    }
    /// A taped call's dice: it starts at the JS's cursor and leaves it where the JS's call did.
    fn skip(&mut self, e: &Value) {
        if e["dice"].is_null() {
            return;
        }
        let (a, b) = (e["dice"][0].as_u64().unwrap() as usize, e["dice"][1].as_u64().unwrap() as usize);
        if self.cur.get() != a {
            self.bad.push(format!("{}: {} at die {} (the JS at {a})", self.name, e["f"], self.cur.get()));
        }
        self.cur.set(b);
    }
    /// What the call found of the war (compared) and what it left (set).
    fn apply(&mut self, w: &mut War, e: &Value) {
        if e.is_null() {
            return;
        }
        let at = |k: &str| format!("{} before {}#{} {k}", self.name, e["f"].as_str().unwrap_or("?"), self.k - 1);
        let (pre, post) = (&e["pre"], &e["post"]);
        let Some(pre_o) = pre.as_object() else { return };
        // ---- found
        for (k, want) in pre_o {
            if want.is_null() {
                continue;
            }
            let got = if let Some(id) = k.strip_prefix('u').and_then(|s| s.parse::<u64>().ok()) {
                match w.unit(id) {
                    Some(u) => {
                        let g = unit_json(u);
                        let want = norm_unit(want.clone(), &g);
                        self.pre.push((g, want, at(k)));
                    }
                    None => self.bad.push(format!("{}: the port has no unit {id}", at(k))),
                }
                continue;
            } else if let Some(i) = k.strip_prefix('i').and_then(|s| s.parse::<usize>().ok()) {
                self.pre.push((island_json(&w.islands[i]), norm_island(want.clone()), at(k)));
                continue;
            } else if let Some(i) = k.strip_prefix('b').and_then(|s| s.parse::<usize>().ok()) {
                match w.proj.get(i) {
                    Some(b) => proj_json(b),
                    None => Value::Null,
                }
            } else {
                match k.as_str() {
                    "order" => json!(w.units.iter().map(|u| u.id).collect::<Vec<_>>()),
                    "P" => json!({ "mat": w.p.mat, "fuel": w.p.fuel }),
                    "E" => json!({ "mat": w.e.mat, "fuel": w.e.fuel, "bship": w.e.bship }),
                    "glob" => glob_json(w, self.want_t),
                    "projN" => json!(w.proj.len()),
                    "defs" => json!(want.as_array().map(|_| w.defence.units.len())),
                    "tech" => tech_json(w),
                    _ => continue, // (cm: compared with the defence at the end)
                }
            };
            let want = if k == "defs" { json!(want.as_array().map(|a| a.len())) } else { want.clone() };
            self.pre.push((got, want, at(k)));
        }
        // ---- left
        let post = post.as_object().unwrap();
        for (k, v) in post {
            if let Some(id) = k.strip_prefix('u').and_then(|s| s.parse::<u64>().ok()) {
                if v.is_null() {
                    continue;
                }
                let nu = unit_from(v);
                match w.units.iter_mut().find(|u| u.id == id) {
                    Some(u) => *u = nu,
                    None => w.units.push(nu),
                }
            }
        }
        if let Some(o) = post.get("order") {
            let ids: Vec<u64> = o.as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
            let mut old = std::mem::take(&mut w.units);
            for id in ids {
                match old.iter().position(|u| u.id == id) {
                    Some(p) => w.units.push(old.swap_remove(p)),
                    None => self.bad.push(format!("{}: unit {id} in the order but not known", at("order"))),
                }
            }
            // (a unit the call took out of the war: the host hands it to the war's ghosts)
            for u in old {
                w.ghosts.retain(|g| g.id != u.id);
                w.ghosts.push(u);
            }
        }
        for (k, v) in post {
            match k.as_str() {
                "P" => {
                    w.p.mat = v["mat"].as_f64().unwrap();
                    w.p.fuel = v["fuel"].as_f64().unwrap();
                }
                "E" => {
                    w.e.mat = v["mat"].as_f64().unwrap();
                    w.e.fuel = v["fuel"].as_f64().unwrap();
                    w.e.bship = v["bship"].as_f64().unwrap();
                }
                "glob" => {
                    w.econ_t = v["econT"].as_f64().unwrap();
                    w.think_t = v["thinkT"].as_f64().unwrap();
                    w.raid_t = v["raidT"].as_f64().unwrap();
                    w.trans_t = v["transT"].as_f64();
                    w.freight_t = v["freightT"].as_f64();
                    w.over = v["over"]
                        .as_object()
                        .map(|o| (o["result"].as_str().unwrap().into(), o["why"].as_str().unwrap().into()));
                    let rh = f64s(&v["researchHold"]);
                    w.research_hold = [rh[0], rh[1], rh[2]];
                    w.carrier = v["carrier"].as_u64();
                    w.enemy_carrier = v["enemyCarrier"].as_u64();
                    w.battleship = v["battleship"].as_u64();
                    self.want_t = v["deckWantT"].as_f64();
                }
                "projN" => {
                    let nn = v.as_u64().unwrap() as usize;
                    w.proj.resize(nn, Default::default());
                }
                "tech" => {
                    // (no call of another domain should research: noted if one does)
                    self.bad.push(format!("{}: a taped call changed the tech trees", at("tech")));
                }
                _ => {}
            }
        }
        for (k, v) in post {
            if let Some(i) = k.strip_prefix('b').and_then(|s| s.parse::<usize>().ok())
                && !v.is_null()
            {
                w.proj[i] = proj_of(v);
            }
            if let Some(i) = k.strip_prefix('i').and_then(|s| s.parse::<usize>().ok()) {
                let mut ni = island_from(v);
                for (sk, s) in ni.structs.iter_mut().enumerate() {
                    if let Some(old) = w.islands[i].structs.get(sk)
                        && old.def.is_some()
                        && s.def.is_some()
                    {
                        s.def = old.def; // (the port's own id for a unit it made)
                    }
                }
                w.islands[i] = ni;
            }
        }
        if let Some(ids) = post.get("defs") {
            let pre_ids: Vec<u64> = pre["defs"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
            let mut old: Vec<Option<ngc_war::defence::brain::DefUnit>> =
                std::mem::take(&mut w.defence.units).into_iter().map(Some).collect();
            for id in ids.as_array().unwrap().iter().map(|x| x.as_u64().unwrap()) {
                if let Some(j) = pre_ids.iter().position(|&p| p == id)
                    && let Some(u) = old.get_mut(j).and_then(|o| o.take())
                {
                    w.defence.units.push(u);
                    continue;
                }
                match e["newDefs"].as_array().and_then(|a| a.iter().find(|d| d["id"].as_u64() == Some(id))) {
                    Some(d) => w.defence.units.push(def_unit_of(d)),
                    None => self.bad.push(format!("{}: defence unit {id} not known", at("defs"))),
                }
            }
        }
        if let Some(c) = post.get("cm") {
            w.defence.cm = cm_of(c);
        }
        w.place_ship_guns();
        w.sync_defence();
    }
    fn taped(&mut self, w: &mut War, f: &str, args: Value) -> Value {
        let e = self.next(f, args);
        if e.is_null() {
            return e;
        }
        if self.cur.get() != e["dice"][0].as_u64().unwrap() as usize {
            self.bad.push(format!("{}: {f} at die {} (the JS at {})", self.name, self.cur.get(), e["dice"][0]));
        }
        self.apply(w, &e);
        self.skip(&e);
        self.replay_gin(w, &e);
        e
    }
    fn query(&mut self, f: &str, args: Value) -> Value {
        let e = self.next(f, args);
        self.skip(&e);
        e["r"].clone()
    }

    // ---- (seventh pass) the ground war's calls, answered by the port
    /// The dice cursor where the JS's call began.
    fn at_die(&mut self, e: &Value) {
        let a = e["dice"][0].as_u64().unwrap() as usize;
        if self.cur.get() != a {
            self.bad.push(format!("{}: {} at die {} (the JS at {a})", self.name, e["f"], self.cur.get()));
            self.cur.set(a);
        }
    }
    fn mt_begin(&mut self, e: &Value, at: String) {
        let mut t = self.mt.borrow_mut();
        t.e = e["mt"].as_array().cloned().unwrap_or_default();
        t.pos = 0;
        t.at = at;
        t.live = true;
    }
    fn mt_end(&mut self) {
        let mut t = self.mt.borrow_mut();
        if t.pos != t.e.len() {
            let next = t.e.get(t.pos).map(|e| e["f"].clone());
            self.bad.push(format!("{}: {} of {} Marines' tape entries used (next: {next:?})", t.at, t.pos, t.e.len()));
        }
        self.mt_n += t.e.len();
        self.mt_ai += t.ai;
        t.ai = 0;
        self.mt_care += t.care;
        self.mt_care_rep += t.care_replayed;
        t.care = 0;
        t.care_replayed = 0;
        t.n = 0;
        self.bad.append(&mut t.bad);
        t.live = false;
    }
    /// The ids the JS gave the units a call added to `W.units` (the squad proxies), in order.
    fn new_ids(w: &War, e: &Value) -> Vec<u64> {
        e["post"]["order"]
            .as_array()
            .map(|o| o.iter().filter_map(|x| x.as_u64()).filter(|id| w.unit(*id).is_none()).collect())
            .unwrap_or_default()
    }
    /// After a top-level call into the ground war made by the port: the JS's calls inside it all made (the feed, the sea
    /// lanes, the LZ choice, the ships' damage...), the dice left where the JS's call left them, the war as it left it.
    fn gw_after(&mut self, w: &War, e: &Value, k0: usize) {
        let inner = e["inner"].as_u64().unwrap_or(0) as usize;
        if self.k != k0 + 1 + inner {
            self.bad.push(format!(
                "{}: {}#{k0}: the port made {} of the JS's {inner} calls inside it ({:?})",
                self.name,
                e["f"],
                self.k as i64 - k0 as i64 - 1,
                self.tape[k0 + 1..(k0 + 1 + inner).min(self.tape.len())]
                    .iter()
                    .map(|x| format!("{}{}", x["f"], x["a"]))
                    .take(4)
                    .collect::<Vec<_>>()
            ));
            self.k = k0 + 1 + inner;
        }
        let b = e["dice"][1].as_u64().unwrap() as usize;
        if self.cur.get() != b {
            self.bad.push(format!(
                "{}: {}#{k0} left the dice at {} (the JS at {b})",
                self.name,
                e["f"],
                self.cur.get()
            ));
            self.cur.set(b);
        }
        let at = |k: &str| format!("{} after the port's {}#{k0} {k}", self.name, e["f"].as_str().unwrap_or("?"));
        let Some(post) = e["post"].as_object() else { return };
        for (k, want) in post {
            if let Some(id) = k.strip_prefix('u').and_then(|s| s.parse::<u64>().ok()) {
                match (w.unit(id), want.is_null()) {
                    (Some(u), false) => {
                        let g = unit_json(u);
                        let want = norm_unit(want.clone(), &g);
                        self.pre.push((g, want, at(k)));
                    }
                    (None, true) => {}
                    (u, _) => {
                        self.bad.push(format!("{}: the port's unit {:?}, the JS's {want}", at(k), u.map(|u| u.id)))
                    }
                }
            } else if let Some(i) = k.strip_prefix('i').and_then(|s| s.parse::<usize>().ok()) {
                self.pre.push((island_json(&w.islands[i]), norm_island(want.clone()), at(k)));
            } else if let Some(i) = k.strip_prefix('b').and_then(|s| s.parse::<usize>().ok()) {
                self.pre.push((w.proj.get(i).map_or(Value::Null, proj_json), want.clone(), at(k)));
            } else {
                let got = match k.as_str() {
                    "order" => json!(w.units.iter().map(|u| u.id).collect::<Vec<_>>()),
                    "P" => json!({ "mat": w.p.mat, "fuel": w.p.fuel }),
                    "E" => json!({ "mat": w.e.mat, "fuel": w.e.fuel, "bship": w.e.bship }),
                    "projN" => json!(w.proj.len()),
                    "defs" => json!(w.defence.units.len()),
                    _ => continue, // (cm: with the defence at the end; glob, tech: not the ground war's)
                };
                let want = if k == "defs" { json!(want.as_array().map(|a| a.len())) } else { want.clone() };
                self.pre.push((got, want, at(k)));
            }
        }
    }
    /// One of `GW.update`, `GW.think` made by the port on the war (the squad proxies' records kept in step).
    fn gw_run<R>(
        &mut self,
        w: &mut War,
        e: &Value,
        k0: usize,
        d: &mut dyn Dice,
        f: impl FnOnce(&mut GroundWar, &mut OnWar<'_, '_>, &mut dyn Dice) -> R,
    ) -> R {
        self.at_die(e);
        self.mt_begin(e, format!("{} {}#{k0}", self.name, e["f"].as_str().unwrap()));
        self.new_ids = Self::new_ids(w, e);
        let mut gw = self.gw.take().unwrap();
        let pl = self.pl.clone();
        self.in_gw = true;
        let r = gw_call(&mut gw, w, &pl, self, d, f);
        self.in_gw = false;
        self.gw = Some(gw);
        self.mt_end();
        *self.gw_calls.entry(e["f"].as_str().unwrap().into()).or_default() += 1;
        self.gw_after(w, e, k0);
        r
    }
    /// The ground war's entry points another domain's taped call made inside it (the rotary module's landing and
    /// hot-LZ choice, the Sea Knight's unload hook), made again by the port after the call's changes to the war.
    fn replay_gin(&mut self, w: &mut War, e: &Value) {
        let Some(list) = e["gin"].as_array() else { return };
        if self.gw.is_none() {
            self.bad.push(format!("{}: {} called the ground war; the step has no ground war state", self.name, e["f"]));
            return;
        }
        for nv in list {
            let f0 = nv["f"].as_str().unwrap().to_string();
            let at = format!("{} inside {}#{}: {f0}", self.name, e["f"], self.k - 1);
            if nv["dice"][0] != nv["dice"][1] {
                self.bad.push(format!("{at}: drew dice (the port's draws none)"));
            }
            self.mt_begin(nv, at.clone());
            let a = &nv["a"];
            self.quiet = true; // (what it says is said inside another domain's call: not on the tape)
            let pl = self.pl.clone();
            let mut gw = self.gw.take().unwrap();
            let mut nod = NoDice(at.clone());
            match f0.as_str() {
                "landing" => {
                    let (uid, side, isle) =
                        (a[0].as_u64().unwrap(), a[1].as_u64().unwrap() as u8, a[2].as_u64().unwrap() as usize);
                    let ch46 = a[3] == "ch46" && a[4] == true;
                    self.new_ids = vec![nv["r"]["proxy"].as_u64().unwrap()];
                    let stick =
                        WStick { figs: figs_of(&nv["r"]["figs"]), uid, t: self.mt.clone(), cur: self.cur.clone() };
                    let p = gw_call(&mut gw, w, &pl, self, &mut nod, |gw, ow, _| {
                        gw.landing(ow, uid, Box::new(stick), side, isle, ch46)
                    });
                    self.pre.push((json!(p), nv["r"]["proxy"].clone(), at.clone()));
                }
                "hotLZ" => {
                    let (isle, side) = (a[0].as_u64().unwrap() as usize, a[1].as_u64().unwrap() as u8);
                    let kind = a[2].as_str().unwrap_or("").to_string();
                    self.nest_lz = Some(nv["lz"].as_array().cloned().unwrap_or_default());
                    let r = gw_call(&mut gw, w, &pl, self, &mut nod, |gw, ow, _| gw.hot_lz(ow, isle, side, &kind));
                    if self.nest_lz.as_ref().is_some_and(|q| !q.is_empty()) {
                        self.bad.push(format!("{at}: the JS chose an LZ the port did not ask for"));
                    }
                    self.nest_lz = None;
                    let got = r.map_or(Value::Null, |l| json!({ "x": l.x, "y": l.y, "z": l.z, "hdg": l.hdg }));
                    self.pre.push((got, nv["r"].clone(), at.clone()));
                }
                "cv.unload" => {
                    let fl = a[1].as_u64().unwrap() as usize;
                    let p = [a[3][0].as_f64().unwrap(), a[3][1].as_f64().unwrap(), a[3][2].as_f64().unwrap()];
                    let prev = nv["prev"].as_bool().unwrap_or(false);
                    let (done, _) = gw.cv.unload(fl, prev, a[2].as_f64().unwrap(), p, &mut gw.sim);
                    gw.cv.feed.clear();
                    self.pre.push((json!(done), nv["r"].clone(), at.clone()));
                }
                "gwBlast" => {
                    // (a crash's W.blast inside the rotary module's call)
                    let g = |k: usize| a[k].as_f64().unwrap();
                    gw.blast(g(0), g(1), g(2), g(3), g(4), a[5].as_u64().unwrap() as u8, &mut nod);
                }
                o => self.bad.push(format!("{at}: {o} not known")),
            }
            self.gw = Some(gw);
            self.quiet = false;
            self.mt_end();
            *self.gw_calls.entry(format!("inside: {f0}")).or_default() += 1;
        }
    }

    // ---- (eighth pass) the rotary module's calls, made by ngc-air's port on the war
    /// The next entry of the rotary call's tape: it must be `name` with the JS's arguments. (The WASP model's build is
    /// skipped: its dice are the sensor head's saccade clock, which the port draws itself.)
    fn rt_next(&self, name: &str, args: Value) -> (Value, u64) {
        let mut t = self.rt.borrow_mut();
        while t.e.get(t.pos).is_some_and(|e| e[0] == "model" && e[1][0] == "wasp") {
            t.pos += 1;
        }
        let Some(e) = t.e.get(t.pos).cloned() else {
            let m = format!("{}: the port's {name}{args} past the rotary tape's end", t.at);
            t.bad.push(m);
            return (Value::Null, 0);
        };
        t.pos += 1;
        if e[0] != name || (!args.is_null() && !same(&e[1], &args)) {
            let m = format!("{}: rotary tape #{}: the port {name}{args}, the JS {}{}", t.at, t.pos - 1, e[0], e[1]);
            t.bad.push(m);
        }
        if rt_taped(name) {
            t.replayed += 1;
        } else {
            t.checked += 1;
        }
        (e[2].clone(), e[3].as_u64().unwrap_or(0))
    }
    /// A query on the rotary tape (no dice inside).
    fn rq(&self, name: &str, args: Value) -> Value {
        let (r, nd) = self.rt_next(name, args);
        if nd != 0 {
            let mut t = self.rt.borrow_mut();
            let m = format!("{}: {name} drew {nd} dice in the JS (a query here)", t.at);
            t.bad.push(m);
        }
        r
    }
    /// A call on the rotary tape: the dice drawn inside it are drawn.
    fn rc(&self, name: &str, args: Value, d: &mut dyn Dice) -> Value {
        let (r, nd) = self.rt_next(name, args);
        for _ in 0..nd {
            d.random();
        }
        r
    }
    fn rt_at(&self) -> String {
        self.rt.borrow().at.clone()
    }
    /// A rotary call begins: its tape, the ground war's entry points it reached in the JS.
    fn rot_begin(&mut self, e: &Value, k0: usize) {
        {
            let mut t = self.rt.borrow_mut();
            t.e = e["rt"].as_array().cloned().unwrap_or_default();
            t.pos = 0;
            t.at = format!("{} {}#{k0}", self.name, e["f"].as_str().unwrap_or("?"));
        }
        self.gin = e["gin"].as_array().cloned().unwrap_or_default().into();
        self.in_rot = true;
        self.quiet = true;
        self.direct += 1;
        self.at_die(e);
    }
    /// ... and ends: every tape entry and ground war entry point used, the war as the JS's call left it.
    fn rot_end(&mut self, w: &War, e: &Value, k0: usize) {
        self.in_rot = false;
        self.quiet = false;
        self.direct -= 1;
        {
            let mut t = self.rt.borrow_mut();
            while t.e.get(t.pos).is_some_and(|e| e[0] == "model" && e[1][0] == "wasp") {
                t.pos += 1;
            }
            if t.pos != t.e.len() {
                let m = format!("{}: {} of {} rotary tape entries used (next: {})", t.at, t.pos, t.e.len(), t.e[t.pos]);
                t.bad.push(m);
            }
            let mut b = std::mem::take(&mut t.bad);
            drop(t);
            self.bad.append(&mut b);
        }
        if !self.gin.is_empty() {
            self.bad.push(format!(
                "{}: {}#{k0}: the JS called the ground war {} more times ({})",
                self.name,
                e["f"],
                self.gin.len(),
                self.gin[0]["f"]
            ));
            self.gin.clear();
        }
        *self.rot_calls.entry(e["f"].as_str().unwrap().into()).or_default() += 1;
        self.gw_after(w, e, k0);
    }
    /// The next of the ground war's entry points the JS's rotary call made.
    fn gin_take(&mut self, f: &str) -> Option<Value> {
        match self.gin.pop_front() {
            Some(nv) if nv["f"] == f => Some(nv),
            Some(nv) => {
                self.bad.push(format!("{}: the port called the ground war's {f}, the JS {}", self.rt_at(), nv["f"]));
                None
            }
            None => {
                self.bad.push(format!("{}: the port called the ground war's {f}, the JS did not", self.rt_at()));
                None
            }
        }
    }
}

// ---- (eighth pass) the air war's calls, made by ngc-air's port on the war
impl H<'_> {
    /// A sea-lane answer of the port's nav against the JS's.
    fn sea(&mut self, got: Value, want: Value, what: String) {
        self.sea_n += 1;
        self.pre.push((got, want, format!("{} {what}", self.name)));
    }
    /// The next entry of the air war call's tape (its own models, the sea lanes, the deck crew; the war's calls).
    fn at_next(&self, name: &str, args: Value) -> (Value, u64) {
        let mut t = self.at.borrow_mut();
        let Some(e) = t.e.get(t.pos).cloned() else {
            let m = format!("{}: the port's {name}{args} past the air tape's end", t.at);
            t.bad.push(m);
            return (Value::Null, 0);
        };
        t.pos += 1;
        if e[0] != name || (!args.is_null() && !same(&e[1], &args)) {
            let m = format!("{}: air tape #{}: the port {name}{args}, the JS {}{}", t.at, t.pos - 1, e[0], e[1]);
            t.bad.push(m);
        }
        if ["model", "lineClear", "deckClear", "place", "cancel", "wet", "nearestWater", "path"].contains(&name) {
            t.replayed += 1;
        } else {
            t.checked += 1;
        }
        (e[2].clone(), e[3].as_u64().unwrap_or(0))
    }
    fn aq(&self, name: &str, args: Value) -> Value {
        let (r, nd) = self.at_next(name, args);
        if nd != 0 {
            let mut t = self.at.borrow_mut();
            let m = format!("{}: {name} drew {nd} dice in the JS (a query here)", t.at);
            t.bad.push(m);
        }
        r
    }
    fn air_begin(&mut self, w: &War, e: &Value, k0: usize) {
        {
            let mut t = self.at.borrow_mut();
            t.e = e["at"].as_array().cloned().unwrap_or_default();
            t.pos = 0;
            t.at = format!("{} {}#{k0}", self.name, e["f"].as_str().unwrap_or("?"));
        }
        self.gin = e["gin"].as_array().cloned().unwrap_or_default().into();
        // the ids the JS gave what the call makes: new units in W.units, then new units waiting in AW.pending
        self.air_new = Self::new_ids(w, e);
        let before: Vec<u64> = self.air.as_ref().unwrap().aw.pending.iter().map(|u| u.id).collect();
        for &id in &self.pending_after {
            if !before.contains(&id) && w.unit(id).is_none() && !self.air_new.contains(&id) {
                self.air_new.push(id);
            }
        }
        self.in_rot = true;
        self.quiet = true;
        self.direct += 1;
        self.at_die(e);
    }
    fn air_end(&mut self, w: &War, e: &Value, k0: usize) {
        self.in_rot = false;
        self.quiet = false;
        self.direct -= 1;
        {
            let mut t = self.at.borrow_mut();
            if t.pos != t.e.len() {
                let m = format!("{}: {} of {} air tape entries used (next: {})", t.at, t.pos, t.e.len(), t.e[t.pos]);
                t.bad.push(m);
            }
            let mut b = std::mem::take(&mut t.bad);
            drop(t);
            self.bad.append(&mut b);
        }
        if !self.gin.is_empty() {
            self.bad.push(format!(
                "{}: {}#{k0}: the JS called the ground war {} more times",
                self.name,
                e["f"],
                self.gin.len()
            ));
            self.gin.clear();
        }
        *self.rot_calls.entry(e["f"].as_str().unwrap().into()).or_default() += 1;
        self.gw_after(w, e, k0);
    }
}

impl AwHooks for H<'_> {
    fn aw_surf_vel(&mut self, w: &War, x: f64, z: f64) -> Option<ngc_air::SurfVel> {
        RotHooks::surf_vel(self, w, x, z)
    }
    fn aw_ship(&self, _: &War, id: u64) -> (f64, f64, Option<(f64, f64)>) {
        self.navy
            .as_ref()
            .unwrap()
            .ship(id)
            .map_or((f64::NAN, f64::NAN, None), |s| (s.speed, s.w, Some((s.att.pitch, s.att.roll))))
    }
    fn aw_deck_at(&mut self, w: &War, id: u64, x: f64, z: f64) -> f64 {
        self.navy.as_ref().unwrap().deck_at(w, id, x, z).unwrap_or(f64::NAN)
    }
    fn aw_hear(&mut self, x: f64, y: f64, z: f64, r: f64) -> f64 {
        ngc_core::jsmath::max(0.0, 1.0 - ngc_core::jsmath::hypot3(x - 5e4, y - 5e4, z - 5e4) / r)
    }
    fn nav_line_clear(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> bool {
        let r = self.aq("lineClear", json!([x0, z0, x1, z1]));
        let v = self.zone.borrow_mut().nav_ready().line_clear(x0, z0, x1, z1);
        self.sea(json!(v), r, format!("lineClear({x0}, {z0}, {x1}, {z1})"));
        v
    }
    fn deck_clear(&mut self) -> String {
        self.aq("deckClear", json!([])).as_str().unwrap_or("").into()
    }
    fn want_deck(&mut self, t: f64) {
        self.want_t = Some(t);
    }
    fn deck_request(
        &mut self,
        _: &War,
        name: &str,
        _: &str,
        _: &mut ngc_air::airframe::Airframe,
    ) -> ngc_air::airwar::DeckReply {
        self.bad.push(format!("{}: the deck crew's request for {name} inside the step (not recorded)", self.name));
        ngc_air::airwar::DeckReply { entry: 0, spotted: false }
    }
    fn deck_state(&mut self, e: u64) -> String {
        self.bad.push(format!("{}: the deck crew's entry {e}'s state asked (not recorded)", self.name));
        String::new()
    }
    fn deck_place(&mut self, e: Option<u64>) -> f64 {
        self.aq("place", json!([e])).as_f64().unwrap_or(f64::NAN)
    }
    fn deck_cancel(&mut self, e: u64, why: &str, a: &mut ngc_air::airframe::Airframe) {
        self.aq("cancel", json!([e, why]));
        a.tow = None; // (out of the queue: the deck lets go of the airframe)
    }
    fn models_due(&mut self, d: &mut dyn Dice) {
        loop {
            let nd = {
                let t = self.at.borrow();
                match t.e.get(t.pos) {
                    Some(e) if e[0] == "model" => e[3].as_u64().unwrap_or(0),
                    _ => break,
                }
            };
            self.at_next("model", Value::Null);
            for _ in 0..nd {
                d.random();
            }
        }
    }
    fn air_unit_id(&mut self, w: &War) -> u64 {
        if self.air_new.is_empty() {
            self.bad.push(format!("{}: the air war made a unit the JS did not", self.name));
            return w.units.iter().map(|u| u.id).max().unwrap_or(0) + 2_000_000;
        }
        self.air_new.remove(0)
    }
    fn aam_id(&self, i: usize, _id: u64) -> u64 {
        self.aam.iter().find(|a| a.0 == i).map_or((1 << 40) + i as u64, |a| a.1)
    }
    fn air_event(&mut self, e: AirEvent<'_>) {
        match e {
            AirEvent::Shoot { kind, side, p, v, life, aam } => {
                let x = aam.map(|(t, s)| json!([t, s]));
                self.at_next("shoot", json!([kind, side, p.x, p.y, p.z, v.x, v.y, v.z, life, x]));
            }
            AirEvent::Damage { ship, amount, kind } => {
                self.at_next("damage", json!([ship, amount, kind]));
            }
            AirEvent::Blast { p, r, dmg, side } => {
                self.at_next("blast", json!([p[0], p[1], p[2], r, dmg, side]));
            }
            AirEvent::Feed { text, kind } => {
                self.at_next("feed", json!([text, kind]));
            }
            AirEvent::Score(n) => {
                self.at_next("score", json!([n]));
            }
            AirEvent::OrderCarrier { x, z } => {
                self.at_next("orderCarrier", json!([x, z]));
            }
            AirEvent::Boom { .. } => {} // (boomAt: a sound, not on the tape)
        }
    }
}

impl Squads for H<'_> {
    fn squad_new(&self, side: u8, cnt: f64, kind: &str, d: &mut dyn Dice) -> SquadId {
        self.rc("squad", json!([side, cnt, kind]), d).as_u64().unwrap_or(0)
    }
    fn squad_len(&self, q: SquadId) -> f64 {
        self.rq("q.len", json!([q])).as_f64().unwrap_or(f64::NAN)
    }
    fn squad_stick(&self, q: SquadId, stick: &[StickPt], path: &[StickPt], d: &mut dyn Dice) {
        let s: Vec<Value> = stick.iter().map(|p| json!([p.x, p.y, p.z, p.yaw, p.g])).collect();
        let pth: Vec<Value> = path.iter().map(|p| json!([p.x, p.y, p.z, p.g])).collect();
        self.rc("q.stick", json!([q, s, pth]), d);
    }
    fn squad_embark(&self, q: SquadId, gap: f64, d: &mut dyn Dice) {
        self.rc("q.embark", json!([q, gap]), d);
    }
    fn squad_boarded(&self, q: SquadId) -> bool {
        self.rq("q.boarded", json!([q])).as_bool().unwrap_or(false)
    }
    fn squad_board_now(&self, q: SquadId, d: &mut dyn Dice) {
        self.rc("q.boardNow", json!([q]), d);
    }
    fn squad_deploy(&self, q: SquadId, path: &[[f64; 3]], slots: &[[f64; 3]], d: &mut dyn Dice) {
        self.rc("q.deploy", json!([q, path, slots, null]), d);
    }
    fn squad_clear(&self, q: SquadId, x: f64, z: f64, r: f64) -> bool {
        self.rq("q.clear", json!([q, x, z, r])).as_bool().unwrap_or(false)
    }
    fn squad_kill_all(&self, q: SquadId, d: &mut dyn Dice) {
        self.rc("q.killAll", json!([q]), d);
    }
    fn squad_dispose(&self, q: SquadId, d: &mut dyn Dice) {
        self.rc("q.dispose", json!([q]), d);
    }
    fn squad_update(&self, q: SquadId, dt: f64, time: f64, _pose: Option<&Pose>, d: &mut dyn Dice) {
        self.rc("q.update", json!([q, dt, time]), d);
    }
    fn squad_state(&self, q: SquadId) -> String {
        self.rq("q.state", json!([q])).as_str().unwrap_or("").into()
    }
    fn squad_set_state(&self, q: SquadId, s: &str, d: &mut dyn Dice) {
        self.rc("q.setState", json!([q, s]), d);
    }
    fn squad_alive(&self, q: SquadId) -> f64 {
        self.rq("q.alive", json!([q])).as_f64().unwrap_or(f64::NAN)
    }
    fn squad_holding(&self, q: SquadId) -> f64 {
        self.rq("q.holding", json!([q])).as_f64().unwrap_or(f64::NAN)
    }
    fn squad_center(&self, q: SquadId) -> (f64, Vector3) {
        let r = self.rq("q.center", json!([q]));
        let g = |k: usize| r[k].as_f64().unwrap_or(f64::NAN);
        (g(0), Vector3::new(g(1), g(2), g(3)))
    }
    fn squad_hit(&self, q: SquadId, k: f64, d: &mut dyn Dice) {
        self.rc("q.hit", json!([q, k]), d);
    }
    fn squad_garrison(&self, q: SquadId, d: &mut dyn Dice) {
        self.rc("q.garrison", json!([q]), d);
    }
    fn squad_shooter(&self, q: SquadId, d: &mut dyn Dice) -> [f64; 3] {
        let r = self.rc("q.shooter", json!([q]), d);
        let g = |k: usize| r[k].as_f64().unwrap_or(f64::NAN);
        [g(0), g(1), g(2)]
    }
    fn squad_count(&self, q: SquadId, states: &[&str]) -> f64 {
        self.rq("q.count", json!([q, states])).as_f64().unwrap_or(f64::NAN)
    }
    fn squad_seat(&self, q: SquadId, _pose: &Pose, d: &mut dyn Dice) {
        self.rc("q.seat", json!([q]), d);
    }
    fn squad_keep_aboard(&self, q: SquadId, alive: f64) {
        self.rq("q.keepAboard", json!([q, alive]));
    }
}

impl RotHooks for H<'_> {
    fn surf_vel(&mut self, w: &War, x: f64, z: f64) -> Option<ngc_air::SurfVel> {
        let s = self.navy.as_ref().unwrap().surf_vel(w, x, z)?;
        Some(ngc_air::SurfVel { vx: s.vx, vy: s.vy, vz: s.vz, w: s.w, cx: s.cx, cz: s.cz })
    }
    fn deck_at(&mut self, w: &War, side: u8, x: f64, z: f64) -> f64 {
        let id = if side == 1 { w.carrier } else { w.enemy_carrier };
        id.and_then(|id| self.navy.as_ref().unwrap().deck_at(w, id, x, z)).unwrap_or(f64::NAN)
    }
    fn ship_motion(&self, _: &War, id: u64) -> (f64, Option<ShipAtt>) {
        match self.navy.as_ref().unwrap().ship(id) {
            Some(s) => {
                let a = s.att;
                let att = ShipAtt {
                    heave: a.heave,
                    pitch: a.pitch,
                    roll: a.roll,
                    v_heave: a.v_heave,
                    v_pitch: a.v_pitch,
                    v_roll: a.v_roll,
                };
                (s.w, Some(att))
            }
            None => (f64::NAN, None),
        }
    }
    fn hear(&self, x: f64, y: f64, z: f64, range: f64) -> f64 {
        // war.js: the listener (SIM MODE's ear: 5e4, 5e4, 5e4)
        let v = ngc_core::jsmath::max(0.0, 1.0 - ngc_core::jsmath::hypot3(x - 5e4, y - 5e4, z - 5e4) / range);
        let r = self.rq("hear", json!([x, y, z, range]));
        if !same(&json!(v), &r) {
            let mut t = self.rt.borrow_mut();
            let m = format!("{}: hear: the port {v}, the JS {r}", t.at);
            t.bad.push(m);
        }
        v
    }
    fn ground_war(&self) -> bool {
        self.gw.is_some()
    }
    // (ninth pass) the people's squads on squad.rs: each call checked against the rotary tape (its answer, its dice)
    fn squad_pool(&self) -> Option<Rc<RefCell<SquadPool>>> {
        self.people.clone()
    }
    fn squad_begin(&self, name: &str, args: &dyn Fn() -> Value) {
        let (r, nd) = self.rt_next(name, args());
        if name == "squad"
            && let (Some(p), Some(q)) = (self.people.as_ref(), r.as_u64())
        {
            // (the JS numbers its squads across the whole run: the port's next handle is the JS's)
            p.borrow_mut().next = q - 1;
        }
        self.sq_open.borrow_mut().push((r, nd, self.cur.get(), name.to_string()));
    }
    fn squad_end(&self, r: &dyn Fn() -> Value) {
        let (want, nd, c0, name) = self.sq_open.borrow_mut().pop().unwrap();
        let got = r();
        let ok = if name == "q.center" && want[0] == json!(0) { got[0] == json!(0) } else { same(&got, &want) };
        let mut t = self.rt.borrow_mut();
        if !ok {
            let m = format!("{}: {name}: the port {got}, the JS {want}", t.at);
            t.bad.push(m);
        }
        let drew = self.cur.get() - c0;
        if drew as u64 != nd {
            let m = format!("{}: {name}: the port drew {drew} dice, the JS {nd}", t.at);
            t.bad.push(m);
        }
        t.replayed -= 1;
        t.checked += 1;
        self.sq_n.set(self.sq_n.get() + 1);
    }
    fn model(&mut self, kind: Kind, d: &mut dyn Dice) {
        // (ninth pass) the port's ModelDice: the blade phases (the stencil drawn long before the kept steps), the count
        // checked against the rotary tape
        let (_, nd) = self.rt_next("model", json!([kind.as_str()]));
        let c0 = self.cur.get();
        ngc_war::rotwar::ModelDice { stencil_made: true }.build(kind, d);
        let mut t = self.rt.borrow_mut();
        if (self.cur.get() - c0) as u64 != nd {
            let m =
                format!("{}: model {}: the port drew {} dice, the JS {nd}", t.at, kind.as_str(), self.cur.get() - c0);
            t.bad.push(m);
        }
        t.replayed -= 1;
        t.checked += 1;
    }
    fn crew_new(&mut self, members: &mut [CrewMember], seed: f64, d: &mut dyn Dice) -> u64 {
        let r = self.rc("crew.new", json!([seed]), d);
        for (m, v) in members.iter_mut().zip(r[1].as_array().cloned().unwrap_or_default().iter()) {
            rothost::member_set(m, v);
        }
        r[0].as_u64().unwrap_or(0)
    }
    fn crew_update(&mut self, crew: u64, members: &mut [CrewMember], dt: f64, time: f64, d: &mut dyn Dice) {
        let r = self.rc("crew.update", json!([crew, dt, time]), d);
        for (m, v) in members.iter_mut().zip(r.as_array().cloned().unwrap_or_default().iter()) {
            rothost::member_set(m, v);
        }
    }
    fn hot_lz(&mut self, w: &mut War, isl: usize, side: u8, kind: Kind, _d: &mut dyn Dice) -> Option<LzTarget> {
        let nv = self.gin_take("hotLZ")?;
        let at = format!("{}: hotLZ", self.rt_at());
        self.pre.push((json!([isl, side, kind.as_str()]), nv["a"].clone(), at.clone()));
        self.mt_begin(&nv, at.clone());
        self.nest_lz = Some(nv["lz"].as_array().cloned().unwrap_or_default());
        let pl = self.pl.clone();
        let mut gw = self.gw.take().unwrap();
        let mut nod = NoDice(at.clone());
        let r = gw_call(&mut gw, w, &pl, self, &mut nod, |gw, ow, _| gw.hot_lz(ow, isl, side, kind.as_str()));
        self.gw = Some(gw);
        if self.nest_lz.as_ref().is_some_and(|q| !q.is_empty()) {
            self.bad.push(format!("{at}: the JS chose an LZ the port did not ask for"));
        }
        self.nest_lz = None;
        self.mt_end();
        *self.gw_calls.entry("inside: hotLZ".into()).or_default() += 1;
        let got = r.as_ref().map_or(Value::Null, |l| json!({ "x": l.x, "y": l.y, "z": l.z, "hdg": l.hdg }));
        self.pre.push((got, nv["r"].clone(), at.clone()));
        let rr = self.rq("hotLZ", json!([isl, side, kind.as_str()]));
        let lz = r.map(|l| LzTarget {
            x: l.x,
            y: l.y,
            z: l.z,
            hdg: Some(l.hdg),
            vx: Some(0.0),
            vz: Some(0.0),
            ..LzTarget::default()
        });
        let gj = lz.as_ref().map_or(
            Value::Null,
            |l| json!({ "x": l.x, "y": l.y, "z": l.z, "hdg": l.hdg, "vx": l.vx, "vz": l.vz, "vy": l.vy }),
        );
        self.pre.push((gj, rr, format!("{at} (its answer to the rotary module)")));
        lz
    }
    fn landing(
        &mut self,
        w: &mut War,
        unit: u64,
        squad: SquadId,
        side: u8,
        isl: Option<usize>,
        _d: &mut dyn Dice,
    ) -> Landed {
        let isle = isl.expect("a landing on an island");
        let ch46 = w.unit(unit).and_then(|u| u.kind.as_deref()) == Some("ch46");
        let cv = side == 1 && ch46;
        let Some(nv) = self.gin_take("landing") else { return Landed { id: 0, casevac: cv } };
        let at = format!("{}: landing", self.rt_at());
        let a = &nv["a"];
        self.pre.push((json!([unit, side, isle]), json!([a[0], a[1], a[2]]), at.clone()));
        self.mt_begin(&nv, at.clone());
        self.new_ids = vec![nv["r"]["proxy"].as_u64().unwrap()];
        let stick: Box<dyn Stick> = match self.people.as_ref() {
            // (ninth pass) the squad the rotary module lands, on the port's squad.rs
            Some(p) => Box::new(CStick {
                inner: ngc_war::squad::PoolStick { pool: p.clone(), q: squad },
                uid: unit,
                t: self.mt.clone(),
                cur: self.cur.clone(),
            }),
            None => Box::new(WStick {
                figs: figs_of(&nv["r"]["figs"]),
                uid: unit,
                t: self.mt.clone(),
                cur: self.cur.clone(),
            }),
        };
        let pl = self.pl.clone();
        let mut gw = self.gw.take().unwrap();
        let mut nod = NoDice(at.clone());
        let p = gw_call(&mut gw, w, &pl, self, &mut nod, |gw, ow, _| gw.landing(ow, unit, stick, side, isle, ch46));
        self.gw = Some(gw);
        self.mt_end();
        *self.gw_calls.entry("inside: landing".into()).or_default() += 1;
        self.pre.push((json!(p), nv["r"]["proxy"].clone(), at.clone()));
        let r = self.rq("landing", json!([unit, side, isle]));
        self.pre.push((json!({ "id": p, "cv": cv }), r, format!("{at} (its answer to the rotary module)")));
        Landed { id: p, casevac: cv }
    }
    fn casevac_unload(
        &mut self,
        _: &mut War,
        unit: u64,
        x: f64,
        z: f64,
        done: bool,
        dt: f64,
        _d: &mut dyn Dice,
    ) -> (bool, bool) {
        let Some(nv) = self.gin_take("cv.unload") else { return (done, false) };
        let at = format!("{}: cv.unload", self.rt_at());
        let a = &nv["a"];
        self.mt_begin(&nv, at.clone());
        let gw = self.gw.as_mut().unwrap();
        let fl = gw.cv.flights.iter().rposition(|f| f.unit == unit).expect("a casevac flight for the Sea Knight");
        let p = [x, a[3][1].as_f64().unwrap_or(f64::NAN), z];
        let (r, ramp) = gw.cv.unload(fl, done, dt, p, &mut gw.sim);
        gw.cv.feed.clear();
        self.mt_end();
        *self.gw_calls.entry("inside: cv.unload".into()).or_default() += 1;
        self.pre.push((json!([unit, fl, dt, done]), json!([a[0], a[1], a[2], nv["prev"]]), at.clone()));
        self.pre.push((json!(r), nv["r"].clone(), at.clone()));
        let rr = self.rq("cv", json!([unit, x, z, done, dt]));
        let want_ramp = rr[1] != rr[2];
        self.pre.push((json!([r, ramp]), json!([rr[0], want_ramp]), format!("{at} (its answer to the rotary module)")));
        (r, ramp)
    }
    fn unit_id(&mut self, _: &War) -> u64 {
        let t = self.rt.borrow();
        t.e[t.pos..].iter().find(|e| e[0] == "addUnit").and_then(|e| e[2].as_u64()).unwrap_or(0)
    }
    fn rot_event(&mut self, e: RotEvent<'_>) {
        match e {
            RotEvent::Shoot { side, p, v, life } => {
                self.rq("shoot", json!(["b", side, p[0], p[1], p[2], v[0], v[1], v[2], life]));
            }
            RotEvent::Feed { text, kind } => {
                self.rq("feed", json!([text, kind]));
            }
            RotEvent::Boom { p, big } => {
                self.rq("boom", json!([p[0], p[1], p[2], big]));
            }
            RotEvent::Blast { p, r, dmg, side } => {
                // (the dice inside: the war's damage, drawn by the port)
                self.rt_next("blast", json!([p[0], p[1], p[2], r, dmg, side]));
            }
            RotEvent::Score(n) => {
                self.rq("score", json!([n]));
            }
            RotEvent::Pick(r) => {
                let want = self.rq("pick", json!([]));
                if json!(r) != want {
                    let m = format!("{}: pickExpansion: the port {r:?}, the JS {want}", self.rt_at());
                    self.rt.borrow_mut().bad.push(m);
                }
            }
            RotEvent::AddUnit { id, .. } => {
                let (want, _) = self.rt_next("addUnit", Value::Null);
                if json!(id) != want {
                    let m = format!("{}: a squad unit {id}, the JS {want}", self.rt_at());
                    self.rt.borrow_mut().bad.push(m);
                }
            }
            RotEvent::Rwr { brg, dist, k, close, firing } => {
                self.rq("rwr", json!(["W", brg, dist, k, close, firing]));
            }
        }
    }
}

// ---------------------------------------------------------------- (seventh pass) the deck on ngc-naval's DeckOps
fn deck_state(s: &str) -> State {
    [
        State::Hangar,
        State::Spot,
        State::Moveup,
        State::Taxi,
        State::Hold,
        State::Oncat,
        State::Tension,
        State::Shot,
        State::Gone,
    ]
    .into_iter()
    .find(|x| x.name() == s)
    .unwrap_or_else(|| panic!("deck state {s}"))
}
/// The deck as the exporter's `deckSer` records it.
fn deck_of(v: &Value) -> DeckOps {
    let g = |x: &Value, k: &str| x[k].as_f64().unwrap_or(f64::NAN);
    let mut d = DeckOps::new();
    d.entries = v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let a = &e["A"];
            Entry {
                id: e["id"].as_u64().unwrap(),
                name: e["name"].as_str().unwrap().into(),
                player: e["player"].as_bool().unwrap(),
                kind: e["kind"].as_str().unwrap().into(),
                a: DeckAircraft {
                    tow: a["tow"].as_object().map(|_| Tow {
                        lx: g(&a["tow"], "lx"),
                        lz: g(&a["tow"], "lz"),
                        hdg: g(&a["tow"], "hdg"),
                        v: g(&a["tow"], "v"),
                    }),
                    cat: a["cat"].as_str().map(String::from),
                    sweep_mode: a["sweepMode"].as_str().map(String::from),
                },
                seq: g(e, "seq"),
                prio: g(e, "prio"),
                state: deck_state(e["state"].as_str().unwrap()),
                t: g(e, "t"),
                s: g(e, "s"),
                spot_i: e["spotI"].as_i64().unwrap() as i32,
                path: e["path"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
                    .collect(),
                k: e["k"].as_u64().unwrap() as usize,
                hdg_end: g(e, "hdgEnd"),
                asked: g(e, "asked"),
                why: e["why"].as_str().unwrap().into(),
                skip: e["skip"].as_bool().unwrap(),
            }
        })
        .collect();
    d.log = v["log"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| Launch { name: l["name"].as_str().unwrap().into(), t: g(l, "t"), wait: g(l, "wait") })
        .collect();
    d.jbd = g(v, "jbd");
    d.cat_gap = g(v, "catGap");
    d.why = v["why"].as_str().unwrap().into();
    let s = &v["stats"];
    d.stats.launched = s["launched"].as_u64().unwrap() as u32;
    d.stats.cancelled = s["cancelled"].as_u64().unwrap() as u32;
    d.stats.max_wait = g(s, "maxWait");
    d.landing = v["landing"].as_bool().unwrap();
    d.seq = g(v, "seq");
    for (p, x) in d.directors.iter_mut().zip(v["directors"].as_array().unwrap()) {
        p.lx = g(x, "lx");
        p.lz = g(x, "lz");
        p.yaw = g(x, "yaw");
        p.mode = if x["mode"] == "signal" { "signal" } else { "idle" };
        p.on = x["on"].as_bool().unwrap();
        p.walking = x["walking"].as_bool();
    }
    d
}
fn deck_json(d: &DeckOps) -> Value {
    json!({
        "entries": d.entries.iter().map(|e| json!({ "id": e.id, "name": e.name, "player": e.player, "kind": e.kind, "seq": e.seq,
            "prio": e.prio, "state": e.state.name(), "t": e.t, "s": e.s, "spotI": e.spot_i, "path": e.path, "k": e.k,
            "hdgEnd": on(Some(e.hdg_end)), "asked": e.asked, "why": e.why, "skip": e.skip,
            "A": { "tow": e.a.tow.map(|t| json!({ "lx": t.lx, "lz": t.lz, "hdg": t.hdg, "v": t.v })), "cat": e.a.cat,
                "sweepMode": e.a.sweep_mode } })).collect::<Vec<_>>(),
        "log": d.log.iter().map(|l| json!({ "name": l.name, "t": l.t, "wait": l.wait })).collect::<Vec<_>>(),
        "jbd": d.jbd, "catGap": d.cat_gap, "why": d.why,
        "stats": { "launched": d.stats.launched, "cancelled": d.stats.cancelled, "maxWait": d.stats.max_wait },
        "landing": d.landing, "seq": d.seq,
        "directors": d.directors.iter().map(|p| json!({ "lx": p.lx, "lz": p.lz, "yaw": p.yaw, "mode": p.mode, "on": p.on,
            "walking": p.walking })).collect::<Vec<_>>(),
    })
}
/// The deck's callers' callbacks (the air war's): `attach` answered from the recording, every call logged as the
/// exporter logs it.
struct DeckReplay<'a> {
    want: &'a [Value],
    log: Vec<Value>,
    now: f64,
}
impl DeckHooks for DeckReplay<'_> {
    fn attach(&mut self, e: &mut Entry) -> bool {
        // (the caller's answer and what it put on the catapult: the air war's)
        let w = self.want.get(self.log.len()).filter(|c| c[0] == "attach");
        let ok = w.and_then(|c| c[2].as_bool()).unwrap_or(false);
        let cat = w.and_then(|c| c[3].as_str()).map(String::from);
        self.log.push(json!(["attach", e.id, ok, cat]));
        e.a.cat = cat;
        ok
    }
    fn on_airborne(&mut self, e: &Entry) {
        self.log.push(json!(["onAirborne", e.id]));
    }
    fn on_cancel(&mut self, e: &Entry, why: &str) {
        self.log.push(json!(["onCancel", e.id, why]));
    }
    fn on_spot(&mut self, e: &Entry) {
        self.log.push(json!(["onSpot", e.id]));
    }
    fn on_unspot(&mut self, e: &Entry) {
        self.log.push(json!(["onUnspot", e.id]));
    }
    fn feed(&mut self, msg: &str) {
        self.log.push(json!(["feed", msg]));
    }
    fn now(&self) -> f64 {
        self.now
    }
}

/// (eighth pass) The deck's callbacks routed to ngc-air's air war: the aircraft in the queue are its units (their
/// airframes are the entries' `A`: the tow and the catapult kept in step both ways).
struct DeckAir<'a, 'b, 'c> {
    st: &'a mut AirState,
    w: &'a mut War,
    h: &'a mut H<'b>,
    d: &'a mut (dyn Dice + 'c),
    log: Vec<Value>,
    now: f64,
}
fn air_of_entry(st: &mut AirState, e: u64) -> Option<&mut ngc_air::airwar::AirUnit> {
    st.units.iter_mut().chain(st.aw.pending.iter_mut()).find(|u| u.deck_e == Some(e))
}
fn tow_to_air(t: Option<Tow>) -> Option<ngc_air::airframe::Tow> {
    t.map(|t| ngc_air::airframe::Tow {
        lx: t.lx,
        lz: t.lz,
        hdg: (!t.hdg.is_nan()).then_some(t.hdg),
        v: (!t.v.is_nan()).then_some(t.v),
    })
}
fn tow_of_air(t: Option<ngc_air::airframe::Tow>) -> Option<Tow> {
    t.map(|t| Tow { lx: t.lx, lz: t.lz, hdg: t.hdg.unwrap_or(f64::NAN), v: t.v.unwrap_or(f64::NAN) })
}
fn cat_of_air(a: &ngc_air::airframe::Airframe) -> Option<String> {
    a.cat.as_ref().map(|c| (if c.stroke { "stroke" } else { "hold" }).to_string())
}
impl DeckAir<'_, '_, '_> {
    /// The entry's tow onto the airframe (the JS's `e.A` is the airframe).
    fn sync(&mut self, e: &Entry) -> Option<u64> {
        let u = air_of_entry(self.st, e.id)?;
        if let Some(p) = u.ai.as_mut() {
            p.a.tow = tow_to_air(e.a.tow);
        }
        Some(u.id)
    }
    fn is_strike(&self, id: u64) -> bool {
        self.w.unit_or_ghost(id).is_some_and(|u| u.ty == "strike")
    }
}
impl DeckHooks for DeckAir<'_, '_, '_> {
    fn attach(&mut self, e: &mut Entry) -> bool {
        let ok = match self.sync(e) {
            Some(id) => awwar::deck_attach(self.st, self.w, self.h, id, self.d),
            None => false,
        };
        e.a.cat = air_of_entry(self.st, e.id).and_then(|u| u.ai.as_ref().and_then(|p| cat_of_air(&p.a)));
        self.log.push(json!(["attach", e.id, ok, e.a.cat]));
        ok
    }
    fn on_airborne(&mut self, e: &Entry) {
        self.log.push(json!(["onAirborne", e.id]));
        let Some(id) = self.sync(e) else { return };
        awwar::deck_on_airborne(self.st, self.w, self.h, id, self.d);
        if self.is_strike(id)
            && let Some(p) = self.st.units.iter_mut().find(|u| u.id == id).and_then(|u| u.ai.as_mut())
        {
            // (strike.js's opts.onAirborne: on the way in; its phase and feed are the strike wing's)
            p.set(ngc_air::pilot::State::Climb, "");
        }
    }
    fn on_cancel(&mut self, e: &Entry, why: &str) {
        self.log.push(json!(["onCancel", e.id, why]));
        let Some(id) = self.sync(e) else { return };
        awwar::deck_on_cancel(self.st, self.w, self.h, id, why, self.d);
        if self.is_strike(id)
            && let Some(u) = self.st.units.iter_mut().find(|u| u.id == id)
        {
            u.dead = true; // (strike.js's opts.onCancel)
            awwar::push(self.st, self.w);
        }
    }
    fn on_spot(&mut self, e: &Entry) {
        self.log.push(json!(["onSpot", e.id]));
        if let Some(id) = self.sync(e) {
            awwar::deck_on_spot(self.st, self.w, self.h, id, self.d);
        }
    }
    fn on_unspot(&mut self, e: &Entry) {
        self.log.push(json!(["onUnspot", e.id]));
        if let Some(id) = self.sync(e) {
            awwar::deck_on_unspot(self.st, self.w, self.h, id, self.d);
        }
    }
    fn feed(&mut self, msg: &str) {
        self.log.push(json!(["feed", msg]));
    }
    fn now(&self) -> f64 {
        self.now
    }
}

/// No dice: a nested ground war call draws none.
struct NoDice(String);
impl Dice for NoDice {
    fn random(&mut self) -> f64 {
        panic!("{}: drew a die", self.0)
    }
}

impl IslandHooks for H<'_> {
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        self.zone.borrow_mut().terrain_h(x, z)
    }
    fn build_structure(&mut self, _: &War, _: &mut dyn Dice, kind: &str, _: u8) -> (f64, f64, bool) {
        self.bad.push(format!("{}: buildStructure({kind}) in a step", self.name));
        (0.0, 0.0, false)
    }
    fn struct_angle(&self, _: usize) -> f64 {
        unreachable!()
    }
    fn on_owner(&mut self, _: &War, isl: usize, was: u8) {
        if self.direct > 0 {
            return; // (inside another domain's call: the telemetry's hook is not on the tape)
        }
        self.query("onOwner", json!([isl, was]));
    }
    fn feed(&mut self, text: &str, kind: &str) {
        if self.quiet {
            return;
        }
        self.next("feed", json!([text, kind]));
    }
    fn reset_domain(&mut self, _: &mut War, _: &mut dyn Dice, _: &str) {
        unreachable!()
    }
    fn make_ship(&mut self, w: &mut War, _: &mut dyn Dice, ty: &str, side: u8, x: f64, z: f64, yaw: f64) -> u64 {
        let e = self.taped(w, "makeShip", json!([ty, side, x, z, yaw]));
        if let Some(navy) = self.navy.as_mut()
            && !e["naval"].is_null()
        {
            let s = naval::naval_of(&e["naval"], &navy.sea);
            navy.ships.push(s);
        }
        e["r"].as_u64().unwrap_or(0)
    }
}
impl TickHooks for H<'_> {
    fn seg_hit(&mut self, w: &mut War, i: usize, from: Vector3, d: &mut dyn Dice) -> bool {
        if self.in_rot {
            self.bad.push(format!("{}: GW.segHit inside a rotary call (not recorded)", self.rt_at()));
            return false;
        }
        if self.gw.is_none() {
            let e = self.taped(w, "segHit", json!([i, a3(from)]));
            return e["r"].as_bool().unwrap_or(false);
        }
        // (seventh pass) GW.segHit on the port's ground war: the round's path against its units
        let k0 = self.k;
        let e = self.next("segHit", json!([i, a3(from)]));
        self.at_die(&e);
        self.mt_begin(&e, format!("{} segHit#{k0}", self.name));
        let b = w.proj[i].clone();
        let (mut heard, mut to) = (b.gw, [b.p.x, b.p.y, b.p.z]);
        let (hit, boom) = self.gw.as_mut().unwrap().seg_hit(
            b.side,
            &b.kind,
            b.life,
            &mut heard,
            [from.x, from.y, from.z],
            &mut to,
            d,
        );
        {
            let p = &mut w.proj[i];
            p.gw = heard;
            p.p = Vector3::new(to[0], to[1], to[2]);
            if boom {
                p.boom = true;
            } else if hit {
                p.gw_hit = true;
            }
        }
        self.mt_end();
        *self.gw_calls.entry("segHit".into()).or_default() += 1;
        self.pre.push((json!(hit), e["r"].clone(), format!("{} segHit#{k0} answer", self.name)));
        self.pre.push((proj_json(&w.proj[i]), e["left"].clone(), format!("{} segHit#{k0} the round", self.name)));
        self.gw_after(w, &e, k0);
        hit
    }
    fn gw_blast(&mut self, w: &War, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8, d: &mut dyn Dice) {
        if self.in_rot {
            // (eighth pass) a crash's blast inside the rotary call: GW.blast on the port's ground war
            let Some(nv) = self.gin_take("gwBlast") else { return };
            let at = format!("{}: gwBlast", self.rt_at());
            self.pre.push((json!([x, y, z, r, dmg, side]), nv["a"].clone(), at.clone()));
            self.mt_begin(&nv, at);
            self.gw.as_mut().unwrap().blast(x, y, z, r, dmg, side, d);
            self.mt_end();
            *self.gw_calls.entry("inside: gwBlast".into()).or_default() += 1;
            return;
        }
        if self.gw.is_some() {
            // (seventh pass) GW.blast on the port's ground war
            let k0 = self.k;
            let e = self.next("gwBlast", json!([x, y, z, r, dmg, side]));
            self.at_die(&e);
            self.mt_begin(&e, format!("{} gwBlast#{k0}", self.name));
            self.gw.as_mut().unwrap().blast(x, y, z, r, dmg, side, d);
            self.mt_end();
            *self.gw_calls.entry("gwBlast".into()).or_default() += 1;
            self.gw_after(w, &e, k0);
            return;
        }
        // (GW.blast reaches the ground war's units only: what it changed of the war, if anything, is noted)
        let e = self.next("gwBlast", json!([x, y, z, r, dmg, side]));
        if e["post"].as_object().is_some_and(|o| !o.is_empty()) {
            self.bad.push(format!(
                "{}: GW.blast changed the war: {:?}",
                self.name,
                e["post"].as_object().unwrap().keys()
            ));
        }
        let _ = w;
        self.skip(&e);
    }
    fn deck_y(&mut self, w: &War, x: f64, z: f64, skip: u8) -> f64 {
        if self.direct > 0 || self.in_gw {
            self.decks += 1;
            return self.navy.as_ref().unwrap().deck_y(w, x, z, skip);
        }
        let r = self.query("deckY", json!([x, z, skip])).as_f64().unwrap_or(f64::NAN);
        let Some(navy) = self.navy.as_ref() else { return r };
        let v = navy.deck_y(w, x, z, skip);
        self.decks += 1;
        if !same(&json!(v), &json!(r)) {
            self.bad.push(format!("{}: deckY({x}, {z}, {skip}): the naval port {v}, the JS {r}", self.name));
        }
        v
    }
    fn ship_at(&mut self, w: &War, x: f64, z: f64) -> Option<u64> {
        if self.direct > 0 {
            self.decks += 1;
            return self.navy.as_ref().unwrap().ship_at(w, x, z);
        }
        let r = self.query("shipAt", json!([x, z])).as_u64();
        let Some(navy) = self.navy.as_ref() else { return r };
        let v = navy.ship_at(w, x, z);
        self.decks += 1;
        if v != r {
            self.bad.push(format!("{}: shipAt({x}, {z}): the naval port {v:?}, the JS {r:?}", self.name));
        }
        v
    }
    fn ship_hit(&mut self, _: &War, id: u64, k: f64, d: &mut dyn Dice) {
        if self.direct > 0 {
            match self.navy.as_mut().and_then(|n| n.ship_mut(id)) {
                Some(s) => {
                    s.ship_dmg().hit(k, None, d);
                }
                None => self.bad.push(format!("{}: shipHit on {id}: no such ship", self.name)),
            }
            return;
        }
        // the ship's damage model (`shipDmg(t).hit`): the naval port's, its dice at the JS's place
        let e = self.next("shipHit", json!([id, k]));
        let (a, b) = (e["dice"][0].as_u64().unwrap_or(0) as usize, e["dice"][1].as_u64().unwrap_or(0) as usize);
        if self.cur.get() != a {
            self.bad.push(format!("{}: shipHit at die {} (the JS at {a})", self.name, self.cur.get()));
        }
        match self.navy.as_mut().and_then(|n| n.ship_mut(id)) {
            Some(s) => {
                s.ship_dmg().hit(k, None, d);
            }
            None => self.bad.push(format!("{}: shipHit on {id}: no such ship", self.name)),
        }
        if self.cur.get() != b {
            self.bad.push(format!("{}: shipHit left the dice at {} (the JS at {b})", self.name, self.cur.get()));
            self.cur.set(b);
        }
    }
    fn is_water(&self, x: f64, z: f64) -> bool {
        self.zone.borrow_mut().is_water(x, z)
    }
    fn hurt_player(&mut self, _: f64, why: &str, _: Option<Vector3>, _: Option<Vector3>, _: Option<&str>) {
        self.bad.push(format!("{}: hurtPlayer({why}): the player is not in a SIM MODE war", self.name));
    }
}
impl UpdateHooks for H<'_> {
    fn ships(&mut self, w: &mut War, dt: f64, d: &mut dyn Dice) {
        // the naval port sails every ship, shoves the hulls apart, sets the decks' velocity (`Navy::update_ships`); the
        // JS's tape entry is what the phase did: its dice span and the ships after it, compared
        let e = self.next("ships", json!([]));
        let (a, b) = (e["dice"][0].as_u64().unwrap() as usize, e["dice"][1].as_u64().unwrap() as usize);
        if self.cur.get() != a {
            self.bad.push(format!("{}: the ships' phase at die {} (the JS at {a})", self.name, self.cur.get()));
        }
        let mut navy = self.navy.take().unwrap();
        self.quiet = true;
        navy.update_ships(w, dt, &mut NavalHost { h: self }, d);
        self.quiet = false;
        self.navy = Some(navy);
        self.pose_ships(w);
        w.place_ship_guns();
        w.sync_defence();
        if self.cur.get() != b {
            self.bad.push(format!(
                "{}: the ships' phase left the dice at {} (the JS at {b})",
                self.name,
                self.cur.get()
            ));
            self.cur.set(b);
        }
        let at = format!("{} after the ships", self.name);
        for (k, want) in e["post"].as_object().unwrap() {
            match k.strip_prefix('u').and_then(|s| s.parse::<u64>().ok()) {
                Some(id) => match w.unit(id) {
                    Some(u) => {
                        let g = unit_json(u);
                        self.pre.push((g.clone(), norm_unit(want.clone(), &g), format!("{at} u{id}")));
                    }
                    None => self.bad.push(format!("{at}: no unit {id}")),
                },
                None => self.bad.push(format!("{at}: the phase changed {k} (not followed by the port's test)")),
            }
        }
    }
    fn rot_update(&mut self, w: &mut War, id: u64, dt: f64, pl: &ngc_war::war::Player, peace: bool, d: &mut dyn Dice) {
        if self.rot.is_none() {
            self.taped(w, "rot.update", json!([id, dt, peace]));
            return;
        }
        // (eighth pass) ngc-air's Rotary on the war
        let k0 = self.k;
        let e = self.next("rot.update", json!([id, dt, peace]));
        self.rot_begin(&e, k0);
        let mut rot = self.rot.take().unwrap();
        rotwar::rot_update(&mut rot, w, self, id, dt, pl, peace, d);
        self.rot = Some(rot);
        self.rot_end(w, &e, k0);
    }
    fn rot_tick(&mut self, w: &mut War, dt: f64, d: &mut dyn Dice) {
        if self.rot.is_none() {
            self.taped(w, "rot.tick", json!([dt]));
            return;
        }
        let k0 = self.k;
        let e = self.next("rot.tick", json!([dt]));
        self.rot_begin(&e, k0);
        let mut rot = self.rot.take().unwrap();
        let pl = self.pl.clone();
        rotwar::rot_tick(&mut rot, w, self, dt, &pl, d);
        self.rot = Some(rot);
        self.rot_end(w, &e, k0);
    }
    fn air_update(&mut self, w: &mut War, id: u64, dt: f64, pl: &ngc_war::war::Player, d: &mut dyn Dice) {
        if self.air.is_none() {
            self.taped(w, "air.update", json!([id, dt]));
            return;
        }
        // (eighth pass) ngc-air's AirWar on the war
        let k0 = self.k;
        let e = self.next("air.update", json!([id, dt]));
        self.air_begin(w, &e, k0);
        let mut st = self.air.take().unwrap();
        if st.units.iter().any(|u| u.id == id) {
            let news = awwar::air_update(&mut st, w, self, id, dt, pl, d);
            if let Some(ngc_air::airwar::DeckNews::Cancelled(jid, _)) = news
                && w.unit(jid).is_some_and(|u| u.ty == "strike")
            {
                // (strike.js's opts.onCancel: the jet is written off)
                if let Some(u) = st.units.iter_mut().find(|u| u.id == jid) {
                    u.dead = true;
                }
                awwar::push(&st, w);
            }
        } else {
            self.bad.push(format!("{}: air.update of unit {id}: not in the air state", self.name));
        }
        self.air = Some(st);
        self.air_end(w, &e, k0);
    }
    fn air_frame(&mut self, w: &mut War, dt: f64, pl: &ngc_war::war::Player, d: &mut dyn Dice) {
        if self.air.is_none() {
            self.taped(w, "air.frame", json!([dt]));
            return;
        }
        let k0 = self.k;
        let e = self.next("air.frame", json!([dt]));
        self.air_begin(w, &e, k0);
        let mut st = self.air.take().unwrap();
        awwar::air_frame(&mut st, w, self, dt, pl, d);
        self.air = Some(st);
        self.air_end(w, &e, k0);
    }
    fn air_think(&mut self, w: &mut War, pl: &ngc_war::war::Player, mix: Option<f64>, d: &mut dyn Dice) {
        if self.air.is_none() {
            self.taped(w, "air.think", json!([]));
            return;
        }
        if mix.is_some() {
            self.bad.push(format!("{}: a doctrine's airArm (not in these wars)", self.name));
        }
        let k0 = self.k;
        let e = self.next("air.think", json!([]));
        self.air_begin(w, &e, k0);
        let mut st = self.air.take().unwrap();
        awwar::air_think(&mut st, w, self, pl, d);
        self.air = Some(st);
        self.air_end(w, &e, k0);
    }
    fn gw_update(&mut self, w: &mut War, dt: f64, _: &ngc_war::war::Player, peace: bool, d: &mut dyn Dice) {
        if self.gw.is_none() {
            self.taped(w, "gw.update", json!([dt, peace]));
            return;
        }
        // (seventh pass) the port's ground war: the bake as SIM MODE's (`bakeMs` 2: floor(2) + 1 rows a step)
        let k0 = self.k;
        let e = self.next("gw.update", json!([dt, peace]));
        self.gw_run(w, &e, k0, d, |gw, ow, dd| gw.update(ow, dt, peace, 3, dd));
    }
    fn gw_think(&mut self, w: &mut War, _: &ngc_war::war::Player, mix: Option<f64>, d: &mut dyn Dice) {
        if self.gw.is_none() {
            self.taped(w, "gw.think", json!([]));
            return;
        }
        if mix.is_some() {
            self.bad.push(format!("{}: a doctrine's groundArm (not in these wars)", self.name));
        }
        let k0 = self.k;
        let e = self.next("gw.think", json!([]));
        self.gw_run(w, &e, k0, d, |gw, ow, dd| gw.think(ow, dd));
    }
    fn presence(&mut self, isl: usize, side: u8) -> f64 {
        let r = self.query("presence", json!([isl, side])).as_f64().unwrap_or(f64::NAN);
        let Some(gw) = self.gw.as_ref() else { return r };
        let v = gw.presence_id(isl as u64, side);
        *self.gw_calls.entry("presence".into()).or_default() += 1;
        if v != r {
            self.bad.push(format!("{}: GW.presence({isl}, {side}): the port {v}, the JS {r}", self.name));
        }
        v
    }
    fn has_rotary(&self) -> bool {
        true
    }
    fn transports(&mut self, w: &War) -> Vec<GwTransport> {
        if let Some(rot) = self.rot.as_ref() {
            // (eighth pass) the rotary module's own state
            let hot = &self.hot;
            return rotwar::transports(rot, w, &|id| hot.get(&id).copied());
        }
        // (the JS's for-of over W.units: the rotary module's transports in transit, with a target, not dying)
        let mut out = Vec::new();
        for u in &w.units {
            let Some(t) = self.trans.iter().find(|t| t["id"].as_u64() == Some(u.id)) else { continue };
            let Target::Island(isle) = u.target else { continue };
            if !t["transit"].as_bool().unwrap() || u.dying {
                continue;
            }
            out.push(GwTransport {
                token: u.id,
                side: u.side,
                kind: t["kind"].as_str().unwrap().into(),
                target: isle,
                p: [u.p.x, u.p.y, u.p.z],
                lz: [t["lz"][0].as_f64().unwrap(), t["lz"][1].as_f64().unwrap()],
                hot_checked: t["hotChecked"].as_u64().map(|x| x as usize),
            });
        }
        out
    }
    fn set_hot_checked(&mut self, id: u64, n: usize) {
        self.hot.insert(id, n);
        if let Some(t) = self.trans.iter_mut().find(|t| t["id"].as_u64() == Some(id)) {
            t["hotChecked"] = json!(n);
        }
    }
    fn set_lz(&mut self, id: u64, lz: Lz) {
        if let Some(rot) = self.rot.as_mut() {
            rotwar::set_lz(rot, id, &lz);
        }
        if let Some(t) = self.trans.iter_mut().find(|t| t["id"].as_u64() == Some(id)) {
            t["lz"] = json!([lz.x, lz.z]);
        }
    }
    fn choose_lz(&mut self, w: &mut War, pad: [f64; 3], isle: usize, kind: &str, offs: &[f64]) -> Option<Lz> {
        let args = json!([pad, isle, kind, offs]);
        if self.rot.is_some() {
            // (eighth pass) the rotary module's chooseLZ on the war, compared with the JS's answer
            let want = match self.nest_lz.as_mut() {
                Some(q) if !q.is_empty() => {
                    let e = q.remove(0);
                    if !same(&e["a"], &args) {
                        self.bad.push(format!("{}: chooseLZ: the port {args}, the JS {}", self.name, e["a"]));
                    }
                    e["r"].clone()
                }
                Some(_) => {
                    self.bad.push(format!("{}: chooseLZ{args}: the JS chose no more", self.name));
                    Value::Null
                }
                None => self.query("chooseLZ", args.clone()),
            };
            self.direct += 1;
            let got = rotwar::choose_lz(w, self, pad, isle, kind, offs);
            self.direct -= 1;
            let gj = got.as_ref().map_or(Value::Null, |l| json!({ "x": l.x, "y": l.y, "z": l.z, "hdg": l.hdg }));
            self.pre.push((gj, want, format!("{} chooseLZ{args}", self.name)));
            *self.rot_calls.entry("chooseLZ".into()).or_default() += 1;
            return got;
        }
        let r = match self.nest_lz.as_mut() {
            Some(q) => {
                if q.is_empty() {
                    self.bad.push(format!("{}: chooseLZ{args}: the JS chose no more", self.name));
                    return None;
                }
                let e = q.remove(0);
                if !same(&e["a"], &args) {
                    self.bad.push(format!("{}: chooseLZ: the port {args}, the JS {}", self.name, e["a"]));
                }
                e["r"].clone()
            }
            None => self.query("chooseLZ", args),
        };
        let g = |k: &str| r[k].as_f64().unwrap_or(f64::NAN);
        if r.is_null() { None } else { Some(Lz { x: g("x"), y: g("y"), z: g("z"), hdg: g("hdg") }) }
    }
    fn proxy_id(&mut self, w: &War) -> u64 {
        if self.new_ids.is_empty() {
            self.bad.push(format!("{}: the port made a squad proxy the JS did not", self.name));
            return w.units.iter().map(|u| u.id).max().unwrap_or(0) + 1_000_000;
        }
        self.new_ids.remove(0)
    }
    fn deck_want_t(&self) -> Option<f64> {
        self.want_t
    }
    fn deck_update(&mut self, w: &mut War, dt: f64, ship: bool, obs: &[DeckObstacle], landing: bool, d: &mut dyn Dice) {
        let o: Vec<Value> = obs.iter().map(|b| json!([b.lx, b.lz, b.r, b.why])).collect();
        if self.air.is_some() {
            // (eighth pass) the deck on ngc-naval's DeckOps from the JS's deck just before its update, its aircraft the air
            // war's units (their tow and catapult from the port's airframes, compared with the JS's), its callbacks
            // ngc-air's air war's; what they did to the war compared after
            let k0 = self.k;
            let e = self.next("deck.update", json!([dt, ship, o, landing]));
            let Some(dk) = e.get("deck").filter(|d| !d.is_null()).cloned() else {
                self.skip(&e);
                return;
            };
            self.air_begin(w, &e, k0);
            let mut ops = deck_of(&dk["pre"]);
            let mut st = self.air.take().unwrap();
            for en in &mut ops.entries {
                if let Some(u) = air_of_entry(&mut st, en.id)
                    && let Some(p) = u.ai.as_ref()
                {
                    en.a.tow = tow_of_air(p.a.tow);
                    en.a.cat = cat_of_air(&p.a);
                }
            }
            let at = format!("{} the deck before its update", self.name);
            self.pre.push((deck_json(&ops), dk["pre"].clone(), at));
            let ob: Vec<Obstacle> =
                obs.iter().map(|b| Obstacle { lx: b.lx, lz: b.lz, r: b.r, why: Some(b.why.clone()) }).collect();
            let now = dk["now"].as_f64().unwrap();
            let log = {
                let mut hk = DeckAir { st: &mut st, w, h: self, d, log: Vec::new(), now };
                ops.update(dt, Some(ship), &ob, landing, &mut hk);
                for en in &ops.entries {
                    hk.sync(en);
                }
                hk.log
            };
            self.air = Some(st);
            let at = format!("{} the deck after its update", self.name);
            self.pre.push((deck_json(&ops), dk["post"].clone(), at.clone()));
            self.pre.push((json!(log), dk["log"].clone(), format!("{at}: its callbacks")));
            self.decks_ops += 1;
            self.deck_entries += ops.entries.len();
            self.air_end(w, &e, k0);
            return;
        }
        // (the air war's callbacks' changes to the war: the taped entry's; the deck itself: ngc-naval's DeckOps from the
        // JS's deck just before the call, compared with the JS's just after, its callbacks in the JS's order)
        let e = self.taped(w, "deck.update", json!([dt, ship, o, landing]));
        let Some(dk) = e.get("deck").filter(|d| !d.is_null()) else { return };
        let mut ops = deck_of(&dk["pre"]);
        let want = dk["log"].as_array().unwrap();
        let mut hk = DeckReplay { want, log: Vec::new(), now: dk["now"].as_f64().unwrap() };
        let ob: Vec<Obstacle> =
            obs.iter().map(|b| Obstacle { lx: b.lx, lz: b.lz, r: b.r, why: Some(b.why.clone()) }).collect();
        ops.update(dt, Some(ship), &ob, landing, &mut hk);
        let at = format!("{} the deck after its update", self.name);
        self.pre.push((deck_json(&ops), dk["post"].clone(), at.clone()));
        self.pre.push((json!(hk.log), dk["log"].clone(), format!("{at}: its callbacks")));
        self.decks_ops += 1;
        self.deck_entries += ops.entries.len();
    }
    fn make_air(
        &mut self,
        w: &mut War,
        d: &mut dyn Dice,
        ty: &str,
        side: u8,
        p: [f64; 3],
        target: Target,
        reinforce: bool,
    ) -> u64 {
        let extra = if target == Target::None && !reinforce {
            Value::Null
        } else {
            json!({ "target": tgt_json(target), "reinforce": reinforce })
        };
        if self.rot.is_none() {
            let e = self.taped(w, "makeAir", json!([ty, side, p[0], p[1], p[2], extra]));
            return e["r"].as_u64().unwrap_or(0);
        }
        // (eighth pass) ROT.make on ngc-air's Rotary, or the war's own aircraft (make_air_own), the JS's id for it
        let k0 = self.k;
        let e = self.next("makeAir", json!([ty, side, p[0], p[1], p[2], extra]));
        let id = e["r"].as_u64().unwrap_or(0);
        self.rot_begin(&e, k0);
        let mut rot = self.rot.take().unwrap();
        rotwar::make_air(&mut rot, w, self, d, id, ty, side, p, target, reinforce);
        self.rot = Some(rot);
        self.rot_end(w, &e, k0);
        id
    }
    // (eighth pass) the sea lanes on ngc-world's nav over the zone's ground (sim/zone.js `Z.navReady`), compared with
    // the JS's answers (on the main tape, or the air war's inside its calls)
    fn wet(&mut self, x: f64, z: f64) -> bool {
        let r = if self.direct > 0 { self.aq("wet", json!([x, z])) } else { self.query("wet", json!([x, z])) };
        let v = self.zone.borrow_mut().nav_ready().wet(x, z);
        self.sea(json!(v), r, format!("wet({x}, {z})"));
        v
    }
    fn nearest_water(&mut self, x: f64, z: f64) -> (f64, f64) {
        let r = if self.direct > 0 {
            self.aq("nearestWater", json!([x, z]))
        } else {
            self.query("nearestWater", json!([x, z]))
        };
        let v = self.zone.borrow_mut().nav_ready().nearest_water(x, z);
        self.sea(json!([v.0, v.1]), r, format!("nearestWater({x}, {z})"));
        v
    }
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<(f64, f64)> {
        let r = if self.direct > 0 {
            self.aq("path", json!([x0, z0, x1, z1]))
        } else {
            self.query("path", json!([x0, z0, x1, z1]))
        };
        let v = self.zone.borrow_mut().nav_ready().path(x0, z0, x1, z1);
        let vj: Vec<Value> = v.iter().map(|q| json!([q.0, q.1])).collect();
        self.sea(json!(vj), r, format!("path({x0}, {z0}, {x1}, {z1})"));
        v
    }
    fn research_done(&mut self, _: u8, _: &str, _: bool) {
        // SIM MODE: the runner's own trees replace war.js's after createWar, with no onDone callbacks
    }
    fn mark(&mut self, _: &War, name: &str) {
        self.marks.push((name.to_string(), self.cur.get(), self.k));
    }
}

#[test]
fn update_matches() {
    let g = Golden::load("war/update.json");
    // (the ground war's battles read the zone's ground too: one for the whole test)
    let zone: &'static RefCell<SimZone> = Box::leak(Box::new(RefCell::new(SimZone::new())));
    let consts = g.doc["consts"].clone();
    {
        let mut z = zone.borrow_mut();
        let t = z.bake();
        z.use_grid(t);
    }
    let mut acc = Acc::new("W.update: one step in place from each recorded state", Tol::DEFAULT);
    let mut pre_acc = Acc::new("W.update: the war as each taped call found it", Tol::DEFAULT);
    let mut bad = Vec::new();
    let mut calls = BTreeMap::<String, usize>::new();
    let (mut steps, mut dice, mut own_dice, mut decks) = (0, 0, 0, 0);
    let (mut gw_steps, mut mt_n, mut mt_ai, mut mt_care, mut mt_care_rep) = (0, 0, 0, 0, 0);
    let (mut deck_ops, mut deck_entries) = (0, 0);
    // (eighth pass) the rotary module
    let mut rot_acc =
        ngc_golden::Acc::new("W.update: the rotary module's state after the step (ngc-air's)", Tol::DEFAULT);
    let mut rot_extra = BTreeSet::new();
    let (mut rot_steps, mut rt_replayed, mut rt_checked, mut rt_taped_dice) = (0, 0, 0, 0usize);
    let mut sq_calls = 0;
    let mut rot_calls = BTreeMap::<String, usize>::new();
    // (eighth pass) the air war
    let mut air_acc = ngc_golden::Acc::new("W.update: the air war's state after the step (ngc-air's)", Tol::DEFAULT);
    let (mut air_steps, mut at_replayed, mut at_checked) = (0, 0, 0);
    let mut sea_n = 0;
    let mut entries = BTreeMap::<&str, usize>::new();
    let mut gw_calls = BTreeMap::<String, usize>::new();
    for c in g.cases() {
        let name = c["name"].as_str().unwrap().to_string();
        let (i, o) = (&c["input"], &c["output"]);
        let st = &i["state"];
        let mut w = war_of(st);
        w.units = st["units"].as_array().unwrap().iter().map(unit_from).collect();
        w.ghosts = st["ghosts"].as_array().unwrap().iter().map(unit_from).collect();
        w.defence = defence_of(&st["def"]);
        w.next_def = 1 << 40;
        let pl = player(&st["pl"]);
        let tape = o["tape"].as_array().unwrap();
        let cur = Rc::new(Cell::new(0));
        let draws = Rc::new(f64s(&o["draws"]));
        let mut h = H {
            zone,
            tape,
            k: 0,
            bad: Vec::new(),
            name: name.clone(),
            cur: cur.clone(),
            want_t: st["deckWantT"].as_f64(),
            pre: Vec::new(),
            marks: Vec::new(),
            calls: BTreeMap::new(),
            navy: None,
            gun_lp: BTreeMap::new(),
            quiet: false,
            decks: 0,
            gw: None,
            mt: Rc::new(RefCell::new(Tape::default())),
            pl: player(&st["pl"]),
            new_ids: Vec::new(),
            trans: Vec::new(),
            nest_lz: None,
            gw_calls: BTreeMap::new(),
            mt_n: 0,
            mt_ai: 0,
            mt_care: 0,
            mt_care_rep: 0,
            decks_ops: 0,
            deck_entries: 0,
            rot: None,
            hot: BTreeMap::new(),
            rt: RefCell::new(Rt::default()),
            gin: VecDeque::new(),
            in_rot: false,
            direct: 0,
            rot_calls: BTreeMap::new(),
            air: None,
            at: RefCell::new(Rt::default()),
            air_new: Vec::new(),
            aam: Vec::new(),
            pending_after: Vec::new(),
            sea_n: 0,
            people: st.get("people").filter(|p| p.is_array()).map(|p| {
                let squads: Vec<(u64, Squad)> = p.as_array().unwrap().iter().map(squad_of).collect();
                Rc::new(RefCell::new(SquadPool { next: 0, squads }))
            }),
            sq_open: RefCell::new(Vec::new()),
            sq_n: Cell::new(0),
            in_gw: false,
        };
        // (eighth pass) the rotary module: every unit it flies (ngc-air's loaders), its crews and squads, its clock
        if let Some(rv) = st.get("rot").filter(|r| !r.is_null()) {
            let mut rv = rv.clone();
            rothost::fix_negz(&mut rv);
            let mut rot = Rotary::new();
            rot.time = rv["time"].as_f64().unwrap_or(0.0);
            for u in rv["units"].as_array().unwrap() {
                if let (_, Some(ru)) = rothost::load_unit(u) {
                    rot.units.push(ru);
                }
            }
            rot.crews = rv["crews"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| CrewRec { u: c[0].as_u64().unwrap(), q: c[1].as_u64().unwrap_or(0), crew: c[2].as_u64() })
                .collect();
            rot.squads = rv["squads"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| SquadRec {
                    q: s["q"].as_u64().unwrap(),
                    u: s["u"].as_u64().unwrap(),
                    isl: s["I"].as_u64().unwrap() as usize,
                    side: s["side"].as_u64().unwrap() as u8,
                    t: s["t"].as_f64().unwrap(),
                    gone: s["gone"].as_bool().unwrap(),
                })
                .collect();
            h.rot = Some(rot);
            for t in st["ground"]["trans"].as_array().into_iter().flatten() {
                if let Some(n) = t["hotChecked"].as_u64() {
                    h.hot.insert(t["id"].as_u64().unwrap(), n as usize);
                }
            }
        }
        // (eighth pass) the air war: AW's own, the units it flies (and the war's strike jets), the recovery-turn marks
        if let Some(av) = st.get("air").filter(|a| !a.is_null()) {
            h.air = Some(airkit::air_state_of(av));
            h.aam = av["aamIds"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| (a[0].as_u64().unwrap() as usize, a[1].as_u64().unwrap()))
                .collect();
            h.pending_after = o["state"]["air"]["aw"]["pending"]
                .as_array()
                .unwrap()
                .iter()
                .map(|u| u["id"].as_u64().unwrap())
                .collect();
        }
        // the naval half: the live sea, each ship's motion, damage model and parts; the gun mounts on the hulls
        let navy = {
            let nv = &st["navy"];
            let mut n = Navy::new(4.0);
            n.sea = naval::sea_of(&nv["sea"]);
            n.ships = nv["ships"].as_array().unwrap().iter().map(|s| naval::naval_of(s, &n.sea)).collect();
            n
        };
        h.navy = Some(navy);
        // (seventh pass) the ground war: groundsim's state, groundwar.js's own, the rotary module's transports
        if let Some(gv) = st.get("ground").filter(|g| !g.is_null()) {
            let isles: Vec<GsIsland> = w
                .islands
                .iter()
                .enumerate()
                .map(|(k, i)| GsIsland { id: k as u64, x: i.x, z: i.z, r: i.r, pad: [i.pad.x, i.pad.z], cave: i.cave })
                .collect();
            let names: Vec<(String, u64)> =
                w.islands.iter().enumerate().map(|(k, i)| (i.name.clone(), k as u64)).collect();
            let terrain: Rc<dyn Fn(f64, f64) -> f64> = Rc::new(move |x, z| zone.borrow_mut().terrain_h(x, z));
            let host = THost { t: h.mt.clone(), consts: consts.clone() };
            let rich = Some(RichOpt { r: gw_t::RICH_R, max: Some(gw_t::RICH_MAX) });
            let sim = GroundSim::new(terrain, isles, 1980.0, Box::new(host), rich, true, false);
            let mut gw = GroundWar::new(sim, [5e4, 5e4, 5e4]);
            h.mt.borrow_mut().live = false;
            gs_load(&mut gw.sim, &gv["gs"], &h.mt);
            load_ground(&mut gw, &gv["gw"], &names, &h.mt, &cur, h.people.as_ref());
            let mut pg = gv["gs"].clone();
            strip_log(&mut pg);
            drop_taped_care(&gs_json(&gw.sim), &mut pg);
            cmp(
                &mut acc,
                &json!({ "gs": gs_json(&gw.sim), "gw": ground_json(&gw) }),
                &json!({ "gs": pg, "gw": no_q(&gv["gw"]) }),
                &format!("{name} the ground war loaded"),
            );
            h.trans = gv["trans"].as_array().cloned().unwrap_or_default();
            h.gw = Some(gw);
        }
        for u in st["units"].as_array().unwrap().iter().filter(|u| u["dims"].as_bool() == Some(true)) {
            let lp = u["guns"]
                .as_array()
                .unwrap()
                .iter()
                .map(|g| (naval::v3(&g["lp"]), g["onHull"].as_bool().unwrap()))
                .collect();
            h.gun_lp.insert(u["id"].as_u64().unwrap(), lp);
        }
        let mut d = Replay { v: draws.clone(), i: cur.clone() };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            w.update(i["dt"].as_f64().unwrap(), &pl, i["peace"].as_bool().unwrap(), RedPlans::Own, &mut h, &mut d);
        }));
        if let Err(e) = r {
            bad.push(format!("{name}: panicked: {:?} {:?}", e.downcast_ref::<String>(), e.downcast_ref::<&str>()));
            bad.extend(h.bad.iter().take(5).cloned());
            continue;
        }
        steps += 1;
        let has_gw = h.gw.is_some();
        dice += draws.len();
        if h.k != tape.len() {
            h.bad.push(format!("{name}: {} of {} tape entries called", h.k, tape.len()));
        }
        if cur.get() != draws.len() {
            h.bad.push(format!("{name}: {} of {} dice drawn", cur.get(), draws.len()));
        }
        // the phase marks: the dice cursor and the tape at each boundary
        for m in o["marks"].as_array().unwrap() {
            let mn = m[0].as_str().unwrap();
            match h.marks.iter().find(|x| x.0 == mn) {
                Some(x) if x.1 == m[1].as_u64().unwrap() as usize && x.2 == m[2].as_u64().unwrap() as usize => {}
                Some(x) => h.bad.push(format!(
                    "{name}: at {mn} the port's dice / tape {} / {}, the JS's {} / {}",
                    x.1, x.2, m[1], m[2]
                )),
                None => h.bad.push(format!("{name}: no mark {mn}")),
            }
        }
        // the dice the port drew itself (outside the taped calls)
        // (seventh pass: the ground war's calls are the port's too where the step has its state; a landing's stick's
        // own dice, the rotary module's, inside GW.update, are not)
        // (eighth pass: the rotary module's calls are the port's where the step has its state; the people's, the deck
        // crew's and the models' dice inside them are not)
        let has_rot = h.rot.is_some();
        let has_air = h.air.is_some();
        let ported = |f: &Value| {
            f == "ships"
                || f == "shipHit"
                || (has_gw && ["gw.update", "gw.think", "segHit", "gwBlast"].iter().any(|g| f == *g))
                || (has_rot && ["rot.update", "rot.tick", "makeAir"].iter().any(|g| f == *g))
                || (has_air && ["air.update", "air.frame", "air.think", "deck.update"].iter().any(|g| f == *g))
                || (has_rot && f == "chooseLZ")
                || ["wet", "nearestWater", "path"].iter().any(|g| f == *g)
        };
        // (ninth pass: the people's squads draw their own dice on squad.rs)
        let people_on = h.people.is_some();
        let rt_dice: usize = if has_rot {
            tape.iter()
                .filter_map(|e| e["rt"].as_array())
                .flatten()
                .filter(|x| rt_taped(x[0].as_str().unwrap_or("")) && !(x[0] == "model" && x[1][0] == "wasp"))
                .filter(|x| !(people_on && (x[0] == "squad" || x[0].as_str().unwrap_or("").starts_with("q."))))
                .filter(|x| x[0] != "model")
                .map(|x| x[3].as_u64().unwrap_or(0) as usize)
                .sum()
        } else {
            0
        };
        rt_taped_dice += rt_dice;
        let at_dice: usize = if has_air {
            tape.iter()
                .filter_map(|e| e["at"].as_array())
                .flatten()
                .filter(|x| x[0] == "model")
                .map(|x| x[3].as_u64().unwrap_or(0) as usize)
                .sum()
        } else {
            0
        };
        let stick_dice: usize = tape
            .iter()
            .filter_map(|e| e["mt"].as_array())
            .flatten()
            .filter(|m| m["f"] == "stick.update")
            .map(|m| (m["d"][1].as_u64().unwrap() - m["d"][0].as_u64().unwrap()) as usize)
            .sum();
        for e in tape {
            let p = ported(&e["f"]) || ["deckY", "shipAt", "feed", "presence"].iter().any(|g| e["f"] == *g);
            *entries.entry(if p { "port" } else { "tape" }).or_default() += 1;
        }
        let taped: usize = stick_dice
            + rt_dice
            + at_dice
            + tape
                .iter()
                .filter(|e| e["dice"].is_array() && !ported(&e["f"]))
                .map(|e| (e["dice"][1].as_u64().unwrap() - e["dice"][0].as_u64().unwrap()) as usize)
                .sum::<usize>();
        own_dice += draws.len() - taped;
        for (got, want, at) in &h.pre {
            cmp(&mut pre_acc, got, want, at);
        }
        for (k, v) in h.calls {
            *calls.entry(k).or_default() += v;
        }
        bad.extend(h.bad);
        // the state after
        let after = &o["state"];
        let at = |k: &str| format!("{name} {k}");
        cmp(
            &mut acc,
            &glob_json(&w, h.want_t),
            &json!({ "time": after["time"], "econT": after["econT"], "thinkT": after["thinkT"],
            "raidT": after["raidT"], "transT": after["transT"], "freightT": after["freightT"], "over": after["over"],
            "researchHold": after["researchHold"], "carrier": after["carrier"], "enemyCarrier": after["enemyCarrier"],
            "battleship": after["battleship"], "deckWantT": after["deckWantT"] }),
            &at("glob"),
        );
        cmp(
            &mut acc,
            &json!({ "mat": w.p.mat, "fuel": w.p.fuel }),
            &json!({ "mat": after["P"]["mat"], "fuel": after["P"]["fuel"] }),
            &at("P"),
        );
        cmp(&mut acc, &json!({ "mat": w.e.mat, "fuel": w.e.fuel, "bship": w.e.bship }), &after["E"], &at("E"));
        cmp(&mut acc, &sorted_done(tech_json(&w)), &sorted_done(after["tech"].clone()), &at("tech"));
        let au = after["units"].as_array().unwrap();
        acc.eq(
            w.units.iter().map(|u| u.id).collect::<Vec<_>>(),
            au.iter().map(|u| u["id"].as_u64().unwrap()).collect(),
            || at("unit order"),
        );
        for (u, v) in w.units.iter().zip(au) {
            let gj = unit_json(u);
            cmp(&mut acc, &gj, &norm_unit(v.clone(), &gj), &at(&format!("unit {}", u.id)));
        }
        {
            // the removed units still named (compared by id: the port keeps only those still named after its removal)
            let named: Vec<u64> =
                after["ghosts"].as_array().unwrap().iter().map(|g| g["id"].as_u64().unwrap()).collect();
            for g in after["ghosts"].as_array().unwrap() {
                let id = g["id"].as_u64().unwrap();
                match w.ghosts.iter().find(|u| u.id == id) {
                    Some(u) => {
                        let gj = unit_json(u);
                        cmp(&mut acc, &gj, &norm_unit(g.clone(), &gj), &at(&format!("ghost {id}")));
                    }
                    None => bad.push(format!("{name}: ghost {id} not kept")),
                }
            }
            for u in &w.ghosts {
                if !named.contains(&u.id) {
                    bad.push(format!("{name}: ghost {} kept, the JS names none", u.id));
                }
            }
        }
        for (k, (isl, v)) in w.islands.iter().zip(after["islands"].as_array().unwrap()).enumerate() {
            cmp(&mut acc, &island_json(isl), &norm_island(v.clone()), &at(&format!("island {k}")));
        }
        cmp(&mut acc, &json!(w.proj.iter().map(proj_json).collect::<Vec<_>>()), &after["proj"], &at("proj"));
        def_compare(&mut acc, &w.defence, &after["def"], &|k: &str| at(&format!("def {k}")));
        // the ships' naval half after the step
        let navy = h.navy.as_ref().unwrap();
        decks += h.decks;
        for s in after["navy"]["ships"].as_array().unwrap() {
            let id = s["id"].as_u64().unwrap();
            match navy.ship(id) {
                Some(n) => cmp(&mut acc, &naval_json(n), &naval_want(s), &at(&format!("naval {id}"))),
                None => bad.push(format!("{name}: the naval port has no ship {id}")),
            }
        }
        // (seventh pass) the ground war after the step
        if let Some(gw) = h.gw.as_mut() {
            // (what the war did to the squad proxies' records: the ground war reads it at its next call)
            ngc_war::groundwar::onwar::proxies_in(gw, &w);
            let gw = &*gw;
            let ga = &after["ground"];
            let mut pg = ga["gs"].clone();
            strip_log(&mut pg);
            let got = gs_json(&gw.sim);
            drop_taped_full(&got, &mut pg);
            drop_taped_care(&got, &mut pg);
            cmp(&mut acc, &got, &pg, &at("ground gs"));
            cmp(&mut acc, &ground_json(gw), &no_q(&ga["gw"]), &at("ground gw"));
            // (the transports there before and after the step: their LZ and hot check)
            for t in ga["trans"].as_array().unwrap() {
                let tat = at(&format!("ground transport {}", t["id"]));
                let tid = t["id"].as_u64().unwrap();
                if let Some(rot) = h.rot.as_ref() {
                    // (eighth pass) the rotary module's own: its LZ, the ground war's hot check
                    match rot.unit(tid) {
                        Some(r) => {
                            let lz = r.lz.as_ref().map(|l| json!([l.x, l.z]));
                            cmp(&mut acc, &json!([lz, h.hot.get(&tid)]), &json!([t["lz"], t["hotChecked"]]), &tat);
                        }
                        None => bad.push(format!("{tat}: not in the port's rotary module")),
                    }
                } else if let Some(g) = h.trans.iter().find(|g| g["id"] == t["id"]) {
                    cmp(&mut acc, &json!([g["lz"], g["hotChecked"]]), &json!([t["lz"], t["hotChecked"]]), &tat);
                }
            }
            gw_steps += 1;
        }
        // (eighth pass) the rotary module after the step: each unit it flies (its war record as the port's war has it,
        // ngc-air's state), its crews and squads
        if let Some(rot) = h.rot.as_ref() {
            let mut ra = after["rot"].clone();
            rothost::fix_negz(&mut ra);
            for s in ra["units"].as_array().unwrap() {
                let id = s["id"].as_u64().unwrap();
                // (no dot before the unit: the JS-only fields are listed by their path inside it)
                let rat = format!("{} rotary unit {id}", name.replace('.', "#"));
                let Some(u) = w.unit(id).or_else(|| w.gone.iter().rev().find(|u| u.id == id)) else {
                    bad.push(format!("{rat}: the port's war has no record of it"));
                    continue;
                };
                match rot.unit(id) {
                    Some(r) => {
                        let got = rothost::unit_json(&rotwar::rec_of(u), Some(r), s["squad"].as_u64());
                        rothost::cmp(&mut rot_acc, &got, s, &rat, &mut rot_extra);
                    }
                    None => bad.push(format!("{rat}: not in the port's rotary module")),
                }
            }
            for r in &rot.units {
                if !ra["units"].as_array().unwrap().iter().any(|s| s["id"].as_u64() == Some(r.id)) {
                    bad.push(format!("{name}: the port's rotary module keeps unit {}, the JS's does not", r.id));
                }
            }
            let crews: Vec<Value> = rot.crews.iter().map(|c| json!([c.u, c.q, c.crew])).collect();
            let squads: Vec<Value> = rot
                .squads
                .iter()
                .map(|s| json!({ "q": s.q, "u": s.u, "I": s.isl, "side": s.side, "t": s.t, "gone": s.gone }))
                .collect();
            rothost::cmp(&mut rot_acc, &json!(crews), &ra["crews"], &at("rotary crews"), &mut rot_extra);
            rothost::cmp(&mut rot_acc, &json!(squads), &ra["squads"], &at("rotary squads"), &mut rot_extra);
            if let Some(p) = h.people.as_ref() {
                // (ninth pass) the people's squads after the step, the port's squad.rs
                // (a figure the ground war took is its view now: its size and visibility are the views', not compared)
                let taken = |v: &Value| {
                    let mut v = v.clone();
                    for q in v.as_array_mut().unwrap() {
                        for g in q["figs"].as_array_mut().unwrap() {
                            if g["gw"] == true {
                                let o = g.as_object_mut().unwrap();
                                o.remove("scale");
                                o.remove("visible");
                            }
                        }
                    }
                    v
                };
                cmp(&mut rot_acc, &taken(&people_json(&p.borrow())), &taken(&after["people"]), &at("people"));
            }
            sq_calls += h.sq_n.get();
            rot_steps += 1;
            let t = h.rt.borrow();
            rt_replayed += t.replayed;
            rt_checked += t.checked;
        }
        // (eighth pass) the air war after the step
        if let Some(st) = h.air.as_ref() {
            airkit::air_cmp(&mut air_acc, st, &after["air"], &format!("{name} air"));
            air_steps += 1;
            let t = h.at.borrow();
            at_replayed += t.replayed;
            at_checked += t.checked;
        }
        for (k, v) in h.rot_calls {
            *rot_calls.entry(k).or_default() += v;
        }
        for (k, v) in h.gw_calls {
            *gw_calls.entry(k).or_default() += v;
        }
        mt_n += h.mt_n;
        mt_ai += h.mt_ai;
        mt_care += h.mt_care;
        mt_care_rep += h.mt_care_rep;
        sea_n += h.sea_n;
        deck_ops += h.decks_ops;
        deck_entries += h.deck_entries;
    }
    println!(
        "the rotary module on ngc-air's port in {rot_steps} steps: {rot_calls:?}; {rt_replayed} entries of its tape replayed (the people's squads, the deck crew, the models: {rt_taped_dice} dice), {rt_checked} checked (the war's calls it made; the people's squads on squad.rs: {sq_calls} of those calls)"
    );
    if !rot_extra.is_empty() {
        println!(
            "    (JS-only rotary fields not compared: {})",
            rot_extra.iter().cloned().collect::<Vec<_>>().join(", ")
        );
    }
    println!(
        "{steps} steps; {dice} dice ({own_dice} drawn by the port's own code, the ships' phase and the ships' damage models included); {decks} deck queries answered by the naval port; calls on the tapes: {calls:?}"
    );
    println!("tape entries answered by the port / replayed: {entries:?}");
    println!("the deck on ngc-naval's DeckOps in {deck_ops} updates ({deck_entries} queue entries)");
    println!(
        "the ground war on the port in {gw_steps} steps: {gw_calls:?}; {mt_n} entries of the Marines' tape replayed, {mt_ai} of them the Marine AI's calls answered by the infantry port and checked; field care on the infantry port: {mt_care} steps checked, {mt_care_rep} replayed"
    );
    for b in bad.iter().take(40) {
        println!("{b}");
    }
    let pre_ok = pre_acc.report();
    let ok = acc.report();
    let rot_ok = rot_acc.report();
    println!(
        "the air war on ngc-air's port in {air_steps} steps; {at_replayed} entries of its tape replayed (the models, the sea lanes, the deck crew), {at_checked} checked (the war's calls it made)"
    );
    let air_ok = air_acc.report();
    println!(
        "the sea lanes on ngc-world's nav: {sea_n} queries (compared with the JS's answers: 'the war as each taped call found it')"
    );
    assert!(bad.is_empty(), "{} tape / dice failures", bad.len());
    assert!(pre_ok && ok && rot_ok && air_ok);
}

// ---------------------------------------------------------------- (ninth pass) the people's squads on squad.rs
/// A squad as update.mjs's `peopleOf` records it, into the port's.
fn squad_of(v: &Value) -> (u64, Squad) {
    let f = |x: &Value| x.as_f64().unwrap_or(f64::NAN);
    let figs = v["figs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| Fig {
            x: f(&g["x"]),
            y: f(&g["y"]),
            z: f(&g["z"]),
            yaw: f(&g["yaw"]),
            st: FigSt::parse(g["st"].as_str().unwrap()),
            wp: g["wp"].as_u64().unwrap() as usize,
            path: g["path"].as_array().map(|p| Rc::new(p.iter().map(|q| [f(&q[0]), f(&q[1]), f(&q[2])]).collect())),
            slot: g["slot"].as_array().map(|s| [f(&s[0]), f(&s[1]), f(&s[2])]),
            t: f(&g["t"]),
            ph: f(&g["ph"]),
            delay: f(&g["delay"]),
            fall: f(&g["fall"]),
            l: g["l"].as_array().map_or([0.0; 3], |l| [f(&l[0]), f(&l[1]), f(&l[2])]),
            lyaw: g["lyaw"].as_f64().unwrap_or(0.0),
            lpath: g["lpath"].as_array().map_or(Vec::new(), |p| {
                p.iter()
                    .map(|q| StickPt {
                        x: f(&q[0]),
                        y: f(&q[1]),
                        z: f(&q[2]),
                        yaw: f(&q[3]),
                        g: q[4].as_bool().unwrap(),
                    })
                    .collect()
            }),
            visible: g["visible"].as_bool().unwrap(),
            scale: f(&g["scale"]),
            pose: ("stand", 0.0),
            gw: g["gw"].as_bool().unwrap(),
        })
        .collect();
    let q = Squad {
        figs,
        side: v["side"].as_u64().unwrap() as u8,
        machine: v["kind"] == "machine",
        state: v["state"].as_str().unwrap().into(),
        dead_t: f(&v["deadT"]),
        pose: None,
    };
    (v["q"].as_u64().unwrap(), q)
}
/// The port's squads in `peopleOf`'s shape.
fn people_json(p: &SquadPool) -> Value {
    let o = |x: f64| if x.is_nan() { Value::Null } else { json!(x) };
    Value::Array(
        p.squads
            .iter()
            .map(|(k, q)| {
                let figs: Vec<Value> = q
                    .figs
                    .iter()
                    .map(|g| {
                        let stuck = !g.lpath.is_empty();
                        json!({ "st": g.st.as_str(), "x": g.x, "y": g.y, "z": g.z, "yaw": g.yaw, "wp": g.wp,
                            "path": g.path.as_ref().map(|p| p.to_vec()), "slot": g.slot, "t": g.t, "ph": g.ph, "delay": g.delay, "fall": g.fall,
                            "l": if stuck { json!(g.l) } else { Value::Null }, "lyaw": if stuck { json!(g.lyaw) } else { Value::Null },
                            "lpath": if stuck { json!(g.lpath.iter().map(|s| json!([s.x, s.y, s.z, o(s.yaw), s.g])).collect::<Vec<_>>()) } else { Value::Null },
                            "visible": g.visible, "scale": g.scale, "gw": g.gw })
                    })
                    .collect();
                json!({ "q": k, "side": q.side, "kind": if q.machine { "machine" } else { "marine" }, "state": q.state, "deadT": q.dead_t, "figs": figs })
            })
            .collect(),
    )
}
/// A landing's squad handle (`q`, ninth pass: how the port finds the stick's squad) is not the ground war's state.
fn no_q(v: &Value) -> Value {
    let mut v = v.clone();
    if let Some(ls) = v["landings"].as_array_mut() {
        for l in ls {
            l.as_object_mut().unwrap().remove("q");
        }
    }
    v
}

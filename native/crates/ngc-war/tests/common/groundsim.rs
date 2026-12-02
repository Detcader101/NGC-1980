//! The ground war's state and the TAPE of the Marines' domain as tools/golden/war/gen/gsstate.mjs writes them: the
//! replay harness of tests/groundsim.rs (and the ground war's glue tests on it).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::Acc;
use super::jsoncmp::cmp;
use super::runaway::{a2, a3, f, ht_json, ht_of, mbt_json, mbt_of, on, strider_json, strider_of};
use super::squad::{
    ai_json, ai_load, j2, jo, kid, kid_json, kid_opt, leak, order_json, order_of, st_str, taken_json, taken_load,
};
use ngc_core::rng::Mulberry32;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_infantry::fieldcare::{CareBattle, CareJob, CareSquad};
use ngc_war::dice::Dice;
use ngc_war::groundwar::groundsim::*;
use ngc_war::groundwar::infantry::{InfantryAi, InfantryBody, view_of};
use ngc_war::groundwar::marines::{CareState, InfantryCare, Shared, care_unit};
use ngc_war::groundwar::mbttrack::TrackDrive;
use ngc_war::runaway::mbt::{Mbt, mbt_params};
use ngc_war::runaway::rwworld::{Obstacle, Taken, World, sandbox_height, sandbox_island};
use ngc_war::runaway::sandbox::{Cadence, Ev, SbEvent};
use ngc_war::runaway::squadai::{Order, Sound, Unit, UnitKind, Weapon};
use ngc_war::runaway::{hovertank as ht, mbt, strider};
use serde_json::json;

// ------------------------------------------------------------------------------------------------- the tape
#[derive(Debug, Default)]
pub struct Tape {
    pub e: Vec<Value>,
    pub pos: usize,
    /// argument and order mismatches (the frame's report)
    pub bad: Vec<String>,
    pub n: usize,
    pub at: String,
    /// loading: the factory makes objects without the tape
    pub live: bool,
    /// values the port's own code answered on the tape's entries (the infantry adapter's)
    pub checked: usize,
    /// bodies carrying the JS's NaN stance clock, run on the infantry port (see CBody: left on the tape before the
    /// seventh pass)
    pub nan_clock: usize,
    /// Marine AI calls answered by the infantry port and checked (ninth pass; the tape before)
    pub ai: usize,
    /// field care on the infantry port: its shared state (the THost's), the battles replayed from the tape instead, and
    /// the steps checked / replayed (ninth pass)
    pub care_shared: Option<Rc<RefCell<Shared>>>,
    pub care_taped: Vec<usize>,
    pub care: usize,
    pub care_replayed: usize,
    /// a battle's field care was replayed from the tape since the state was loaded (the module's counters are the JS's)
    pub care_dirty: bool,
}
pub type T = Rc<RefCell<Tape>>;
impl Tape {
    pub fn next(&mut self, f: &str) -> Value {
        let e = self
            .e
            .get(self.pos)
            .cloned()
            .unwrap_or_else(|| panic!("{}: the port called {f}; the JS's tape has ended", self.at));
        let g = e["f"].as_str().unwrap();
        assert_eq!(g, f, "{}: tape entry {}: the JS called {g}, the port {f}", self.at, self.pos);
        self.pos += 1;
        e
    }
    pub fn peek(&self) -> Option<&str> {
        self.e.get(self.pos).map(|e| e["f"].as_str().unwrap())
    }
    /// what the port's own code answered (or left) against what the JS recorded under `key`
    pub fn res(&mut self, e: &Value, key: &str, got: Value) {
        let mut a = Acc::new("results", Tol::DEFAULT);
        cmp(&mut a, &got, &e[key], &format!("{} tape {} {} {key}", self.at, self.pos - 1, e["f"]));
        self.n += a.n;
        self.checked += a.n;
        if a.bad > 0 {
            self.bad.extend(a.mismatch);
        }
    }
    /// the port's arguments against the JS's
    pub fn args(&mut self, e: &Value, got: Value) {
        let mut a = Acc::new("args", Tol::DEFAULT);
        cmp(&mut a, &got, &e["a"], &format!("{} tape {} {}", self.at, self.pos - 1, e["f"]));
        self.n += a.n;
        if a.bad > 0 {
            self.bad.extend(a.mismatch);
        }
    }
}

pub fn body_of(v: &Value) -> MarBody {
    let s = |k: &str| v[k].as_str().unwrap().to_string();
    let h = f64s(&v["hp"]);
    MarBody {
        x: f(&v["x"]),
        y: f(&v["y"]),
        z: f(&v["z"]),
        yaw: f(&v["yaw"]),
        vx: f(&v["vx"]),
        vz: f(&v["vz"]),
        speed: f(&v["speed"]),
        alive: v["alive"].as_bool().unwrap(),
        able: v["able"].as_bool().unwrap(),
        why: s("why"),
        laws: f(&v["laws"]),
        gl: f(&v["gl"]),
        frags: f(&v["frags"]),
        hp: std::array::from_fn(|i| h[i]),
        stance: s("stance"),
        stance_from: s("stanceFrom"),
        stance_to: s("stanceTo"),
        stance_t: f(&v["stanceT"]),
        gait: f(&v["gait"]),
        wounded: f(&v["wounded"]),
        mags: f(&v["mags"]),
    }
}
/// `bodyFull` of a body left on the tape (CBody) is not the port's: dropped from what the JS recorded wherever the
/// port's state has none.
pub fn drop_taped_full(got: &Value, want: &mut Value) {
    match (got, want) {
        (Value::Object(g), Value::Object(w)) => {
            if g.get("bodyFull") == Some(&Value::Null) && w.contains_key("bodyFull") {
                w.insert("bodyFull".into(), Value::Null);
            }
            for (k, wv) in w.iter_mut() {
                if let Some(gv) = g.get(k) {
                    drop_taped_full(gv, wv);
                }
            }
        }
        (Value::Array(g), Value::Array(w)) => {
            for (gv, wv) in g.iter().zip(w.iter_mut()) {
                drop_taped_full(gv, wv);
            }
        }
        _ => {}
    }
}
pub fn body_json(b: &MarBody) -> Value {
    json!({ "x": b.x, "y": b.y, "z": b.z, "yaw": b.yaw, "vx": b.vx, "vz": b.vz, "speed": b.speed, "alive": b.alive, "able": b.able,
        "why": b.why, "laws": b.laws, "gl": b.gl, "frags": b.frags, "hp": b.hp, "stance": b.stance, "stanceFrom": b.stance_from,
        "stanceTo": b.stance_to, "stanceT": b.stance_t, "gait": b.gait, "wounded": b.wounded, "mags": b.mags })
}
pub fn mai_of(v: &Value) -> Option<MarAi> {
    if v.is_null() {
        return None;
    }
    Some(MarAi {
        mv: if v["move"].is_null() { None } else { Some(a2(&v["move"])) },
        pace: v["pace"].as_str().unwrap().into(),
        pace_v: on(&v["paceV"]),
        stance: v["stance"].as_str().unwrap().into(),
        face: on(&v["face"]),
        aim: if v["aim"].is_null() { None } else { Some(a3(&v["aim"])) },
        aim_id: kid_opt(&v["aimId"]),
        fire: v["fire"].as_str().map(String::from),
        law: v["law"].as_bool().unwrap(),
        frag: v["frag"].as_bool().unwrap(),
        supp: f(&v["supp"]),
        state: v["state"].as_str().unwrap().into(),
    })
}
pub fn mai_json(a: &Option<MarAi>) -> Value {
    match a {
        None => Value::Null,
        Some(a) => {
            json!({ "move": j2(a.mv), "pace": a.pace, "paceV": jo(a.pace_v), "stance": a.stance, "face": jo(a.face),
            "aim": a.aim, "aimId": a.aim_id.as_ref().map_or(Value::Null, kid_json), "fire": a.fire, "law": a.law, "frag": a.frag,
            "supp": a.supp, "state": a.state })
        }
    }
}
pub fn cas_of(v: &Value) -> Option<Cas> {
    if v.is_null() {
        None
    } else {
        Some(Cas {
            held: v["held"].as_bool().unwrap(),
            carry: v["carry"].as_u64(),
            to_huey: if v["toHuey"].is_null() { None } else { Some(a2(&v["toHuey"])) },
            walk_ccp: v["walkCCP"].as_bool().unwrap(),
        })
    }
}
pub fn crawl_of(v: &Value) -> Option<Crawl> {
    if v.is_null() {
        None
    } else {
        Some(Crawl { vx: f(&v["vx"]), vz: f(&v["vz"]), walk: v["walk"].as_bool().unwrap() })
    }
}
pub fn crawl_json(c: &Option<Crawl>) -> Value {
    c.map_or(Value::Null, |c| json!({ "vx": c.vx, "vz": c.vz, "walk": c.walk }))
}
pub fn rich_of(v: &Value) -> RichView {
    let s = |k: &str| v[k].as_str().unwrap().to_string();
    RichView {
        pos: a3(&v["pos"]),
        vel: a2(&v["vel"]),
        yaw: f(&v["yaw"]),
        aim_yaw: f(&v["aimYaw"]),
        w_yaw: f(&v["wYaw"]),
        cam_yaw: f(&v["camYaw"]),
        speed: f(&v["speed"]),
        stance: s("stance"),
        stance_from: s("stanceFrom"),
        stance_to: s("stanceTo"),
        stance_t: f(&v["stanceT"]),
        gait_phase: f(&v["gaitPhase"]),
        dead: v["dead"].as_bool().unwrap(),
        cause: v["cause"].as_str().map(String::from),
        ko: f(&v["ko"]),
        med_acc: f(&v["medAcc"]),
        inv: v["inv"].as_u64().unwrap(),
    }
}
pub fn rich_json(r: &RichView) -> Value {
    json!({ "pos": r.pos, "vel": r.vel, "yaw": r.yaw, "aimYaw": r.aim_yaw, "wYaw": r.w_yaw, "camYaw": r.cam_yaw, "speed": r.speed,
        "stance": r.stance, "stanceFrom": r.stance_from, "stanceTo": r.stance_to, "stanceT": r.stance_t, "gaitPhase": r.gait_phase,
        "dead": r.dead, "cause": r.cause, "ko": r.ko, "medAcc": r.med_acc, "inv": r.inv })
}
pub fn rhit_of(v: &Value) -> RichHit {
    RichHit {
        kind: v["kind"].as_str().unwrap().into(),
        part: v["part"].as_str().map(String::from),
        dmg: f(&v["dmg"]),
        pen: on(&v["pen"]),
        bleed: on(&v["bleed"]),
        dir: if v["dir"].is_null() { None } else { Some(a3(&v["dir"])) },
        victim_yaw: on(&v["victimYaw"]),
        source: v["source"].as_str().map(String::from),
        range_m: on(&v["rangeM"]),
    }
}
pub fn rhit_json(h: &RichHit) -> Value {
    json!({ "kind": h.kind, "part": h.part, "dmg": h.dmg, "pen": jo(h.pen), "bleed": jo(h.bleed), "dir": h.dir,
        "victimYaw": jo(h.victim_yaw), "source": h.source, "rangeM": jo(h.range_m) })
}
pub fn order_j(o: &Order) -> Value {
    let v = order_json(o);
    json!({ "type": v["type"], "x": v.get("x").cloned().unwrap_or(Value::Null), "z": v.get("z").cloned().unwrap_or(Value::Null),
        "r": v.get("r").cloned().unwrap_or(Value::Null) })
}
pub fn ev_of(v: &Value) -> Ev {
    match v {
        Value::Number(_) => Ev::N(f(v)),
        Value::Bool(b) => Ev::B(*b),
        Value::String(s) => Ev::S(s.clone()),
        Value::Array(_) => Ev::A(f64s(v)),
        _ => Ev::Null,
    }
}
pub fn props_of(v: &Value) -> Vec<(&'static str, Ev)> {
    v.as_object().unwrap().iter().map(|(k, x)| (leak(k), ev_of(x))).collect()
}
pub fn event_json(e: &SbEvent) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("e".into(), json!(e.e));
    m.insert("t".into(), json!(e.t));
    for (k, v) in &e.f {
        m.insert(
            (*k).into(),
            match v {
                Ev::N(x) => json!(x),
                Ev::B(x) => json!(x),
                Ev::S(x) => json!(x),
                Ev::A(x) => json!(x),
                Ev::Null => Value::Null,
            },
        );
    }
    Value::Object(m)
}
pub fn tgt_json(t: &GsTarget) -> Value {
    json!({ "id": kid_json(&t.id), "side": t.side, "kind": t.kind, "x": t.x, "y": t.y, "z": t.z, "vx": jo(t.vx), "vz": jo(t.vz), "h": t.h,
        "alive": t.alive, "firing": jo(t.firing), "cover": jo(t.cover) })
}
pub fn snd_json(s: &Sound) -> Value {
    json!({ "x": s.x, "y": s.y, "z": s.z, "loud": s.loud, "side": s.side, "kind": s.kind, "src": s.src.as_ref().map_or(Value::Null, kid_json) })
}

// ------------------------------------------------------------------------------------------------- the Marines' bodies
/// A Marine's body on the infantry port (ngc_war::groundwar::infantry::InfantryBody), checked against the JS's tape:
/// each body call groundsim makes is the next entry of the tape (the JS's order and arguments); the port's answer and
/// the body it leaves are compared with what the JS recorded (Tape::res). The body goes on from the PORT's state.
#[derive(Debug)]
pub struct CBody {
    id: u64,
    real: InfantryBody,
    t: T,
    /// counted once as a body that carries the JS's NaN stance clock (see `nan_clock`)
    taped: Cell<bool>,
}
impl CBody {
    /// JS DEFECT carried: groundsim.js copies the rich rifleman's stance clock into a body that never changed stance
    /// itself (`M.stanceT = S.stanceT` with `M.stanceDur` unset), so marine.js's next step makes it NaN
    /// (`stanceT + dt / undefined`) and the body's stance freezes. The infantry port carries the NaN clock
    /// (`Marine::stance_t` / `set_stance_t`, seventh pass): such a body runs on the implementation like any other and
    /// is only counted here (it was left on the JS's tape before).
    fn nan_clock(&self) {
        if !self.taped.get() && self.real.st().stance_t.is_nan() {
            self.taped.set(true);
            self.t.borrow_mut().nan_clock += 1;
        }
    }
}
impl MarineBody for CBody {
    fn st(&self) -> &MarBody {
        self.real.st()
    }
    fn st_mut(&mut self) -> &mut MarBody {
        self.real.st_mut()
    }
    fn height(&self) -> f64 {
        let e = {
            let mut t = self.t.borrow_mut();
            let e = t.next("body.height");
            t.args(&e, json!([self.id]));
            e
        };
        self.nan_clock();
        let r = self.real.height();
        self.t.borrow_mut().res(&e, "r", json!(r));
        r
    }
    fn step(&mut self, dt: f64, c: &BodyCmd, env: &dyn Fn(f64, f64) -> f64) {
        let e = {
            let mut t = self.t.borrow_mut();
            let e = t.next("body.step");
            t.args(&e, json!([self.id, dt, { "vx": jo(c.vx), "vz": jo(c.vz), "stance": c.stance, "face": jo(c.face), "crawl": c.crawl }]));
            e
        };
        self.nan_clock();
        self.real.step(dt, c, env);
        self.t.borrow_mut().res(&e, "s", body_json(self.real.st()));
    }
    fn seg_hit(&self, a: [f64; 3], b: [f64; 3], pad: f64) -> f64 {
        let e = {
            let mut t = self.t.borrow_mut();
            let e = t.next("body.segHit");
            t.args(&e, json!([self.id, a[0], a[1], a[2], b[0], b[1], b[2], pad]));
            e
        };
        self.nan_clock();
        let r = self.real.seg_hit(a, b, pad);
        self.t.borrow_mut().res(&e, "r", json!(r));
        r
    }
    fn hit(&mut self, h: &BodyHitIn) -> BodyHit {
        let e = {
            let mut t = self.t.borrow_mut();
            let e = t.next("body.hit");
            t.args(&e, json!([self.id, { "point": h.point, "hp": h.hp, "kind": h.kind, "why": h.why, "part": null }]));
            e
        };
        self.nan_clock();
        let r = self.real.hit(h);
        let mut t = self.t.borrow_mut();
        t.res(&e, "r", json!({ "part": r.part, "kia": r.kia, "wia": r.wia }));
        t.res(&e, "s", body_json(self.real.st()));
        r
    }
    fn part_at(&self, p: [f64; 3]) -> String {
        let e = {
            let mut t = self.t.borrow_mut();
            let e = t.next("partAt");
            t.args(&e, json!([self.id, p]));
            e
        };
        self.nan_clock();
        let r = self.real.part_at(p);
        self.t.borrow_mut().res(&e, "r", json!(r));
        r
    }
    fn infantry(&self) -> Option<&InfantryBody> {
        Some(&self.real)
    }
}

/// A battle's Marine squad AI on the infantry port (ngc_war::groundwar::infantry::InfantryAi), checked against the JS's
/// tape (ninth pass; the tape answered these calls before): each AI call groundsim makes is the next entry of the tape
/// (the JS's order and arguments), and what the port's AI leaves (the members' views, their suppression, a steering
/// velocity, the cover spots claimed on the battle's world) is compared with what the JS recorded. The AI goes on from
/// the PORT's state (loaded whole with the ground war's: `load`).
#[derive(Debug)]
pub struct CAi {
    isle: u64,
    pub real: InfantryAi,
    t: T,
}
/// The JS's `views(AI)`: every squad's members in order, each with his view (`ai.fire` false, the host's peace, as
/// null: the views the port keeps cannot tell them apart and the AI never does).
fn ai_views(ai: &InfantryAi) -> Value {
    let mut out = Vec::new();
    for sq in ai.ai.state["squads"].as_array().unwrap() {
        for i in sq["members"].as_array().unwrap() {
            let i = i.as_u64().unwrap() as usize;
            out.push(json!([ai.ids[i], mai_json(&Some(view_of(&ai.ai.member(i)["ai"])))]));
        }
    }
    Value::Array(out)
}
fn ai_supps(ai: &InfantryAi) -> Value {
    let mut out = Vec::new();
    for sq in ai.ai.state["squads"].as_array().unwrap() {
        for i in sq["members"].as_array().unwrap() {
            let i = i.as_u64().unwrap() as usize;
            out.push(json!([ai.ids[i], ai.ai.member(i)["ai"]["supp"]]));
        }
    }
    Value::Array(out)
}
fn fire_false_as_null(v: &mut Value) {
    for e in v.as_array_mut().unwrap() {
        if e[1]["fire"] == json!(false) {
            e[1]["fire"] = Value::Null;
        }
    }
}
impl CAi {
    fn enter(&self, f: &str, a: Value) -> Value {
        let mut t = self.t.borrow_mut();
        let e = t.next(f);
        t.args(&e, a);
        t.ai += 1;
        e
    }
    fn views(&self, e: &Value, s: &Value) {
        let mut want = s.clone();
        fire_false_as_null(&mut want);
        let mut w = e.clone();
        w["s"] = want;
        self.t.borrow_mut().res(&w, "s", ai_views(&self.real));
    }
}
impl MarineAi for CAi {
    fn add_squad(&mut self, id: &str, side: u8, members: &[u64], order: &Order, units: &mut [GsUnit]) {
        let e = self.enter("ai.addSquad", json!([self.isle, id, side, members, order_j(order)]));
        self.real.add_squad(id, side, members, order, units);
        self.views(&e, &e["s"]);
    }
    fn add_member(&mut self, id: &str, m: u64, units: &mut [GsUnit]) {
        let e = self.enter("ai.addMember", json!([self.isle, id, m]));
        self.real.add_member(id, m, units);
        self.views(&e, &e["s"]);
    }
    fn order(&mut self, id: &str, order: &Order, units: &mut [GsUnit]) {
        let e = self.enter("ai.order", json!([self.isle, id, order_j(order)]));
        self.real.order(id, order, units);
        self.views(&e, &e["s"]);
    }
    fn hear(&mut self, s: &Sound) {
        self.enter("ai.hear", json!([self.isle, snd_json(s)]));
        self.real.hear(s);
    }
    fn near_miss(&mut self, id: u64, k: f64, units: &mut [GsUnit]) {
        let e = self.enter("ai.nearMiss", json!([self.isle, id, k]));
        self.real.near_miss(id, k, units);
        self.t.borrow_mut().res(&e, "s", ai_supps(&self.real));
    }
    fn casualty(&mut self, id: u64, kind: &str, units: &mut [GsUnit]) {
        let e = self.enter("ai.casualty", json!([self.isle, id, kind]));
        self.real.casualty(id, kind, units);
        self.t.borrow_mut().res(&e, "s", ai_supps(&self.real));
    }
    fn update(&mut self, dt: f64, targets: &[GsTarget], units: &mut [GsUnit], world: &World) {
        let e = self.enter("ai.update", json!([self.isle, dt, targets.iter().map(tgt_json).collect::<Vec<_>>()]));
        self.real.update(dt, targets, units, world);
        self.views(&e, &e["s"]["views"]);
        // the cover spots claimed on the battle's world (the machines' and the Marines')
        let mut w = e.clone();
        w["taken"] = e["s"]["taken"].clone();
        self.t.borrow_mut().res(&w, "taken", taken_json(world));
    }
    fn steer_vel(&mut self, id: u64, speed: f64, units: &[GsUnit], world: &World) -> [f64; 2] {
        let e = self.enter("ai.steerVel", json!([self.isle, id, speed]));
        let r = self.real.steer_vel(id, speed, units, world);
        self.t.borrow_mut().res(&e, "r", json!(r));
        r
    }
    fn unit_gone(&mut self, u: &GsUnit, squad: Option<&str>) {
        self.real.unit_gone(u, squad);
    }
    fn infantry(&self) -> Option<&InfantryAi> {
        Some(&self.real)
    }
    fn infantry_mut(&mut self) -> Option<&mut InfantryAi> {
        Some(&mut self.real)
    }
}

#[derive(Debug)]
pub struct TRich {
    id: u64,
    st: RichView,
    t: T,
}
impl TRich {
    fn call(&mut self, f: &str, a: Value) -> Value {
        let mut t = self.t.borrow_mut();
        let e = t.next(f);
        let mut args = vec![json!(self.id)];
        args.extend(a.as_array().unwrap().iter().cloned());
        t.args(&e, Value::Array(args));
        if !e["s"].is_null() {
            self.st = rich_of(&e["s"]);
        }
        e
    }
}
impl RichMarine for TRich {
    fn st(&self) -> &RichView {
        &self.st
    }
    fn st_mut(&mut self) -> &mut RichView {
        &mut self.st
    }
    fn place(&mut self, x: f64, z: f64, yaw: f64, _b: &MarBody, _env: &dyn Fn(f64, f64) -> f64) {
        self.call("rich.place", json!([x, z, yaw]));
    }
    fn step(
        &mut self,
        dt: f64,
        _a: &MarAi,
        _env: &dyn Fn(f64, f64) -> f64,
        steer: [f64; 2],
        w: &Want,
    ) -> Vec<RichShot> {
        let want = json!({ "fire": w.fire, "aim": w.aim, "supp": w.supp, "gap": w.gap, "burstS": w.burst_s, "pause": w.pause,
            "crawl": crawl_json(&w.crawl) });
        let e = self.call("rich.step", json!([dt, steer, want]));
        e["r"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| RichShot {
                x: f(&s["x"]),
                y: f(&s["y"]),
                z: f(&s["z"]),
                dir: a3(&s["dir"]),
                v: f(&s["v"]),
                weapon: s["weapon"].as_str().map(String::from),
            })
            .collect()
    }
    fn hit(&mut self, h: &RichHit) {
        self.call("rich.hit", json!([rhit_json(h)]));
    }
    fn med_hit(&mut self, h: &RichHit) {
        self.call("rich.medHit", json!([rhit_json(h)]));
    }
    fn med_step(&mut self, dt: f64) {
        self.call("rich.medStep", json!([dt]));
    }
    fn state(&mut self) -> String {
        self.call("rich.state", json!([]))["r"].as_str().unwrap().into()
    }
    fn rounds_left(&mut self) -> f64 {
        f(&self.call("rich.roundsLeft", json!([]))["r"])
    }
    fn bleed_rate(&mut self) -> f64 {
        f(&self.call("rich.bleedRate", json!([]))["r"])
    }
    fn pain(&mut self) -> f64 {
        f(&self.call("rich.pain", json!([]))["r"])
    }
}

// ------------------------------------------------------------------------------------------------- field care
/// Casualty care on the infantry port (ngc_war::groundwar::marines::InfantryCare), checked against the JS's tape
/// (ninth pass; the tape answered `FC.step` before): each callback field care makes into the ground war is the next
/// entry of the tape (the JS's order and arguments; `rtd`'s answer compared), and what the step leaves (the men's
/// intent, casualty views, crawls, kits; groundsim's generator) is compared with the JS's `fc.end`. Field care's own
/// state (the full casualty records, the squads' jobs and clocks, the CCP cache) is loaded with the ground war's
/// (`care_load`). A battle with a rich Marine on it (his models are still the tape's: `TRich`) or a job for an outside
/// patient is replayed from the tape as before (`Tape::care_taped`, counted).
#[derive(Debug)]
pub struct CFc {
    t: T,
    real: InfantryCare,
}
/// The tape's field care: its callbacks replayed into the ground war, the men's views and the generator's cursor
/// taken from `fc.end`.
fn replay_fc(t: &T, gs: &mut dyn CareHost) {
    loop {
        let f0 =
            t.borrow().peek().map(String::from).unwrap_or_else(|| panic!("field care: the tape ended inside FC.step"));
        let e = t.borrow_mut().next(&f0);
        let a = &e["a"];
        match f0.as_str() {
            "cb.kill" => gs.kill(a[0].as_u64().unwrap(), a[1].as_str().unwrap()),
            "cb.rtd" => {
                let r = gs.rtd(a[0].as_u64().unwrap(), f(&a[1]));
                if Some(r) != e["r"].as_bool() {
                    let mut tt = t.borrow_mut();
                    let at = tt.at.clone();
                    tt.bad.push(format!("{at}: rtd answered {r}, the JS {}", e["r"]));
                }
            }
            "cb.drag" => gs.drag(a[0].as_u64().unwrap(), f(&a[1]), f(&a[2]), f(&a[3])),
            "cb.carry" => gs.carry(a[0].as_u64().unwrap(), a[1].as_u64(), a[2].as_u64()),
            "cb.ev" => gs.ev(leak(a[0].as_str().unwrap()), props_of(&a[1])),
            "cb.kitOf" => {
                gs.kit_of(a[0].as_u64().unwrap());
            }
            "cb.patients" => gs.patients(a[0].as_u64().unwrap()),
            "fc.end" => {
                let s = &e["s"];
                let want = s["r"].as_u64().unwrap() as u32;
                let r = gs.rng();
                let mut n = 0;
                while r.state() != want {
                    r.next_f64();
                    n += 1;
                    assert!(n < 100_000, "field care: groundsim's generator never reaches the JS's cursor");
                }
                for v in s["units"].as_array().unwrap() {
                    let id = v[0].as_u64().unwrap();
                    let x = &v[1];
                    if let Some(u) = gs.units_mut().iter_mut().find(|u| u.id == id) {
                        let m = u.mar_mut();
                        m.ai = mai_of(&x["ai"]);
                        m.cas = cas_of(&x["cas"]);
                        m.crawl = crawl_of(&x["crawl"]);
                        m.kit = x["kit"].as_u64();
                        if let Some(r) = m.rich.as_mut() {
                            *r.st_mut() = rich_of(&x["rich"]);
                        }
                    }
                }
                return;
            }
            o => panic!("field care: the JS called {o} inside FC.step and the port did not"),
        }
    }
}
fn ev_json(fl: &[(&'static str, Ev)]) -> Value {
    let mut m = serde_json::Map::new();
    for (k, v) in fl {
        m.insert(
            (*k).into(),
            match v {
                Ev::N(x) => json!(x),
                Ev::B(x) => json!(x),
                Ev::S(x) => json!(x),
                Ev::A(x) => json!(x),
                Ev::Null => Value::Null,
            },
        );
    }
    Value::Object(m)
}
/// The ground war as field care sees it, each callback checked against the next entry of the tape.
struct CheckCare<'a> {
    inner: &'a mut dyn CareHost,
    t: T,
}
impl CheckCare<'_> {
    fn enter(&self, f: &str, a: Value) -> Value {
        let mut t = self.t.borrow_mut();
        let e = t.next(f);
        t.args(&e, a);
        e
    }
}
impl CareHost for CheckCare<'_> {
    fn kill(&mut self, id: u64, why: &str) {
        self.enter("cb.kill", json!([id, why]));
        self.inner.kill(id, why);
    }
    fn rtd(&mut self, id: u64, k: f64) -> bool {
        let e = self.enter("cb.rtd", json!([id, k]));
        let r = self.inner.rtd(id, k);
        self.t.borrow_mut().res(&e, "r", json!(r));
        r
    }
    fn drag(&mut self, id: u64, x: f64, z: f64, yaw: f64) {
        self.enter("cb.drag", json!([id, x, z, yaw]));
        self.inner.drag(id, x, z, yaw);
    }
    fn carry(&mut self, id: u64, m: Option<u64>, from: Option<u64>) {
        self.enter("cb.carry", json!([id, m, from]));
        self.inner.carry(id, m, from);
    }
    fn ev(&mut self, e: &'static str, fl: Vec<(&'static str, Ev)>) {
        self.enter("cb.ev", json!([e, ev_json(&fl)]));
        self.inner.ev(e, fl);
    }
    fn kit_of(&mut self, id: u64) -> u64 {
        self.enter("cb.kitOf", json!([id]));
        self.inner.kit_of(id)
    }
    fn patients(&mut self, island: u64) {
        self.enter("cb.patients", json!([island]));
        self.inner.patients(island);
    }
    fn rng(&mut self) -> &mut Mulberry32 {
        self.inner.rng()
    }
    fn units_mut(&mut self) -> &mut Vec<GsUnit> {
        self.inner.units_mut()
    }
    fn marine_ai(&mut self, b: usize) -> Option<&mut InfantryAi> {
        self.inner.marine_ai(b)
    }
    fn island_pad(&self, b: usize) -> [f64; 2] {
        self.inner.island_pad(b)
    }
    fn h_at(&self, x: f64, z: f64) -> f64 {
        self.inner.h_at(x, z)
    }
    fn world_at(&self, x: f64, z: f64, f: &mut dyn FnMut(&World)) -> bool {
        self.inner.world_at(x, z, f)
    }
}
impl FieldCare for CFc {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn step(&mut self, b: usize, island: u64, dt: f64, gs: &mut dyn CareHost) {
        {
            let mut t = self.t.borrow_mut();
            let e = t.next("fc.step");
            t.args(&e, json!([island, dt]));
        }
        // (a man made rich during this step: his models are the tape's)
        if gs.units_mut().iter().any(|u| u.b == Some(b) && u.mar.as_ref().is_some_and(|m| m.rich.is_some()))
            && !self.t.borrow().care_taped.contains(&b)
        {
            self.t.borrow_mut().care_taped.push(b);
        }
        if self.t.borrow().care_taped.contains(&b) {
            self.t.borrow_mut().care_replayed += 1;
            self.t.borrow_mut().care_dirty = true;
            replay_fc(&self.t, gs);
            return;
        }
        {
            let mut ck = CheckCare { inner: gs, t: self.t.clone() };
            self.real.step(b, island, dt, &mut ck);
        }
        let mut t = self.t.borrow_mut();
        let e = t.next("fc.end");
        t.care += 1;
        let s = &e["s"];
        let mut got = Vec::new();
        for v in s["units"].as_array().unwrap() {
            let id = v[0].as_u64().unwrap();
            if let Some(u) = gs.units_mut().iter().find(|u| u.id == id) {
                let m = u.mar();
                let cas = m.cas.as_ref().map_or(
                    Value::Null,
                    |c| json!({ "held": c.held, "carry": c.carry, "toHuey": c.to_huey, "walkCCP": c.walk_ccp }),
                );
                got.push(json!([id, { "ai": mai_json(&m.ai), "cas": cas, "crawl": crawl_json(&m.crawl), "kit": m.kit,
                    "rich": m.rich.as_ref().map(|r| rich_json(r.st())) }]));
            }
        }
        let mut w = e.clone();
        w["units"] = s["units"].clone();
        w["r"] = s["r"].clone();
        let mut ws = w["units"].clone();
        for x in ws.as_array_mut().unwrap() {
            if x[1]["ai"]["fire"] == json!(false) {
                x[1]["ai"]["fire"] = Value::Null;
            }
        }
        w["units"] = ws;
        t.res(&w, "units", Value::Array(got));
        t.res(&w, "r", json!(gs.rng().state()));
    }
}

/// Field care's own state as gen/gsstate.mjs records it (`careSt`), onto the loaded ground war: the full casualty
/// records, the squads' clocks (on the Marine AI's squads, as in the JS) and jobs, the CCP cache. A battle that cannot
/// run on the port (a rich Marine on the tape, an outside patient) is marked to be replayed from the tape.
pub fn care_load(gs: &mut GroundSim, s: &Value, t: &T) {
    let Some(sh) = t.borrow().care_shared.clone() else { return };
    let c = &s["care"];
    let mut sh = sh.borrow_mut();
    sh.care = CareState::default();
    let mut taped = Vec::new();
    if c.is_null() {
        t.borrow_mut().care_taped = taped;
        return;
    }
    let mut fs = c["fc"].clone();
    let pause = fs.as_object_mut().unwrap().remove("pause");
    sh.care.fc.state = fs;
    sh.care.fc.pause = pause == Some(json!(true));
    // the men (their intent: the AI's objects)
    for v in gs.units.iter().filter(|u| u.mar.is_some()) {
        let ai =
            v.b.and_then(|b| gs.battles[b].mar.infantry())
                .and_then(|a| a.ids.iter().position(|x| *x == v.id).map(|i| a.ai.member(i)["ai"].clone()));
        let mut u = care_unit(v, ai);
        if let Some(cas) = c["cas"].as_array().unwrap().iter().find(|x| x[0].as_u64() == Some(v.id)) {
            u.state["cas"] = cas[1].clone();
        }
        sh.care.units.push(u);
    }
    let cid = |sh: &Shared, id: &Value| sh.care.units.iter().position(|u| u.state["id"] == *id);
    for bv in c["battles"].as_array().unwrap() {
        let Some(b) = gs.battles.iter().position(|b| gs.islands[b.isle].id == bv["I"].as_u64().unwrap()) else {
            continue;
        };
        while sh.care.battles.len() <= b {
            sh.care.battles.push(CareBattle { state: json!({}), squads: Vec::new() });
        }
        let isl = &gs.islands[gs.battles[b].isle];
        let mut st = json!({ "I": { "id": isl.id, "pad": { "x": isl.pad[0], "z": isl.pad[1] } } });
        if !bv["ccp"].is_null() {
            st["ccp"] = bv["ccp"].clone();
        }
        if !bv["ccpFor"].is_null() {
            st["ccpFor"] = bv["ccpFor"].clone();
        }
        let mut squads = Vec::new();
        let mut ok = gs.units.iter().all(|u| u.b != Some(b) || u.mar.as_ref().is_none_or(|m| m.rich.is_none()));
        for (si, sv) in bv["squads"].as_array().unwrap().iter().enumerate() {
            let ai = gs.battles[b].mar.infantry_mut().unwrap();
            for k in ["quietT", "lastThreat"] {
                if !sv[k].is_null() {
                    ai.ai.squad_mut(si)[k] = sv[k].clone();
                }
            }
            let mut job = |j: &Value| -> Option<CareJob> {
                if j.is_null() {
                    return None;
                }
                let (m, p) = (cid(&sh, &j["medic"]), cid(&sh, &j["patient"]));
                if j["ext"] == true || m.is_none() || p.is_none() {
                    ok = false;
                    return None;
                }
                Some(CareJob { medic: m.unwrap(), patient: p.unwrap(), state: j["state"].clone() })
            };
            let jobs: Vec<CareJob> = sv["jobs"].as_array().unwrap().iter().filter_map(&mut job).collect();
            let care = job(&sv["care"]);
            squads.push(CareSquad {
                state: json!({}),
                members: Vec::new(),
                jobs,
                care,
                jobs_set: sv["jobsSet"] == true,
                care_set: sv["careSet"] == true,
            });
        }
        sh.care.battles[b] = CareBattle { state: st, squads };
        if !ok {
            taped.push(b);
        }
    }
    t.borrow_mut().care_taped = taped;
    t.borrow_mut().care_dirty = false;
}

#[derive(Debug)]
pub struct THost {
    pub t: T,
    pub consts: Value,
}
impl MarineHost for THost {
    fn body(
        &mut self,
        id: u64,
        role: &str,
        x: f64,
        z: f64,
        yaw: f64,
        seed: Option<f64>,
        env: &dyn Fn(f64, f64) -> f64,
    ) -> Box<dyn MarineBody> {
        let mut t = self.t.borrow_mut();
        let e = t.next("body.new");
        t.args(&e, json!([id, role, x, z, yaw, jo(seed)]));
        let real = InfantryBody::create(id, role, x, z, yaw, seed, env);
        t.res(&e, "s", body_json(real.st()));
        Box::new(CBody { id, real, t: self.t.clone(), taped: Cell::new(false) })
    }
    fn ai(&mut self, island: u64, seed: f64) -> Box<dyn MarineAi> {
        if self.t.borrow().live {
            let mut t = self.t.borrow_mut();
            let e = t.next("ai.new");
            t.args(&e, json!([island, seed]));
        }
        Box::new(CAi { isle: island, real: InfantryAi::new(seed), t: self.t.clone() })
    }
    fn rich(&mut self, u: &GsUnit, inv: u64) -> Box<dyn RichMarine> {
        let mut t = self.t.borrow_mut();
        let e = t.next("rich.new");
        t.args(&e, json!([u.id, inv]));
        Box::new(TRich { id: u.id, st: rich_of(&e["s"]), t: self.t.clone() })
    }
    fn field_care(&mut self) -> Box<dyn FieldCare> {
        let sh = Rc::new(RefCell::new(Shared::default()));
        self.t.borrow_mut().care_shared = Some(sh.clone());
        Box::new(CFc { t: self.t.clone(), real: InfantryCare::new(sh) })
    }
    fn fragment_hits(&mut self, preset: &str, dist: f64, r: &mut Mulberry32, prone: bool) -> Vec<RichHit> {
        let mut t = self.t.borrow_mut();
        let e = t.next("fragmentHits");
        t.args(&e, json!([preset, dist, prone]));
        let want = e["s"]["r"].as_u64().unwrap() as u32;
        let mut n = 0;
        while r.state() != want {
            r.next_f64();
            n += 1;
            assert!(n < 10_000, "fragmentHits: the generator never reaches the JS's cursor");
        }
        e["r"].as_array().unwrap().iter().map(rhit_of).collect()
    }
    fn loadout(&mut self, kit: &str) -> u64 {
        let mut t = self.t.borrow_mut();
        let e = t.next("loadout");
        t.args(&e, json!([kit]));
        e["r"].as_u64().unwrap()
    }
    /// carepose.js drillAt on the infantry port, checked against the tape
    fn drill_at(&mut self, tt: f64, thr: &mut Thr) -> bool {
        let mut t = self.t.borrow_mut();
        let e = t.next("drill");
        t.args(&e, json!([tt]));
        let r = ngc_war::groundwar::infantry::drill_at(tt, thr);
        t.res(&e, "r", json!(r));
        if r {
            t.res(&e, "s", json!({ "phase": thr.phase, "p": thr.p }));
        }
        r
    }
    fn role_kit(&self, role: &str) -> Option<String> {
        self.consts["roleKit"][role].as_str().map(String::from)
    }
    fn pace_speed(&self, pace: &str) -> Option<f64> {
        self.consts["speed"][pace].as_f64()
    }
    fn release_t(&self) -> f64 {
        f(&self.consts["releaseT"])
    }
    fn cook_s(&self) -> f64 {
        f(&self.consts["cookS"])
    }
}

#[derive(Debug)]
pub struct THooks {
    pub on: bool,
    pub t: T,
}
impl GsHooks for THooks {
    fn has_targets_for(&self) -> bool {
        self.on
    }
    fn targets_for(&mut self, island: u64, side: u8) -> Vec<GsTarget> {
        let mut t = self.t.borrow_mut();
        let e = t.next("hook.targetsFor");
        t.args(&e, json!([island, side]));
        e["r"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| GsTarget {
                id: kid(&v["id"]),
                side: v["side"].as_u64().unwrap() as u8,
                kind: v["kind"].as_str().unwrap().into(),
                x: f(&v["x"]),
                y: f(&v["y"]),
                z: f(&v["z"]),
                vx: on(&v["vx"]),
                vz: on(&v["vz"]),
                h: f(&v["h"]),
                alive: v["alive"].as_bool().unwrap(),
                firing: on(&v["firing"]),
                cover: on(&v["cover"]),
            })
            .collect()
    }
    fn has_ext_seg(&self) -> bool {
        self.on
    }
    fn ext_seg(&mut self, p: &GsProj, a: [f64; 3], b: [f64; 3], _isle: Option<usize>) -> Option<f64> {
        let mut t = self.t.borrow_mut();
        let e = t.next("hook.extSeg");
        t.args(&e, json!([{ "ammo": p.ammo, "side": p.side, "src": p.src, "vx": p.vx, "vy": p.vy, "vz": p.vz }, a[0], a[1], a[2], b[0], b[1], b[2]]));
        e["r"]["t"].as_f64()
    }
    fn ext_apply(&mut self, x: f64, y: f64, z: f64) {
        let mut t = self.t.borrow_mut();
        let e = t.next("hook.apply");
        t.args(&e, json!([x, y, z]));
    }
    fn has_ext_blast(&self) -> bool {
        self.on
    }
    fn ext_blast(&mut self, x: f64, y: f64, z: f64, r: f64, power: f64, side: u8) {
        let mut t = self.t.borrow_mut();
        let e = t.next("hook.extBlast");
        t.args(&e, json!([x, y, z, r, power, side]));
    }
}

// ------------------------------------------------------------------------------------------------- state
pub fn pending_of(sim: &mut GsSim, v: &Value) {
    for e in v.as_array().unwrap() {
        let name = e["e"].as_str().unwrap();
        let hit = || (e["part"].as_str().unwrap_or("").to_string(), f(&e["dmg"]), e["pen"].as_bool().unwrap_or(false));
        match sim {
            GsSim::Strider(s) => s.events.push(match name {
                "fall" => strider::Event::Fall { why: e["why"].as_str().unwrap().into() },
                "blind" => strider::Event::Blind,
                "disarmed" => strider::Event::Disarmed,
                "destroyed" => strider::Event::Destroyed,
                "hit" => strider::Event::Hit {
                    part: strider::part_index(e["part"].as_str().unwrap()).unwrap(),
                    dmg: f(&e["dmg"]),
                    pen: e["pen"].as_bool().unwrap(),
                },
                o => panic!("pending strider event {o}"),
            }),
            GsSim::Hover(s) => s.events.push(match name {
                "fire" => ht::Event::Fire,
                "destroyed" => ht::Event::Destroyed,
                _ => {
                    let (part, dmg, pen) = hit();
                    ht::Event::Hit { part, dmg, pen }
                }
            }),
            GsSim::Mbt(s) => s.events.push(match name {
                "fire" => mbt::Event::Fire,
                "destroyed" => mbt::Event::Destroyed,
                _ => {
                    let (part, dmg, pen) = hit();
                    mbt::Event::Hit { part, dmg, pen }
                }
            }),
            GsSim::MbtTrack(s) => s.events.push(match name {
                "fire" => mbt::Event::Fire,
                "destroyed" => mbt::Event::Destroyed,
                _ => {
                    let (part, dmg, pen) = hit();
                    mbt::Event::Hit { part, dmg, pen }
                }
            }),
        }
    }
}
pub fn pending_json(sim: &GsSim) -> Value {
    let hit = |part: &str, dmg: f64, pen: bool| json!({ "e": "hit", "part": part, "dmg": dmg, "pen": pen });
    Value::Array(match sim {
        GsSim::Strider(s) => s
            .events
            .iter()
            .map(|e| match e {
                strider::Event::Fall { why } => json!({ "e": "fall", "why": why }),
                strider::Event::Blind => json!({ "e": "blind" }),
                strider::Event::Disarmed => json!({ "e": "disarmed" }),
                strider::Event::Destroyed => json!({ "e": "destroyed" }),
                strider::Event::Hit { part, dmg, pen } => hit(strider::PART_NAMES[*part], *dmg, *pen),
                o => json!({ "e": format!("{o:?}") }),
            })
            .collect(),
        GsSim::Hover(s) => s
            .events
            .iter()
            .map(|e| match e {
                ht::Event::Fire => json!({ "e": "fire" }),
                ht::Event::Destroyed => json!({ "e": "destroyed" }),
                ht::Event::Hit { part, dmg, pen } => hit(part, *dmg, *pen),
            })
            .collect(),
        GsSim::Mbt(s) => s
            .events
            .iter()
            .map(|e| match e {
                mbt::Event::Fire => json!({ "e": "fire" }),
                mbt::Event::Destroyed => json!({ "e": "destroyed" }),
                mbt::Event::Hit { part, dmg, pen } => hit(part, *dmg, *pen),
            })
            .collect(),
        GsSim::MbtTrack(s) => s
            .events
            .iter()
            .map(|e| match e {
                mbt::Event::Fire => json!({ "e": "fire" }),
                mbt::Event::Destroyed => json!({ "e": "destroyed" }),
                mbt::Event::Hit { part, dmg, pen } => hit(part, *dmg, *pen),
            })
            .collect(),
    })
}
pub fn order_opt(v: &Value) -> Option<Order> {
    if v.is_null() { None } else { Some(order_of(v)) }
}
pub fn battle_ix(gs: &GroundSim, island: &Value) -> Option<usize> {
    let id = island.as_u64()?;
    gs.battles.iter().position(|b| gs.islands[b.isle].id == id)
}

pub fn unit_of(gs: &GroundSim, v: &Value, t: &T) -> GsUnit {
    let kind = GsKind::parse(v["kind"].as_str().unwrap());
    let tr = &v["transit"];
    let mut u = GsUnit {
        id: v["id"].as_u64().unwrap(),
        side: v["side"].as_u64().unwrap() as u8,
        kind,
        alive: v["alive"].as_bool().unwrap(),
        up: v["up"].as_bool().unwrap(),
        cd: f(&v["cd"]),
        rl: f(&v["rl"]),
        fired_t: f(&v["firedT"]),
        dead_t: f(&v["deadT"]),
        vx: f(&v["vx"]),
        vz: f(&v["vz"]),
        lite: v["lite"].as_bool().unwrap(),
        x: f(&v["x"]),
        y: f(&v["y"]),
        z: f(&v["z"]),
        yaw: f(&v["yaw"]),
        h: f(&v["h"]),
        hp: f(&v["hp"]),
        tag: v["tag"].as_str().map(String::from),
        b: battle_ix(gs, &v["B"]),
        squad: v["squad"].as_str().map(String::from),
        dead: v["dead"].as_bool().unwrap(),
        transit: if tr.is_null() {
            None
        } else {
            Some(Transit {
                route: tr["route"].as_array().unwrap().iter().map(a2).collect(),
                i: tr["i"].as_u64().unwrap() as usize,
                b: battle_ix(gs, &tr["B"]).unwrap(),
                order: order_opt(&tr["order"]),
            })
        },
        rw: None,
        mar: None,
    };
    if kind == GsKind::Marine {
        u.mar = Some(MarPart {
            role: v["role"].as_str().unwrap().into(),
            able: v["able"].as_bool().unwrap(),
            laws: f(&v["laws"]),
            gl: f(&v["gl"]),
            frags: f(&v["frags"]),
            burst: f(&v["burst"]),
            law_t: f(&v["lawT"]),
            law_aim: on(&v["lawAim"]),
            seed: f(&v["seed"]),
            name: v["name"].as_str().map(String::from),
            want_law: v["wantLaw"].as_bool().unwrap(),
            last_fire: v["lastFire"].as_str().map(String::from),
            thr_t: on(&v["thrT"]),
            thr: if v["thr"].is_null() {
                None
            } else {
                Some(Thr {
                    phase: v["thr"]["phase"].as_str().unwrap().into(),
                    p: f(&v["thr"]["p"]),
                    gone: v["thr"]["gone"].as_bool().unwrap(),
                })
            },
            thr_aim: if v["thrAim"].is_null() { None } else { Some(a3(&v["thrAim"])) },
            kit: v["kit"].as_u64(),
            rich_on: v["richOn"].as_bool().unwrap(),
            rich_prev: v["richPrev"].as_str().map(String::from),
            last_part: v["lastPart"].as_str().map(String::from),
            evac: v["evac"].as_bool().unwrap(),
            body: Box::new(CBody {
                id: u.id,
                real: InfantryBody::from_state(body_of(&v["body"]), &v["bodyFull"]),
                t: t.clone(),
                taped: Cell::new(false),
            }),
            ai: mai_of(&v["ai"]),
            cas: cas_of(&v["cas"]),
            crawl: crawl_of(&v["crawl"]),
            rich: if v["rich"].is_null() {
                None
            } else {
                Some(Box::new(TRich { id: u.id, st: rich_of(&v["rich"]), t: t.clone() }) as Box<dyn RichMarine>)
            },
        });
        return u;
    }
    let mbt_type = v["mbtType"].as_str().map(st_str);
    let mut sim = match kind {
        GsKind::Strider => GsSim::Strider(Box::new(strider_of(&v["sim"]))),
        GsKind::Hovertank => {
            let mut s = ht_of(&v["sim"]);
            s.id = u.id;
            GsSim::Hover(Box::new(s))
        }
        _ if !v["track"].is_null() => {
            GsSim::MbtTrack(Box::new(track_mbt_of(u.id, mbt_type.unwrap(), &v["sim"], &v["track"])))
        }
        _ => {
            let mut s = mbt_of(&v["sim"], mbt_type.unwrap());
            s.id = u.id;
            GsSim::Mbt(Box::new(s))
        }
    };
    pending_of(&mut sim, &v["pending"]);
    let w = &v["weapon"];
    u.rw = Some(RwPart {
        mbt_type,
        eye: f(&v["eye"]),
        gun: on(&v["gun"]),
        vehicle: v["vehicle"].as_bool().unwrap(),
        weapon_name: v["weaponName"].as_str().map_or("", st_str),
        weapon: Weapon { range: f(&w["range"]), anti_armor: w["antiArmor"].as_bool().unwrap(), rpm: f(&w["rpm"]) },
        mag: f(&v["mag"]),
        coax: if v["coax"].is_null() {
            None
        } else {
            Some(Cadence { cd: f(&v["coax"]["cd"]), rl: f(&v["coax"]["rl"]), mag: f(&v["coax"]["mag"]) })
        },
        head_yaw: on(&v["headYaw"]),
        blind: v["blind"].as_bool().unwrap(),
        prone: v["prone"].as_bool().unwrap(),
        stum: v["stum"].as_bool().unwrap(),
        shut_t: on(&v["shutT"]),
        shutdown: v["shutdown"].as_bool().unwrap(),
        sim,
    });
    u
}
pub fn unit_json(gs: &GroundSim, u: &GsUnit) -> Value {
    let isle = |b: Option<usize>| b.map_or(Value::Null, |b| json!(gs.islands[gs.battles[b].isle].id));
    let mut o = json!({ "id": u.id, "side": u.side, "kind": u.kind.name(), "alive": u.alive, "up": u.up, "cd": u.cd, "rl": u.rl,
        "firedT": u.fired_t, "deadT": u.dead_t, "vx": u.vx, "vz": u.vz, "lite": u.lite, "x": u.x, "y": u.y, "z": u.z, "yaw": u.yaw, "h": u.h,
        "hp": u.hp, "tag": u.tag, "B": isle(u.b), "squad": u.squad, "dead": u.dead,
        "transit": u.transit.as_ref().map_or(Value::Null, |t| json!({ "route": t.route, "i": t.i, "B": isle(Some(t.b)),
            "order": t.order.as_ref().map_or(Value::Null, order_j) })) });
    let m = o.as_object_mut().unwrap();
    if let Some(p) = &u.mar {
        let x = json!({ "role": p.role, "able": p.able, "laws": p.laws, "gl": p.gl, "frags": p.frags, "burst": p.burst, "lawT": p.law_t,
            "lawAim": jo(p.law_aim), "seed": p.seed, "name": p.name, "wantLaw": p.want_law, "lastFire": p.last_fire, "thrT": jo(p.thr_t),
            "thr": p.thr.as_ref().map_or(Value::Null, |t| json!({ "phase": t.phase, "p": t.p, "gone": t.gone })), "thrAim": p.thr_aim,
            "kit": p.kit, "richOn": p.rich_on, "richPrev": p.rich_prev, "lastPart": p.last_part, "evac": p.evac,
            "body": body_json(p.body.st()), "bodyFull": p.body.infantry().map_or(Value::Null, |b| b.full()), "ai": mai_json(&p.ai), "cas": p.cas.as_ref().map_or(Value::Null, |c| json!({ "held": c.held, "carry": c.carry, "toHuey": c.to_huey, "walkCCP": c.walk_ccp })),
            "crawl": crawl_json(&p.crawl), "rich": p.rich.as_ref().map_or(Value::Null, |r| rich_json(r.st())) });
        m.extend(x.as_object().unwrap().clone());
    }
    if let Some(r) = &u.rw {
        let sim = match &r.sim {
            GsSim::Strider(s) => strider_json(s),
            GsSim::Hover(s) => ht_json(s),
            GsSim::Mbt(s) => mbt_json(s),
            GsSim::MbtTrack(s) => track_mbt_json(s).0,
        };
        let track = match &r.sim {
            GsSim::MbtTrack(s) => track_mbt_json(s).1,
            _ => Value::Null,
        };
        let x = json!({ "mbtType": r.mbt_type, "track": track, "eye": r.eye, "gun": jo(r.gun), "vehicle": r.vehicle,
            "weaponName": if r.weapon_name.is_empty() { Value::Null } else { json!(r.weapon_name) },
            "weapon": { "range": r.weapon.range, "antiArmor": r.weapon.anti_armor, "rpm": r.weapon.rpm }, "mag": r.mag,
            "coax": r.coax.map_or(Value::Null, |c| json!({ "mag": c.mag, "cd": c.cd, "rl": c.rl })), "headYaw": jo(r.head_yaw),
            "blind": r.blind, "prone": r.prone, "stum": r.stum, "shutT": jo(r.shut_t), "shutdown": r.shutdown, "sim": sim,
            "pending": pending_json(&r.sim) });
        m.extend(x.as_object().unwrap().clone());
    }
    o
}
pub fn ghost_of(v: &Value) -> Unit {
    let w = &v["weapon"];
    Unit {
        id: v["id"].as_u64().unwrap(),
        kind: UnitKind::parse(v["kind"].as_str().unwrap()),
        x: f(&v["x"]),
        y: f(&v["y"]),
        z: f(&v["z"]),
        yaw: f(&v["yaw"]),
        head_yaw: on(&v["headYaw"]),
        eye: f(&v["eye"]),
        gun: on(&v["gun"]),
        alive: v["alive"].as_bool().unwrap(),
        up: v["up"].as_bool().unwrap(),
        prone: v["prone"].as_bool().unwrap(),
        blind: v["blind"].as_bool().unwrap(),
        hp: f(&v["hp"]),
        weapon: Weapon { range: f(&w["range"]), anti_armor: w["antiArmor"].as_bool().unwrap(), rpm: f(&w["rpm"]) },
        vehicle: v["vehicle"].as_bool().unwrap(),
    }
}
pub fn ghost_json(g: &Unit) -> Value {
    json!({ "id": g.id, "kind": g.kind.name(), "x": g.x, "y": g.y, "z": g.z, "yaw": g.yaw, "headYaw": jo(g.head_yaw), "eye": g.eye,
        "gun": jo(g.gun), "alive": g.alive, "up": g.up, "prone": g.prone, "blind": g.blind, "hp": g.hp,
        "weapon": { "range": g.weapon.range, "antiArmor": g.weapon.anti_armor, "rpm": g.weapon.rpm }, "vehicle": g.vehicle })
}
pub fn proj_of(gs: &GroundSim, p: &Value) -> GsProj {
    GsProj {
        side: p["side"].as_u64().unwrap() as u8,
        src: p["src"].as_u64().unwrap(),
        ammo: ammo_name(p["ammo"].as_str().unwrap()),
        x: f(&p["x"]),
        y: f(&p["y"]),
        z: f(&p["z"]),
        vx: f(&p["vx"]),
        vy: f(&p["vy"]),
        vz: f(&p["vz"]),
        life: f(&p["life"]),
        heat: p["heat"].as_bool().unwrap(),
        gl: p["gl"].as_bool().unwrap(),
        big: p["big"].as_bool().unwrap(),
        b: battle_ix(gs, &p["B"]),
        near: p["near"].as_array().map(|a| a.iter().map(|x| x.as_u64().unwrap()).collect()),
        fuse: f(&p["fuse"]),
        frag: p["frag"].as_bool().unwrap(),
        rest: p["rest"].as_bool().unwrap(),
    }
}
pub fn proj_json(gs: &GroundSim, p: &GsProj) -> Value {
    json!({ "side": p.side, "src": p.src, "ammo": p.ammo, "x": p.x, "y": p.y, "z": p.z, "vx": p.vx, "vy": p.vy, "vz": p.vz, "life": p.life,
        "heat": p.heat, "gl": p.gl, "big": p.big, "B": p.b.map_or(Value::Null, |b| json!(gs.islands[gs.battles[b].isle].id)),
        "near": p.near, "fuse": p.fuse, "frag": p.frag, "rest": p.rest })
}

/// Loads the recorded state (the ground war is the case's, made once: its maps and battles carry over).
pub fn load(gs: &mut GroundSim, s: &Value, t: &T) {
    gs.time = f(&s["time"]);
    gs.next_id = s["nextId"].as_u64().unwrap();
    gs.r = Mulberry32::new(s["r"].as_u64().unwrap() as u32);
    gs.peace = s["peace"].as_bool().unwrap();
    gs.peace_mar = s["peaceMar"].as_bool().unwrap();
    gs.cam = a3(&s["cam"]);
    let st = &s["stats"];
    gs.stats = GsStats {
        shots: a2(&st["shots"]),
        hits: a2(&st["hits"]),
        rich_shots: f(&st["richShots"]),
        war_hits: a2(&st["warHits"]),
        kills: a2(&st["kills"]),
        kia: f(&st["kia"]),
        wia: f(&st["wia"]),
        rtd: f(&st["rtd"]),
        dow: f(&st["dow"]),
        evac: f(&st["evac"]),
        frags: on(&st["frags"]),
        frags_dropped: on(&st["fragsDropped"]),
    };
    gs.rich_steps = f(&s["richSteps"]);
    let terrain = gs.terrain();
    for m in s["maps"].as_array().unwrap() {
        let k = gs.islands.iter().position(|i| i.id == m["I"].as_u64().unwrap()).unwrap();
        gs.maps.restore(&*terrain, k, m["rows"].as_u64().unwrap() as usize, m["ready"].as_bool().unwrap());
        let list = &m["taken"];
        if !list.as_array().unwrap().is_empty() || gs.maps.map(k).unwrap().inner_built() {
            taken_load(gs.maps.map(k).unwrap().prepared(&*terrain), list);
        }
    }
    for bv in s["battles"].as_array().unwrap() {
        let k = gs.islands.iter().position(|i| i.id == bv["I"].as_u64().unwrap()).unwrap();
        let b = gs.battle(k);
        let GroundSim { battles, maps, .. } = &mut *gs;
        let bb = &mut battles[b];
        // the Marine AI whole (ninth pass), its cover handles on the map's query if it is built
        let isle = bb.isle;
        if let Some(ai) = bb.mar.infantry_mut() {
            let m = maps.map(isle).unwrap();
            ai.load(&bv["mar"], if m.inner_built() { Some(m.prepared(&*terrain)) } else { None });
        }
        bb.near = bv["near"].as_bool().unwrap();
        bb.acc = f(&bv["acc"]);
        bb.lod_n = bv["lodN"].as_u64().map(|x| x as usize);
        bb.sq = bv["sq"].as_u64().unwrap();
        bb.units = bv["units"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
        ai_load(&mut bb.rw, &bv["rw"]);
        bb.ghosts = bv["ghosts"].as_array().unwrap().iter().map(ghost_of).collect();
    }
    let units: Vec<GsUnit> = s["units"].as_array().unwrap().iter().map(|v| unit_of(gs, v, t)).collect();
    gs.units = units;
    gs.proj = s["proj"].as_array().unwrap().iter().map(|p| proj_of(gs, p)).collect();
    gs.events = s["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let mut fl = props_of(e);
            let name = fl.iter().position(|(k, _)| *k == "e").map(|i| fl.remove(i)).unwrap();
            let t = fl.iter().position(|(k, _)| *k == "t").map(|i| fl.remove(i)).unwrap();
            let (Ev::S(name), Ev::N(t)) = (name.1, t.1) else { unreachable!() };
            SbEvent { e: leak(&name), t, f: fl }
        })
        .collect();
    care_load(gs, s, t);
}
pub fn state_json(gs: &GroundSim) -> Value {
    let s = &gs.stats;
    let terrain = gs.terrain();
    let maps: Vec<Value> = gs
        .maps
        .maps()
        .map(|m| {
            let taken = if m.inner_built() { taken_json(m.prepared(&*terrain)) } else { json!([]) };
            json!({ "I": gs.islands[m.isle].id, "rows": m.rows, "ready": m.ready, "taken": taken })
        })
        .collect();
    let battles: Vec<Value> = gs
        .battles
        .iter()
        .map(|b| {
            json!({ "I": gs.islands[b.isle].id, "near": b.near, "acc": b.acc, "lodN": b.lod_n, "sq": b.sq, "units": b.units,
                "rw": ai_json(&b.rw), "mar": b.mar.infantry().map(|a| a.state(&gs.units)), "ghosts": b.rw.squads.iter().flat_map(|s| s.members.iter()).filter_map(|m| b.ghosts.iter().find(|g| g.id == *m)).map(ghost_json).collect::<Vec<_>>() })
        })
        .collect();
    json!({ "time": gs.time, "nextId": gs.next_id, "r": gs.r.state(), "peace": gs.peace, "peaceMar": gs.peace_mar, "cam": gs.cam,
        "stats": { "shots": s.shots, "hits": s.hits, "richShots": s.rich_shots, "warHits": s.war_hits, "kills": s.kills, "kia": s.kia,
            "wia": s.wia, "rtd": s.rtd, "dow": s.dow, "evac": s.evac, "frags": jo(s.frags), "fragsDropped": jo(s.frags_dropped) },
        "richSteps": gs.rich_steps, "maps": maps, "battles": battles,
        "care": gs.fc.as_ref().and_then(|f| f.as_any().downcast_ref::<CFc>()).map(|c| c.json(gs)),
        "units": gs.units.iter().map(|u| unit_json(gs, u)).collect::<Vec<_>>(),
        "proj": gs.proj.iter().map(|p| proj_json(gs, p)).collect::<Vec<_>>(),
        "events": gs.events.iter().map(event_json).collect::<Vec<_>>() })
}

pub struct Draws(pub Vec<f64>, pub usize);
impl Dice for Draws {
    fn random(&mut self) -> f64 {
        let v = *self.0.get(self.1).expect("a die the JS did not draw");
        self.1 += 1;
        v
    }
}

/// One call of a recorded iteration: the port's answer as the exporter writes it.
pub fn run_call(gs: &mut GroundSim, c: &Value, hooks: &mut dyn GsHooks, d: &mut Draws) -> Value {
    let a = &c["args"];
    let v3 = |i: usize| [f(&a[i]), f(&a[i + 1]), f(&a[i + 2])];
    match c["op"].as_str().unwrap() {
        "step" => {
            gs.peace_mar = a["peaceMar"].as_bool().unwrap();
            let cam = [f(&a["cam"]["x"]), f(&a["cam"]["y"]), f(&a["cam"]["z"])];
            gs.step(
                f(&a["dt"]),
                Some(cam),
                a["peace"].as_bool().unwrap(),
                f(&a["bakeMs"]).floor() as usize + 1,
                hooks,
                d,
            );
            Value::Null
        }
        "segHit" => {
            let r =
                gs.seg_hit(a[0].as_u64().unwrap() as u8, a[1].as_str().unwrap(), v3(2), v3(5), on(&a[8]), f(&a[9]), d);
            r.map_or(Value::Null, |r| json!({ "t": r.t, "unit": r.unit, "x": r.x, "y": r.y, "z": r.z }))
        }
        "blast" => {
            gs.blast(f(&a[0]), f(&a[1]), f(&a[2]), f(&a[3]), f(&a[4]), a[5].as_u64().unwrap() as u8, None, d);
            Value::Null
        }
        "hearWar" => {
            gs.hear_war(f(&a[0]), f(&a[1]), f(&a[2]), a[3].as_u64().unwrap() as u8, f(&a[4]), kid(&a[5]));
            Value::Null
        }
        "addHover" => json!(gs.add_hover(battle_ix(gs, &a[0]), f(&a[1]), f(&a[2]), f(&a[3]), Some("RW7-T".into()))),
        "transit" => {
            let b = gs.battles.iter().position(|b| gs.islands[b.isle].id == a[2].as_u64().unwrap()).unwrap();
            gs.transit(a[0].as_u64().unwrap(), a[1].as_array().unwrap().iter().map(a2).collect(), b, order_opt(&a[3]));
            Value::Null
        }
        "casualties" => json!(gs.casualties(f(&a[0]), f(&a[1]), f(&a[2]))),
        "evacuate" => {
            gs.evacuate(a[0].as_u64().unwrap());
            Value::Null
        }
        "hitUnit" => {
            let r = gs.hit_unit(
                a[0].as_u64().unwrap() as u8,
                a[1].as_str().unwrap(),
                a[2].as_u64().unwrap(),
                v3(3),
                a3(&a[6]),
                on(&a[7]),
                d,
            );
            json!({ "part": r.part, "pen": r.pen })
        }
        "place" => {
            gs.place(a[0].as_u64().unwrap(), f(&a[1]), f(&a[2]), Some(f(&a[3])), None);
            Value::Null
        }
        o => panic!("op {o}"),
    }
}

/// The squad AI's log grows for ever (the state records only its length): not compared.
pub fn strip_log(s: &mut Value) {
    for b in s["battles"].as_array_mut().unwrap() {
        b["rw"].as_object_mut().unwrap().remove("logN");
    }
}
/// An obstacle as `setObstacles` takes it (`{ ...q }`: the island's own, its base read again)
pub fn fresh(o: &Obstacle) -> Obstacle {
    let mut q = if o.kind == ngc_war::runaway::rwworld::ObKind::Box {
        Obstacle::boxed(o.x, o.z, o.hx, o.hz, o.yaw, o.h, o.mat)
    } else {
        Obstacle::cyl(o.x, o.z, o.r, o.h, o.mat)
    };
    q.seed = o.seed;
    q
}

/// A seized MBT on trackfm (mbttrack.js's drive): the MBT's fields (`mbtSt`), the adapter's, its placeholder and
/// trackfm's whole state.
pub fn track_mbt_of(id: u64, ty: &'static str, s: &Value, tr: &Value) -> Mbt<TrackDrive> {
    let p = mbt_params(ty);
    let mut t = Mbt::new(p.clone(), TrackDrive::new(&p, None).unwrap(), id);
    t.turret_yaw = f(&s["turretYaw"]);
    t.gun_pitch = f(&s["gunPitch"]);
    t.reload = f(&s["reload"]);
    let h = &s["hp"];
    t.hp = mbt::MbtHp {
        hull: f(&h["hull"]),
        turret: f(&h["turret"]),
        engine: f(&h["engine"]),
        tracks: f(&h["tracks"]),
        gun: f(&h["gun"]),
    };
    t.alive = s["alive"].as_bool().unwrap();
    let d = &mut t.drive;
    d.p = a3(&s["p"]);
    d.yaw = f(&s["yaw"]);
    d.pitch = f(&s["pitch"]);
    d.roll = f(&s["roll"]);
    d.speed = f(&s["speed"]);
    d.yaw_rate = f(&s["yawRate"]);
    d.wheel_spin = a2(&s["wheelSpin"]);
    d.engine = f(&s["engine"]);
    d.full = tr["full"].as_bool().unwrap();
    d.rpm = f(&tr["rpm"]);
    d.gear = super::track::name(tr["gear"].as_str().unwrap());
    let l = &tr["lite"];
    let li = &mut d.lite;
    li.p = a3(&l["p"]);
    li.yaw = f(&l["yaw"]);
    li.pitch = f(&l["pitch"]);
    li.roll = f(&l["roll"]);
    li.speed = f(&l["speed"]);
    li.yaw_rate = f(&l["yawRate"]);
    li.wheel_spin = a2(&l["wheelSpin"]);
    li.engine = f(&l["engine"]);
    li.slip = f(&l["slip"]);
    super::track::load_track_into(&mut d.sim, &tr["sim"]);
    t
}
/// (`mbtSt`, the track part)
pub fn track_mbt_json(t: &Mbt<TrackDrive>) -> (Value, Value) {
    let d = &t.drive;
    let l = &d.lite;
    (
        json!({ "p": d.p, "yaw": d.yaw, "pitch": d.pitch, "roll": d.roll, "speed": d.speed, "yawRate": d.yaw_rate, "wheelSpin": d.wheel_spin,
            "engine": d.engine, "turretYaw": t.turret_yaw, "gunPitch": t.gun_pitch, "reload": t.reload,
            "hp": { "hull": t.hp.hull, "turret": t.hp.turret, "engine": t.hp.engine, "tracks": t.hp.tracks, "gun": t.hp.gun }, "alive": t.alive }),
        json!({ "full": d.full, "rpm": d.rpm, "gear": d.gear,
            "lite": { "p": l.p, "yaw": l.yaw, "pitch": l.pitch, "roll": l.roll, "speed": l.speed, "yawRate": l.yaw_rate,
                "wheelSpin": l.wheel_spin, "engine": l.engine, "slip": l.slip },
            "sim": super::track::track_json(&d.sim) }),
    )
}

impl CFc {
    /// Field care's state in gen/gsstate.mjs's shape (`careSt`); a battle replayed from the tape and its men are
    /// `"<taped>"` (the tape keeps their views, not field care's records: see `drop_taped_care`).
    pub fn json(&self, gs: &GroundSim) -> Value {
        let sh = self.real.shared.borrow();
        let taped = self.t.borrow().care_taped.clone();
        let mut fc = sh.care.fc.state.clone();
        if sh.care.fc.pause {
            fc["pause"] = json!(true);
        }
        if self.t.borrow().care_dirty {
            fc = json!("<taped>");
        }
        let id_of = |k: usize| sh.care.units[k].state["id"].clone();
        let job = |j: &Option<CareJob>| {
            j.as_ref().map_or(
                Value::Null,
                |j| json!({ "medic": id_of(j.medic), "patient": id_of(j.patient), "ext": false, "state": j.state }),
            )
        };
        let battles: Vec<Value> = gs
            .battles
            .iter()
            .enumerate()
            .map(|(b, bt)| {
                let id = gs.islands[bt.isle].id;
                if taped.contains(&b) {
                    return json!({ "I": id, "taped": true });
                }
                let cb = sh.care.battles.get(b);
                let squads: Vec<Value> = match bt.mar.infantry() {
                    Some(a) => a.ai.state["squads"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .enumerate()
                        .map(|(si, s)| {
                            let cs = cb.and_then(|c| c.squads.get(si));
                            json!({ "quietT": s["quietT"], "lastThreat": s["lastThreat"],
                                "jobs": cs.map_or(Vec::new(), |c| c.jobs.iter().map(|j| job(&Some(j.clone()))).collect::<Vec<_>>()),
                                "care": cs.map_or(Value::Null, |c| job(&c.care)), "jobsSet": cs.is_some_and(|c| c.jobs_set),
                                "careSet": cs.is_some_and(|c| c.care_set) })
                        })
                        .collect(),
                    None => Vec::new(),
                };
                let st = cb.map_or(json!({}), |c| c.state.clone());
                json!({ "I": id, "ccp": st["ccp"], "ccpFor": st["ccpFor"], "squads": squads })
            })
            .collect();
        let mut cas = Vec::new();
        for u in gs.units.iter().filter(|u| u.mar.is_some()) {
            let Some(c) = &u.mar().cas else { continue };
            if u.b.is_some_and(|b| taped.contains(&b)) {
                cas.push(json!([u.id, "<taped>"]));
                continue;
            }
            let mut full = sh
                .care
                .units
                .iter()
                .find(|x| x.state["id"].as_u64() == Some(u.id))
                .map_or(json!({}), |x| x.state["cas"].clone());
            if !full.is_object() {
                full = json!({});
            }
            if !c.held {
                full["held"] = Value::Null;
            }
            full["carry"] = json!(c.carry);
            full["toHuey"] = c.to_huey.map_or(Value::Null, |t| json!(t));
            if c.walk_ccp || full.get("walkCCP").is_some() {
                full["walkCCP"] = json!(c.walk_ccp);
            }
            cas.push(json!([u.id, full]));
        }
        json!({ "fc": fc, "battles": battles, "cas": cas })
    }
}
/// What the tape kept of a battle replayed from it (its field care: `CFc::json`'s `"<taped>"` marks) is not compared.
pub fn drop_taped_care(got: &Value, want: &mut Value) {
    let (Some(g), Some(w)) = (got.get("care"), want.get_mut("care")) else { return };
    if g.is_null() || w.is_null() {
        return;
    }
    if g["fc"] == "<taped>" {
        w["fc"] = json!("<taped>");
    }
    for (k, b) in g["battles"].as_array().unwrap().iter().enumerate() {
        if b["taped"] == true {
            w["battles"][k] = b.clone();
        }
    }
    let gc = g["cas"].as_array().unwrap().clone();
    for e in w["cas"].as_array_mut().unwrap() {
        if gc.iter().any(|x| x[0] == e[0] && x[1] == "<taped>") {
            e[1] = json!("<taped>");
        }
    }
}

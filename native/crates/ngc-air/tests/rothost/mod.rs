//! The rotary host's golden (rotaryhost.json): the recorded states loaded into the port, the port's state written in
//! the snapshot's shape, and the world a recorded call ran in: [`TapeWorld`] answers every call into another domain
//! from the tape, checks its arguments and draws the dice drawn inside it.
#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};

use ngc_air::SurfVel;
use ngc_air::rotary::ch46::{Ch46, Mods as Ch46Mods};
use ngc_air::rotary::ch46ai::CH46_AI;
use ngc_air::rotary::ch46damage::{CH46_DMG_PARTS, Ch46Damage, Ch46Sys, DmgEvent};
use ngc_air::rotary::embark::{CrewMember, Embark, StickPt, mode_str};
use ngc_air::rotary::host::*;
use ngc_air::rotary::mv22::{MV22_PILOT, Mods as Mv22Mods, Mv22};
use ngc_air::rotary::mv22ai::MV22_AI;
use ngc_air::rotary::pilot::{CH46_PILOT, Integrators, Pilot, Stick};
use ngc_air::rotary::rb::{Body, Touch};
use ngc_air::rotary::rotor::Rotor;
use ngc_air::rotary::tiltpilot::{TiltCtl, TiltI, TiltPilot};
use ngc_air::rotary::transportai::{LandedAt, Phase, Spot, TCmd, Target, Track, TransportAi, WaveoffLine};
use ngc_air::rotary::unit::{Airframe, TransportUnit};
use ngc_air::rotary::wasp::{Mods as WaspMods, WASP_PILOT, Wasp};
use ngc_air::rotary::waspai::{Hide, Pass, WaspAi, WaspCmd, WaspMode, WaspOpts};
use ngc_air::rotary::waspunit::{WaspTgt, WaspUnit};
use ngc_core::dice::Dice;
use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Acc, Value, f64_of};
use serde_json::json;

// ------------------------------------------------------------------------------------------------ values
/// -0 comes as the string "-0" in the states the test loads: turned back into a number.
pub fn fix_negz(v: &mut Value) {
    match v {
        Value::String(s) if s == "-0" => *v = Value::from(-0.0f64),
        Value::Array(a) => a.iter_mut().for_each(fix_negz),
        Value::Object(o) => o.values_mut().for_each(fix_negz),
        _ => {}
    }
}
pub fn n(v: &Value) -> f64 {
    if v.is_null() { f64::NAN } else { f64_of(v) }
}
pub fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
pub fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or_else(|| panic!("expected a bool, found {v}"))
}
pub fn a3(v: &Value) -> [f64; 3] {
    [n(&v[0]), n(&v[1]), n(&v[2])]
}
pub fn v3(v: &Value) -> Vector3 {
    Vector3::new(n(&v[0]), n(&v[1]), n(&v[2]))
}
fn on(x: Option<f64>) -> Value {
    match x {
        Some(x) => num(x),
        None => Value::Null,
    }
}
pub fn num(x: f64) -> Value {
    serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number)
}
fn arr(a: &[f64]) -> Value {
    Value::Array(a.iter().map(|&x| num(x)).collect())
}
fn vec3(v: Vector3) -> Value {
    arr(&[v.x, v.y, v.z])
}
pub fn st(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}
fn dead_of(v: &Value) -> Option<&'static str> {
    match v.as_str() {
        None | Some("") => None,
        Some(s) => Some(st(s)),
    }
}

// ------------------------------------------------------------------------------------------------ targets, views
pub fn target_of(v: &Value) -> RotTarget {
    if v.is_null() {
        RotTarget::None
    } else if v["player"].as_bool() == Some(true) {
        RotTarget::Player
    } else if !v["unit"].is_null() {
        RotTarget::Unit(v["unit"].as_u64().unwrap())
    } else if !v["struct"].is_null() {
        RotTarget::Struct(v["isl"].as_u64().unwrap() as usize, v["struct"].as_u64().unwrap() as usize)
    } else {
        RotTarget::Island(v["isl"].as_u64().unwrap() as usize)
    }
}
pub fn target_json(t: RotTarget) -> Value {
    match t {
        RotTarget::None => Value::Null,
        RotTarget::Player => json!({ "player": true }),
        RotTarget::Island(i) => json!({ "isl": i }),
        RotTarget::Struct(i, k) => json!({ "isl": i, "struct": k }),
        RotTarget::Unit(id) => json!({ "unit": id }),
    }
}
pub fn view_of(v: &Value) -> UnitView {
    let f = v[6].as_u64().unwrap();
    UnitView {
        id: v[0].as_u64().unwrap(),
        ty: v[1].as_str().unwrap_or("").into(),
        kind: v[2].as_str().map(String::from),
        side: v[3].as_u64().unwrap() as u8,
        p: if v[4].is_null() { None } else { Some(v3(&v[4])) },
        v: if v[5].is_null() { None } else { Some(v3(&v[5])) },
        dead: f & 1 != 0,
        dying: f & 2 != 0,
        gone: f & 4 != 0,
        dims: f & 8 != 0,
        rot_s: f & 16 != 0,
        rot: f & 32 != 0,
        target: target_of(&v[7]),
    }
}
fn att_of(a: &Value) -> Option<ShipAtt> {
    if a.is_null() {
        return None;
    }
    let g = |k: &str| opt(&a[k]).unwrap_or(f64::NAN);
    Some(ShipAtt {
        heave: g("heave"),
        pitch: g("pitch"),
        roll: g("roll"),
        v_heave: g("vHeave"),
        v_pitch: g("vPitch"),
        v_roll: g("vRoll"),
    })
}
fn carrier_of_json(c: &Value) -> Option<CarrierView> {
    if c.is_null() {
        return None;
    }
    Some(CarrierView {
        p: v3(&c["p"]),
        v: v3(&c["v"]),
        yaw: n(&c["yaw"]),
        w: n(&c["w"]),
        att: att_of(&c["att"]),
        sinking: opt(&c["sinking"]),
        sky_up: b(&c["skyUp"]),
    })
}
pub fn player_of(p: &Value) -> PlayerView {
    PlayerView { alive: b(&p["alive"]), in_cave: b(&p["inCave"]), pos: v3(&p["pos"]), vel: v3(&p["vel"]) }
}

// ------------------------------------------------------------------------------------------------ the tape world
/// The world a recorded call ran in.
pub struct TapeWorld {
    pub tape: Vec<Value>,
    pub pos: Cell<usize>,
    pub time: f64,
    pub units: RefCell<Vec<UnitView>>,
    pub ghosts: Vec<UnitView>,
    pub structs: HashMap<(usize, usize), StructView>,
    pub islands: Vec<IslandView>,
    pub carriers: [Option<CarrierView>; 2],
    pub ground: bool,
    pub pick: bool,
    pub acc: RefCell<Acc>,
    pub at: String,
    /// What the tape said each world call answered, for the after-state (`crew.update`, `blast`).
    pub crew_after: RefCell<Vec<(u64, Value)>>,
}
impl TapeWorld {
    pub fn new(world: &Value, held: Option<&Value>, tape: &Value, acc: Acc, at: String) -> TapeWorld {
        let islands = world["islands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| IslandView {
                owner: i[0].as_u64().unwrap() as u8,
                owner0: i[1].as_u64().unwrap() as u8,
                hq: b(&i[2]),
                cave: b(&i[3]),
                name: i[4].as_str().unwrap().into(),
                pad: [n(&i[5]), n(&i[6]), n(&i[7])],
            })
            .collect();
        let mut ghosts = Vec::new();
        let mut structs = HashMap::new();
        if let Some(h) = held {
            ghosts = h["ghosts"].as_array().unwrap().iter().map(view_of).collect();
            for s in h["structs"].as_array().unwrap() {
                structs.insert(
                    (s[0].as_u64().unwrap() as usize, s[1].as_u64().unwrap() as usize),
                    StructView {
                        x: n(&s[2]),
                        y: n(&s[3]),
                        z: n(&s[4]),
                        h: opt(&s[5]),
                        dead: b(&s[6]),
                        gone: b(&s[7]),
                        side: s[8].as_u64().map(|x| x as u8),
                    },
                );
            }
        }
        TapeWorld {
            tape: tape.as_array().unwrap().clone(),
            pos: Cell::new(0),
            time: n(&world["time"]),
            units: RefCell::new(world["units"].as_array().unwrap().iter().map(view_of).collect()),
            ghosts,
            structs,
            islands,
            carriers: [carrier_of_json(&world["carriers"][0]), carrier_of_json(&world["carriers"][1])],
            ground: b(&world["ground"]),
            pick: b(&world["pick"]),
            acc: RefCell::new(acc),
            at,
            crew_after: RefCell::new(Vec::new()),
        }
    }
    /// The next tape entry: it must be `name`; its arguments are checked; returns (answer, dice drawn inside).
    /// The WASP's model build: its dice are the sensor head's saccade clock, which the port draws itself.
    pub fn skip_wasp_model(&self) {
        let i = self.pos.get();
        if self.tape.get(i).is_some_and(|e| e[0] == "model" && e[1][0] == "wasp") {
            assert_eq!(
                self.tape[i][3].as_u64(),
                Some(3),
                "{}: the WASP model's build drew other than the saccade's three dice",
                self.at
            );
            self.pos.set(i + 1);
        }
    }
    pub fn next(&self, name: &str, args: Value) -> (Value, u64) {
        self.skip_wasp_model();
        let i = self.pos.get();
        let e = self
            .tape
            .get(i)
            .unwrap_or_else(|| panic!("{}: the port called {name}{args} past the tape's end ({i})", self.at));
        let en = e[0].as_str().unwrap();
        if en != name {
            panic!("{}: tape entry {i}: the JS called {en}{}, the port {name}{args}", self.at, e[1]);
        }
        self.pos.set(i + 1);
        let at = format!("{} tape {i} {name}", self.at);
        self.acc.borrow_mut().json(&args, &e[1], &at);
        (e[2].clone(), e[3].as_u64().unwrap())
    }
    fn q(&self, name: &str, args: Value) -> Value {
        let (r, nd) = self.next(name, args);
        assert_eq!(nd, 0, "{}: {name} drew dice in the JS but is a query here", self.at);
        r
    }
    fn call(&self, name: &str, args: Value, d: &mut dyn Dice) -> Value {
        let (r, nd) = self.next(name, args);
        for _ in 0..nd {
            d.random();
        }
        r
    }
}

pub fn member_set(m: &mut CrewMember, v: &Value) {
    m.x = n(&v["x"]);
    m.z = n(&v["z"]);
    m.y = opt(&v["y"]);
    m.yaw = n(&v["yaw"]);
    m.mode = mode_str(v["mode"].as_str().unwrap());
    m.seg = opt(&v["seg"]);
    m.s = opt(&v["s"]);
    m.speed = opt(&v["speed"]);
    m.final_mode = v["final"].as_str().map(mode_str);
    m.x0 = opt(&v["x0"]);
    m.z0 = opt(&v["z0"]);
    m.yaw0 = opt(&v["yaw0"]);
    m.path = if v["path"].is_null() {
        None
    } else {
        let p = &v["path"];
        Some([[n(&p[0][0]), n(&p[0][1])], [n(&p[1][0]), n(&p[1][1])]])
    };
}
pub fn member_of(v: &Value) -> CrewMember {
    let mut m = CrewMember {
        x: 0.0,
        z: 0.0,
        y: None,
        yaw: 0.0,
        mode: "idle",
        jersey: st(v["jersey"].as_str().unwrap()),
        hands: b(&v["hands"]),
        path: None,
        seg: None,
        s: None,
        speed: None,
        final_mode: None,
        x0: None,
        z0: None,
        yaw0: None,
    };
    member_set(&mut m, v);
    m
}
pub fn member_json(m: &CrewMember) -> Value {
    json!({
        "x": num(m.x), "z": num(m.z), "y": on(m.y), "yaw": num(m.yaw), "mode": m.mode, "seg": on(m.seg), "s": on(m.s),
        "speed": on(m.speed), "final": m.final_mode, "x0": on(m.x0), "z0": on(m.z0), "yaw0": on(m.yaw0),
        "path": m.path.map(|p| json!([[num(p[0][0]), num(p[0][1])], [num(p[1][0]), num(p[1][1])]])), "jersey": m.jersey, "hands": m.hands,
    })
}
fn kind_name(k: Kind) -> &'static str {
    k.as_str()
}

impl Squads for TapeWorld {
    fn squad_new(&self, side: u8, cnt: f64, kind: &str, d: &mut dyn Dice) -> SquadId {
        self.call("squad", json!([side, num(cnt), kind]), d).as_u64().unwrap()
    }
    fn squad_len(&self, q: SquadId) -> f64 {
        n(&self.q("q.len", json!([q])))
    }
    fn squad_stick(&self, q: SquadId, stick: &[StickPt], path: &[StickPt], d: &mut dyn Dice) {
        let s: Vec<Value> = stick.iter().map(|p| json!([num(p.x), num(p.y), num(p.z), num(p.yaw), p.g])).collect();
        let pth: Vec<Value> = path.iter().map(|p| json!([num(p.x), num(p.y), num(p.z), p.g])).collect();
        self.call("q.stick", json!([q, s, pth]), d);
    }
    fn squad_embark(&self, q: SquadId, gap: f64, d: &mut dyn Dice) {
        self.call("q.embark", json!([q, num(gap)]), d);
    }
    fn squad_boarded(&self, q: SquadId) -> bool {
        b(&self.q("q.boarded", json!([q])))
    }
    fn squad_board_now(&self, q: SquadId, d: &mut dyn Dice) {
        self.call("q.boardNow", json!([q]), d);
    }
    fn squad_deploy(&self, q: SquadId, path: &[[f64; 3]], slots: &[[f64; 3]], d: &mut dyn Dice) {
        let p: Vec<Value> = path.iter().map(|x| arr(x)).collect();
        let s: Vec<Value> = slots.iter().map(|x| arr(x)).collect();
        self.call("q.deploy", json!([q, p, s, null]), d);
    }
    fn squad_clear(&self, q: SquadId, x: f64, z: f64, r: f64) -> bool {
        b(&self.q("q.clear", json!([q, num(x), num(z), num(r)])))
    }
    fn squad_kill_all(&self, q: SquadId, d: &mut dyn Dice) {
        self.call("q.killAll", json!([q]), d);
    }
    fn squad_dispose(&self, q: SquadId, d: &mut dyn Dice) {
        self.call("q.dispose", json!([q]), d);
    }
    fn squad_update(&self, q: SquadId, dt: f64, time: f64, _pose: Option<&Pose>, d: &mut dyn Dice) {
        self.call("q.update", json!([q, num(dt), num(time)]), d);
    }
    fn squad_state(&self, q: SquadId) -> String {
        self.q("q.state", json!([q])).as_str().unwrap().into()
    }
    fn squad_set_state(&self, q: SquadId, s: &str, d: &mut dyn Dice) {
        self.call("q.setState", json!([q, s]), d);
    }
    fn squad_alive(&self, q: SquadId) -> f64 {
        n(&self.q("q.alive", json!([q])))
    }
    fn squad_holding(&self, q: SquadId) -> f64 {
        n(&self.q("q.holding", json!([q])))
    }
    fn squad_center(&self, q: SquadId) -> (f64, Vector3) {
        let r = self.q("q.center", json!([q]));
        (n(&r[0]), Vector3::new(n(&r[1]), n(&r[2]), n(&r[3])))
    }
    fn squad_hit(&self, q: SquadId, k: f64, d: &mut dyn Dice) {
        self.call("q.hit", json!([q, num(k)]), d);
    }
    fn squad_garrison(&self, q: SquadId, d: &mut dyn Dice) {
        self.call("q.garrison", json!([q]), d);
    }
    fn squad_shooter(&self, q: SquadId, d: &mut dyn Dice) -> [f64; 3] {
        a3(&self.call("q.shooter", json!([q]), d))
    }
    fn squad_count(&self, q: SquadId, states: &[&str]) -> f64 {
        n(&self.q("q.count", json!([q, states])))
    }
    fn squad_seat(&self, q: SquadId, _pose: &Pose, d: &mut dyn Dice) {
        self.call("q.seat", json!([q]), d);
    }
    fn squad_keep_aboard(&self, q: SquadId, alive: f64) {
        self.q("q.keepAboard", json!([q, num(alive)]));
    }
}

impl RotWorld for TapeWorld {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        n(&self.q("g", json!([num(x), num(z)])))
    }
    fn water(&self, x: f64, z: f64) -> bool {
        b(&self.q("w", json!([num(x), num(z)])))
    }
    fn surf_vel(&self, x: f64, z: f64) -> Option<SurfVel> {
        let r = self.q("sv", json!([num(x), num(z)]));
        if r.is_null() {
            return None;
        }
        Some(SurfVel { vx: n(&r[0]), vz: n(&r[1]), w: n(&r[2]), cx: n(&r[3]), cz: n(&r[4]), vy: n(&r[5]) })
    }
    fn is_water(&self, x: f64, z: f64) -> bool {
        b(&self.q("iw", json!([num(x), num(z)])))
    }
    fn deck_at(&self, side: u8, x: f64, z: f64) -> f64 {
        n(&self.q("da", json!([side, num(x), num(z)])))
    }
    fn smoke_blocks(&self, a: [f64; 3], c: [f64; 3]) -> bool {
        b(&self.q("smoke", json!([num(a[0]), num(a[1]), num(a[2]), num(c[0]), num(c[1]), num(c[2])])))
    }
    fn time(&self) -> f64 {
        self.time
    }
    fn units(&self) -> Vec<UnitView> {
        self.units.borrow().clone()
    }
    fn unit_view(&self, id: u64) -> Option<UnitView> {
        self.units.borrow().iter().chain(self.ghosts.iter()).find(|o| o.id == id).cloned()
    }
    fn carrier(&self, side: u8) -> Option<CarrierView> {
        self.carriers[side as usize - 1]
    }
    fn island(&self, i: usize) -> IslandView {
        self.islands[i].clone()
    }
    fn hq(&self, side: u8) -> usize {
        self.islands.iter().position(|i| i.hq && i.owner0 == side).unwrap()
    }
    fn structs(&self, isl: usize) -> Vec<[f64; 3]> {
        let r = self.q("structs", json!([isl]));
        r.as_array().unwrap().iter().map(a3).collect()
    }
    fn struct_view(&self, isl: usize, k: usize) -> StructView {
        *self.structs.get(&(isl, k)).unwrap_or_else(|| panic!("{}: struct {isl}/{k} not recorded", self.at))
    }
    fn ground_war(&self) -> bool {
        self.ground
    }
    fn has_pick_expansion(&self) -> bool {
        self.pick
    }
    fn pick_expansion(&self, d: &mut dyn Dice) -> Option<usize> {
        self.call("pick", json!([]), d).as_u64().map(|x| x as usize)
    }
    fn shoot(&self, side: u8, p: [f64; 3], v: [f64; 3], life: f64, _col: Option<[f64; 3]>, d: &mut dyn Dice) {
        self.call(
            "shoot",
            json!(["b", side, num(p[0]), num(p[1]), num(p[2]), num(v[0]), num(v[1]), num(v[2]), num(life)]),
            d,
        );
    }
    fn feed(&self, msg: &str, kind: &str, d: &mut dyn Dice) {
        self.call("feed", json!([msg, kind]), d);
    }
    fn boom_at(&self, x: f64, y: f64, z: f64, big: f64, d: &mut dyn Dice) {
        self.call("boom", json!([num(x), num(y), num(z), num(big)]), d);
    }
    fn blast(&self, x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8, d: &mut dyn Dice) {
        let a = self.call("blast", json!([num(x), num(y), num(z), num(r), num(dmg), side]), d);
        *self.units.borrow_mut() = a.as_array().unwrap().iter().map(view_of).collect();
    }
    fn add_score(&self, s: f64, d: &mut dyn Dice) {
        self.call("score", json!([num(s)]), d);
    }
    fn hear(&self, x: f64, y: f64, z: f64, range: f64) -> f64 {
        n(&self.q("hear", json!([num(x), num(y), num(z), num(range)])))
    }
    fn rwr_add(&self, brg: f64, dist: f64, k: f64, close: bool, firing: bool) {
        self.q("rwr", json!(["W", num(brg), num(dist), num(k), close, firing]));
    }
    fn hot_lz(&self, isl: usize, side: u8, kind: Kind, d: &mut dyn Dice) -> Option<Target> {
        let r = self.call("hotLZ", json!([isl, side, kind_name(kind)]), d);
        lz_of(&r)
    }
    fn landing(&self, unit: u64, _squad: SquadId, side: u8, isl: Option<usize>, d: &mut dyn Dice) -> Landed {
        let r = self.call("landing", json!([unit, side, isl]), d);
        Landed { id: r["id"].as_u64().unwrap(), casevac: b(&r["cv"]) }
    }
    fn casevac_unload(&self, unit: u64, x: f64, z: f64, done: bool, dt: f64, d: &mut dyn Dice) -> (bool, bool) {
        let r = self.call("cv", json!([unit, num(x), num(z), done, num(dt)]), d);
        (b(&r[0]), n(&r[1]) != n(&r[2]))
    }
    fn add_squad_unit(&self, rec: &UnitRec, isl: usize, d: &mut dyn Dice) -> u64 {
        let r = self.call(
            "addUnit",
            json!([
                rec.side,
                num(rec.p.x),
                num(rec.p.y),
                num(rec.p.z),
                num(rec.hp),
                num(rec.cd),
                on(rec.cap_time),
                isl
            ]),
            d,
        );
        r.as_u64().unwrap()
    }
    fn model(&self, kind: Kind, d: &mut dyn Dice) {
        self.call("model", json!([kind_name(kind)]), d);
    }
    fn crew_new(&self, members: &mut [CrewMember], seed: f64, d: &mut dyn Dice) -> CrewId {
        let r = self.call("crew.new", json!([num(seed)]), d);
        for (m, v) in members.iter_mut().zip(r[1].as_array().unwrap()) {
            member_set(m, v);
        }
        r[0].as_u64().unwrap()
    }
    fn crew_update(&self, crew: CrewId, members: &mut [CrewMember], dt: f64, time: f64, d: &mut dyn Dice) {
        let r = self.call("crew.update", json!([crew, num(dt), num(time)]), d);
        for (m, v) in members.iter_mut().zip(r.as_array().unwrap()) {
            member_set(m, v);
        }
    }
}

/// The dice a recorded call drew, in order; the test checks all were drawn.
pub struct TapeDice {
    pub v: Vec<f64>,
    pub i: usize,
}
impl Dice for TapeDice {
    fn random(&mut self) -> f64 {
        let x = *self.v.get(self.i).unwrap_or_else(|| panic!("the port drew a die past the JS's {} ", self.v.len()));
        self.i += 1;
        x
    }
}

// ------------------------------------------------------------------------------------------------ loaders
pub fn lz_of(t: &Value) -> Option<Target> {
    if t.is_null() {
        return None;
    }
    Some(Target {
        x: n(&t["x"]),
        y: n(&t["y"]),
        z: n(&t["z"]),
        hdg: opt(&t["hdg"]),
        vx: opt(&t["vx"]),
        vz: opt(&t["vz"]),
        vy: opt(&t["vy"]),
        ..Target::default()
    })
}
pub fn load_rotor(r: &mut Rotor, s: &Value) {
    let g = |k: &str| n(&s[k]);
    r.li = g("li");
    r.tx = g("tx");
    r.ty = g("ty");
    r.t = g("T");
    r.q = g("Q");
    r.ct = g("ct");
    r.cq = g("cq");
    r.mu = g("mu");
    r.lam = g("lam");
    r.lc = g("lc");
    r.stall = g("stall");
    r.vrs = g("vrs");
    r.ge = g("ge");
    r.a_ret = g("aRet");
    r.power = g("power");
    r.vi = g("vi");
    r.f = a3(&s["F"]);
    r.m = a3(&s["M"]);
    r.clock = opt(&s["_t"]);
}
pub fn rotor_json(r: &Rotor) -> Value {
    let mut o = json!({
        "F": arr(&r.f), "M": arr(&r.m), "li": num(r.li), "tx": num(r.tx), "ty": num(r.ty), "T": num(r.t), "Q": num(r.q),
        "ct": num(r.ct), "cq": num(r.cq), "mu": num(r.mu), "lam": num(r.lam), "lc": num(r.lc), "stall": num(r.stall),
        "vrs": num(r.vrs), "ge": num(r.ge), "aRet": num(r.a_ret), "power": num(r.power), "vi": num(r.vi),
    });
    if let Some(t) = r.clock {
        o["_t"] = num(t);
    }
    o
}
pub fn load_body(bd: &mut Body, s: &Value) {
    bd.pos = a3(&s["pos"]);
    bd.vel = a3(&s["vel"]);
    let q = &s["q"];
    bd.q = [n(&q[0]), n(&q[1]), n(&q[2]), n(&q[3])];
    bd.w = a3(&s["w"]);
    bd.f = a3(&s["F"]);
    bd.m = a3(&s["M"]);
    bd.contacts = n(&s["contacts"]);
    bd.load = n(&s["load"]);
    bd.landed = b(&s["landed"]);
    bd.agl = n(&s["agl"]);
    bd.wet = b(&s["wet"]);
    bd.gear_down = b(&s["gearDown"]);
    bd.max_sink = n(&s["maxSink"]);
    bd.obstructed = b(&s["obstructed"]);
    bd.touch =
        if s["touch"].is_null() { None } else { Some(Touch { vy: n(&s["touch"]["vy"]), hs: n(&s["touch"]["hs"]) }) };
    for (i, sl) in s["slip"].as_array().unwrap().iter().enumerate() {
        bd.slip[i] = [n(&sl[0]), n(&sl[1])];
    }
    bd.was_down = b(&s["wasDown"]);
    bd.nsum_prev = n(&s["nsumPrev"]);
    for (i, g) in s["gear"].as_array().unwrap().iter().enumerate() {
        bd.gear[i].mu = n(&g["mu"]);
        bd.gear[i].mu_s = opt(&g["muS"]);
    }
}
pub fn body_json(bd: &Body) -> Value {
    json!({
        "pos": arr(&bd.pos), "vel": arr(&bd.vel), "q": arr(&bd.q), "w": arr(&bd.w), "F": arr(&bd.f), "M": arr(&bd.m),
        "contacts": num(bd.contacts), "load": num(bd.load), "landed": bd.landed, "agl": num(bd.agl), "wet": bd.wet,
        "gearDown": bd.gear_down, "maxSink": num(bd.max_sink), "obstructed": bd.obstructed,
        "touch": bd.touch.map(|t| json!({ "vy": num(t.vy), "hs": num(t.hs) })),
        "slip": bd.slip.iter().map(|s| arr(s)).collect::<Vec<_>>(), "wasDown": bd.was_down, "nsumPrev": num(bd.nsum_prev),
        "gear": bd.gear.iter().map(|g| { let mut o = json!({ "mu": num(g.mu) }); if let Some(x) = g.mu_s { o["muS"] = num(x); } o }).collect::<Vec<_>>(),
    })
}
fn events_of(v: &Value) -> Vec<&'static str> {
    v.as_array().map_or(vec![], |a| a.iter().map(|e| st(e.as_str().unwrap())).collect())
}
fn ch46_mods_of(m: &Value) -> Option<Ch46Mods> {
    if m.is_null() {
        return None;
    }
    Some(Ch46Mods {
        sas_ok: m["sasOk"].as_bool(),
        lift_f: opt(&m["liftF"]),
        lift_a: opt(&m["liftA"]),
        vib: opt(&m["vib"]),
        fuel: opt(&m["fuel"]),
        eng: [m["eng0"].as_bool(), m["eng1"].as_bool()],
        eng_k: [opt(&m["engK0"]), opt(&m["engK1"])],
    })
}
fn ch46_mods_json(m: &Option<Ch46Mods>) -> Value {
    let Some(m) = m else { return Value::Null };
    let mut o = serde_json::Map::new();
    let mut put = |k: &str, v: Option<Value>| {
        if let Some(v) = v {
            o.insert(k.into(), v);
        }
    };
    put("sasOk", m.sas_ok.map(Value::from));
    put("liftF", m.lift_f.map(num));
    put("liftA", m.lift_a.map(num));
    put("vib", m.vib.map(num));
    put("fuel", m.fuel.map(num));
    put("eng0", m.eng[0].map(Value::from));
    put("eng1", m.eng[1].map(Value::from));
    put("engK0", m.eng_k[0].map(num));
    put("engK1", m.eng_k[1].map(num));
    Value::Object(o)
}
pub fn load_ch46(s: &Value) -> Ch46 {
    let mut c = Ch46::new(9.81);
    let g = |k: &str| n(&s[k]);
    c.payload = g("payload");
    c.fuel_kg = g("fuelKg");
    c.omega = g("omega");
    c.gov = g("gov");
    c.xmsn = g("xmsn");
    for (i, e) in s["eng"].as_array().unwrap().iter().enumerate() {
        let x = &mut c.eng[i];
        x.on = b(&e["on"]);
        x.ok = b(&e["ok"]);
        x.lit = b(&e["lit"]);
        x.n1 = n(&e["n1"]);
        x.p = n(&e["p"]);
        x.q = n(&e["q"]);
    }
    c.c.coll = n(&s["c"]["coll"]);
    c.c.lon = n(&s["c"]["lon"]);
    c.c.lat = n(&s["c"]["lat"]);
    c.c.ped = n(&s["c"]["ped"]);
    c.sas = b(&s["sas"]);
    c.lct = g("lct");
    c.ias = g("ias");
    c.vz = g("vz");
    c.agl = g("agl");
    c.landed = b(&s["landed"]);
    c.torque = g("torque");
    c.power = g("power");
    c.dead = dead_of(&s["dead"]);
    c.rho = g("rho");
    c.vib = g("vib");
    c.gov_i = opt(&s["govI"]);
    c.live = opt(&s["live"]);
    c.p_avail = opt(&s["pAvail"]);
    c.mods = ch46_mods_of(&s["mods"]);
    c.events = events_of(&s["events"]);
    load_rotor(&mut c.rf, &s["rf"]);
    load_rotor(&mut c.ra, &s["ra"]);
    load_body(&mut c.body, &s["body"]);
    c
}
pub fn ch46_json(c: &Ch46) -> Value {
    let mut o = json!({
        "payload": num(c.payload), "fuelKg": num(c.fuel_kg), "omega": num(c.omega), "gov": num(c.gov), "xmsn": num(c.xmsn),
        "eng": c.eng.iter().map(|e| json!({ "on": e.on, "ok": e.ok, "lit": e.lit, "n1": num(e.n1), "p": num(e.p), "q": num(e.q) })).collect::<Vec<_>>(),
        "c": { "coll": num(c.c.coll), "lon": num(c.c.lon), "lat": num(c.c.lat), "ped": num(c.c.ped) }, "sas": c.sas, "lct": num(c.lct),
        "ias": num(c.ias), "vz": num(c.vz), "agl": num(c.agl), "landed": c.landed, "torque": num(c.torque), "power": num(c.power),
        "dead": c.dead.unwrap_or(""), "rho": num(c.rho), "vib": num(c.vib), "rf": rotor_json(&c.rf), "ra": rotor_json(&c.ra),
        "body": body_json(&c.body), "events": c.events, "mods": ch46_mods_json(&c.mods),
    });
    for (k, x) in [("govI", c.gov_i), ("live", c.live), ("pAvail", c.p_avail)] {
        if let Some(x) = x {
            o[k] = num(x);
        }
    }
    o
}
fn mv22_mods_of(m: &Value) -> Option<Mv22Mods> {
    if m.is_null() {
        return None;
    }
    Some(Mv22Mods {
        sas_ok: m["sasOk"].as_bool(),
        lift_r: opt(&m["liftR"]),
        lift_l: opt(&m["liftL"]),
        eng: [m["eng0"].as_bool(), m["eng1"].as_bool()],
    })
}
fn mv22_mods_json(m: &Option<Mv22Mods>) -> Value {
    let Some(m) = m else { return Value::Null };
    let mut o = serde_json::Map::new();
    if let Some(x) = m.sas_ok {
        o.insert("sasOk".into(), x.into());
    }
    if let Some(x) = m.lift_r {
        o.insert("liftR".into(), num(x));
    }
    if let Some(x) = m.lift_l {
        o.insert("liftL".into(), num(x));
    }
    for k in 0..2 {
        if let Some(x) = m.eng[k] {
            o.insert(format!("eng{k}"), x.into());
        }
    }
    Value::Object(o)
}
pub fn load_mv22(s: &Value) -> Mv22 {
    let mut c = Mv22::new(9.81);
    let g = |k: &str| n(&s[k]);
    c.payload = g("payload");
    c.fuel_kg = g("fuelKg");
    c.omega = g("omega");
    for (i, e) in s["eng"].as_array().unwrap().iter().enumerate() {
        c.eng[i].ok = b(&e["ok"]);
        c.eng[i].n1 = n(&e["n1"]);
        c.eng[i].p = n(&e["p"]);
    }
    c.nac = g("nac");
    c.nac_cmd = g("nacCmd");
    c.gear = g("gear");
    c.gear_cmd = g("gearCmd");
    c.flap = g("flap");
    c.c.tcl = n(&s["c"]["tcl"]);
    c.c.lon = n(&s["c"]["lon"]);
    c.c.lat = n(&s["c"]["lat"]);
    c.c.ped = n(&s["c"]["ped"]);
    c.ias = g("ias");
    c.alpha = g("alpha");
    c.beta = g("beta");
    c.agl = g("agl");
    c.landed = b(&s["landed"]);
    c.power = g("power");
    c.torque = g("torque");
    c.dead = dead_of(&s["dead"]);
    c.rho = g("rho");
    c.wing_l = g("wingL");
    c.download = g("download");
    c.rpm_cmd = g("rpmCmd");
    c.k_h = g("kH");
    c.th_gov = g("thGov");
    c.th75 = opt(&s["th75"]);
    c.os_i = opt(&s["osI"]);
    c.gov_i = opt(&s["govI"]);
    c.live = opt(&s["live"]);
    c.mods = mv22_mods_of(&s["mods"]);
    c.events = events_of(&s["events"]);
    load_rotor(&mut c.r_r, &s["rR"]);
    load_rotor(&mut c.r_l, &s["rL"]);
    load_body(&mut c.body, &s["body"]);
    c
}
pub fn mv22_json(c: &Mv22) -> Value {
    let mut o = json!({
        "payload": num(c.payload), "fuelKg": num(c.fuel_kg), "omega": num(c.omega),
        "eng": c.eng.iter().map(|e| json!({ "ok": e.ok, "n1": num(e.n1), "p": num(e.p) })).collect::<Vec<_>>(),
        "nac": num(c.nac), "nacCmd": num(c.nac_cmd), "gear": num(c.gear), "gearCmd": num(c.gear_cmd), "flap": num(c.flap),
        "c": { "tcl": num(c.c.tcl), "lon": num(c.c.lon), "lat": num(c.c.lat), "ped": num(c.c.ped) }, "ias": num(c.ias),
        "alpha": num(c.alpha), "beta": num(c.beta), "agl": num(c.agl), "landed": c.landed, "power": num(c.power),
        "torque": num(c.torque), "dead": c.dead.unwrap_or(""), "rho": num(c.rho), "wingL": num(c.wing_l),
        "download": num(c.download), "rpmCmd": num(c.rpm_cmd), "kH": num(c.k_h), "thGov": num(c.th_gov),
        "rR": rotor_json(&c.r_r), "rL": rotor_json(&c.r_l), "body": body_json(&c.body), "events": c.events, "mods": mv22_mods_json(&c.mods),
    });
    for (k, x) in [("th75", c.th75), ("osI", c.os_i), ("govI", c.gov_i), ("live", c.live)] {
        if let Some(x) = x {
            o[k] = num(x);
        }
    }
    o
}
pub fn load_wasp(s: &Value) -> Wasp {
    let mut w = Wasp::new(9.81);
    let g = |k: &str| n(&s[k]);
    w.thrust = g("thrust");
    w.power = g("power");
    w.vf = g("vf");
    w.lip_m = g("lipM");
    w.mom_drag = g("momDrag");
    w.agl = g("agl");
    w.landed = b(&s["landed"]);
    w.dead = dead_of(&s["dead"]);
    w.rho = g("rho");
    w.duct_share = g("ductShare");
    w.thr_cmd = g("thrCmd");
    w.sas = b(&s["sas"]);
    w.extra = opt(&s["extra"]);
    w.mods = if s["mods"].is_null() {
        None
    } else {
        Some(WaspMods { power: opt(&s["mods"]["power"]), sas_ok: s["mods"]["sasOk"].as_bool() })
    };
    w.events = events_of(&s["events"]);
    load_body(&mut w.body, &s["body"]);
    w
}
fn wasp_mods_json(m: &WaspMods) -> Value {
    let mut o = serde_json::Map::new();
    if let Some(p) = m.power {
        o.insert("power".into(), num(p));
    }
    if let Some(s) = m.sas_ok {
        o.insert("sasOk".into(), s.into());
    }
    Value::Object(o)
}
fn dmg_event_json(e: &DmgEvent) -> Value {
    let mut o = json!({ "e": e.e });
    if let Some(k) = e.k {
        o["k"] = k.into();
    }
    if let Some(i) = e.id {
        o["id"] = i.into();
    }
    o
}
pub fn wasp_json(w: &Wasp) -> Value {
    let mut o = json!({
        "thrust": num(w.thrust), "power": num(w.power), "vf": num(w.vf), "lipM": num(w.lip_m), "momDrag": num(w.mom_drag),
        "agl": num(w.agl), "landed": w.landed, "dead": w.dead.unwrap_or(""), "rho": num(w.rho), "ductShare": num(w.duct_share),
        "thrCmd": num(w.thr_cmd), "sas": w.sas, "body": body_json(&w.body), "events": w.events,
        "mods": w.mods.map(|m| wasp_mods_json(&m)),
    });
    if let Some(x) = w.extra {
        o["extra"] = num(x);
    }
    o
}
fn tcmd(c: &Value) -> TCmd {
    let o = |k: &str| opt(&c[k]);
    TCmd {
        vx: o("vx"),
        vz: o("vz"),
        vy: o("vy"),
        hdg: o("hdg"),
        ax: o("ax"),
        az: o("az"),
        speed: o("speed"),
        dist: o("dist"),
        closing: o("closing"),
        h_des: o("hDes"),
        tilt: o("tilt"),
        a_max: o("aMax"),
        coll_fix: o("collFix"),
        pitch: o("pitch"),
        roll: o("roll"),
        ground: c["ground"].as_bool().unwrap_or(false),
        turning: c["turning"].as_bool().unwrap_or(false),
    }
}
fn tcmd_json(c: &TCmd) -> Value {
    json!({
        "vx": on(c.vx), "vz": on(c.vz), "vy": on(c.vy), "hdg": on(c.hdg), "ax": on(c.ax), "az": on(c.az), "speed": on(c.speed),
        "dist": on(c.dist), "closing": on(c.closing), "hDes": on(c.h_des), "tilt": on(c.tilt), "aMax": on(c.a_max),
        "collFix": on(c.coll_fix), "pitch": on(c.pitch), "roll": on(c.roll), "ground": c.ground, "turning": c.turning,
    })
}
fn why(s: &str) -> &'static str {
    match s {
        "high" => "high",
        "fast" => "fast",
        "fouled" => "fouled",
        o => panic!("why {o}"),
    }
}
pub fn load_tai(s: &Value, kind: Kind) -> TransportAi {
    let mut ai = TransportAi::new(if kind == Kind::Ch46 { CH46_AI } else { MV22_AI });
    ai.phase = Phase::parse(s["phase"].as_str().unwrap());
    ai.t = n(&s["t"]);
    ai.t_all = n(&s["tAll"]);
    ai.cmd = tcmd(&s["cmd"]);
    let ta = &s["ta"];
    ai.ta = Track {
        vx: n(&ta["vx"]),
        vz: n(&ta["vz"]),
        ax: n(&ta["ax"]),
        az: n(&ta["az"]),
        ok: ta["ok"].as_bool().unwrap_or(false),
    };
    ai.log = s["log"].as_array().unwrap().iter().map(|l| (n(&l[0]), Phase::parse(l[1].as_str().unwrap()))).collect();
    ai.gate_off = b(&s["gateOff"]);
    ai.wo_log = s["woLog"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| WaveoffLine {
            why: why(l[0].as_str().unwrap()),
            dist: n(&l[1]),
            rel: n(&l[2]),
            closing: n(&l[3]),
            high: n(&l[4]),
        })
        .collect();
    ai.chk = opt(&s["chk"]);
    ai.waveoffs = opt(&s["waveoffs"]);
    ai.wo_hdg = opt(&s["woHdg"]);
    ai.c0 = opt(&s["c0"]);
    ai.why = s["why"].as_str().map(why);
    ai.spot = if s["spot"].is_object() {
        Some(Spot { x: n(&s["spot"]["x"]), z: n(&s["spot"]["z"]), hdg: opt(&s["spot"]["hdg"]) })
    } else {
        None
    };
    ai.landed_at = if s["landedAt"].is_object() {
        let l = &s["landedAt"];
        Some(LandedAt { x: n(&l["x"]), z: n(&l["z"]), off: n(&l["off"]), t: n(&l["t"]) })
    } else {
        None
    };
    ai
}
pub fn tai_json(a: &TransportAi) -> Value {
    let mut o = json!({
        "phase": a.phase.as_str(), "t": num(a.t), "tAll": num(a.t_all), "cmd": tcmd_json(&a.cmd),
        "ta": { "vx": num(a.ta.vx), "vz": num(a.ta.vz), "ax": num(a.ta.ax), "az": num(a.ta.az), "ok": a.ta.ok },
        "log": a.log.iter().map(|(t, p)| json!([num(*t), p.as_str()])).collect::<Vec<_>>(), "gateOff": a.gate_off,
        "woLog": a.wo_log.iter().map(|l| json!([l.why, num(l.dist), num(l.rel), num(l.closing), num(l.high)])).collect::<Vec<_>>(),
        "spot": a.spot.map(|s| json!({ "x": num(s.x), "z": num(s.z), "hdg": on(s.hdg) })),
        "landedAt": a.landed_at.map(|l| json!({ "x": num(l.x), "z": num(l.z), "off": num(l.off), "t": num(l.t) })),
    });
    for (k, x) in [("chk", a.chk), ("waveoffs", a.waveoffs), ("woHdg", a.wo_hdg), ("c0", a.c0)] {
        if let Some(x) = x {
            o[k] = num(x);
        }
    }
    if let Some(w) = a.why {
        o["why"] = w.into();
    }
    o
}
fn integ(i: &Value) -> Integrators {
    Integrators {
        lon: n(&i["lon"]),
        lat: n(&i["lat"]),
        ped: n(&i["ped"]),
        coll: n(&i["coll"]),
        th: n(&i["th"]),
        ph: n(&i["ph"]),
    }
}
pub fn load_pilot(p: &Value, g: ngc_air::rotary::pilot::Gains) -> (Pilot, Option<f64>) {
    let mut x = Pilot::new(g);
    x.i = integ(&p["i"]);
    let c = &p["ctl"];
    x.ctl = Stick { coll: n(&c["coll"]), lon: n(&c["lon"]), lat: n(&c["lat"]), ped: n(&c["ped"]) };
    x.th_t = n(&p["thT"]);
    x.ph_t = n(&p["phT"]);
    x.r_t = n(&p["rT"]);
    (x, opt(&p["cMax"]))
}
pub fn pilot_json(p: &Pilot, c_max: Option<f64>, with_cmax: bool) -> Value {
    let i = &p.i;
    let mut o = json!({
        "i": { "lon": num(i.lon), "lat": num(i.lat), "ped": num(i.ped), "coll": num(i.coll), "th": num(i.th), "ph": num(i.ph) },
        "ctl": { "coll": num(p.ctl.coll), "lon": num(p.ctl.lon), "lat": num(p.ctl.lat), "ped": num(p.ctl.ped) },
        "thT": num(p.th_t), "phT": num(p.ph_t), "rT": num(p.r_t),
    });
    if with_cmax {
        o["cMax"] = on(c_max);
    }
    o
}
pub fn load_tilt(p: &Value) -> (TiltPilot, Option<f64>) {
    let mut x = TiltPilot::new(MV22_PILOT);
    let i = &p["i"];
    x.i = TiltI {
        lon: n(&i["lon"]),
        lat: n(&i["lat"]),
        ped: n(&i["ped"]),
        tcl: n(&i["tcl"]),
        th: n(&i["th"]),
        ph: n(&i["ph"]),
        aoa: n(&i["aoa"]),
        tcl_a: n(&i["tclA"]),
    };
    let c = &p["ctl"];
    x.ctl = TiltCtl {
        tcl: n(&c["tcl"]),
        lon: n(&c["lon"]),
        lat: n(&c["lat"]),
        ped: n(&c["ped"]),
        nac: n(&c["nac"]),
        gear: n(&c["gear"]),
        flap: n(&c["flap"]),
    };
    x.th_t = n(&p["thT"]);
    x.ph_t = n(&p["phT"]);
    x.nac_t = n(&p["nacT"]);
    x.k = n(&p["k"]);
    (x, opt(&p["cMax"]))
}
pub fn tilt_json(p: &TiltPilot, c_max: Option<f64>) -> Value {
    let i = &p.i;
    let c = &p.ctl;
    json!({
        "i": { "lon": num(i.lon), "lat": num(i.lat), "ped": num(i.ped), "tcl": num(i.tcl), "th": num(i.th), "ph": num(i.ph), "aoa": num(i.aoa), "tclA": num(i.tcl_a) },
        "ctl": { "tcl": num(c.tcl), "lon": num(c.lon), "lat": num(c.lat), "ped": num(c.ped), "nac": num(c.nac), "gear": num(c.gear), "flap": num(c.flap) },
        "thT": num(p.th_t), "phT": num(p.ph_t), "nacT": num(p.nac_t), "k": num(p.k), "cMax": on(c_max),
    })
}
pub fn load_wai(s: &Value) -> WaspAi {
    let o = &s["o"];
    let mut a = WaspAi::new(WaspOpts {
        id: opt(&o["id"]),
        slot: opt(&o["slot"]),
        slots: opt(&o["slots"]),
        home: o["home"].as_array().map(|h| [n(&h[0]), n(&h[1])]),
    });
    a.mode = WaspMode::parse(s["mode"].as_str().unwrap());
    a.t = n(&s["t"]);
    let c = &s["cmd"];
    a.cmd = WaspCmd { vx: n(&c["vx"]), vz: n(&c["vz"]), vy: n(&c["vy"]), hdg: n(&c["hdg"]) };
    a.fire = b(&s["fire"]);
    a.aim_ok = b(&s["aimOk"]);
    a.sweep = n(&s["sweep"]);
    a.look = opt(&s["look"]);
    a.pass = if s["pass"].is_object() {
        let p = &s["pass"];
        Some(Pass {
            side: n(&p["side"]),
            off: n(&p["off"]),
            start: n(&p["start"]),
            done: if p["done"].is_boolean() { None } else { Some(n(&p["done"])) },
            bearing: n(&p["bearing"]),
        })
    } else {
        None
    };
    a.hide = if s["hide"].is_object() {
        let h = &s["hide"];
        Some(Hide { x: n(&h["x"]), y: n(&h["y"]), z: n(&h["z"]) })
    } else {
        None
    };
    a
}
pub fn wai_json(a: &WaspAi) -> Value {
    json!({
        "mode": a.mode.as_str(), "t": num(a.t), "cmd": { "vx": num(a.cmd.vx), "vz": num(a.cmd.vz), "vy": num(a.cmd.vy), "hdg": num(a.cmd.hdg) },
        "fire": a.fire, "aimOk": a.aim_ok, "sweep": num(a.sweep), "look": on(a.look),
        "pass": a.pass.map(|p| json!({ "side": num(p.side), "off": num(p.off), "start": num(p.start), "done": p.done.map_or(Value::Bool(false), num), "bearing": num(p.bearing) })),
        "hide": a.hide.map(|h| json!({ "x": num(h.x), "y": num(h.y), "z": num(h.z) })),
        "o": { "id": on(a.o.id), "slot": on(a.o.slot), "slots": on(a.o.slots), "home": a.o.home.map(|h| arr(&h)) },
    })
}
fn pose_of(p: &Value) -> Pose {
    let q = &p["q"];
    Pose { p: v3(&p["p"]), q: Quaternion::new(n(&q[0]), n(&q[1]), n(&q[2]), n(&q[3])) }
}
fn pose_json(p: &Pose) -> Value {
    json!({ "p": vec3(p.p), "q": arr(&[p.q.x, p.q.y, p.q.z, p.q.w]) })
}
fn embark_of(e: &Value, kind: Kind) -> Option<Embark> {
    if e.is_null() {
        return None;
    }
    Some(Embark {
        kind,
        step: n(&e["step"]),
        t: n(&e["t"]),
        chocked: b(&e["chocked"]),
        members: e["members"].as_array().map(|a| a.iter().map(member_of).collect()),
        crew: e["crew"].as_u64(),
    })
}
fn embark_json(e: &Option<Embark>) -> Value {
    match e {
        None => Value::Null,
        Some(e) => json!({
            "step": num(e.step), "t": num(e.t), "chocked": e.chocked,
            "members": e.members.as_ref().map(|m| m.iter().map(member_json).collect::<Vec<_>>()), "crew": e.crew,
        }),
    }
}
fn cdm_of(c: &Value) -> Option<Cdm> {
    if c.is_null() {
        return None;
    }
    let mut hp = [1.0; 15];
    for (k, p) in CH46_DMG_PARTS.iter().enumerate() {
        hp[k] = n(&c["hp"][p.id]);
    }
    let dd = &c["D"];
    let mut d = Ch46Damage::new();
    d.fire = [n(&dd["fire"][0]), n(&dd["fire"][1])];
    d.fire_t = [n(&dd["fireT"][0]), n(&dd["fireT"][1])];
    d.bottles = n(&dd["bottles"]);
    d.sync_gone = b(&dd["syncGone"]);
    d.events = dd["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| DmgEvent {
            e: st(e["e"].as_str().unwrap()),
            k: e["k"].as_u64().map(|k| k as usize),
            id: e["id"].as_str().map(st),
        })
        .collect();
    let s = &c["sys"];
    Some(Cdm {
        hp,
        sys: Ch46Sys { ecl: [n(&s["ecl"][0]), n(&s["ecl"][1])], afcs: b(&s["afcs"]), sas: b(&s["sas"]) },
        last_hp: n(&c["lastHp"]),
        fire_t: n(&c["fireT"]),
        d,
    })
}
fn cdm_json(c: &Option<Cdm>) -> Value {
    let Some(c) = c else { return Value::Null };
    let mut hp = serde_json::Map::new();
    for (k, p) in CH46_DMG_PARTS.iter().enumerate() {
        hp.insert(p.id.into(), num(c.hp[k]));
    }
    json!({
        "hp": hp, "sys": { "ecl": arr(&c.sys.ecl), "afcs": c.sys.afcs, "sas": c.sys.sas }, "lastHp": num(c.last_hp), "fireT": num(c.fire_t),
        "D": { "fire": arr(&c.d.fire), "fireT": arr(&c.d.fire_t), "bottles": num(c.d.bottles),
            "events": c.d.events.iter().map(dmg_event_json).collect::<Vec<_>>(),
            "syncGone": c.d.sync_gone },
    })
}
fn kind_of(s: &str) -> Kind {
    match s {
        "ch46" => Kind::Ch46,
        "mv22" => Kind::Mv22,
        "wasp" => Kind::Wasp,
        _ => Kind::Squad,
    }
}

/// A recorded unit: the war's record and this module's state.
pub fn load_unit(s: &Value) -> (UnitRec, Option<RotUnit>) {
    let rec = UnitRec {
        id: s["id"].as_u64().unwrap(),
        ty: s["type"].as_str().unwrap().into(),
        kind: s["kind"].as_str().map(String::from),
        side: s["side"].as_u64().unwrap() as u8,
        p: v3(&s["p"]),
        v: v3(&s["v"]),
        yaw: n(&s["yaw"]),
        hp: n(&s["hp"]),
        hp_max: n(&s["hpMax"]),
        r: n(&s["r"]),
        cd: n(&s["cd"]),
        ph: n(&s["ph"]),
        state: s["state"].as_str().map(String::from),
        landed: b(&s["landed"]),
        dead: b(&s["dead"]),
        dying: b(&s["dying"]),
        gone: b(&s["gone"]),
        stowed: b(&s["stowed"]),
        target: target_of(&s["target"]),
        raid: target_of(&s["raid"]),
        home: s["home"].as_array().map(|h| [n(&h[0]), n(&h[1])]),
        reinforce: b(&s["reinforce"]),
        phase: opt(&s["phase"]),
        retarget: opt(&s["retarget"]),
        cap_time: opt(&s["capTime"]),
    };
    let Some(kind) = s["kind"].as_str().map(kind_of) else { return (rec, None) };
    let u = &s["U"];
    let craft = match kind {
        Kind::Ch46 | Kind::Mv22 => {
            let airframe = if kind == Kind::Ch46 {
                let (p, c_max) = load_pilot(&u["P"], CH46_PILOT);
                Airframe::Ch46 {
                    s: Box::new(load_ch46(&u["S"])),
                    p,
                    c_max,
                    engines: b(&u["engines"]),
                    gun_aim: if u["gunAim"].is_null() { None } else { Some(v3(&u["gunAim"])) },
                    gun_firing: b(&u["gunFiring"]),
                }
            } else {
                let (p, c_max) = load_tilt(&u["P"]);
                Airframe::Mv22 { s: Box::new(load_mv22(&u["S"])), p, c_max }
            };
            Craft::Transport(Box::new(TransportUnit {
                kind,
                side: rec.side,
                craft: airframe,
                ai: load_tai(&u["AI"], kind),
                squad: u["squad"].as_u64().unwrap(),
                n: if kind == Kind::Ch46 { 13.0 } else { 12.0 },
                ramp: n(&u["ramp"]),
                ramp_t: n(&u["rampT"]),
                unload_t: n(&u["unloadT"]),
                deployed: b(&u["deployed"]),
                time: n(&u["time"]),
                dead: dead_of(&u["dead"]),
                ev: u["ev"].as_str().map(st),
                parked: b(&u["parked"]),
                squad_external: b(&u["squadExternal"]),
                fold: opt(&u["fold"]).unwrap_or(0.0),
                folding: u["folding"].as_bool().unwrap_or(false),
                park_t: opt(&u["parkT"]),
                pad: [n(&u["pad"][0]), n(&u["pad"][1])],
                spot: s["spot"].as_array().map(|a| [n(&a[0]), n(&a[1])]),
                pose: pose_of(&u["pose"]),
                embark: embark_of(&u["embark"], kind),
                casevac: b(&u["cv"]),
            }))
        }
        Kind::Wasp => {
            let (p, _) = load_pilot(&u["P"], WASP_PILOT);
            let t = &u["target"];
            Craft::Wasp(Box::new(WaspUnit {
                s: Box::new(load_wasp(&u["S"])),
                p,
                ai: load_wai(&u["AI"]),
                dead: dead_of(&u["dead"]),
                cd: n(&u["cd"]),
                burst: n(&u["burst"]),
                firing: n(&u["firing"]),
                target: if t.is_null() {
                    None
                } else {
                    Some(WaspTgt {
                        x: n(&t["x"]),
                        y: n(&t["y"]),
                        z: n(&t["z"]),
                        vx: n(&t["vx"]),
                        vy: n(&t["vy"]),
                        vz: n(&t["vz"]),
                    })
                },
                ev: u["ev"].as_str().map(st),
                pose: pose_of(&u["pose"]),
                speed: 90.0,
                sacc: n(&u["sacc"]),
            }))
        }
        Kind::Squad => unreachable!(),
    };
    let r = RotUnit {
        id: rec.id,
        kind,
        side: rec.side,
        lz: lz_of(&s["lz"]),
        lp: if s["lp"].is_null() { None } else { Some(v3(&s["lp"])) },
        eng_hit: b(&s["engHit"]),
        crashing: b(&s["crashing"]),
        crash_t: opt(&s["crashT"]),
        catastrophic: b(&s["catastrophic"]),
        crashed: b(&s["crashed"]),
        cdm: cdm_of(&s["cdm"]),
        g_t: opt(&s["gT"]),
        g_b: opt(&s["gB"]),
        g_c: opt(&s["gC"]),
        g_tgt: s["gTgt"].as_u64(),
        squad_unit: s["squadUnit"].as_u64(),
        spot: s["spot"].as_array().map(|a| [n(&a[0]), n(&a[1])]),
        ambush: b(&s["ambush"]),
        die_t: opt(&s["dieT"]),
        crash_why: s["crashWhy"].as_str().map(st),
        had_tgt: b(&s["hadTgt"]),
        craft,
    };
    (rec, Some(r))
}

/// A unit in the snapshot's shape (rotaryhost.mjs `unitSnap`).
pub fn unit_json(rec: &UnitRec, r: Option<&RotUnit>, squad: Option<SquadId>) -> Value {
    let mut o = json!({
        "id": rec.id, "type": rec.ty, "kind": rec.kind, "side": rec.side, "p": vec3(rec.p), "v": vec3(rec.v), "yaw": num(rec.yaw),
        "hp": num(rec.hp), "hpMax": num(rec.hp_max), "r": num(rec.r), "cd": num(rec.cd), "ph": num(rec.ph), "state": rec.state,
        "landed": rec.landed, "dead": rec.dead, "dying": rec.dying, "gone": rec.gone, "stowed": rec.stowed,
        "target": target_json(rec.target), "raid": target_json(rec.raid), "home": rec.home.map(|h| arr(&h)), "reinforce": rec.reinforce,
        "phase": on(rec.phase), "retarget": on(rec.retarget), "capTime": on(rec.cap_time), "squad": squad,
    });
    let Some(r) = r else { return o };
    let extra = json!({
        "ambush": r.ambush, "dieT": on(r.die_t), "crashWhy": r.crash_why, "hadTgt": r.had_tgt,
        "lz": r.lz.map(|z| json!({ "x": num(z.x), "y": num(z.y), "z": num(z.z), "hdg": on(z.hdg), "vx": on(z.vx), "vz": on(z.vz), "vy": on(z.vy) })),
        "lp": r.lp.map(vec3), "engHit": r.eng_hit, "crashing": r.crashing, "crashT": on(r.crash_t), "catastrophic": r.catastrophic,
        "crashed": r.crashed, "cdm": cdm_json(&r.cdm), "gT": on(r.g_t), "gB": on(r.g_b), "gC": on(r.g_c), "gTgt": r.g_tgt,
        "squadUnit": r.squad_unit, "spot": r.spot.map(|s| arr(&s)),
    });
    for (k, v) in extra.as_object().unwrap() {
        o[k] = v.clone();
    }
    o["U"] = match &r.craft {
        Craft::Transport(t) => {
            let mut u = json!({
                "AI": tai_json(&t.ai), "ramp": num(t.ramp), "rampT": num(t.ramp_t), "unloadT": num(t.unload_t), "deployed": t.deployed,
                "time": num(t.time), "dead": t.dead.unwrap_or(""), "ev": t.ev, "parked": t.parked, "squadExternal": t.squad_external,
                "squad": t.squad, "pad": arr(&t.pad), "pose": pose_json(&t.pose), "cv": t.casevac, "embark": embark_json(&t.embark),
            });
            match &t.craft {
                Airframe::Ch46 { s, p, c_max, engines, gun_aim, gun_firing } => {
                    u["S"] = ch46_json(s);
                    u["P"] = pilot_json(p, *c_max, true);
                    u["engines"] = (*engines).into();
                    u["gunAim"] = gun_aim.map_or(Value::Null, vec3);
                    u["gunFiring"] = (*gun_firing).into();
                }
                Airframe::Mv22 { s, p, c_max } => {
                    u["S"] = mv22_json(s);
                    u["P"] = tilt_json(p, *c_max);
                    u["fold"] = num(t.fold);
                    u["folding"] = t.folding.into();
                    u["parkT"] = on(t.park_t);
                }
            }
            u
        }
        Craft::Wasp(x) => json!({
            "S": wasp_json(&x.s), "P": pilot_json(&x.p, None, false), "AI": wai_json(&x.ai), "cd": num(x.cd), "burst": num(x.burst),
            "firing": num(x.firing), "sacc": num(x.sacc), "dead": x.dead.unwrap_or(""), "ev": x.ev, "pose": pose_json(&x.pose),
            "target": x.target.map(|t| json!({ "x": num(t.x), "y": num(t.y), "z": num(t.z), "vx": num(t.vx), "vy": num(t.vy), "vz": num(t.vz) })),
        }),
        Craft::Squad(_) => Value::Null,
    };
    o
}

/// Compare the port's tree with the JS's: every key the port writes must be in the JS's (a key the JS left undefined
/// may be absent there when the port has it null or false); keys only the JS has are listed in `extra`.
pub fn cmp(acc: &mut Acc, got: &Value, want: &Value, at: &str, extra: &mut BTreeSet<String>) {
    match (got, want) {
        (Value::Object(g), Value::Object(w)) => {
            for (k, gv) in g {
                match w.get(k) {
                    Some(wv) => cmp(acc, gv, wv, &format!("{at}.{k}"), extra),
                    None => {
                        if !(gv.is_null() || gv == &Value::Bool(false)) {
                            acc.eq(format!("{gv}"), "(absent)".to_string(), || format!("{at}.{k}"));
                        }
                    }
                }
            }
            for k in w.keys() {
                if !g.contains_key(k) {
                    extra.insert(strip_idx(&format!("{at}.{k}")));
                }
            }
        }
        (Value::Array(g), Value::Array(w)) => {
            acc.eq(g.len(), w.len(), || format!("{at}.length"));
            for (i, (g, w)) in g.iter().zip(w).enumerate() {
                cmp(acc, g, w, &format!("{at}[{i}]"), extra);
            }
        }
        _ => acc.json(got, want, at),
    }
}
fn strip_idx(s: &str) -> String {
    let mut out = String::new();
    let mut skip = false;
    for c in s.chars() {
        if c == '[' {
            skip = true;
            out.push_str("[]");
        } else if c == ']' {
            skip = false;
        } else if !skip {
            out.push(c);
        }
    }
    // the record's own number is the first path segment
    out.split_once('.').map_or(out.clone(), |(_, r)| r.to_string())
}

impl ngc_air::rotary::troops::TroopsWorld for TapeWorld {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        RotWorld::ground_y(self, x, z)
    }
    fn on_deployed(&self, q: SquadId, cnt: f64, isl: Option<usize>, d: &mut dyn Dice) -> bool {
        b(&self.call("deployed", json!([q, num(cnt), isl]), d))
    }
}
/// A world with nothing in it but the tape (the player's craft's calls).
pub fn bare_world(tape: &Value, at: String) -> TapeWorld {
    let w = json!({ "time": 0, "units": [], "islands": [], "carriers": [null, null], "ground": false, "pick": false });
    TapeWorld::new(&w, None, tape, Acc::new("", ngc_golden::Tol::DEFAULT), at)
}

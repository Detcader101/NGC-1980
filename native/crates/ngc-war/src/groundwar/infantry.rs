//! The Marines' body on the infantry port: an adapter from groundsim's call-level traits ([`MarineBody`], the body
//! and drill parts of [`MarineHost`]) to `ngc_infantry` (`marine::Marine`: marine.js's cheap kinematic body;
//! `carepose::drill_at`: the M67 drill's timing). `ngc-infantry` does not know the war; the adapter lives here.
//!
//! groundsim reads and writes a body's fields directly ([`MarBody`], `st_mut`); the infantry body keeps marine.js's
//! whole state `M` (the hit rolls' counters, the stance clock, the trunk roll as well). Before each call into the
//! infantry body the fields groundsim may have written are copied in, after it the fields it may have changed are
//! copied out, so both stay one object as in the JS.
//!
//! [`InfantryHost`] answers `createMarine` and `drillAt` itself and hands everything else (the Marine squad AI, the rich
//! Marine, field care, fragmentHits, the inventory's loadouts, the tables) to the host it wraps.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;

use ngc_core::rng::Mulberry32;
use ngc_infantry::marine::Marine;
use ngc_infantry::marineai::{CoverId, CoverScore as MaiCoverScore, World as MaiWorld};
use serde_json::{Value, json};

use super::groundsim::{
    BodyCmd, BodyHit, BodyHitIn, FieldCare, GsTarget, GsUnit, MAR_PARTS, MarAi, MarBody, MarSound, MarineAi,
    MarineBody, MarineHost, RichHit, RichMarine, Thr,
};
use crate::runaway::rwworld::{Cover, Prepared, Taken, World};
use crate::runaway::squadai::{KnowId, Order, OrderType, Sound};

/// A Marine's body on `ngc_infantry::marine::Marine`.
#[derive(Debug)]
pub struct InfantryBody {
    m: RefCell<Marine>,
    st: MarBody,
}

/// marine.js's state from groundsim's view of it (the stance clock through the infantry port's NaN-preserving setter:
/// groundsim.js can hand a body a NaN clock, a JS defect carried).
fn write_in(m: &mut Marine, b: &MarBody) {
    let s = &mut m.state;
    s["x"] = json!(b.x);
    s["y"] = json!(b.y);
    s["z"] = json!(b.z);
    s["yaw"] = json!(b.yaw);
    s["vx"] = json!(b.vx);
    s["vz"] = json!(b.vz);
    s["speed"] = json!(b.speed);
    s["alive"] = json!(b.alive);
    s["able"] = json!(b.able);
    s["why"] = json!(b.why);
    s["laws"] = json!(b.laws);
    s["gl"] = json!(b.gl);
    s["frags"] = json!(b.frags);
    for (k, p) in MAR_PARTS.iter().enumerate() {
        s["hp"][*p] = json!(b.hp[k]);
    }
    s["stance"] = json!(b.stance);
    s["stanceFrom"] = json!(b.stance_from);
    s["stanceTo"] = json!(b.stance_to);
    s["gait"] = json!(b.gait);
    s["wounded"] = json!(b.wounded);
    s["mags"] = json!(b.mags);
    m.set_stance_t(b.stance_t);
}
/// groundsim's view of marine.js's state (the stance clock may be NaN: `Marine::stance_t`).
fn read_out(m: &Marine) -> MarBody {
    let s = &m.state;
    let f = |k: &str| s[k].as_f64().unwrap_or_else(|| panic!("marine state {k}: {}", s[k]));
    let t = |k: &str| s[k].as_str().unwrap_or_else(|| panic!("marine state {k}")).to_string();
    MarBody {
        x: f("x"),
        y: f("y"),
        z: f("z"),
        yaw: f("yaw"),
        vx: f("vx"),
        vz: f("vz"),
        speed: f("speed"),
        alive: s["alive"].as_bool().unwrap(),
        able: s["able"].as_bool().unwrap(),
        why: t("why"),
        laws: f("laws"),
        gl: f("gl"),
        frags: f("frags"),
        hp: std::array::from_fn(|k| s["hp"][MAR_PARTS[k]].as_f64().unwrap()),
        stance: t("stance"),
        stance_from: t("stanceFrom"),
        stance_to: t("stanceTo"),
        stance_t: m.stance_t(),
        gait: f("gait"),
        wounded: f("wounded"),
        mags: f("mags"),
    }
}

/// The keys of marine.js's state that groundsim does not see (see [`InfantryBody::full`]).
pub const FULL_KEYS: [&str; 14] = [
    "id",
    "side",
    "kind",
    "role",
    "seed",
    "deadT",
    "rounds",
    "firedT",
    "fireKind",
    "stanceDur",
    "headN",
    "hits",
    "trunkRolled",
    "trunkKia",
];

impl InfantryBody {
    /// `createMarine({ id, role, x, z, yaw, env, seed })`.
    pub fn create(
        id: u64,
        role: &str,
        x: f64,
        z: f64,
        yaw: f64,
        seed: Option<f64>,
        env: &dyn Fn(f64, f64) -> f64,
    ) -> Self {
        let mut o = json!({ "id": id, "role": role, "x": x, "z": z, "yaw": yaw });
        if let Some(s) = seed {
            o["seed"] = json!(s);
        }
        let m = Marine::new(&o, Some(env));
        let st = read_out(&m);
        InfantryBody { m: RefCell::new(m), st }
    }
    /// A body as it stands: groundsim's view and the rest of marine.js's state (`full`: [`FULL_KEYS`], null for what
    /// the JS has not set yet).
    pub fn from_state(st: MarBody, full: &Value) -> Self {
        let mut m = Marine { state: json!({ "vx": 0, "events": [], "hp": {} }) };
        write_in(&mut m, &st);
        for k in FULL_KEYS {
            if !full[k].is_null() || k == "fireKind" {
                m.state[k] = full[k].clone();
            }
        }
        InfantryBody { m: RefCell::new(m), st }
    }
    /// The rest of marine.js's state, [`FULL_KEYS`] (null: not set).
    pub fn full(&self) -> Value {
        let m = self.m.borrow();
        let mut o = serde_json::Map::new();
        for k in FULL_KEYS {
            o.insert(k.into(), m.state.get(k).cloned().unwrap_or(Value::Null));
        }
        Value::Object(o)
    }
    /// marine.js's `M.stanceDur` (None: not set yet: the body has not changed stance since it was made).
    pub fn stance_dur(&self) -> Option<f64> {
        self.m.borrow().state["stanceDur"].as_f64()
    }
    /// The infantry body with groundsim's writes copied in.
    fn synced(&self) -> std::cell::RefMut<'_, Marine> {
        let mut m = self.m.borrow_mut();
        write_in(&mut m, &self.st);
        m
    }
}

impl MarineBody for InfantryBody {
    fn st(&self) -> &MarBody {
        &self.st
    }
    fn st_mut(&mut self) -> &mut MarBody {
        &mut self.st
    }
    fn height(&self) -> f64 {
        self.synced().height()
    }
    fn step(&mut self, dt: f64, c: &BodyCmd, env: &dyn Fn(f64, f64) -> f64) {
        let mut cmd = json!({});
        if let Some(v) = c.vx {
            cmd["vx"] = json!(v);
        }
        if let Some(v) = c.vz {
            cmd["vz"] = json!(v);
        }
        if let Some(s) = &c.stance {
            cmd["stance"] = json!(s);
        }
        if let Some(f) = c.face {
            cmd["face"] = json!(f);
        }
        if let Some(k) = c.crawl {
            cmd["crawl"] = json!(k);
        }
        let st = {
            let mut m = self.synced();
            // (envLand: the height only, no water)
            m.step(dt, &cmd, env, None);
            read_out(&m)
        };
        self.st = st;
    }
    fn seg_hit(&self, a: [f64; 3], b: [f64; 3], pad: f64) -> f64 {
        self.synced().seg_hit(a, b, pad)
    }
    fn hit(&mut self, h: &BodyHitIn) -> BodyHit {
        let mut o = json!({ "hp": h.hp, "kind": h.kind });
        if let Some(p) = h.point {
            o["point"] = json!({ "x": p[0], "y": p[1], "z": p[2] });
        }
        if let Some(w) = &h.why {
            o["why"] = json!(w);
        }
        let (r, st) = {
            let mut m = self.synced();
            let r = m.hit(&o);
            (r, read_out(&m))
        };
        self.st = st;
        BodyHit {
            part: r["part"].as_str().map(String::from),
            kia: r["kia"].as_bool().unwrap(),
            wia: r["wia"].as_bool().unwrap(),
        }
    }
    fn part_at(&self, p: [f64; 3]) -> String {
        self.synced().part_at(p).into()
    }
    fn infantry(&self) -> Option<&InfantryBody> {
        Some(self)
    }
}

/// `drillAt(t, thr)` on `ngc_infantry::carepose::drill_at`: false when the drill is over, else `thr`'s phase and
/// progress.
pub fn drill_at(t: f64, thr: &mut Thr) -> bool {
    match ngc_infantry::carepose::drill_at(t) {
        Some((phase, p)) => {
            thr.phase = phase.into();
            thr.p = p;
            true
        }
        None => false,
    }
}

/// A [`MarineHost`] whose bodies and M67 drill are the infantry port's; the rest is `inner`'s.
#[derive(Debug)]
pub struct InfantryHost<H: MarineHost> {
    pub inner: H,
}
impl<H: MarineHost> MarineHost for InfantryHost<H> {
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
        Box::new(InfantryBody::create(id, role, x, z, yaw, seed, env))
    }
    fn ai(&mut self, island: u64, seed: f64) -> Box<dyn MarineAi> {
        self.inner.ai(island, seed)
    }
    fn rich(&mut self, u: &GsUnit, inv: u64) -> Box<dyn RichMarine> {
        self.inner.rich(u, inv)
    }
    fn field_care(&mut self) -> Box<dyn FieldCare> {
        self.inner.field_care()
    }
    fn fragment_hits(&mut self, preset: &str, dist: f64, r: &mut Mulberry32, prone: bool) -> Vec<RichHit> {
        self.inner.fragment_hits(preset, dist, r, prone)
    }
    fn loadout(&mut self, kit: &str) -> u64 {
        self.inner.loadout(kit)
    }
    fn drill_at(&mut self, t: f64, thr: &mut Thr) -> bool {
        drill_at(t, thr)
    }
    fn role_kit(&self, role: &str) -> Option<String> {
        self.inner.role_kit(role)
    }
    fn pace_speed(&self, pace: &str) -> Option<f64> {
        self.inner.pace_speed(pace)
    }
    fn release_t(&self) -> f64 {
        self.inner.release_t()
    }
    fn cook_s(&self) -> f64 {
        self.inner.cook_s()
    }
}

// ------------------------------------------------------------------------------------------------- the Marine AI
/// How many of the Marine AI's last log entries the goldens record (gen/gsstate.mjs `LOG_TAIL`); the adapter keeps
/// at least these (the JS's log grows for ever and nothing reads it).
pub const LOG_TAIL: usize = 6;
const LOG_KEEP: usize = 64;

/// A battle's Marine squad AI on `ngc_infantry::marineai::MarineAi` (marineai.js `createMarineAI(M.world, { seed })`).
///
/// In the JS the AI's members ARE the ground war's units: it reads their place, `alive`, `able`, `laws`, `frags`, `gl`
/// and `role`, and writes their `u.ai`, which groundsim and field care also write (the host's peace, a firing position
/// moved ashore, a grenade thrown, a medic's errands). The infantry AI keeps its members as JSON; before each call the
/// units' fields and their [`MarAi`] views are copied in, after it the views are copied out, so both stay one object.
///
/// The world is the battle map's query ([`World`]); its cover spots are handed to the AI by their index in the
/// query's spot list (`W.allCover`), as JSON mirrors whose claims (`taken`, `takenT`) are written back after the call.
/// A spot the AI holds (`a.cover`) is an object of one query in the JS: when gwmap.js rebuilds the query the holder
/// keeps the old object, so the adapter turns its handles into the spots as they last were.
#[derive(Clone, Debug)]
pub struct InfantryAi {
    pub ai: ngc_infantry::marineai::MarineAi,
    /// the members' unit ids, in the AI's member order
    pub ids: Vec<u64>,
    /// the query the AI's `{ $cover }` handles index (None: the next one it is given)
    query_id: Option<u64>,
    /// those spots as they were at the end of the last call
    held: HashMap<usize, Value>,
    /// log entries dropped from the front
    log_base: usize,
}

fn taken_json(t: Taken) -> Value {
    match t {
        Taken::None => Value::Null,
        Taken::Id(id) => json!(id),
        Taken::Tf => json!("tf"),
    }
}
fn taken_of(v: &Value) -> Taken {
    match v {
        Value::Null => Taken::None,
        Value::String(s) if s == "tf" => Taken::Tf,
        Value::Number(n) => Taken::Id(n.as_u64().unwrap_or_else(|| n.as_f64().unwrap() as u64)),
        o => panic!("a cover spot's claim {o}"),
    }
}
/// A cover spot as the JS's object (`{ x, z, y, h, nx, nz, ob, taken, takenT }`; `ob` is not the AI's).
pub fn cover_json(c: &Cover) -> Value {
    json!({ "x": c.x, "z": c.z, "y": c.y, "h": c.h, "nx": c.nx, "nz": c.nz, "taken": taken_json(c.taken.get()), "takenT": c.taken_t.get() })
}
pub fn kid_json(k: &KnowId) -> Value {
    match k {
        KnowId::Id(n) => json!(n),
        KnowId::Snd(s) => json!(s),
    }
}
fn kid_of(v: &Value) -> Option<KnowId> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(KnowId::Snd(s.clone())),
        Value::Number(n) => Some(KnowId::Id(n.as_u64().unwrap_or_else(|| n.as_f64().unwrap() as u64))),
        o => panic!("a target id {o}"),
    }
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}
/// An order as the JS's object (`{ type, x, z, r }`, what is undefined left out).
pub fn order_json(o: &Order) -> Value {
    let ty = match o.ty {
        OrderType::Take => "take",
        OrderType::Defend => "defend",
        OrderType::Patrol => "patrol",
        OrderType::Retreat => "retreat",
        OrderType::Hold => "hold",
    };
    let mut v = json!({ "type": ty });
    for (k, x) in [("x", o.x), ("z", o.z), ("r", o.r)] {
        if let Some(x) = x {
            v[k] = json!(x);
        }
    }
    if !o.points.is_empty() {
        v["points"] = json!(o.points);
    }
    v
}
/// A target as groundsim lists it for the Marine AI (undefined fields left out).
pub fn target_json(t: &GsTarget) -> Value {
    let mut v = json!({ "id": kid_json(&t.id), "side": t.side, "kind": t.kind, "x": t.x, "y": t.y, "z": t.z, "h": t.h, "alive": t.alive });
    for (k, x) in [("vx", t.vx), ("vz", t.vz), ("firing", t.firing), ("cover", t.cover)] {
        if let Some(x) = x {
            v[k] = json!(x);
        }
    }
    v
}
/// A sound (`{ x, y, z, loud, side, kind, src }`, `src` left out when undefined).
pub fn sound_json(s: &Sound) -> Value {
    let mut v = json!({ "x": s.x, "y": s.y, "z": s.z, "loud": s.loud, "side": s.side, "kind": s.kind });
    if let Some(k) = &s.src {
        v["src"] = kid_json(k);
    }
    v
}
/// groundsim's view of the AI's intent for a man (`u.ai`).
pub fn view_of(a: &Value) -> MarAi {
    let s = |k: &str| a[k].as_str().unwrap_or_else(|| panic!("marine ai {k}: {}", a[k])).to_string();
    MarAi {
        mv: if a["move"].is_null() { None } else { Some([num(&a["move"][0]), num(&a["move"][1])]) },
        pace: s("pace"),
        pace_v: a["paceV"].as_f64(),
        stance: s("stance"),
        face: a["face"].as_f64(),
        aim: if a["aim"].is_null() { None } else { Some([num(&a["aim"][0]), num(&a["aim"][1]), num(&a["aim"][2])]) },
        aim_id: kid_of(&a["aimId"]),
        fire: a["fire"].as_str().map(String::from),
        law: truthy(&a["law"]),
        frag: truthy(&a["frag"]),
        supp: num(&a["supp"]),
        state: s("state"),
    }
}
/// What groundsim and field care wrote into `u.ai`, back into the AI's object (the view keeps only whether a LAW or a
/// grenade is the man's job: the host only ever clears them).
pub fn view_in(a: &mut Value, v: &MarAi) {
    a["move"] = v.mv.map_or(Value::Null, |m| json!(m));
    a["pace"] = json!(v.pace);
    match v.pace_v {
        Some(p) => a["paceV"] = json!(p),
        None => {
            a.as_object_mut().unwrap().remove("paceV");
        }
    }
    a["stance"] = json!(v.stance);
    match v.face {
        Some(f) => a["face"] = json!(f),
        None => {
            a.as_object_mut().unwrap().remove("face");
        }
    }
    a["aim"] = v.aim.map_or(Value::Null, |m| json!(m));
    a["aimId"] = v.aim_id.as_ref().map_or(Value::Null, kid_json);
    match &v.fire {
        Some(f) => a["fire"] = json!(f),
        None if a["fire"].is_string() => a["fire"] = Value::Null,
        None => {}
    }
    if !v.law && truthy(&a["law"]) {
        a["law"] = Value::Null;
    }
    if !v.frag && truthy(&a["frag"]) {
        a["frag"] = Value::Null;
    }
    a["supp"] = json!(v.supp);
    a["state"] = json!(v.state);
}
/// A member's JSON from its unit (what marineai.js reads of `m`).
fn member_fields(m: &mut Value, u: &GsUnit) {
    let p = u.mar();
    m["id"] = json!(u.id);
    m["role"] = json!(p.role);
    m["x"] = json!(u.x);
    m["y"] = json!(u.y);
    m["z"] = json!(u.z);
    m["yaw"] = json!(u.yaw);
    m["alive"] = json!(u.alive);
    m["able"] = json!(p.able);
    m["laws"] = json!(p.laws);
    m["frags"] = json!(p.frags);
    m["gl"] = json!(p.gl);
}
fn members_in(state: &mut Value, ids: &[u64], units: &[GsUnit], only: Option<u64>) {
    for (i, id) in ids.iter().enumerate() {
        if only.is_some_and(|o| o != *id) {
            continue;
        }
        let Some(u) = units.iter().find(|u| u.id == *id) else { continue };
        let m = &mut state["members"][i];
        member_fields(m, u);
        if let Some(v) = &u.mar().ai
            && !m["ai"].is_null()
        {
            view_in(&mut m["ai"], v);
        }
    }
}

/// The Marine AI's world: the battle map's query, its cover spots as JSON mirrors by their index in `W.allCover`.
struct AiWorld<'a, 'w> {
    w: &'a World<'w>,
    /// spot index -> (obstacle, its spot)
    flat: Vec<(usize, usize)>,
    /// obstacle -> its first spot's index
    off: Vec<usize>,
    mirror: Vec<OnceCell<Value>>,
}
impl std::fmt::Debug for AiWorld<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AiWorld({} spots)", self.flat.len())
    }
}
impl<'a, 'w> AiWorld<'a, 'w> {
    fn new(w: &'a World<'w>) -> Self {
        let mut flat = Vec::new();
        let mut off = Vec::with_capacity(w.obstacles.len());
        for (i, o) in w.obstacles.iter().enumerate() {
            off.push(flat.len());
            for k in 0..o.cover.len() {
                flat.push((i, k));
            }
        }
        let mirror = (0..flat.len()).map(|_| OnceCell::new()).collect();
        AiWorld { w, flat, off, mirror }
    }
    fn cover(&self, cp: usize) -> &Cover {
        let (i, k) = self.flat[cp];
        &self.w.obstacles[i].cover[k]
    }
    /// The AI's claims back onto the query's spots.
    fn write_back(&self) {
        for (cp, m) in self.mirror.iter().enumerate() {
            if let Some(v) = m.get() {
                let c = self.cover(cp);
                c.taken.set(taken_of(&v["taken"]));
                c.taken_t.set(v["takenT"].as_f64());
            }
        }
    }
}
impl MaiWorld for AiWorld<'_, '_> {
    fn height(&mut self, x: f64, z: f64) -> f64 {
        self.w.h(x, z)
    }
    fn los(&mut self, a: [f64; 3], b: [f64; 3]) -> bool {
        self.w.los(a[0], a[1], a[2], b[0], b[1], b[2])
    }
    fn is_water(&mut self, x: f64, z: f64) -> bool {
        self.w.is_water(x, z)
    }
    fn cover_points(&mut self, x: f64, z: f64, r: f64) -> Vec<CoverId> {
        self.w.cover_points(x, z, r).into_iter().map(|(i, k)| self.off[i] + k).collect()
    }
    fn cover_score(&mut self, cp: CoverId, t: [f64; 3], low: f64, high: f64) -> MaiCoverScore {
        // (the spot as the AI may have just claimed it: the score does not read the claim)
        let s = self.w.cover_score(self.cover(cp), t[0], t[1], t[2], low, high);
        MaiCoverScore { hidden: s.hidden, can_fire: s.can_fire, facing: s.facing }
    }
    fn cover_point(&self, cp: CoverId) -> &Value {
        self.mirror[cp].get_or_init(|| cover_json(self.cover(cp)))
    }
    fn cover_point_mut(&mut self, cp: CoverId) -> &mut Value {
        let v = cover_json(self.cover(cp));
        let _ = self.mirror[cp].get_or_init(|| v);
        self.mirror[cp].get_mut().unwrap()
    }
    fn raycast(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<f64> {
        self.w.raycast(a[0], a[1], a[2], b[0], b[1], b[2]).map(|h| h.t)
    }
    fn steer(&mut self, x: f64, z: f64, dx: f64, dz: f64, r: f64, look: f64, ignore: f64) -> [f64; 2] {
        self.w.steer(x, z, dx, dz, r, look, ignore)
    }
}

impl InfantryAi {
    /// `createMarineAI(world, { seed })` (`rng(seed)`: the seed `>>> 0`).
    pub fn new(seed: f64) -> Self {
        InfantryAi {
            ai: ngc_infantry::marineai::MarineAi::new(ngc_core::jsmath::to_uint32(seed)),
            ids: Vec::new(),
            query_id: None,
            held: HashMap::new(),
            log_base: 0,
        }
    }
    fn ix(&self, id: u64) -> Option<usize> {
        self.ids.iter().position(|x| *x == id)
    }
    /// A unit as a member (added to the AI's members the first time).
    fn member(&mut self, id: u64, units: &[GsUnit]) -> usize {
        if let Some(i) = self.ix(id) {
            return i;
        }
        let u = units.iter().find(|u| u.id == id).unwrap_or_else(|| panic!("Marine AI: unit {id} is not in GS.units"));
        let mut m = json!({ "ai": null });
        member_fields(&mut m, u);
        self.ids.push(id);
        self.ai.insert_member(m)
    }
    fn read_out(&self, units: &mut [GsUnit]) {
        for (i, id) in self.ids.iter().enumerate() {
            let a = &self.ai.member(i)["ai"];
            if a.is_null() {
                continue;
            }
            if let Some(u) = units.iter_mut().find(|u| u.id == *id) {
                u.mar_mut().ai = Some(view_of(a));
            }
        }
    }
    fn trim_log(&mut self) {
        let log = self.ai.state["log"].as_array_mut().unwrap();
        if log.len() > LOG_KEEP {
            let n = log.len() - LOG_TAIL;
            log.drain(..n);
            self.log_base += n;
        }
    }
    /// The world the AI is about to be given: a rebuilt query turns the handles the AI holds into the spots as they
    /// last were (the JS's holder keeps the old object).
    fn sync_gen(&mut self, w: &World) {
        let g = w.query_id();
        if self.query_id.is_some_and(|old| old != g) {
            for m in self.ai.state["members"].as_array_mut().unwrap() {
                let c = &mut m["ai"]["cover"];
                if let Some(k) = c.get("$cover").and_then(Value::as_u64) {
                    *c = self
                        .held
                        .get(&(k as usize))
                        .cloned()
                        .unwrap_or_else(|| panic!("Marine AI: cover {k} not held"));
                }
            }
            self.held.clear();
        }
        self.query_id = Some(g);
    }
    /// The spots the AI holds, as they are now.
    fn hold(&mut self, aw: &AiWorld) {
        self.held.clear();
        for m in self.ai.state["members"].as_array().unwrap() {
            if let Some(k) = m["ai"]["cover"].get("$cover").and_then(Value::as_u64) {
                self.held.insert(k as usize, aw.cover_point(k as usize).clone());
            }
        }
    }
    fn with_world<R>(
        &mut self,
        w: &World,
        f: impl FnOnce(&mut ngc_infantry::marineai::MarineAi, &mut AiWorld) -> R,
    ) -> R {
        self.sync_gen(w);
        let mut aw = AiWorld::new(w);
        let r = f(&mut self.ai, &mut aw);
        aw.write_back();
        self.hold(&aw);
        r
    }

    /// Loads the AI's whole state as gen/gsstate.mjs records it (`marSt`); `prep`: the battle map's query when it is
    /// built (the one the state's `{ $cover }` handles index).
    pub fn load(&mut self, v: &Value, prep: Option<&Prepared>) {
        self.ids = v["members"].as_array().unwrap().iter().map(|m| m["id"].as_u64().unwrap()).collect();
        let log = v["log"].clone();
        self.log_base = v["logN"].as_u64().unwrap() as usize - log.as_array().unwrap().len();
        let state = json!({ "squads": v["squads"], "members": v["members"], "time": v["time"], "sounds": v["sounds"],
            "log": log, "byMember": v["byMember"] });
        self.ai.load_snapshot(state, v["rng"].as_u64().unwrap() as u32);
        self.held.clear();
        self.query_id = prep.map(|p| p.query_id());
        if let Some(p) = prep {
            let h = |_: f64, _: f64| 0.0;
            let w = World::view(&h, None, p);
            let aw = AiWorld::new(&w);
            self.hold(&aw);
        }
    }
    /// The AI's whole state in gen/gsstate.mjs's shape (`marSt`), with the members as the units are now (in the JS
    /// they are the units) and listed in the squads' order.
    pub fn state(&self, units: &[GsUnit]) -> Value {
        let mut st = self.ai.state.clone();
        members_in(&mut st, &self.ids, units, None);
        // the JS's member order: the squads' members, each once
        let mut order: Vec<usize> = Vec::new();
        for sq in st["squads"].as_array().unwrap() {
            for i in sq["members"].as_array().unwrap() {
                let i = i.as_u64().unwrap() as usize;
                if !order.contains(&i) {
                    order.push(i);
                }
            }
        }
        // (then a man the host took out of his squad: only the member index holds him)
        for e in st["byMember"].as_array().unwrap() {
            let i = e[1]["m"].as_u64().unwrap() as usize;
            if !order.contains(&i) {
                order.push(i);
            }
        }
        let new_ix = |i: usize| order.iter().position(|x| *x == i).map_or(Value::from(-1), Value::from);
        let members: Vec<Value> = order.iter().map(|&i| st["members"][i].clone()).collect();
        let mut squads = st["squads"].clone();
        for sq in squads.as_array_mut().unwrap() {
            let ms: Vec<Value> =
                sq["members"].as_array().unwrap().iter().map(|i| new_ix(i.as_u64().unwrap() as usize)).collect();
            sq["members"] = Value::Array(ms);
            // (field care's clocks on the squad objects are field care's state, not the AI's)
            for k in super::marines::CARE_SQUAD_KEYS {
                sq.as_object_mut().unwrap().remove(k);
            }
        }
        let mut by = st["byMember"].clone();
        for e in by.as_array_mut().unwrap() {
            let i = e[1]["m"].as_u64().unwrap() as usize;
            e[1]["m"] = new_ix(i);
        }
        let log = st["log"].as_array().unwrap();
        let tail: Vec<Value> = log[log.len().saturating_sub(LOG_TAIL)..].to_vec();
        json!({ "squads": squads, "members": members, "time": st["time"], "sounds": st["sounds"],
            "logN": self.log_base + log.len(), "log": tail, "byMember": by, "rng": self.ai.rng.state() })
    }
}

impl MarineAi for InfantryAi {
    fn add_squad(&mut self, id: &str, side: u8, members: &[u64], order: &Order, units: &mut [GsUnit]) {
        members_in(&mut self.ai.state, &self.ids, units, None);
        let ms: Vec<usize> = members.iter().map(|&m| self.member(m, units)).collect();
        self.ai.add_squad(json!(id), Some(json!(side)), &ms, Some(order_json(order)));
        self.read_out(units);
    }
    fn add_member(&mut self, id: &str, m: u64, units: &mut [GsUnit]) {
        if !self.ai.state["squads"].as_array().unwrap().iter().any(|s| s["id"] == id) {
            return;
        }
        members_in(&mut self.ai.state, &self.ids, units, None);
        let mi = self.member(m, units);
        self.ai.add_member(&json!(id), mi);
        self.read_out(units);
    }
    fn order(&mut self, id: &str, order: &Order, units: &mut [GsUnit]) {
        members_in(&mut self.ai.state, &self.ids, units, None);
        self.ai.order(&json!(id), order_json(order));
        self.trim_log();
        self.read_out(units);
    }
    fn hear(&mut self, s: &MarSound) {
        self.ai.hear(sound_json(s));
    }
    fn near_miss(&mut self, id: u64, k: f64, units: &mut [GsUnit]) {
        members_in(&mut self.ai.state, &self.ids, units, None);
        self.ai.near_miss(&json!(id), k);
        self.read_out(units);
    }
    fn casualty(&mut self, id: u64, kind: &str, units: &mut [GsUnit]) {
        members_in(&mut self.ai.state, &self.ids, units, None);
        self.ai.casualty(&json!(id), kind);
        self.trim_log();
        self.read_out(units);
    }
    fn update(&mut self, dt: f64, targets: &[GsTarget], units: &mut [GsUnit], world: &World) {
        members_in(&mut self.ai.state, &self.ids, units, None);
        let tg: Vec<Value> = targets.iter().map(target_json).collect();
        self.with_world(world, |ai, aw| ai.update(dt, &tg, aw));
        self.trim_log();
        self.read_out(units);
    }
    fn steer_vel(&mut self, id: u64, speed: f64, units: &[GsUnit], world: &World) -> [f64; 2] {
        members_in(&mut self.ai.state, &self.ids, units, Some(id));
        let i = self.ix(id).unwrap_or_else(|| panic!("Marine AI: steerVel for {id}, not a member"));
        self.with_world(world, |ai, aw| ai.steer_vel(i, speed, aw))
    }
    fn unit_gone(&mut self, u: &GsUnit, squad: Option<&str>) {
        let Some(i) = self.ix(u.id) else { return };
        members_in(&mut self.ai.state, &self.ids, std::slice::from_ref(u), Some(u.id));
        let Some(squad) = squad else { return };
        let Some(sq) = self.ai.state["squads"].as_array_mut().unwrap().iter_mut().find(|s| s["id"] == squad) else {
            return;
        };
        let ms = sq["members"].as_array_mut().unwrap();
        if let Some(j) = ms.iter().position(|m| m.as_u64() == Some(i as u64)) {
            ms.remove(j);
        }
    }
    fn infantry(&self) -> Option<&InfantryAi> {
        Some(self)
    }
    fn infantry_mut(&mut self) -> Option<&mut InfantryAi> {
        Some(self)
    }
}

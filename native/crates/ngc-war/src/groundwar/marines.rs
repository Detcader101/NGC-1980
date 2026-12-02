//! The Marines' domain on the infantry port, for a ground war that runs with no tape: the production [`MarineHost`]
//! (the bodies and the squad AI of `super::infantry`, the rich Marine on `ngc_infantry::richmarine`, casualty care on
//! `ngc_infantry::fieldcare::FieldCare::step`, `fragmentHits`, the inventory's loadouts).
//!
//! The calls are Sol's (findings/native-infantry.md; the mailbox entries CDX-20261113-013 and -014), and the wiring
//! follows the infantry agent's battle harness (tools/golden/infantry/_support/warbench: `rich.rs`, `care.rs`), with the
//! battle's live map in place of its fixed sandbox. One inventory arena and one item allocator are shared by every
//! rich Marine, every kit and field care (the JS's items are objects any of them may hold).
//!
//! Field care works on the same objects as the JS: the battle's Marine AI squads (it writes `S.quietT`,
//! `S.lastThreat` on them and the men's `u.ai`), the men's casualty records (`u.cas`: the full record is kept here, the
//! ground war sees [`Cas`]), their crawl, their kits and their rich models.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use ngc_core::rng::Mulberry32;
use ngc_infantry::fieldcare as fc;
use ngc_infantry::inventory::{Inventory, ItemId};
use ngc_infantry::richmarine::{self, RichMarine as Rich};
use ngc_infantry::weapons::ItemAllocator;
use ngc_infantry::{carepose, marineai, medical};
use serde_json::{Value, json};

use super::groundsim::{
    CareHost, Cas, Crawl, FieldCare, GsUnit, MAR_PARTS, MarAi, MarBody, MarineAi, MarineBody, MarineHost, RichHit,
    RichMarine, RichShot, RichView, Thr, Want,
};
use super::infantry::{InfantryAi, InfantryBody, drill_at, view_in, view_of};
use crate::runaway::rwworld::{Cover, Taken};
use crate::runaway::sandbox::Ev;

fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}

/// What the Marines' domain keeps for the whole war.
#[derive(Debug, Default)]
pub struct Shared {
    pub inventory: Inventory,
    pub alloc: ItemAllocator,
    /// the rich Marines by unit id
    pub rich: Vec<(u64, Rc<RefCell<Rich>>)>,
    pub care: CareState,
}
/// A rich Marine's model as the war keeps it: one per man, shared by his [`InfantryRich`], [`Shared::rich`] and his
/// care record (field care works on the model itself: ngc-infantry's `CareRich` for `Rc<RefCell<_>>`,
/// CDX-20261114-036).
pub type RichCore = Rc<RefCell<Rich>>;
/// A care record on the war's own rich models (no copy of a model: the record holds the man's [`RichCore`]).
pub type CareUnit = fc::CareUnit<RichCore>;
/// Field care's own state: the module (`FC`), its record of each battle (the CCP cache, the squads' jobs) and of
/// each man (the full casualty record).
#[derive(Debug, Default)]
pub struct CareState {
    pub fc: fc::FieldCare,
    pub battles: Vec<fc::CareBattle>,
    pub units: Vec<CareUnit>,
}

/// The production [`MarineHost`].
#[derive(Clone, Debug, Default)]
pub struct Marines {
    pub shared: Rc<RefCell<Shared>>,
}

/// A body as marine.js's object (what the rich Marine reads of it).
pub fn body_json(b: &MarBody) -> Value {
    let hp: serde_json::Map<String, Value> =
        MAR_PARTS.iter().enumerate().map(|(i, k)| ((*k).to_owned(), json!(b.hp[i]))).collect();
    json!({ "x": b.x, "y": b.y, "z": b.z, "yaw": b.yaw, "vx": b.vx, "vz": b.vz, "speed": b.speed, "alive": b.alive, "able": b.able,
        "why": b.why, "laws": b.laws, "gl": b.gl, "frags": b.frags, "hp": hp, "stance": b.stance, "stanceFrom": b.stance_from,
        "stanceTo": b.stance_to, "stanceT": b.stance_t, "gait": b.gait, "wounded": b.wounded, "mags": b.mags })
}
/// A Marine as groundsim's object (what the rich Marine and field care read of `u`).
pub fn unit_json(u: &GsUnit) -> Value {
    let p = u.mar();
    json!({ "id": u.id, "role": p.role, "seed": p.seed, "name": p.name, "x": u.x, "y": u.y, "z": u.z, "yaw": u.yaw, "alive": u.alive,
        "able": p.able, "side": u.side, "body": body_json(p.body.st()) })
}

/// A string field set to `s` (not reallocated when it already holds it).
fn put_str(o: &mut Value, k: &str, s: &str) {
    if o.get(k).and_then(Value::as_str) != Some(s) {
        o[k] = Value::String(s.to_owned());
    }
}
/// `o[k] = json!(x)` without building a value when the field is there (a number as `json!` makes it: NaN is null).
fn put_f64(o: &mut Value, k: &str, x: f64) {
    match o.get_mut(k) {
        Some(d) => *d = Value::from(x),
        None => o[k] = Value::from(x),
    }
}
const BODY_KEYS: [&str; 21] = [
    "x",
    "y",
    "z",
    "yaw",
    "vx",
    "vz",
    "speed",
    "alive",
    "able",
    "why",
    "laws",
    "gl",
    "frags",
    "hp",
    "stance",
    "stanceFrom",
    "stanceTo",
    "stanceT",
    "gait",
    "wounded",
    "mags",
];
/// `*o = body_json(b)`, in place when `o` is already a body record with exactly its keys (a host's speed-up: the
/// same value without building the record; anything else is replaced whole, as before).
fn body_into(o: &mut Value, b: &MarBody) {
    let same =
        o.as_object().is_some_and(|m| m.len() == BODY_KEYS.len() && BODY_KEYS.iter().all(|k| m.contains_key(*k)))
            && o["hp"]
                .as_object()
                .is_some_and(|m| m.len() == MAR_PARTS.len() && MAR_PARTS.iter().all(|k| m.contains_key(*k)));
    if !same {
        *o = body_json(b);
        return;
    }
    for (k, x) in [
        ("x", b.x),
        ("y", b.y),
        ("z", b.z),
        ("yaw", b.yaw),
        ("vx", b.vx),
        ("vz", b.vz),
        ("speed", b.speed),
        ("laws", b.laws),
        ("gl", b.gl),
        ("frags", b.frags),
        ("stanceT", b.stance_t),
        ("gait", b.gait),
        ("wounded", b.wounded),
        ("mags", b.mags),
    ] {
        put_f64(o, k, x);
    }
    o["alive"] = Value::Bool(b.alive);
    o["able"] = Value::Bool(b.able);
    put_str(o, "why", &b.why);
    put_str(o, "stance", &b.stance);
    put_str(o, "stanceFrom", &b.stance_from);
    put_str(o, "stanceTo", &b.stance_to);
    let hp = &mut o["hp"];
    for (i, k) in MAR_PARTS.iter().enumerate() {
        put_f64(hp, k, b.hp[i]);
    }
}
/// What `for (k, x) of unit_json(v) { o[k] = x }` does, without building the record (a host's speed-up).
fn unit_into(o: &mut Value, u: &GsUnit) {
    let p = u.mar();
    if !o.is_object() {
        for (k, x) in unit_json(u).as_object().unwrap() {
            o[k] = x.clone();
        }
        return;
    }
    o["id"] = json!(u.id);
    put_str(o, "role", &p.role);
    put_f64(o, "seed", p.seed);
    match &p.name {
        Some(s) => put_str(o, "name", s),
        None => o["name"] = Value::Null,
    }
    put_f64(o, "x", u.x);
    put_f64(o, "y", u.y);
    put_f64(o, "z", u.z);
    put_f64(o, "yaw", u.yaw);
    o["alive"] = Value::Bool(u.alive);
    o["able"] = Value::Bool(p.able);
    o["side"] = json!(u.side);
    body_into(&mut o["body"], p.body.st());
}

// ------------------------------------------------------------------------------------------------- the rich Marine
fn rich_read(r: &Rich) -> RichView {
    let s = &r.rifleman.soldier.state;
    let st = |k: &str| s[k].as_str().unwrap().to_owned();
    RichView {
        pos: [n(&s["pos"], "x"), n(&s["pos"], "y"), n(&s["pos"], "z")],
        vel: [n(&s["vel"], "x"), n(&s["vel"], "z")],
        yaw: n(s, "yaw"),
        aim_yaw: n(s, "aimYaw"),
        w_yaw: n(s, "wYaw"),
        cam_yaw: n(s, "camYaw"),
        speed: n(s, "speed"),
        stance: st("stance"),
        stance_from: st("stanceFrom"),
        stance_to: st("stanceTo"),
        stance_t: n(s, "stanceT"),
        gait_phase: n(s, "gaitPhase"),
        dead: r.medical.state["dead"] == true,
        cause: r.medical.state["cause"].as_str().map(str::to_owned),
        ko: n(&r.medical.state, "ko"),
        med_acc: n(&r.state, "medAcc"),
        inv: r.bridge.root as u64,
    }
}
fn rich_write(r: &mut Rich, v: &RichView) {
    let s = &mut r.rifleman.soldier.state;
    s["pos"] = json!({ "x": v.pos[0], "y": v.pos[1], "z": v.pos[2] });
    s["vel"] = json!({ "x": v.vel[0], "y": 0, "z": v.vel[1] });
    s["yaw"] = json!(v.yaw);
    s["aimYaw"] = json!(v.aim_yaw);
    s["wYaw"] = json!(v.w_yaw);
    s["camYaw"] = json!(v.cam_yaw);
    s["speed"] = json!(v.speed);
    s["stance"] = json!(v.stance);
    s["stanceFrom"] = json!(v.stance_from);
    s["stanceTo"] = json!(v.stance_to);
    s["stanceT"] = json!(v.stance_t);
    s["gaitPhase"] = json!(v.gait_phase);
    r.medical.state["dead"] = v.dead.into();
    r.medical.state["cause"] = json!(v.cause);
    r.medical.state["ko"] = v.ko.into();
    r.state["medAcc"] = v.med_acc.into();
}
fn hit_json(h: &RichHit) -> Value {
    let mut v = json!({ "kind": h.kind, "dmg": h.dmg });
    for (k, x) in [
        ("part", json!(h.part)),
        ("pen", json!(h.pen)),
        ("bleed", json!(h.bleed)),
        ("dir", json!(h.dir)),
        ("victimYaw", json!(h.victim_yaw)),
        ("source", json!(h.source)),
        ("rangeM", json!(h.range_m)),
    ] {
        if !x.is_null() {
            v[k] = x;
        }
    }
    v
}

/// A near Marine on the real rifleman and medical sims (richmarine.js `createRichMarine`).
#[derive(Debug)]
pub struct InfantryRich {
    pub core: Rc<RefCell<Rich>>,
    st: RichView,
    shared: Rc<RefCell<Shared>>,
}
impl InfantryRich {
    pub fn new(u: &GsUnit, inv: u64, shared: Rc<RefCell<Shared>>) -> Self {
        let r = {
            let mut h = shared.borrow_mut();
            let Shared { inventory, alloc, .. } = &mut *h;
            Rich::new(&unit_json(u), inventory, Some(inv as usize), alloc)
        };
        let st = rich_read(&r);
        let core = Rc::new(RefCell::new(r));
        shared.borrow_mut().rich.push((u.id, core.clone()));
        InfantryRich { core, st, shared }
    }
    fn input(&self) {
        rich_write(&mut self.core.borrow_mut(), &self.st);
    }
    fn output(&mut self) {
        self.st = rich_read(&self.core.borrow());
    }
}
impl RichMarine for InfantryRich {
    fn infantry(&self) -> Option<std::cell::Ref<'_, Rich>> {
        Some(self.core.borrow())
    }
    fn st(&self) -> &RichView {
        &self.st
    }
    fn st_mut(&mut self) -> &mut RichView {
        &mut self.st
    }
    fn place(&mut self, x: f64, z: f64, yaw: f64, b: &MarBody, env: &dyn Fn(f64, f64) -> f64) {
        self.input();
        self.core.borrow_mut().place(x, z, yaw, &body_json(b), env);
        self.output();
    }
    fn step(&mut self, dt: f64, a: &MarAi, env: &dyn Fn(f64, f64) -> f64, steer: [f64; 2], w: &Want) -> Vec<RichShot> {
        self.input();
        let mut a0 = json!({});
        view_in(&mut a0, a);
        let mut want = json!({ "fire": w.fire, "aim": w.aim, "supp": w.supp, "gap": w.gap, "burstS": w.burst_s, "pause": w.pause });
        if let Some(c) = w.crawl {
            want["crawl"] = json!({ "vx": c.vx, "vz": c.vz, "walk": c.walk });
        }
        let shots = {
            let mut h = self.shared.borrow_mut();
            let Shared { inventory, alloc, .. } = &mut *h;
            self.core.borrow_mut().step(dt, &a0, env, steer, &want, inventory, alloc)
        };
        self.output();
        shots
            .as_array()
            .unwrap()
            .iter()
            .map(|s| RichShot {
                x: n(s, "x"),
                y: n(s, "y"),
                z: n(s, "z"),
                dir: std::array::from_fn(|i| s["dir"][i].as_f64().unwrap()),
                v: n(s, "v"),
                weapon: s["weapon"].as_str().map(str::to_owned),
            })
            .collect()
    }
    fn hit(&mut self, h: &RichHit) {
        self.input();
        self.core.borrow_mut().hit(&hit_json(h), &mut self.shared.borrow_mut().inventory);
        self.output();
    }
    fn med_hit(&mut self, h: &RichHit) {
        self.input();
        self.core.borrow_mut().med_hit(&hit_json(h));
        self.output();
    }
    fn med_step(&mut self, dt: f64) {
        self.input();
        self.core.borrow_mut().med_step(dt, &mut self.shared.borrow_mut().inventory);
        self.output();
    }
    fn state(&mut self) -> String {
        self.input();
        let s = self.core.borrow_mut().state().to_owned();
        self.output();
        s
    }
    fn rounds_left(&mut self) -> f64 {
        self.input();
        self.core.borrow_mut().rounds_left(&mut self.shared.borrow_mut().inventory)
    }
    fn bleed_rate(&mut self) -> f64 {
        self.input();
        self.core.borrow().medical.bleed_rate()
    }
    fn pain(&mut self) -> f64 {
        self.input();
        self.core.borrow().medical.pain()
    }
}

// ------------------------------------------------------------------------------------------------- field care
/// The keys field care keeps on the Marine AI's squad objects (the AI never reads them).
pub const CARE_SQUAD_KEYS: [&str; 2] = ["quietT", "lastThreat"];

/// `careWorld` (groundsim.js): `hAt`, the sea under 0.15 m, the ready battle map's query at a line's midpoint (or
/// open ground), its cover spots and their scores.
struct CareW<'a, 'b, 'c> {
    gs: &'a RefCell<&'b mut (dyn CareHost + 'c)>,
}
fn cover_value(c: &Cover) -> Value {
    json!({ "x": c.x, "z": c.z, "y": c.y, "h": c.h, "nx": c.nx, "nz": c.nz })
}
impl fc::CareWorld for CareW<'_, '_, '_> {
    fn height(&mut self, x: f64, z: f64) -> f64 {
        self.gs.borrow().h_at(x, z)
    }
    fn is_water(&mut self, x: f64, z: f64) -> bool {
        self.gs.borrow().h_at(x, z) < 0.15
    }
    fn los(&mut self, a: [f64; 3], b: [f64; 3]) -> bool {
        let mut r = true;
        self.gs.borrow().world_at((a[0] + b[0]) / 2.0, (a[2] + b[2]) / 2.0, &mut |w| {
            r = w.los(a[0], a[1], a[2], b[0], b[1], b[2]);
        });
        r
    }
    fn cover_points(&mut self, x: f64, z: f64, r: f64) -> Vec<Value> {
        let mut out = Vec::new();
        self.gs.borrow().world_at(x, z, &mut |w| {
            out = w.cover_points(x, z, r).into_iter().map(|(i, k)| cover_value(&w.obstacles[i].cover[k])).collect();
        });
        out
    }
    fn cover_score(&mut self, c: &Value, t: [f64; 3], eye: f64, high: f64) -> Value {
        // (the score reads the spot's place, height and facing only)
        let cp = Cover {
            x: n(c, "x"),
            z: n(c, "z"),
            y: n(c, "y"),
            h: n(c, "h"),
            nx: n(c, "nx"),
            nz: n(c, "nz"),
            ob: 0,
            taken: Cell::new(Taken::None),
            taken_t: Cell::new(None),
        };
        let mut out = json!({ "hidden": false, "canFire": true, "facing": 0 });
        self.gs.borrow().world_at(cp.x, cp.z, &mut |w| {
            let s = w.cover_score(&cp, t[0], t[1], t[2], eye, high);
            out = json!({ "hidden": s.hidden, "canFire": s.can_fire, "facing": s.facing });
        });
        out
    }
}

fn cid(units: &[CareUnit], id: u64) -> Option<usize> {
    units.iter().position(|u| u.state["id"].as_u64() == Some(id))
}
/// The care records by id: the first record of each id (what [`cid`] finds), built once a step (a host's speed-up:
/// `cid` scanned every record for every Marine).
fn cids(units: &[CareUnit]) -> HashMap<u64, usize> {
    let mut m = HashMap::with_capacity(units.len());
    for (i, u) in units.iter().enumerate() {
        if let Some(id) = u.state["id"].as_u64() {
            m.entry(id).or_insert(i);
        }
    }
    m
}
/// A care record's unit fields from the ground war's (the full casualty record is field care's, the view's changes
/// merged in).
fn refresh(u: &mut CareUnit, v: &GsUnit, rich: &[(u64, Rc<RefCell<Rich>>)]) {
    let p = v.mar();
    unit_into(&mut u.state, v);
    if let Some(a) = &p.ai {
        if !u.state["ai"].is_object() {
            u.state["ai"] = json!({});
        }
        view_in(&mut u.state["ai"], a);
    }
    let p_rich = crate::prof::span("fc.rich_in");
    // (the man's own model, not a copy: the view's state is written into it here, where it went into the copy
    // before; between here and the flush only field care and its callbacks read it, and they flush first)
    u.rich = rich.iter().find(|(id, _)| *id == v.id).map(|(_, r)| {
        if let Some(view) = p.rich.as_ref() {
            rich_write(&mut r.borrow_mut(), view.st());
        }
        Rc::clone(r)
    });
    drop(p_rich);
    u.inventory_root = p.kit.map(|i| i as usize);
    match &p.cas {
        Some(c) => {
            if !u.state["cas"].is_object() {
                u.state["cas"] = json!({});
            }
            let cas = &mut u.state["cas"];
            if !c.held {
                cas["held"] = Value::Null;
            }
            if let Some(i) = c.carry {
                cas["carry"] = i.into();
            } else if cas.get("carry").is_some() {
                cas["carry"] = Value::Null;
            }
            if let Some(to) = c.to_huey {
                cas["toHuey"] = json!(to);
            } else if cas.get("toHuey").is_some() {
                cas["toHuey"] = Value::Null;
            }
            if c.walk_ccp || cas.get("walkCCP").is_some() {
                cas["walkCCP"] = c.walk_ccp.into();
            }
        }
        None => {
            if u.state.get("cas").is_some() {
                u.state["cas"] = Value::Null;
            }
        }
    }
    match &p.crawl {
        Some(c) => u.state["crawl"] = json!({ "vx": c.vx, "vz": c.vz, "walk": c.walk }),
        None => {
            if let Some(o) = u.state.as_object_mut() {
                o.remove("crawl");
            }
        }
    }
}
/// (sim5) groundsim.js `GS.place(u, x, z, yaw)` and its `sync(u)` on a man the ground war no longer holds: the JS
/// moves the object field care still holds (a buddy dragging a man a casevac has flown out: a JS defect carried, see
/// findings/native-sim.md, sim5's faults); here the only record left of him is field care's, so it is moved there:
/// the body's place (`y`: `hAt(x, z)`), yaw and speed, his rich model's (`S.pos`, `S.vel`, the four yaws), and the
/// unit's own place and yaw (`sync`).
fn place_gone(u: &mut CareUnit, x: f64, z: f64, yaw: Option<f64>, y: f64) {
    {
        let b = &mut u.state["body"];
        if b.is_object() {
            put_f64(b, "x", x);
            put_f64(b, "z", z);
            put_f64(b, "y", y);
            if let Some(yaw) = yaw {
                put_f64(b, "yaw", yaw);
            }
            put_f64(b, "vx", 0.0);
            put_f64(b, "vz", 0.0);
        }
    }
    if let Some(r) = &u.rich {
        let mut r = r.borrow_mut();
        let s = &mut r.rifleman.soldier.state;
        s["pos"]["x"] = json!(x);
        s["pos"]["z"] = json!(z);
        s["pos"]["y"] = json!(y);
        s["vel"]["x"] = json!(0.0);
        s["vel"]["z"] = json!(0.0);
        if let Some(yaw) = yaw {
            for k in ["yaw", "aimYaw", "wYaw", "camYaw"] {
                s[k] = json!(yaw);
            }
        }
    }
    let b = u.state["body"].clone();
    for k in ["x", "y", "z", "yaw", "vx", "vz"] {
        if u.state.get(k).is_some() || ["x", "y", "z", "yaw"].contains(&k) {
            let v = n(&b, k);
            put_f64(&mut u.state, k, v);
        }
    }
}
/// What field care left on its records, onto the ground war's views (and the rich models).
fn flush(units: &[CareUnit], gs: &mut dyn CareHost) {
    let ix = cids(units);
    for v in gs.units_mut() {
        if v.mar.is_none() {
            continue;
        }
        let vid = v.id;
        let Some(u) = ix.get(&vid).map(|&k| &units[k]) else { continue };
        let p = v.mar_mut();
        if u.state["ai"].is_object() {
            p.ai = Some(view_of(&u.state["ai"]));
        }
        let c = &u.state["cas"];
        p.cas = if c.is_object() {
            Some(Cas {
                held: !c["held"].is_null() && c["held"] != false,
                carry: c["carry"].as_u64(),
                to_huey: c["toHuey"].as_array().map(|a| [a[0].as_f64().unwrap(), a[1].as_f64().unwrap()]),
                walk_ccp: c["walkCCP"] == true,
            })
        } else {
            None
        };
        let c = &u.state["crawl"];
        p.crawl =
            if c.is_object() { Some(Crawl { vx: n(c, "vx"), vz: n(c, "vz"), walk: c["walk"] == true }) } else { None };
        let _p = crate::prof::span("fc.rich_out");
        // (field care treated the man's own model: nothing to copy back)
        if let Some(r) = &u.rich
            && let Some(view) = p.rich.as_mut()
        {
            *view.st_mut() = rich_read(&r.borrow());
        }
    }
}
fn ev_of(v: &Value) -> Ev {
    match v {
        Value::Null => Ev::Null,
        Value::Bool(b) => Ev::B(*b),
        Value::Number(x) => Ev::N(x.as_f64().unwrap()),
        Value::String(s) => Ev::S(s.clone()),
        Value::Array(a) => Ev::A(a.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect()),
        o => panic!("a care event's field {o}"),
    }
}
fn ev_key(s: &str) -> &'static str {
    match s {
        "id" => "id",
        "medic" => "medic",
        "to" => "to",
        "x" => "x",
        "y" => "y",
        "z" => "z",
        "doc" => "doc",
        "ext" => "ext",
        "label" => "label",
        "time" => "time",
        "text" => "text",
        "atCCP" => "atCCP",
        "carry" => "carry",
        o => Box::leak(o.to_owned().into_boxed_str()),
    }
}
/// Field care's callbacks into the ground war: each flushes field care's records first and reads the man back after.
struct Callbacks<'a, 'b, 'c> {
    gs: &'a RefCell<&'b mut (dyn CareHost + 'c)>,
    island: u64,
    rich: &'a [(u64, Rc<RefCell<Rich>>)],
}
impl Callbacks<'_, '_, '_> {
    fn id(units: &[CareUnit], i: usize) -> u64 {
        units[i].state["id"].as_u64().unwrap()
    }
    /// (sim5) The man is in `GS.units`.
    fn present(&self, id: u64) -> bool {
        self.gs.borrow_mut().units_mut().iter().any(|v| v.id == id)
    }
    fn before(&self, units: &[CareUnit]) {
        flush(units, &mut **self.gs.borrow_mut());
    }
    fn after(&self, units: &mut [CareUnit], id: u64) {
        let mut gs = self.gs.borrow_mut();
        if let Some(v) = gs.units_mut().iter().find(|v| v.id == id)
            && let Some(k) = cid(units, id)
        {
            refresh(&mut units[k], v, self.rich);
        }
    }
}
impl fc::CareHost<RichCore> for Callbacks<'_, '_, '_> {
    fn kill(&mut self, i: usize, why: &str, units: &mut [CareUnit]) {
        self.before(units);
        let id = Self::id(units, i);
        self.gs.borrow_mut().kill(id, why);
        self.after(units, id);
    }
    fn rtd(&mut self, i: usize, k: f64, units: &mut [CareUnit]) -> bool {
        self.before(units);
        let id = Self::id(units, i);
        let ok = self.gs.borrow_mut().rtd(id, k);
        self.after(units, id);
        ok
    }
    fn drag(&mut self, i: usize, x: f64, z: f64, yaw: f64, units: &mut [CareUnit]) {
        self.before(units);
        let id = Self::id(units, i);
        if !self.present(id) {
            // (sim5) a man the ground war no longer holds (flown out by a casevac, `GS.evacuate`, while a buddy drags
            // him): the JS's `GS.place(u)` moves the object all the same; here, his care record (see `place_gone`)
            let y = self.gs.borrow().h_at(x, z);
            place_gone(&mut units[i], x, z, Some(yaw), y);
            return;
        }
        self.gs.borrow_mut().drag(id, x, z, yaw);
        self.after(units, id);
    }
    fn carry(&mut self, i: usize, m: Option<usize>, from: Option<usize>, units: &mut [CareUnit]) {
        self.before(units);
        let id = Self::id(units, i);
        if !self.present(id) {
            // (sim5) fieldcare.js `carry(u, m, from)` on a man the ground war no longer holds (as `drag` above):
            // `u.cas.carry`, then `GS.place(u, ...)` on his care record, the carrier or `from` read where they are
            let at = |k: usize, units: &[CareUnit]| -> [f64; 3] {
                let kid = Self::id(units, k);
                let mut gs = self.gs.borrow_mut();
                match gs.units_mut().iter().find(|v| v.id == kid) {
                    Some(v) => [v.x, v.z, v.yaw],
                    None => [n(&units[k].state, "x"), n(&units[k].state, "z"), n(&units[k].state, "yaw")],
                }
            };
            let cas_on = units[i].state["cas"].is_object();
            match m {
                Some(mk) => {
                    if cas_on {
                        units[i].state["cas"]["carry"] = json!(Self::id(units, mk));
                    }
                    let [x, z, yaw] = at(mk, units);
                    let y = self.gs.borrow().h_at(x, z);
                    place_gone(&mut units[i], x, z, Some(yaw), y);
                }
                None => {
                    if cas_on {
                        units[i].state["cas"]["carry"] = Value::Null;
                    }
                    if let Some(fk) = from {
                        let [fx, fz, fy] = at(fk, units);
                        let (x, z) = (fx - ngc_core::jsmath::sin(fy) * 1.0, fz - ngc_core::jsmath::cos(fy) * 1.0);
                        let y = self.gs.borrow().h_at(x, z);
                        place_gone(&mut units[i], x, z, Some(fy + std::f64::consts::PI), y);
                    }
                }
            }
            return;
        }
        // (sim5, F6) the man is held but his carrier `m` (or `from`) is not (flown out by a casevac while he carried
        // him): groundsim.js's `carry` reads `m.x`, `m.z`, `m.yaw` from the object all the same; here the carrier's
        // last place is his care record's (as `at` above), and the man is placed with `GS.place` (the host's `drag`)
        let gone = |k: Option<usize>, units: &[CareUnit]| k.is_some_and(|k| !self.present(Self::id(units, k)));
        if gone(m, units) || gone(from, units) {
            let at = |k: usize, units: &[CareUnit]| -> [f64; 3] {
                let kid = Self::id(units, k);
                let mut gs = self.gs.borrow_mut();
                match gs.units_mut().iter().find(|v| v.id == kid) {
                    Some(v) => [v.x, v.z, v.yaw],
                    None => [n(&units[k].state, "x"), n(&units[k].state, "z"), n(&units[k].state, "yaw")],
                }
            };
            let carry = m.map(|k| Self::id(units, k));
            if let Some(v) = self.gs.borrow_mut().units_mut().iter_mut().find(|v| v.id == id)
                && let Some(c) = v.mar_mut().cas.as_mut()
            {
                c.carry = carry;
            }
            match m {
                Some(mk) => {
                    let [x, z, yaw] = at(mk, units);
                    self.gs.borrow_mut().drag(id, x, z, yaw);
                }
                None => {
                    if let Some(fk) = from {
                        let [fx, fz, fy] = at(fk, units);
                        let (x, z) = (fx - ngc_core::jsmath::sin(fy) * 1.0, fz - ngc_core::jsmath::cos(fy) * 1.0);
                        self.gs.borrow_mut().drag(id, x, z, fy + std::f64::consts::PI);
                    }
                }
            }
            self.after(units, id);
            return;
        }
        self.gs.borrow_mut().carry(id, m.map(|k| Self::id(units, k)), from.map(|k| Self::id(units, k)));
        self.after(units, id);
    }
    fn ev(&mut self, e: &'static str, p: Value) {
        let f = p.as_object().unwrap().iter().map(|(k, v)| (ev_key(k), ev_of(v))).collect();
        self.gs.borrow_mut().ev(e, f);
    }
    /// `kitOf(u)`: the man's kit (his rich model's, or a loadout for his role made now) in the shared arena
    fn kit_of(&mut self, i: usize, units: &mut [CareUnit], inventory: &mut Inventory) -> Option<ItemId> {
        if units[i].state["ext"] == true {
            return units[i].inventory_root;
        }
        let uid = Self::id(units, i);
        let mut gs = self.gs.borrow_mut();
        let v = gs.units_mut().iter_mut().find(|u| u.id == uid).unwrap();
        let p = v.mar_mut();
        let root = p
            .kit
            .map(|k| k as usize)
            .or_else(|| units[i].read_rich().map(|r| r.bridge.root))
            .unwrap_or_else(|| inventory.loadout(richmarine::role_kit(&p.role).unwrap_or("rifleman")));
        p.kit = Some(root as u64);
        units[i].inventory_root = Some(root);
        Some(root)
    }
    fn patients(&mut self, _: &fc::CareBattle, _: &mut Vec<CareUnit>) -> Vec<usize> {
        // (the host's patients: the player's Marine, casevac's; a war with no player has none)
        self.gs.borrow_mut().patients(self.island);
        Vec::new()
    }
}

/// Casualty care (fieldcare.js `createFieldCare`) on `ngc_infantry::fieldcare::FieldCare`.
#[derive(Debug)]
pub struct InfantryCare {
    pub shared: Rc<RefCell<Shared>>,
}
impl InfantryCare {
    pub fn new(shared: Rc<RefCell<Shared>>) -> Self {
        InfantryCare { shared }
    }
}
impl FieldCare for InfantryCare {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn step(&mut self, b: usize, island: u64, dt: f64, gs: &mut dyn CareHost) {
        let p = crate::prof::span("fc.prep");
        let shared = self.shared.clone();
        let mut sh = shared.borrow_mut();
        let Shared { inventory, rich, care, .. } = &mut *sh;
        while care.battles.len() <= b {
            care.battles.push(fc::CareBattle { state: json!({}), squads: Vec::new() });
        }
        let pad = gs.island_pad(b);
        care.battles[b].state["I"] = json!({ "id": island, "pad": { "x": pad[0], "z": pad[1] } });
        // the battle's Marine AI: its squads and the men's intent (one object with the units' in the JS)
        let p_ai = crate::prof::span("fc.prep_ai");
        let (squads, by_id): (Vec<Value>, Vec<(u64, Value)>) = {
            let a = gs.marine_ai(b).expect("field care: the battle's Marine AI is not the infantry port's");
            let squads = a.ai.state["squads"].as_array().unwrap().clone();
            let by_id = a.ids.iter().enumerate().map(|(i, id)| (*id, a.ai.member(i)["ai"].clone())).collect();
            (squads, by_id)
        };
        drop(p_ai);
        let p_ref = crate::prof::span("fc.refresh");
        let mut ix = cids(&care.units);
        // (each id's intent: the first of the id, as `find` took it)
        let mut ai_of: HashMap<u64, usize> = HashMap::with_capacity(by_id.len());
        for (i, (id, _)) in by_id.iter().enumerate() {
            ai_of.entry(*id).or_insert(i);
        }
        for v in gs.units_mut().iter().filter(|u| u.mar.is_some()) {
            let k = *ix.entry(v.id).or_insert_with(|| {
                care.units.push(CareUnit { state: json!({}), rich: None, medical: None, inventory_root: None });
                care.units.len() - 1
            });
            let u = &mut care.units[k];
            if let Some(&i) = ai_of.get(&v.id) {
                u.state["ai"] = by_id[i].1.clone();
            }
            refresh(u, v, rich);
        }
        drop(p_ref);
        let ids_of = |sq: &Value| -> Vec<u64> {
            sq["members"].as_array().unwrap().iter().map(|i| by_id[i.as_u64().unwrap() as usize].0).collect()
        };
        for (si, s) in squads.iter().enumerate() {
            let members: Vec<usize> = ids_of(s).into_iter().filter_map(|id| ix.get(&id).copied()).collect();
            let mut st = s.clone();
            st.as_object_mut().unwrap().remove("members");
            let bat = &mut care.battles[b];
            if bat.squads.len() <= si {
                bat.squads.push(fc::CareSquad {
                    state: st.clone(),
                    members: Vec::new(),
                    jobs: Vec::new(),
                    care: None,
                    jobs_set: false,
                    care_set: false,
                });
            }
            let sq = &mut bat.squads[si];
            sq.state = st;
            sq.members = members;
        }
        drop(p);
        let p = crate::prof::span("fc.core");
        let CareState { fc, battles, units } = care;
        let mut rng: Mulberry32 = gs.rng().clone();
        {
            let cell = RefCell::new(&mut *gs);
            let mut world = CareW { gs: &cell };
            let mut cb = Callbacks { gs: &cell, island, rich };
            fc.step(&mut battles[b], dt, units, inventory, &mut rng, &mut world, &mut cb);
        }
        *gs.rng() = rng;
        drop(p);
        let p = crate::prof::span("fc.flush");
        flush(units, gs);
        drop(p);
        let _p = crate::prof::span("fc.back");
        // back into the Marine AI: the squads (field care's keys on them) and the men's intent
        let a = gs.marine_ai(b).unwrap();
        for (si, sq) in battles[b].squads.iter().enumerate() {
            let members = a.ai.squad(si)["members"].clone();
            let mut st = sq.state.clone();
            st["members"] = members;
            *a.ai.squad_mut(si) = st;
        }
        let ix = cids(units);
        for (i, id) in a.ids.clone().into_iter().enumerate() {
            if let Some(k) = ix.get(&id).copied()
                && units[k].state["ai"].is_object()
            {
                a.ai.member_mut(i)["ai"] = units[k].state["ai"].clone();
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------- the host
impl MarineHost for Marines {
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
    fn ai(&mut self, _island: u64, seed: f64) -> Box<dyn MarineAi> {
        Box::new(InfantryAi::new(seed))
    }
    fn rich(&mut self, u: &GsUnit, inv: u64) -> Box<dyn RichMarine> {
        Box::new(InfantryRich::new(u, inv, self.shared.clone()))
    }
    fn field_care(&mut self) -> Box<dyn FieldCare> {
        Box::new(InfantryCare::new(self.shared.clone()))
    }
    fn fragment_hits(&mut self, preset: &str, dist: f64, r: &mut Mulberry32, prone: bool) -> Vec<RichHit> {
        medical::fragment_hits(preset, dist, r, prone, None)
            .into_iter()
            .map(|v| RichHit {
                kind: v["kind"].as_str().unwrap_or("").into(),
                part: v["part"].as_str().map(str::to_owned),
                dmg: n(&v, "dmg"),
                pen: v["pen"].as_f64(),
                bleed: v["bleed"].as_f64(),
                dir: v["dir"]
                    .as_array()
                    .map(|a| [a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap()]),
                victim_yaw: v["victimYaw"].as_f64(),
                source: v["source"].as_str().map(str::to_owned),
                range_m: v["rangeM"].as_f64(),
            })
            .collect()
    }
    fn loadout(&mut self, kit: &str) -> u64 {
        self.shared.borrow_mut().inventory.loadout(kit) as u64
    }
    fn drill_at(&mut self, t: f64, thr: &mut Thr) -> bool {
        drill_at(t, thr)
    }
    fn role_kit(&self, role: &str) -> Option<String> {
        richmarine::role_kit(role).map(str::to_owned)
    }
    fn pace_speed(&self, pace: &str) -> Option<f64> {
        marineai::pace_speed(pace)
    }
    fn release_t(&self) -> f64 {
        carepose::ai_release_t()
    }
    /// `AI_COOK_S`: carepose.js AI_DRILL's 'cook' entry
    fn cook_s(&self) -> f64 {
        1.0
    }
}

/// A Marine's care record from the ground war's unit and the AI's object for his intent (`ai`); the full casualty
/// record, when there is one, is the caller's to set (`state["cas"]`). Loading a recorded war (the tests).
pub fn care_unit(v: &GsUnit, ai: Option<Value>) -> CareUnit {
    let mut u = CareUnit { state: json!({}), rich: None, medical: None, inventory_root: None };
    if let Some(a) = ai {
        u.state["ai"] = a;
    }
    refresh(&mut u, v, &[]);
    u
}

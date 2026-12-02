//! groundwar/fieldcare.js squad loop. Stable arena indices replace the source's unit/job references.
use crate::{
    fieldcare::{AidItem, CareRich, MedicalRead, MedicalWrite, RichRead, RichWrite, constants, pick_aid},
    inventory::{Inventory, ItemId},
    medical::{self, Medical},
    richmarine::RichMarine,
};
use ngc_core::{jsmath as m, rng::Mulberry32};
use serde_json::{Value, json};
use std::collections::HashSet;
/// Stable unit-arena index. Jobs and callbacks keep this handle even if the host removes a dead display unit.
pub type CareId = usize;
#[derive(Clone, Debug)]
pub struct CareUnit<R = RichMarine> {
    /// Source unit fields (including `ai`, `body`, `cas`, `crawl`, or the external patient's `ext` / `moving`).
    pub state: Value,
    pub rich: Option<R>,
    pub medical: Option<Medical>,
    pub inventory_root: Option<ItemId>,
}
impl CareUnit {
    pub fn medical(&self) -> Option<&Medical> {
        if self.state["ext"] == true { self.medical.as_ref() } else { self.rich.as_ref().map(|r| &r.medical) }
    }
    pub fn medical_mut(&mut self) -> Option<&mut Medical> {
        if self.state["ext"] == true { self.medical.as_mut() } else { self.rich.as_mut().map(|r| &mut r.medical) }
    }
}
impl<R: CareRich> CareUnit<R> {
    /// The model guard ends before the next host callback. Shared records contain the host's actual Rc.
    pub fn read_rich(&self) -> Option<RichRead<'_>> {
        self.rich.as_ref().map(CareRich::read)
    }
    pub fn read_medical(&self) -> Option<MedicalRead<'_>> {
        if self.state["ext"] == true {
            self.medical.as_ref().map(MedicalRead::Owned)
        } else {
            self.read_rich().map(RichRead::medical)
        }
    }
    pub fn write_medical(&mut self) -> Option<MedicalWrite<'_>> {
        if self.state["ext"] == true {
            self.medical.as_mut().map(MedicalWrite::Owned)
        } else {
            self.rich.as_mut().map(CareRich::write).map(RichWrite::medical)
        }
    }
    fn root(&self) -> Option<ItemId> {
        self.inventory_root.or(self.read_rich().map(|r| r.bridge.root))
    }
    fn start(&mut self, request: &Value) -> Value {
        if self.state["ext"] == true {
            self.medical.as_mut().unwrap().start_treatment(request)
        } else {
            let mut guard = self.rich.as_mut().unwrap().write();
            let r = &mut *guard;
            r.medical.with_shared_rng(&mut r.rifleman.rng, |m| m.start_treatment(request))
        }
    }
}
#[derive(Clone, Debug)]
pub struct CareJob {
    pub medic: CareId,
    pub patient: CareId,
    pub state: Value,
}
#[derive(Clone, Debug)]
pub struct CareSquad {
    /// The Marine AI's squad record, excluding its member references and care-job references.
    pub state: Value,
    pub members: Vec<CareId>,
    pub jobs: Vec<CareJob>,
    pub care: Option<CareJob>,
    pub jobs_set: bool,
    pub care_set: bool,
}
#[derive(Clone, Debug)]
pub struct CareBattle {
    /// Source battle fields excluding `mar`; includes `I.pad`, and preserves the lazy `ccp` / `ccpFor` cache.
    pub state: Value,
    pub squads: Vec<CareSquad>,
}
pub trait CareWorld {
    fn height(&mut self, x: f64, z: f64) -> f64;
    fn is_water(&mut self, x: f64, z: f64) -> bool;
    fn los(&mut self, a: [f64; 3], b: [f64; 3]) -> bool;
    fn cover_points(&mut self, x: f64, z: f64, r: f64) -> Vec<Value>;
    fn cover_score(&mut self, cover: &Value, threat: [f64; 3], eye: f64, w: f64) -> Value;
}
/// The host keeps its unit/inventory arenas; callbacks work on the same handles the care loop is using.
/// A groundsim adapter can translate those handles to its own stable unit ids at each call.
pub trait CareHost<R: CareRich = RichMarine> {
    fn kill(&mut self, id: CareId, why: &str, units: &mut [CareUnit<R>]);
    fn rtd(&mut self, id: CareId, k: f64, units: &mut [CareUnit<R>]) -> bool;
    fn drag(&mut self, id: CareId, x: f64, z: f64, yaw: f64, units: &mut [CareUnit<R>]);
    fn carry(&mut self, id: CareId, medic: Option<CareId>, from: Option<CareId>, units: &mut [CareUnit<R>]);
    fn ev(&mut self, e: &'static str, props: Value);
    fn kit_of(&mut self, id: CareId, units: &mut [CareUnit<R>], inventory: &mut Inventory) -> Option<ItemId>;
    fn patients(&mut self, battle: &CareBattle, units: &mut Vec<CareUnit<R>>) -> Vec<CareId>;
    fn has_carry(&self) -> bool {
        true
    }
    fn has_rtd(&self) -> bool {
        true
    }
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(x) => x.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn d2(ax: f64, az: f64, bx: f64, bz: f64) -> f64 {
    m::hypot2(ax - bx, az - bz)
}
fn quiet(sq: &CareSquad) -> bool {
    !truth(&sq.state["threat"])
        && (matches!(s(&sq.state, "state"), "defend" | "hold" | "move")
            || (sq.state["state"] == "withdraw" && n(&sq.state, "stateT") > 20.0))
}
fn threat(sq: &CareSquad) -> &Value {
    if truth(&sq.state["threat"]) { &sq.state["threat"] } else { &sq.state["lastThreat"] }
}
fn pos<R>(u: &CareUnit<R>) -> [f64; 3] {
    [n(&u.state, "x"), n(&u.state, "y"), n(&u.state, "z")]
}
fn awake<R: CareRich>(u: &CareUnit<R>) -> bool {
    if let Some(r) = u.read_rich() {
        r.medical.state["unconscious"] != true && r.medical.state["dead"] != true
    } else {
        truth(&u.state["cas"]["conscious"])
    }
}
fn walk<R: CareRich>(u: &CareUnit<R>) -> bool {
    if let Some(r) = u.read_rich() {
        r.can_walk()
    } else {
        truth(&u.state["cas"]["conscious"])
            && n(&u.state["body"]["hp"], "legL") > 0.0
            && n(&u.state["body"]["hp"], "legR") > 0.0
    }
}
fn urgency<R: CareRich>(u: &CareUnit<R>) -> f64 {
    if let Some(r) = u.read_rich() {
        r.medical.bleed_rate()
            + if r.medical.state["unconscious"] == true { 50.0 } else { 0.0 }
            + if truth(&r.medical.state["ptx"]) { 80.0 } else { 0.0 }
    } else if u.state["ext"] == true {
        u.medical.as_ref().unwrap().bleed_rate()
    } else if truth(&u.state["cas"]) && u.state["cas"]["treated"] != true {
        100.0 + n(&u.state["cas"], "t")
    } else {
        0.0
    }
}
#[derive(Clone, Debug)]
pub struct FieldCare {
    pub state: Value,
    pub pause: bool,
}
impl Default for FieldCare {
    fn default() -> Self {
        Self::new()
    }
}
impl FieldCare {
    pub fn new() -> Self {
        let drag = medical::drag_speed(&json!({"weaponUse":"both","speedMul":1}), 95.0, 25.0);
        let carry = medical::carry_speed(&json!({"weaponUse":"both","speedMul":1,"sprint":true}), 95.0, 25.0);
        Self {
            state: json!({"log":[],"stats":{"treated":0,"rtd":0,"dow":0,"dragged":0,"callouts":0,"treatments":0,"playerTreated":0},"dragV":drag,"carryV":carry}),
            pause: false,
        }
    }
    fn stat(&mut self, k: &str) {
        self.state["stats"][k] = (n(&self.state["stats"], k) + 1.0).into();
    }
    fn jit(rng: &mut Mulberry32, a: f64, b: f64) -> f64 {
        a + (b - a) * rng.next_f64()
    }
    fn cas_of<R>(u: &mut CareUnit<R>, rng: &mut Mulberry32) {
        if truth(&u.state["cas"]) {
            return;
        }
        let c = &constants()["CARE"];
        let call = Self::jit(rng, 0.5, 2.5);
        let conscious = rng.next_f64() < n(c, "CONSCIOUS");
        let bleed = Self::jit(rng, c["BLEED_OUT"][0].as_f64().unwrap(), c["BLEED_OUT"][1].as_f64().unwrap());
        u.state["cas"] = json!({"t":0,"callT":call,"treated":false,"treatT":0,"need":0,"conscious":conscious,"bleed":bleed,"cover":null,"atCCP":false,"held":null});
    }
    pub fn ccp(&mut self, battle: &mut CareBattle, sq: Option<&CareSquad>, world: &mut dyn CareWorld) -> Value {
        let thr = sq.map(threat).filter(|v| truth(v));
        if truth(&battle.state["ccp"])
            && (thr.is_none() || battle.state["ccpFor"] == sq.map(|s| s.state["id"].clone()).unwrap_or(Value::Null))
        {
            return battle.state["ccp"].clone();
        }
        let pad = &battle.state["I"]["pad"];
        let (mut ax, mut az) = (1.0, 0.0);
        if let Some(thr) = thr {
            ax = n(pad, "x") - thr[0].as_f64().unwrap();
            az = n(pad, "z") - thr[1].as_f64().unwrap();
            let l = m::hypot2(ax, az);
            let l = if l != 0.0 { l } else { 1.0 };
            ax /= l;
            az /= l;
        }
        let (mut best, mut bs) = (Value::Null, -1e9);
        for k in 0..8 {
            let a = m::atan2(az, ax) + (k as f64 - 3.5) * 0.35;
            let x = n(pad, "x") + m::cos(a) * n(&constants()["CARE"], "CCP");
            let z = n(pad, "z") + m::sin(a) * n(&constants()["CARE"], "CCP");
            if world.is_water(x, z) {
                continue;
            }
            let h = world.height(x, z);
            let rough = (world.height(x + 2.0, z) - h).abs() + (world.height(x, z + 2.0) - h).abs();
            let hidden = if let Some(thr) = thr {
                let tx = thr[0].as_f64().unwrap();
                let tz = thr[1].as_f64().unwrap();
                let ty = world.height(tx, tz) + 1.7;
                !world.los([tx, ty, tz], [x, h + 0.5, z])
            } else {
                false
            };
            let score = -(k as f64 - 3.5).abs() - rough * 2.0 + if hidden { 3.0 } else { 0.0 };
            if score > bs {
                bs = score;
                best = json!({"x":x,"z":z,"y":h});
            }
        }
        if best.is_null() {
            let x = n(pad, "x") + 8.0;
            let z = n(pad, "z");
            best = json!({"x":x,"z":z,"y":world.height(x,z)});
        }
        battle.state["ccp"] = best.clone();
        if let Some(sq) = sq {
            battle.state["ccpFor"] = sq.state["id"].clone();
        } else {
            battle.state.as_object_mut().unwrap().remove("ccpFor");
        }
        best
    }
    fn treat<R: CareRich>(
        &mut self,
        medic: CareId,
        p: CareId,
        dt: f64,
        skill: &str,
        units: &mut [CareUnit<R>],
        inv: &mut Inventory,
        rng: &mut Mulberry32,
        host: &mut dyn CareHost<R>,
    ) -> bool {
        let by = json!({"self":false,"skill":skill});
        if units[p].rich.is_some() || units[p].state["ext"] == true {
            let ext = units[p].state["ext"] == true;
            if units[p].read_medical().unwrap().state["dead"] == true {
                return false;
            }
            if truth(&units[p].read_medical().unwrap().state["action"]["by"]["self"]) && !ext {
                units[p].write_medical().unwrap().cancel_treatment();
            }
            if !units[p].read_medical().unwrap().state["action"].is_null() {
                if ext && units[p].state["moving"] == true {
                    units[p].write_medical().unwrap().cancel_treatment();
                }
                return true;
            }
            let kit = host.kit_of(medic, units, inv);
            let aid = pick_aid(units[p].read_medical().as_deref(), inv, &[units[p].root(), kit], &by);
            let Some(aid) = aid else {
                return false;
            };
            let item = match aid.item {
                AidItem::Inventory(it) => inv.snapshot(it),
                AidItem::Special(s) => s.into(),
            };
            let result = units[p].start(&json!({"item":item,"region":aid.region,"by":by}));
            if result["ok"] == true {
                self.stat("treatments");
                if ext {
                    self.stat("playerTreated");
                }
                let pt = &units[p].state;
                host.ev("treat",json!({"id":pt["id"],"medic":units[medic].state["id"],"label":aid.label,"time":aid.time,"x":pt["x"],"y":pt["y"],"z":pt["z"],"ext":ext}));
            }
            return truth(&result["ok"]);
        }
        Self::cas_of(&mut units[p], rng);
        if !truth(&units[p].state["cas"]["need"]) {
            let t = &constants()["CARE"]["TREAT"][if skill == "corpsman" { "doc" } else { "buddy" }];
            units[p].state["cas"]["need"] = Self::jit(rng, t[0].as_f64().unwrap(), t[1].as_f64().unwrap()).into();
        }
        units[p].state["cas"]["treatT"] = (n(&units[p].state["cas"], "treatT") + dt).into();
        if n(&units[p].state["cas"], "treatT") >= n(&units[p].state["cas"], "need") {
            units[p].state["cas"]["treated"] = true.into();
            self.stat("treated");
            let pt = &units[p].state;
            host.ev(
                "treated",
                json!({"id":pt["id"],"medic":units[medic].state["id"],"x":pt["x"],"y":pt["y"],"z":pt["z"]}),
            );
            return false;
        }
        true
    }
    fn done_with<R: CareRich>(p: &CareUnit<R>, inv: &Inventory) -> bool {
        if p.state["ext"] == true {
            let m = p.medical.as_ref().unwrap();
            m.state["action"].is_null()
                && (m.bleed_rate() < 4.0
                    || pick_aid(Some(m), inv, &[p.root(), None], &json!({"self":false,"skill":"corpsman"})).is_none())
        } else if let Some(r) = p.read_rich() {
            r.medical.state["action"].is_null() && p.state["cas"]["treated"] == true
        } else {
            p.state["cas"]["treated"] == true
        }
    }
    fn again<R: CareRich>(
        p: &CareUnit<R>,
        doc: Option<CareId>,
        units: &mut [CareUnit<R>],
        inv: &mut Inventory,
        host: &mut dyn CareHost<R>,
    ) -> bool {
        let Some(r) = p.read_rich() else {
            return false;
        };
        if r.medical.bleed_rate() <= 20.0 {
            return false;
        }
        let root = r.bridge.root;
        drop(r);
        let kit = doc.and_then(|d| host.kit_of(d, units, inv));
        pick_aid(
            p.read_medical().as_deref(),
            inv,
            &[Some(root), kit],
            &json!({"self":false,"skill":if doc.is_some(){"corpsman"}else{"rifleman"}}),
        )
        .is_some()
    }
    /// One whole fieldcare.js step. Arenas and callbacks belong to the host; this module owns care state only.
    pub fn step<R: CareRich>(
        &mut self,
        battle: &mut CareBattle,
        dt: f64,
        units: &mut Vec<CareUnit<R>>,
        inv: &mut Inventory,
        rng: &mut Mulberry32,
        world: &mut dyn CareWorld,
        host: &mut dyn CareHost<R>,
    ) {
        if self.pause {
            return;
        }
        let external = host.patients(battle, units);
        for si in 0..battle.squads.len() {
            let mut sq = battle.squads[si].clone();
            if truth(&sq.state["threat"]) {
                sq.state["lastThreat"] = sq.state["threat"].clone();
            }
            sq.state["quietT"] = if truth(&sq.state["threat"]) { 0.0 } else { n(&sq.state, "quietT") + dt }.into();
            let mut casualties = vec![];
            for &id in &sq.members {
                if units[id].state["alive"] != true {
                    units[id].state["cas"] = Value::Null;
                    continue;
                }
                if units[id].state["able"] == true {
                    if truth(&units[id].state["cas"]) && !truth(&units[id].state["cas"]["held"]) {
                        units[id].state["cas"] = Value::Null;
                    }
                    continue;
                }
                Self::cas_of(&mut units[id], rng);
                units[id].state["cas"]["t"] = (n(&units[id].state["cas"], "t") + dt).into();
                casualties.push(id);
                let conscious = awake(&units[id]);
                if units[id].rich.is_none() && units[id].state["cas"]["treated"] != true {
                    units[id].state["cas"]["bleed"] = (n(&units[id].state["cas"], "bleed") - dt).into();
                    if n(&units[id].state["cas"], "bleed") <= 0.0 {
                        self.stat("dow");
                        host.kill(id, "DIED OF WOUNDS", units);
                        continue;
                    }
                }
                if conscious && units[id].state["cas"]["treated"] != true && !truth(&units[id].state["cas"]["held"]) {
                    units[id].state["cas"]["callT"] = (n(&units[id].state["cas"], "callT") - dt).into();
                    if n(&units[id].state["cas"], "callT") <= 0.0 {
                        let call = &constants()["CARE"]["CALL"];
                        units[id].state["cas"]["callT"] =
                            Self::jit(rng, call[0].as_f64().unwrap(), call[1].as_f64().unwrap()).into();
                        self.stat("callouts");
                        let text = if n(&units[id].state["cas"], "t") < 8.0 {
                            "I'M HIT!"
                        } else if rng.next_f64() < 0.6 {
                            "CORPSMAN!"
                        } else {
                            "CORPSMAN UP!"
                        };
                        let u = &units[id].state;
                        host.ev("callout", json!({"id":u["id"],"x":u["x"],"y":n(u,"y")+0.4,"z":u["z"],"text":text}));
                    }
                }
                units[id].state["crawl"] = Value::Null;
                let thr = threat(&sq);
                if conscious
                    && !truth(&units[id].state["cas"]["held"])
                    && !truth(&units[id].state["cas"]["medic"])
                    && units[id].state["cas"]["atCCP"] != true
                    && truth(thr)
                    && n(&sq.state, "quietT") < 20.0
                {
                    if !truth(&units[id].state["cas"]["cover"]) || units[id].state["cas"].get("coverT").is_none() {
                        units[id].state["cas"]["coverT"] = 0.into();
                        let (mut best, mut bs) = (Value::Null, -1e9);
                        let tx = thr[0].as_f64().unwrap();
                        let tz = thr[1].as_f64().unwrap();
                        let ty = world.height(tx, tz) + 1.7;
                        let p = pos(&units[id]);
                        for cp in world.cover_points(p[0], p[2], 9.0) {
                            let sc = world.cover_score(&cp, [tx, ty, tz], 0.5, 1.0);
                            let score = if truth(&sc["hidden"]) { 3.0 } else { 0.0 }
                                - d2(n(&cp, "x"), n(&cp, "z"), p[0], p[2]) / 3.0;
                            if score > bs {
                                bs = score;
                                best = cp;
                            }
                        }
                        units[id].state["cas"]["cover"] =
                            if truth(&best) && bs > 0.0 { json!([best["x"], best["z"]]) } else { "none".into() };
                    }
                    let cover = &units[id].state["cas"]["cover"];
                    if cover.is_array() {
                        let cx = cover[0].as_f64().unwrap();
                        let cz = cover[1].as_f64().unwrap();
                        let p = pos(&units[id]);
                        if d2(cx, cz, p[0], p[2]) > 0.8 {
                            let dx = cx - p[0];
                            let dz = cz - p[2];
                            let l = m::hypot2(dx, dz);
                            units[id].state["crawl"] = json!({"vx":dx/l*0.25,"vz":dz/l*0.25,"walk":false});
                        }
                    }
                }
                if truth(&units[id].state["cas"]["toHuey"])
                    && !truth(&units[id].state["cas"]["held"])
                    && !truth(&units[id].state["cas"]["medic"])
                    && walk(&units[id])
                {
                    let p = pos(&units[id]);
                    let to = &units[id].state["cas"]["toHuey"];
                    let dx = to[0].as_f64().unwrap() - p[0];
                    let dz = to[1].as_f64().unwrap() - p[2];
                    let l = m::hypot2(dx, dz);
                    if l > 3.0 {
                        units[id].state["crawl"] = json!({"vx":dx/l*1.0,"vz":dz/l*1.0,"walk":true});
                    }
                } else if truth(&units[id].state["cas"]["walkCCP"])
                    && !truth(&units[id].state["cas"]["held"])
                    && !truth(&units[id].state["cas"]["medic"])
                {
                    let dest = self.ccp(battle, Some(&sq), world);
                    let p = pos(&units[id]);
                    let dx = n(&dest, "x") - p[0];
                    let dz = n(&dest, "z") - p[2];
                    let l = m::hypot2(dx, dz);
                    if l < 2.5 || truth(&sq.state["threat"]) {
                        units[id].state["cas"]["walkCCP"] = false.into();
                        if l < 3.5 {
                            units[id].state["cas"]["atCCP"] = true.into();
                        }
                    } else {
                        units[id].state["crawl"] = json!({"vx":dx/l*1.0,"vz":dz/l*1.0,"walk":true});
                    }
                }
            }
            let cx = sq.state["cx"].as_f64().or_else(|| sq.members.first().map(|i| n(&units[*i].state, "x")));
            let cz = sq.state["cz"].as_f64().or_else(|| sq.members.first().map(|i| n(&units[*i].state, "z")));
            for &id in &external {
                let p = &units[id];
                let needs_care = if let (Some(cx), Some(cz), Some(med)) = (cx, cz, p.read_medical()) {
                    let at = pos(p);
                    d2(at[0], at[2], cx, cz) < n(&constants()["CARE"], "PLAYER_RANGE")
                        && med.state["dead"] != true
                        && (med.bleed_rate() > 6.0
                            || med.state["unconscious"] == true
                            || (!med.state["action"].is_null() && p.state["careBy"] == sq.state["id"]))
                } else {
                    false
                };
                if needs_care {
                    units[id].state["careBy"] = sq.state["id"].clone();
                    casualties.push(id);
                }
            }
            sq.jobs.retain(|job| {
                let valid = units[job.medic].state["alive"] == true
                    && units[job.medic].state["able"] == true
                    && if units[job.patient].state["ext"] == true {
                        casualties.contains(&job.patient) || job.state["phase"] == "treat"
                    } else {
                        units[job.patient].state["alive"] == true
                    };
                if !valid {
                    if truth(&units[job.patient].state["cas"]) {
                        units[job.patient].state["cas"]["medic"] = Value::Null;
                    }
                    units[job.medic].state["ai"].as_object_mut().unwrap().remove("paceV");
                }
                valid
            });
            let mut busy_m: HashSet<_> = sq.jobs.iter().map(|j| j.medic).collect();
            let mut busy_p: HashSet<_> = sq.jobs.iter().map(|j| j.patient).collect();
            let doc = sq.members.iter().copied().find(|i| {
                units[*i].state["role"] == "doc" && units[*i].state["alive"] == true && units[*i].state["able"] == true
            });
            if !casualties.is_empty() && (sq.jobs.len() as f64) < n(&constants()["CARE"], "JOBS") {
                let mut order = vec![];
                for &p in &casualties {
                    if busy_p.contains(&p) || truth(&units[p].state["cas"]["held"]) {
                        continue;
                    }
                    if units[p].state["cas"]["treated"] == true {
                        let patient = units[p].clone();
                        if !Self::again(&patient, doc, units, inv, host) {
                            continue;
                        }
                    }
                    order.push(p);
                }
                order.sort_by(|a, b| urgency(&units[*b]).partial_cmp(&urgency(&units[*a])).unwrap());
                for p in order {
                    if sq.jobs.len() as f64 >= n(&constants()["CARE"], "JOBS") {
                        break;
                    }
                    let patient = pos(&units[p]);
                    let mut medic = None;
                    let mut skill = "rifleman";
                    if let Some(doc) = doc {
                        let at = pos(&units[doc]);
                        if !busy_m.contains(&doc)
                            && d2(at[0], at[2], patient[0], patient[2]) < n(&constants()["CARE"], "DOC_RANGE")
                        {
                            medic = Some(doc);
                            skill = "corpsman";
                        }
                    }
                    if medic.is_none() {
                        let mut bd = n(&constants()["CARE"], "BUDDY_RANGE");
                        let calm = quiet(&sq) || sq.state["state"] == "defend";
                        for &i in &sq.members {
                            let u = &units[i];
                            if u.state["alive"] == true
                                && u.state["able"] == true
                                && Some(&i) != sq.members.first()
                                && u.state["role"] != "mg"
                                && u.state["role"] != "doc"
                                && !busy_m.contains(&i)
                            {
                                let at = pos(u);
                                let d = d2(at[0], at[2], patient[0], patient[2]);
                                if d < bd && (calm || d < 6.0) {
                                    bd = d;
                                    medic = Some(i);
                                }
                            }
                        }
                    }
                    if let Some(medic) = medic {
                        sq.jobs.push(CareJob { medic, patient: p, state: json!({"phase":"go","skill":skill,"t":0}) });
                        busy_m.insert(medic);
                        busy_p.insert(p);
                        if truth(&units[p].state["cas"]) {
                            units[p].state["cas"]["medic"] = units[medic].state["id"].clone();
                        }
                        let at = pos(&units[medic]);
                        host.ev("medic",json!({"id":units[medic].state["id"],"to":units[p].state["id"],"x":at[0],"y":at[1],"z":at[2],"doc":skill=="corpsman","ext":units[p].state["ext"]==true}));
                    }
                }
            }
            let heli =
                casualties.iter().find_map(|p| units[*p].state["cas"].get("toHuey").filter(|v| truth(v)).cloned());
            if (quiet(&sq) && n(&sq.state, "quietT") > n(&constants()["CARE"], "QUIET")) || heli.is_some() {
                let point = self.ccp(battle, Some(&sq), world);
                for &p in &casualties {
                    let u = &units[p];
                    if heli.is_none()
                        && u.state["ext"] != true
                        && truth(&u.state["cas"])
                        && u.state["cas"]["treated"] == true
                        && u.state["cas"]["atCCP"] != true
                        && !truth(&u.state["cas"]["held"])
                        && !truth(&u.state["cas"]["walkCCP"])
                        && !busy_p.contains(&p)
                        && walk(u)
                    {
                        let at = pos(u);
                        let id = u.state["id"].clone();
                        units[p].state["cas"]["walkCCP"] = true.into();
                        host.ev("walking", json!({"id":id,"x":at[0],"y":at[1],"z":at[2]}));
                    }
                }
                let dest = |u: &CareUnit<R>| {
                    let to = &u.state["cas"]["toHuey"];
                    if truth(to) {
                        [to[0].as_f64().unwrap(), to[1].as_f64().unwrap()]
                    } else {
                        [n(&point, "x"), n(&point, "z")]
                    }
                };
                let wait = casualties.iter().copied().find(|p| {
                    let u = &units[*p];
                    let at = pos(u);
                    let to = dest(u);
                    u.state["ext"] != true
                        && truth(&u.state["cas"])
                        && (u.state["cas"]["treated"] == true || truth(&u.state["cas"]["toHuey"]))
                        && !u.read_rich().is_some_and(|r| !r.medical.state["action"].is_null())
                        && !(u.state["cas"]["atCCP"] == true && !truth(&u.state["cas"]["toHuey"]))
                        && !truth(&u.state["cas"]["held"])
                        && !truth(&u.state["cas"]["walkCCP"])
                        && !(truth(&u.state["cas"]["toHuey"]) && walk(u))
                        && !busy_p.contains(p)
                        && d2(at[0], at[2], to[0], to[1]) > 3.5
                });
                if let Some(wait) = wait {
                    if (sq.jobs.len() as f64) < n(&constants()["CARE"], "JOBS") {
                        let at = pos(&units[wait]);
                        let (mut best, mut bd) = (None, 80.0);
                        for &i in &sq.members {
                            let u = &units[i];
                            if u.state["alive"] == true
                                && u.state["able"] == true
                                && Some(&i) != sq.members.first()
                                && !busy_m.contains(&i)
                            {
                                let m = pos(u);
                                let d = d2(m[0], m[2], at[0], at[2]);
                                if d < bd {
                                    bd = d;
                                    best = Some(i);
                                }
                            }
                        }
                        if let Some(best) = best {
                            sq.jobs.push(CareJob{medic:best,patient:wait,state:json!({"phase":"fetch","skill":if units[best].state["role"]=="doc"{"corpsman"}else{"rifleman"},"t":0})});
                            busy_p.insert(wait);
                        }
                    }
                }
                for &p in &casualties {
                    let u = &units[p];
                    let at = pos(u);
                    if truth(&u.state["cas"])
                        && u.state["cas"]["atCCP"] != true
                        && d2(at[0], at[2], n(&point, "x"), n(&point, "z")) < 3.5
                    {
                        units[p].state["cas"]["atCCP"] = true.into();
                    }
                }
            }
            let jobs = std::mem::take(&mut sq.jobs);
            sq.jobs_set = true;
            sq.care_set = true;
            sq.care = None;
            for (i, mut job) in jobs.into_iter().enumerate() {
                let end = self.run_job(battle, &sq, &mut job, dt, units, inv, rng, world, host);
                if i == 0 {
                    sq.care = Some(job.clone());
                }
                if !end {
                    sq.jobs.push(job);
                }
            }
            battle.squads[si] = sq;
        }
    }
    fn end<R: CareRich>(job: &CareJob, units: &mut [CareUnit<R>]) -> bool {
        if truth(&units[job.patient].state["cas"]) {
            units[job.patient].state["cas"]["medic"] = Value::Null;
        }
        units[job.medic].state["ai"].as_object_mut().unwrap().remove("paceV");
        true
    }
    fn run_job<R: CareRich>(
        &mut self,
        battle: &mut CareBattle,
        sq: &CareSquad,
        job: &mut CareJob,
        dt: f64,
        units: &mut [CareUnit<R>],
        inv: &mut Inventory,
        rng: &mut Mulberry32,
        world: &mut dyn CareWorld,
        host: &mut dyn CareHost<R>,
    ) -> bool {
        let medic = job.medic;
        let p = job.patient;
        job.state["t"] = (n(&job.state, "t") + dt).into();
        let at = pos(&units[medic]);
        let pt = pos(&units[p]);
        let d = d2(at[0], at[2], pt[0], pt[2]);
        let fight = truth(&sq.state["threat"]) && !quiet(sq);
        units[medic].state["ai"]["fire"] = Value::Null;
        units[medic].state["ai"]["aim"] = Value::Null;
        if truth(&units[medic].state["ai"]["law"]) {
            units[medic].state["ai"]["law"] = Value::Null;
        }
        match s(&job.state, "phase") {
            "go" | "fetch" => {
                let thr = threat(sq);
                let (mut tx, mut tz) = (pt[0], pt[2]);
                if truth(thr) {
                    let ax = pt[0] - thr[0].as_f64().unwrap();
                    let az = pt[2] - thr[1].as_f64().unwrap();
                    let l = m::hypot2(ax, az);
                    let l = if l != 0.0 { l } else { 1.0 };
                    tx += ax / l * 0.9;
                    tz += az / l * 0.9;
                }
                units[medic].state["ai"]["move"] = json!([tx, tz]);
                units[medic].state["ai"]["face"] = m::atan2(-(pt[0] - at[0]), -(pt[2] - at[2])).into();
                let pace = if d > 14.0 {
                    if fight && n(&units[medic].state["ai"], "supp") < 0.6 { "rush" } else { "run" }
                } else if fight {
                    "crawl"
                } else {
                    "walk"
                };
                units[medic].state["ai"]["pace"] = pace.into();
                units[medic].state["ai"]["stance"] = if pace == "crawl" { "prone" } else { "stand" }.into();
                units[medic].state["ai"].as_object_mut().unwrap().remove("paceV");
                let skill = if job.state["skill"] == "corpsman" { "corpsman" } else { "buddy aid" };
                let target = if units[p].state["ext"] == true {
                    "the player".into()
                } else {
                    format!("casualty {}", id_text(&units[p].state["id"]))
                };
                units[medic].state["ai"]["state"] = if job.state["phase"] == "go" {
                    format!("{skill}: to {target}")
                } else {
                    "fetching a casualty".into()
                }
                .into();
                if d < n(&constants()["CARE"], "REACH") + if units[p].state["ext"] == true { 0.2 } else { 0.0 } {
                    if job.state["phase"] == "go" {
                        job.state["phase"] = "treat".into();
                        host.ev("kneel", json!({"id":units[medic].state["id"],"to":units[p].state["id"]}));
                    } else {
                        job.state["phase"] = "drag".into();
                        if truth(&units[p].state["cas"]) {
                            units[p].state["cas"]["held"] = units[medic].state["id"].clone();
                        }
                        self.stat("dragged");
                        host.ev("drag",json!({"id":units[medic].state["id"],"to":units[p].state["id"],"x":pt[0],"y":pt[1],"z":pt[2]}));
                    }
                }
                if n(&job.state, "t") > 90.0 {
                    return Self::end(job, units);
                }
            }
            "treat" => {
                units[medic].state["ai"]["move"] =
                    if d > n(&constants()["CARE"], "REACH") + 0.6 { json!([pt[0], pt[2]]) } else { Value::Null };
                units[medic].state["ai"]["pace"] = "walk".into();
                units[medic].state["ai"]["face"] = m::atan2(-(pt[0] - at[0]), -(pt[2] - at[2])).into();
                units[medic].state["ai"]["stance"] = if fight { "prone" } else { "crouch" }.into();
                units[medic].state["ai"]["state"] =
                    format!("{}: treating", if job.state["skill"] == "corpsman" { "corpsman" } else { "buddy aid" })
                        .into();
                if d > medical::BUDDY_TREAT_RANGE_M + 0.3 {
                    if units[p].read_medical().is_some_and(|m| !m.state["action"].is_null()) {
                        units[p].write_medical().unwrap().cancel_treatment();
                    }
                    job.state["phase"] = "go".into();
                    return false;
                }
                if units[p].state["ext"] != true
                    && units[p].state["able"] == true
                    && !units[p].read_rich().is_some_and(|r| !r.medical.state["action"].is_null())
                {
                    host.ev(
                        "done",
                        json!({"id":units[medic].state["id"],"to":units[p].state["id"],"x":pt[0],"y":pt[1],"z":pt[2]}),
                    );
                    return Self::end(job, units);
                }
                let busy = self.treat(medic, p, dt, s(&job.state, "skill"), units, inv, rng, host);
                if !busy || Self::done_with(&units[p], inv) {
                    if truth(&units[p].state["cas"]) {
                        units[p].state["cas"]["treated"] = true.into();
                    }
                    if units[p].state["ext"] != true && units[p].rich.is_some() {
                        self.stat("treated");
                    }
                    host.ev("done",json!({"id":units[medic].state["id"],"to":units[p].state["id"],"ext":units[p].state["ext"]==true,"x":pt[0],"y":pt[1],"z":pt[2]}));
                    if units[p].state["ext"] != true
                        && units[p].rich.is_none()
                        && truth(&units[p].state["body"])
                        && units[p].state["body"]["alive"] == true
                        && host.has_rtd()
                        && host.rtd(p, n(&constants()["CARE"], "RTD"), units)
                    {
                        self.stat("rtd");
                    }
                    if units[p].state["ext"] == true {
                        units[p].state["careBy"] = Value::Null;
                    }
                    return Self::end(job, units);
                }
            }
            "drag" => {
                let to = &units[p].state["cas"]["toHuey"];
                let point = if truth(to) { json!({"x":to[0],"z":to[1]}) } else { self.ccp(battle, Some(sq), world) };
                let dd = d2(at[0], at[2], n(&point, "x"), n(&point, "z"));
                let held = truth(&units[p].state["cas"]) && units[p].state["cas"]["held"] == units[medic].state["id"];
                job.state["holdT"] = (n(&job.state, "holdT") + dt).into();
                if held
                    && !truth(&job.state["carry"])
                    && dd > n(&constants()["CARE"], "CARRY_MIN")
                    && !truth(&sq.state["threat"])
                    && units[medic].state["able"] == true
                    && n(&job.state, "holdT") > 1.5
                    && host.has_carry()
                {
                    job.state["carry"] = true.into();
                    self.stat("carried");
                    host.ev(
                        "carry",
                        json!({"id":units[medic].state["id"],"to":units[p].state["id"],"x":pt[0],"y":pt[1],"z":pt[2]}),
                    );
                }
                let carry = job.state["carry"] == true;
                units[medic].state["ai"]["move"] = json!([point["x"], point["z"]]);
                units[medic].state["ai"]["pace"] = "walk".into();
                units[medic].state["ai"]["paceV"] = self.state[if carry { "carryV" } else { "dragV" }].clone();
                units[medic].state["ai"]["stance"] = "stand".into();
                units[medic].state["ai"]["state"] =
                    if carry { "carrying a casualty" } else { "dragging a casualty" }.into();
                if carry {
                    units[medic].state["ai"].as_object_mut().unwrap().remove("face");
                } else {
                    units[medic].state["ai"]["face"] = m::atan2(-(pt[0] - at[0]), -(pt[2] - at[2])).into();
                }
                if held {
                    if carry {
                        host.carry(p, Some(medic), None, units);
                    } else {
                        let bx = at[0] - pt[0];
                        let bz = at[2] - pt[2];
                        let bl = m::hypot2(bx, bz);
                        let bl = if bl != 0.0 { bl } else { 1.0 };
                        if bl > n(&constants()["CARE"], "DRAG_D") {
                            host.drag(
                                p,
                                at[0] - bx / bl * n(&constants()["CARE"], "DRAG_D"),
                                at[2] - bz / bl * n(&constants()["CARE"], "DRAG_D"),
                                m::atan2(bx, bz),
                                units,
                            );
                        }
                    }
                }
                if dd < 2.5
                    || (truth(&sq.state["threat"]) && !truth(&units[p].state["cas"]["toHuey"]))
                    || n(&job.state, "t") > 240.0
                    || units[medic].state["able"] != true
                {
                    if truth(&units[p].state["cas"]) {
                        units[p].state["cas"]["held"] = Value::Null;
                        units[p].state["cas"]["atCCP"] = (dd < 4.0).into();
                    }
                    if carry {
                        if host.has_carry() {
                            host.carry(p, None, Some(medic), units);
                        }
                        job.state["carry"] = false.into();
                    }
                    host.ev("dropped", json!({"id":units[medic].state["id"],"to":units[p].state["id"],"atCCP":dd<4.0}));
                    return Self::end(job, units);
                }
            }
            _ => {}
        }
        false
    }
}
fn id_text(v: &Value) -> String {
    v.as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.as_f64().map(ngc_core::jsutil::js_num_str).unwrap_or_else(|| "undefined".into()))
}

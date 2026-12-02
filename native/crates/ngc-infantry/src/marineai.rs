//! groundwar/marineai.js. Ordered contact maps and stable member/cover handles preserve JS identities.
//! World queries are supplied by the host, with no dependency on ngc-war or a renderer.
use ngc_core::{
    jsmath as m,
    jsutil::{js_num_str, to_fixed},
    rng::Mulberry32,
};
use serde_json::{Value, json};
use std::{f64::consts::PI, fmt::Debug, sync::OnceLock};
pub fn constants() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    &D.get_or_init(|| serde_json::from_str(include_str!("marineai.data.json")).unwrap())["MAR_T"]
}
pub type MemberId = usize;
pub type SquadId = usize;
pub type CoverId = usize;
#[derive(Clone, Copy, Debug)]
pub struct CoverScore {
    pub hidden: bool,
    pub can_fire: bool,
    pub facing: f64,
}
pub trait World: Debug {
    fn height(&mut self, x: f64, z: f64) -> f64;
    fn los(&mut self, a: [f64; 3], b: [f64; 3]) -> bool;
    fn is_water(&mut self, x: f64, z: f64) -> bool;
    fn cover_points(&mut self, x: f64, z: f64, r: f64) -> Vec<CoverId>;
    fn cover_score(&mut self, cp: CoverId, threat: [f64; 3], low: f64, high: f64) -> CoverScore;
    fn cover_point(&self, cp: CoverId) -> &Value;
    fn cover_point_mut(&mut self, cp: CoverId) -> &mut Value;
    fn raycast(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<f64>;
    fn steer(&mut self, x: f64, z: f64, dx: f64, dz: f64, r: f64, look: f64, ignore: f64) -> [f64; 2];
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(f64::NAN)
}
fn nd(v: &Value, k: &str, d: f64) -> f64 {
    v[k].as_f64().unwrap_or(d)
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn a(v: &Value, i: usize) -> f64 {
    v[i].as_f64().unwrap_or(f64::NAN)
}
fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    m::min(hi, m::max(lo, v))
}
fn d2(ax: f64, az: f64, bx: f64, bz: f64) -> f64 {
    m::hypot2(ax - bx, az - bz)
}
fn ang_n(v: f64) -> f64 {
    ((v % (2.0 * PI)) + 3.0 * PI) % (2.0 * PI) - PI
}
fn nonzero(v: f64) -> f64 {
    if v != 0.0 && !v.is_nan() { v } else { 1.0 }
}
fn push(v: &mut Value, x: Value) {
    v.as_array_mut().unwrap().push(x);
}
fn get_map<'a>(map: &'a Value, key: &Value) -> Option<&'a Value> {
    map.as_array().unwrap().iter().find(|p| p[0] == *key).map(|p| &p[1])
}
fn get_map_mut<'a>(map: &'a mut Value, key: &Value) -> Option<&'a mut Value> {
    map.as_array_mut().unwrap().iter_mut().find(|p| p[0] == *key).map(|p| &mut p[1])
}
fn set_map(map: &mut Value, key: Value, value: Value) {
    if let Some(old) = get_map_mut(map, &key) {
        *old = value;
    } else {
        push(map, json!([key, value]));
    }
}
fn delete_map(map: &mut Value, key: &Value) {
    map.as_array_mut().unwrap().retain(|p| p[0] != *key);
}
fn members(sq: &Value) -> Vec<usize> {
    sq["members"].as_array().unwrap().iter().map(|i| i.as_u64().unwrap() as usize).collect()
}
fn eye_h(ai: &Value) -> f64 {
    match s(ai, "stance") {
        "prone" => 0.35,
        "crouch" => 1.05,
        _ => 1.62,
    }
}
fn decay(map: &mut Value, life: f64, time: f64) {
    for pair in map.as_array_mut().unwrap().iter_mut() {
        let k = &mut pair[1];
        let age = time - n(k, "t");
        if truth(&k["seen"]) && age > 1.5 {
            k["seen"] = false.into();
        }
        k["conf"] = m::max(0.0, if truth(&k["heard"]) { 0.5 } else { 1.0 } - age / life).into();
        let e = m::min(age, 3.0);
        k["px"] = (n(k, "x") + n(k, "vx") * e).into();
        k["pz"] = (n(k, "z") + n(k, "vz") * e).into();
    }
    map.as_array_mut().unwrap().retain(|p| n(&p[1], "conf") > 0.0);
}
#[derive(Clone, Debug)]
pub struct MarineAi {
    pub state: Value,
    pub rng: Mulberry32,
}
impl MarineAi {
    pub fn new(seed: u32) -> Self {
        Self {
            state: json!({"squads":[],"members":[],"time":0,"sounds":[],"log":[],"byMember":[]}),
            rng: Mulberry32::new(seed),
        }
    }
    fn time(&self) -> f64 {
        n(&self.state, "time")
    }
    fn jit(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.rng.next_f64()
    }
    pub fn insert_member(&mut self, member: Value) -> MemberId {
        let id = self.state["members"].as_array().unwrap().len();
        push(&mut self.state["members"], member);
        id
    }
    pub fn member(&self, id: MemberId) -> &Value {
        &self.state["members"][id]
    }
    pub fn member_mut(&mut self, id: MemberId) -> &mut Value {
        &mut self.state["members"][id]
    }
    pub fn squad(&self, id: SquadId) -> &Value {
        &self.state["squads"][id]
    }
    pub fn squad_mut(&mut self, id: SquadId) -> &mut Value {
        &mut self.state["squads"][id]
    }
    fn init_member(&mut self, member: MemberId, squad: SquadId, slot: usize) {
        let team = if slot == 0 { 0 } else { 1 + (slot - 1) / 4 };
        let look = self.rng.next_f64() * 0.2;
        let wait = self.jit(1.0, 4.0);
        let yaw = nd(self.member(member), "yaw", 0.0);
        self.member_mut(member)["ai"] = json!({"move":null,"pace":"walk","stance":"stand","aim":null,"aimId":null,"fire":null,"state":"move","note":"","supp":0,"team":team,"own":[],"spot":[],"lookT":look,"react":0,"contactT":-1,"rushT":0,"waitT":wait,"cover":null,"coverT":-99,"lookYaw":yaw,"slot":slot});
        let id = self.member(member)["id"].clone();
        set_map(&mut self.state["byMember"], id, json!({"m":member,"S":squad}));
    }
    pub fn add_squad(&mut self, id: Value, side: Option<Value>, ms: &[MemberId], order: Option<Value>) -> SquadId {
        let index = self.state["squads"].as_array().unwrap().len();
        let think = self.rng.next_f64() * 0.8;
        let sq = json!({"id":id,"side":side.filter(|v|!v.is_null()).unwrap_or(json!(1)),"members":ms,"order":order.filter(truth).unwrap_or(json!({"type":"hold"})),"state":"move","stateT":0,"know":[],"reports":[],"thinkT":think,"morale":1,"base":1,"man":2,"flankSide":0,"phaseT":0,"leaderNow":null,"confuse":0,"rally":null,"threat":null,"ratio":1,"casualties":0,"note":"","start":ms.len()});
        for (i, &m) in ms.iter().enumerate() {
            self.init_member(m, index, i);
        }
        push(&mut self.state["squads"], sq);
        index
    }
    fn find_squad(&self, id: &Value) -> Option<usize> {
        self.state["squads"].as_array().unwrap().iter().position(|sq| sq["id"] == *id)
    }
    pub fn add_member(&mut self, id: &Value, m: MemberId) -> Option<SquadId> {
        let sq = self.find_squad(id)?;
        let i = self.squad(sq)["members"].as_array().unwrap().len();
        push(&mut self.state["squads"][sq]["members"], json!(m));
        let start = m::max(n(self.squad(sq), "start"), (i + 1) as f64);
        self.squad_mut(sq)["start"] = start.into();
        self.init_member(m, sq, i);
        Some(sq)
    }
    fn set_state(&mut self, sq: &mut Value, st: &str, note: &str) {
        if sq["state"] != st {
            sq["state"] = st.into();
            sq["stateT"] = 0.into();
            sq["phaseT"] = 0.into();
            let e = json!({"t":self.time(),"sq":sq["id"],"st":st,"note":note});
            push(&mut self.state["log"], e);
        }
        sq["note"] = note.into();
    }
    pub fn order(&mut self, id: &Value, order: Value) {
        let Some(i) = self.find_squad(id) else { return };
        let mut sq = self.state["squads"][i].take();
        sq["order"] = order;
        if sq["state"] != "withdraw" {
            let st = if matches!(s(&sq["order"], "type"), "defend" | "hold") { "defend" } else { "move" };
            self.set_state(&mut sq, st, "");
        }
        for m in members(&sq) {
            if !self.member(m)["ai"].is_null() {
                self.member_mut(m)["ai"]["cover"] = Value::Null;
            }
        }
        self.state["squads"][i] = sq;
    }
    pub fn hear(&mut self, sound: Value) {
        push(&mut self.state["sounds"], sound);
    }
    pub fn squad_of(&self, id: &Value) -> Option<SquadId> {
        get_map(&self.state["byMember"], id).map(|p| p["S"].as_u64().unwrap() as usize)
    }
    pub fn near_miss(&mut self, id: &Value, k: f64) {
        let Some(e) = get_map(&self.state["byMember"], id).cloned() else { return };
        let i = e["m"].as_u64().unwrap() as usize;
        let supp = clamp(n(&self.member(i)["ai"], "supp") + k, 0.0, 1.3);
        self.member_mut(i)["ai"]["supp"] = supp.into();
        if n(&self.member(i)["ai"], "contactT") < 0.0 {
            let time = self.time();
            let react = self.jit(0.6, 2.2);
            self.member_mut(i)["ai"]["contactT"] = time.into();
            self.member_mut(i)["ai"]["react"] = react.into();
        }
    }
    pub fn casualty(&mut self, id: &Value, kind: &str) {
        let Some(e) = get_map(&self.state["byMember"], id).cloned() else { return };
        let mi = e["m"].as_u64().unwrap() as usize;
        let si = e["S"].as_u64().unwrap() as usize;
        let mut sq = self.state["squads"][si].take();
        sq["casualties"] = (n(&sq, "casualties") + 1.0).into();
        sq["morale"] = clamp(
            n(&sq, "morale")
                - if kind == "kia" { 0.11 } else { 0.07 }
                - if n(&self.member(mi)["ai"], "team") == 0.0 { 0.15 } else { 0.0 },
            0.0,
            1.0,
        )
        .into();
        let (x, z) = (n(self.member(mi), "x"), n(self.member(mi), "z"));
        for m in members(&sq) {
            let p = self.member(m);
            if truth(&p["alive"]) && d2(n(p, "x"), n(p, "z"), x, z) < 25.0 {
                let ai = &mut self.member_mut(m)["ai"];
                ai["supp"] = clamp(n(ai, "supp") + 0.25, 0.0, 1.3).into();
            }
        }
        if members(&sq).first() == Some(&mi) || sq["leaderNow"] == self.member(mi)["id"] {
            sq["confuse"] = self.jit(4.0, 8.0).into();
            let e = json!({"t":self.time(),"sq":sq["id"],"st":"SL DOWN"});
            push(&mut self.state["log"], e);
        }
        self.state["squads"][si] = sq;
    }
    fn able(&self, sq: &Value) -> Vec<usize> {
        members(sq).into_iter().filter(|&i| truth(&self.member(i)["alive"]) && truth(&self.member(i)["able"])).collect()
    }
    fn perceive(&mut self, sq: &mut Value, dt: f64, targets: &[Value], world: &mut dyn World) {
        let time = self.time();
        for mi in members(sq) {
            let member = self.member(mi).clone();
            if !truth(&member["alive"]) {
                continue;
            }
            let mut ai = member["ai"].clone();
            ai["lookT"] = (n(&ai, "lookT") - dt).into();
            if n(&ai, "lookT") > 0.0 {
                self.member_mut(mi)["ai"] = ai;
                continue;
            }
            let ldt = 0.2 - n(&ai, "lookT");
            ai["lookT"] = (0.2 * self.jit(0.8, 1.25)).into();
            let x = n(&member, "x");
            let y = n(&member, "y");
            let z = n(&member, "z");
            let thr = &sq["threat"];
            let base = if truth(thr) {
                m::atan2(-(a(thr, 0) - x), -(a(thr, 1) - z))
            } else if truth(&ai["move"]) {
                m::atan2(-(a(&ai["move"], 0) - x), -(a(&ai["move"], 1) - z))
            } else {
                nd(&ai, "sector", n(&member, "yaw"))
            };
            ai["lookYaw"] =
                (base + m::sin(time * 0.6 + n(&member, "id") * 1.7) * if truth(thr) { 0.5 } else { 1.1 }).into();
            let ey = y + eye_h(&ai);
            let pinned = n(&ai, "supp") > 0.7;
            for t in targets {
                if !truth(&t["alive"]) || t["side"] == sq["side"] {
                    continue;
                }
                let dx = n(t, "x") - x;
                let dz = n(t, "z") - z;
                let d = m::hypot2(dx, dz);
                let mut sp = get_map(&ai["spot"], &t["id"]).and_then(Value::as_f64).unwrap_or(0.0);
                let mut vis = false;
                let heavy = matches!(s(t, "kind"), "hovertank" | "mbt");
                if d < 260.0
                    * if heavy {
                        1.6
                    } else if t["kind"] == "air" {
                        2.0
                    } else {
                        1.0
                    }
                {
                    let off = ang_n(m::atan2(-dx, -dz) - n(&ai, "lookYaw")).abs();
                    if (off < 2.4 / 2.0 || d < 30.0 || nd(t, "firing", 99.0) < 1.5)
                        && !(pinned && self.rng.next_f64() < 0.6)
                    {
                        vis = world.los([x, ey, z], [n(t, "x"), n(t, "y") + n(t, "h") * 0.85, n(t, "z")])
                            || world.los([x, ey, z], [n(t, "x"), n(t, "y") + n(t, "h") * 0.45, n(t, "z")]);
                    }
                }
                if vis {
                    let mv = m::hypot2(nd(t, "vx", 0.0), nd(t, "vz", 0.0));
                    let rate =
                        (0.5 + 1.2 * m::min(1.0, mv / 2.0) + if nd(t, "firing", 99.0) < 2.0 { 2.5 } else { 0.0 })
                            * (1.0 - 0.6 * nd(t, "cover", 0.0))
                            * clamp(1.3 - d / 260.0, 0.15, 1.3)
                            * if heavy { 2.2 } else { 1.0 }
                            * if ai["stance"] == "prone" { 0.7 } else { 1.0 }
                            * (1.0 - 0.5 * m::min(1.0, n(&ai, "supp")));
                    sp = m::min(1.5, sp + rate * ldt);
                } else {
                    sp = m::max(0.0, sp - ldt * 0.4);
                }
                set_map(&mut ai["spot"], t["id"].clone(), json!(sp));
                if vis && sp >= 1.0 {
                    let fresh = get_map(&ai["own"], &t["id"]).is_none_or(|k| !truth(&k["seen"]));
                    let k = json!({"id":t["id"],"x":t["x"],"y":t["y"],"z":t["z"],"vx":nd(t,"vx",0.0),"vz":nd(t,"vz",0.0),"h":t["h"],"kind":t["kind"],"t":time,"conf":1,"seen":true,"firing":nd(t,"firing",99.0)});
                    set_map(&mut ai["own"], t["id"].clone(), k.clone());
                    if fresh {
                        if n(&ai, "contactT") < 0.0 {
                            ai["contactT"] = time.into();
                            ai["react"] = self.jit(0.6, 2.2).into();
                        }
                        let err = d * 0.05 + 3.0;
                        let an = self.rng.next_f64() * 6.283;
                        let at = time + self.jit(1.0, 2.6);
                        let mut report = k;
                        report["x"] = (n(t, "x") + m::cos(an) * err).into();
                        report["z"] = (n(t, "z") + m::sin(an) * err).into();
                        report["seen"] = false.into();
                        report["by"] = member["id"].clone();
                        push(&mut sq["reports"], json!({"at":at,"k":report}));
                    } else if self.rng.next_f64() < 0.08 {
                        let at = time + self.jit(1.0, 2.6);
                        let mut report = k;
                        report["seen"] = false.into();
                        report["by"] = member["id"].clone();
                        push(&mut sq["reports"], json!({"at":at,"k":report}));
                    }
                }
            }
            self.member_mut(mi)["ai"] = ai;
        }
        for ev in self.state["sounds"].as_array().unwrap().clone() {
            if ev["side"] == sq["side"] {
                continue;
            }
            for mi in members(sq) {
                let member = self.member(mi).clone();
                if !truth(&member["alive"]) {
                    continue;
                }
                let d = d2(n(&member, "x"), n(&member, "z"), n(&ev, "x"), n(&ev, "z"));
                if d > n(&ev, "loud") {
                    continue;
                }
                let mut ai = member["ai"].clone();
                if n(&ai, "contactT") < 0.0 && d < n(&ev, "loud") * 0.6 {
                    ai["contactT"] = time.into();
                    ai["react"] = self.jit(0.6, 2.2).into();
                }
                let id = ev.get("src").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| {
                    json!(format!(
                        "snd{},{}",
                        js_num_str(m::round(n(&ev, "x") / 15.0)),
                        js_num_str(m::round(n(&ev, "z") / 15.0))
                    ))
                });
                let old = get_map(&ai["own"], &id).cloned();
                if old.as_ref().is_some_and(|k| truth(&k["seen"]) && time - n(k, "t") < 2.0) {
                    get_map_mut(&mut ai["own"], &id).unwrap()["firing"] = 0.into();
                    self.member_mut(mi)["ai"] = ai;
                    continue;
                }
                let err = d * 0.2;
                let an = self.rng.next_f64() * 6.283;
                let kind = old
                    .as_ref()
                    .map(|o| s(o, "kind"))
                    .filter(|s| !s.is_empty())
                    .unwrap_or(if ev["kind"] == "blast" { "hovertank" } else { "strider" });
                let k = json!({"id":id,"x":n(&ev,"x")+m::cos(an)*err,"y":ev["y"],"z":n(&ev,"z")+m::sin(an)*err,"vx":0,"vz":0,"h":2,"kind":kind,"t":time,"conf":0.5,"seen":false,"heard":true,"firing":0});
                set_map(&mut ai["own"], id, k.clone());
                if self.rng.next_f64() < 0.3 {
                    let at = time + self.jit(1.0, 2.6);
                    push(&mut sq["reports"], json!({"at":at,"k":k}));
                }
                self.member_mut(mi)["ai"] = ai;
            }
        }
        let count = sq["reports"].as_array().unwrap().len();
        for i in (0..count).rev() {
            if n(&sq["reports"][i], "at") > time {
                continue;
            }
            let report = sq["reports"].as_array_mut().unwrap().remove(i);
            let k = &report["k"];
            if get_map(&sq["know"], &k["id"]).is_none_or(|old| n(old, "t") <= n(k, "t")) {
                set_map(&mut sq["know"], k["id"].clone(), k.clone());
            }
        }
        decay(&mut sq["know"], 40.0, time);
        for mi in members(sq) {
            decay(&mut self.member_mut(mi)["ai"]["own"], 30.0, time);
        }
        for t in targets {
            if !truth(&t["alive"]) {
                delete_map(&mut sq["know"], &t["id"]);
                for mi in members(sq) {
                    delete_map(&mut self.member_mut(mi)["ai"]["own"], &t["id"]);
                }
            }
        }
    }
    fn threat_of(k: &Value, x: f64, z: f64) -> f64 {
        nd(&constants()["THREAT"], s(k, "kind"), 1.0) * n(k, "conf")
            / (1.0 + d2(nd(k, "px", n(k, "x")), nd(k, "pz", n(k, "z")), x, z) / 120.0)
            * if nd(k, "firing", 99.0) < 3.0 { 1.5 } else { 1.0 }
    }
    fn think(&mut self, sq: &mut Value, world: &mut dyn World) {
        let ms = self.able(sq);
        if ms.is_empty() {
            self.set_state(sq, "dead", "");
            return;
        }
        sq["leaderNow"] = self.member(ms[0])["id"].clone();
        let cx = ms.iter().fold(0.0, |v, &mi| v + n(self.member(mi), "x")) / ms.len() as f64;
        let cz = ms.iter().fold(0.0, |v, &mi| v + n(self.member(mi), "z")) / ms.len() as f64;
        sq["cx"] = cx.into();
        sq["cz"] = cz.into();
        if n(sq, "confuse") > 0.0 {
            sq["note"] = "squad leader down".into();
            return;
        }
        let near: Vec<Value> = sq["know"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| &p[1])
            .filter(|k| n(k, "conf") > 0.25 && d2(n(k, "px"), n(k, "pz"), cx, cz) < 380.0)
            .cloned()
            .collect();
        let (mut own, mut theirs) = (0.0, 0.0);
        for &mi in &ms {
            let p = self.member(mi);
            own += n(&constants()["POWER"], s(p, "role"))
                * if n(p, "laws") > 0.0 { 1.25 } else { 1.0 }
                * (1.0 - 0.4 * m::min(1.0, n(&p["ai"], "supp")));
        }
        for k in &near {
            theirs += nd(&constants()["THREAT"], s(k, "kind"), 1.0)
                * if matches!(s(k, "kind"), "hovertank" | "mbt") {
                    if ms.iter().any(|&i| n(self.member(i), "laws") > 0.0) { 0.7 } else { 1.4 }
                } else {
                    1.0
                };
        }
        sq["ratio"] = if theirs != 0.0 { own / theirs } else { 99.0 }.into();
        let (mut tx, mut tz, mut tw) = (0.0, 0.0, 0.0);
        for k in &near {
            let w = Self::threat_of(k, cx, cz);
            tx += n(k, "px") * w;
            tz += n(k, "pz") * w;
            tw += w;
        }
        sq["threat"] = if tw != 0.0 { json!([tx / tw, tz / tw]) } else { Value::Null };
        let o = sq["order"].clone();
        let supp = ms.iter().fold(0.0, |v, &mi| v + n(&self.member(mi)["ai"], "supp")) / ms.len() as f64;
        sq["morale"] = clamp(n(sq, "morale") + 0.006 * 0.8 * if near.is_empty() { 1.0 } else { 0.3 }, 0.0, 1.0).into();
        if sq["state"] == "withdraw" {
            if near.is_empty() && n(sq, "stateT") > 15.0 {
                self.set_state(sq, "hold", "rallied");
                return;
            }
            if truth(&sq["rally"])
                && d2(cx, cz, a(&sq["rally"], 0), a(&sq["rally"], 1)) < 14.0
                && n(sq, "stateT") > 10.0
            {
                self.set_state(sq, if near.is_empty() { "hold" } else { "defend" }, "at the rally");
                sq["order"] = json!({"type":"defend","x":sq["rally"][0],"z":sq["rally"][1],"r":18});
            }
            return;
        }
        let lost = 1.0 - ms.len() as f64 / n(sq, "start");
        if !near.is_empty()
            && o["type"] != "defend"
            && (n(sq, "morale") < 0.25
                || (n(sq, "ratio") < 0.45 && lost > 0.3)
                || (lost > 0.55 && n(sq, "ratio") < 1.0))
        {
            let ax = if truth(&sq["threat"]) { cx - a(&sq["threat"], 0) } else { 0.0 };
            let az = if truth(&sq["threat"]) { cz - a(&sq["threat"], 1) } else { 1.0 };
            let al = nonzero(m::hypot2(ax, az));
            sq["rally"] =
                if truth(&o["rally"]) { o["rally"].clone() } else { json!([cx + ax / al * 90.0, cz + az / al * 90.0]) };
            for _ in 0..6 {
                if !world.is_water(a(&sq["rally"], 0), a(&sq["rally"], 1)) {
                    break;
                }
                sq["rally"][0] = ((a(&sq["rally"], 0) + cx) / 2.0).into();
                sq["rally"][1] = ((a(&sq["rally"], 1) + cz) / 2.0).into();
            }
            let note = format!(
                "breaking contact (morale {}, ratio {})",
                to_fixed(n(sq, "morale"), 2),
                to_fixed(n(sq, "ratio"), 2)
            );
            self.set_state(sq, "withdraw", &note);
            return;
        }
        if near.is_empty() {
            let goal = matches!(s(&o, "type"), "take" | "defend" | "hold").then(|| [nd(&o, "x", cx), nd(&o, "z", cz)]);
            let there = goal.is_some_and(|g| d2(cx, cz, g[0], g[1]) < m::max(14.0, nd(&o, "r", 20.0) * 0.6));
            self.set_state(
                sq,
                if there || matches!(s(&o, "type"), "defend" | "hold") { "defend" } else { "move" },
                if there { "on the objective" } else { "" },
            );
            return;
        }
        if matches!(s(&o, "type"), "defend" | "hold") {
            self.set_state(sq, "defend", "engaging");
            return;
        }
        if sq["state"] == "move" {
            self.set_state(sq, "contact", "contact");
            return;
        }
        if sq["state"] == "contact" && n(sq, "stateT") < self.jit(4.0, 7.0) {
            return;
        }
        let nearest = near.iter().fold(f64::INFINITY, |v, k| m::min(v, d2(n(k, "px"), n(k, "pz"), cx, cz)));
        let quiet = near.iter().all(|k| nd(k, "firing", 99.0) > 3.0);
        if n(sq, "ratio") > 2.2 && nearest < 70.0 && (quiet || supp < 0.25) && n(sq, "stateT") > 8.0 {
            if sq["state"] != "assault" {
                let note = format!("ratio {}", to_fixed(n(sq, "ratio"), 1));
                self.set_state(sq, "assault", &note);
            }
            return;
        }
        if supp > 0.7 && sq["state"] != "pinned" {
            self.set_state(sq, "pinned", "pinned down");
            return;
        }
        if sq["state"] == "pinned" {
            if supp < 0.35 && n(sq, "stateT") > 5.0 {
                self.set_state(sq, "fight", "back in it");
            }
            return;
        }
        if sq["state"] != "fight" {
            self.set_state(sq, "fight", "base of fire, manoeuvre");
            if truth(&sq["threat"]) {
                let tx = a(&sq["threat"], 0);
                let tz = a(&sq["threat"], 1);
                let ax = cx - tx;
                let az = cz - tz;
                let dd = nonzero(m::hypot2(ax, az));
                let b0 = m::atan2(az, ax);
                let r = clamp(dd * 0.7, 30.0, 120.0);
                let (mut best, mut bs) = (0.0, -1e9);
                for sd in [-1.0, 1.0] {
                    let fx = tx + m::cos(b0 + sd * 1.05) * r;
                    let fz = tz + m::sin(b0 + sd * 1.05) * r;
                    if world.is_water(fx, fz) {
                        continue;
                    }
                    let mut sc = self.rng.next_f64() * 1.5;
                    for i in 1..=4 {
                        let px = cx + (fx - cx) * i as f64 / 4.0;
                        let pz = cz + (fz - cz) * i as f64 / 4.0;
                        let y0 = world.height(tx, tz) + 1.8;
                        let y1 = world.height(px, pz) + 0.9;
                        if !world.los([tx, y0, tz], [px, y1, pz]) {
                            sc += 1.0;
                        }
                    }
                    sc += world.cover_points(fx, fz, 25.0).len() as f64 * 0.3;
                    if sc > bs {
                        bs = sc;
                        best = sd;
                    }
                }
                let sd = if best != 0.0 { best } else { 1.0 };
                sq["flankSide"] = sd.into();
                sq["flank"] = json!({"x":tx+m::cos(b0+sd*1.05)*r,"z":tz+m::sin(b0+sd*1.05)*r});
            }
            let base = 1.0 + (self.rng.next_f64() * 3.0).floor();
            sq["base"] = base.into();
            sq["man"] = (1.0 + (base % 3.0)).into();
            sq["phaseT"] = 0.into();
            sq["swapAt"] = self.jit(25.0, 40.0).into();
        }
        sq["phaseT"] = (n(sq, "phaseT") + 0.8).into();
        if n(sq, "phaseT") > n(sq, "swapAt") {
            let base = sq["base"].clone();
            sq["base"] = sq["man"].clone();
            sq["man"] = base;
            sq["phaseT"] = 0.into();
            sq["swapAt"] = self.jit(25.0, 45.0).into();
            sq["note"] = "teams swap".into();
        }
    }
    fn pick_target(sq: &Value, member: &Value, ai: &Value) -> Option<Value> {
        let (mut best, mut bs) = (None, 0.0);
        for (li, map) in [&ai["own"], &sq["know"]].into_iter().enumerate() {
            for pair in map.as_array().unwrap() {
                let k = &pair[1];
                if n(k, "conf") < 0.2 {
                    continue;
                }
                let d = d2(nd(k, "px", n(k, "x")), nd(k, "pz", n(k, "z")), n(member, "x"), n(member, "z"));
                if d > 460.0 {
                    continue;
                }
                let armour = matches!(s(k, "kind"), "hovertank" | "mbt");
                let mut score = nd(&constants()["THREAT"], s(k, "kind"), 1.0) * n(k, "conf") / (1.0 + d / 100.0)
                    * if nd(k, "firing", 99.0) < 3.0 { 1.8 } else { 1.0 }
                    * if truth(&k["seen"]) {
                        1.6
                    } else if li != 0 {
                        0.4
                    } else {
                        0.7
                    };
                if armour {
                    score *= if n(member, "laws") > 0.0 && d < 200.0 { 2.5 } else { 0.35 };
                }
                if k["kind"] == "air" {
                    score *= 0.4;
                }
                if score > bs {
                    bs = score;
                    best = Some(k.clone());
                }
            }
        }
        best
    }
    fn resolve_cover(value: &Value, world: &dyn World) -> Value {
        if let Some(id) = value["$cover"].as_u64() { world.cover_point(id as usize).clone() } else { value.clone() }
    }
    fn choose_cover(
        &mut self,
        member: &Value,
        ax: f64,
        az: f64,
        max_r: f64,
        thr: &Value,
        world: &mut dyn World,
    ) -> Value {
        if !truth(thr) {
            return Value::Null;
        }
        let tx = a(thr, 0);
        let tz = a(thr, 1);
        let ty = world.height(tx, tz) + 1.6;
        let (mut best, mut bs) = (Value::Null, -1e9);
        for id in world.cover_points(ax, az, max_r) {
            let cp = world.cover_point(id).clone();
            if truth(&cp["taken"]) && cp["taken"] != member["id"] && n(&cp, "takenT") > self.time() {
                continue;
            }
            let sc = world.cover_score(id, [tx, ty, tz], 0.9, 1.6);
            let score = if sc.hidden { 3.0 } else { 0.0 } + if sc.can_fire { 2.0 } else { 0.0 } + sc.facing
                - d2(n(&cp, "x"), n(&cp, "z"), n(member, "x"), n(member, "z")) / 12.0
                - d2(n(&cp, "x"), n(&cp, "z"), ax, az) / 14.0
                + self.rng.next_f64() * 1.2;
            if score > bs {
                bs = score;
                best = json!({"$cover":id});
            }
        }
        if !truth(&best) || bs < 2.5 {
            let (mut tb, mut ts) = (Value::Null, -1e9);
            for _ in 0..12 {
                let an = self.rng.next_f64() * 6.283;
                let r = 3.0 + self.rng.next_f64() * max_r * 0.8;
                let x = ax + m::cos(an) * r;
                let z = az + m::sin(an) * r;
                if world.is_water(x, z) {
                    continue;
                }
                let y = world.height(x, z);
                let hid = !world.los([tx, ty, tz], [x, y + 0.45, z]);
                let see = world.los([x, y + 0.9, z], [tx, ty, tz]);
                let score = if hid { 2.5 } else { 0.0 } + if see { 2.0 } else { 0.0 }
                    - d2(x, z, n(member, "x"), n(member, "z")) / 12.0
                    - d2(x, z, ax, az) / 14.0;
                if score > ts {
                    ts = score;
                    tb = json!({"x":x,"z":z,"y":y,"h":0.5,"nx":0,"nz":0,"terrain":true});
                }
            }
            if truth(&tb) && ts > bs {
                best = tb;
            }
        }
        if let Some(id) = best["$cover"].as_u64() {
            if truth(&world.cover_point(id as usize)["terrain"]) {
                return best;
            }
            let cp = world.cover_point_mut(id as usize);
            cp["taken"] = member["id"].clone();
            cp["takenT"] = (self.time() + 15.0).into();
        }
        best
    }
    fn ring_slot(&mut self, sq: &mut Value, ai: &Value, x: f64, z: f64, r: f64) -> [f64; 2] {
        let i = n(ai, "slot");
        let count = members(sq).len() as f64;
        if i == 0.0 {
            return [x + 2.0, z + 2.0];
        }
        if sq["ringA"].is_null() {
            sq["ringA"] = (self.rng.next_f64() * 6.283).into();
        }
        let angle = (i - 1.0) / m::max(1.0, count - 1.0) * PI * 2.0 + n(sq, "ringA");
        [x + m::cos(angle) * r, z + m::sin(angle) * r]
    }
    // Preserve JS !(frags > 0), including NaN/undefined; allowed by the workspace.
    fn act(&mut self, sq: &mut Value, mi: usize, dt: f64, world: &mut dyn World) {
        let member = self.member(mi).clone();
        let mut ai = member["ai"].clone();
        let previous_stance = s(&ai, "stance").to_owned();
        let time = self.time();
        ai["supp"] = m::max(0.0, n(&ai, "supp") - dt * 0.15).into();
        if !truth(&member["alive"]) || !truth(&member["able"]) {
            ai["move"] = Value::Null;
            ai["fire"] = Value::Null;
            ai["state"] = json!(if truth(&member["alive"]) { "wounded" } else { "dead" });
            ai["stance"] = "prone".into();
            self.member_mut(mi)["ai"] = ai;
            return;
        }
        let o = sq["order"].clone();
        let st = s(sq, "state").to_owned();
        let thr = sq["threat"].clone();
        let ms = self.able(sq);
        let index = ms.iter().position(|&m| m == mi).map(|i| i as f64).unwrap_or(-1.0);
        let lead = member["id"] == sq["leaderNow"];
        let x = n(&member, "x");
        let y = n(&member, "y");
        let z = n(&member, "z");
        let cx = nd(sq, "cx", x);
        let cz = nd(sq, "cz", z);
        for k in ["fire", "aim", "aimId"] {
            ai[k] = Value::Null;
        }
        ai.as_object_mut().unwrap().remove("face");
        let reacting = n(&ai, "contactT") >= 0.0 && time - n(&ai, "contactT") < n(&ai, "react");
        if truth(&ai["law"]) && (time > n(&ai["law"], "until") || n(&member, "laws") <= 0.0) {
            ai["law"] = Value::Null;
        }
        if truth(&ai["frag"]) && (time > n(&ai["frag"], "until") || !(n(&member, "frags") > 0.0)) {
            ai["frag"] = Value::Null;
        }
        let mut tgt = if reacting { None } else { Self::pick_target(sq, &member, &ai) };
        for kind in ["law", "frag"] {
            if truth(&ai[kind]) && !reacting {
                let id = &ai[kind]["id"];
                let k = get_map(&sq["know"], id).or_else(|| get_map(&ai["own"], id));
                if let Some(k) = k.filter(|k| n(k, "conf") > 0.2) {
                    tgt = Some(k.clone());
                } else {
                    ai[kind] = Value::Null;
                }
            }
        }
        if let Some(tgt) = &tgt {
            let tx = nd(tgt, "px", n(tgt, "x"));
            let tz = nd(tgt, "pz", n(tgt, "z"));
            let ty0 = if !tgt["y"].is_null() { n(tgt, "y") } else { world.height(tx, tz) };
            let d = d2(tx, tz, x, z);
            let hgt = if tgt["kind"] == "strider" {
                if matches!(s(&member, "role"), "mg" | "ar") {
                    0.32
                } else if d < 160.0 {
                    0.9
                } else {
                    0.6
                }
            } else {
                0.55
            };
            ai["aimId"] = tgt["id"].clone();
            let ht = if truth(&tgt["h"]) { n(tgt, "h") } else { 1.8 };
            let aim = [tx, ty0 + ht * hgt, tz];
            ai["aim"] = json!(aim);
            let ey = y + eye_h(&ai) - 0.05;
            let clear = world.los([x, ey, z], aim);
            let armour = matches!(s(tgt, "kind"), "hovertank" | "mbt");
            let mut wpn = match s(&member, "role") {
                "ar" => "auto",
                "mg" => "mg",
                _ => "rifle",
            };
            if !truth(&ai["law"])
                && n(&member, "laws") > 0.0
                && ((armour && d < 200.0)
                    || (tgt["kind"] == "strider"
                        && d < 140.0
                        && truth(&tgt["seen"])
                        && self.rng.next_f64() < 0.35 * dt)
                    || (tgt["kind"] == "aa" && d < 170.0))
            {
                ai["law"] = json!({"id":tgt["id"],"until":time+self.jit(5.0,8.0)});
            }
            if !truth(&ai["law"])
                && !truth(&ai["frag"])
                && n(&member, "frags") > 0.0
                && !armour
                && d > 10.0
                && d < 30.0
                && (!clear || n(tgt, "cover") > 0.3 || (tgt["kind"] == "strider" && d < 20.0))
                && self.rng.next_f64() < 0.3 * dt
                && !members(sq).iter().any(|&i| {
                    i != mi
                        && truth(&self.member(i)["alive"])
                        && d2(n(self.member(i), "x"), n(self.member(i), "z"), tx, tz) < 12.0
                })
            {
                ai["frag"] = json!({"id":tgt["id"],"until":time+6.0});
            }
            if truth(&ai["law"]) {
                wpn = "law";
            } else if truth(&ai["frag"]) {
                wpn = "frag";
            } else if member["role"] == "gren"
                && n(&member, "gl") > 0.0
                && d > 40.0
                && d < 330.0
                && (!clear || n(tgt, "cover") > 0.3 || tgt["kind"] == "strider" || self.rng.next_f64() < 0.3)
            {
                wpn = "gl";
            }
            if armour && wpn != "law" {
                wpn = "";
            }
            let mut ok = clear && (truth(&tgt["seen"]) || time - n(tgt, "t") < 2.0);
            if !ok
                && !wpn.is_empty()
                && wpn != "law"
                && matches!(st.as_str(), "fight" | "defend" | "contact")
                && d < 260.0
            {
                ok = world.raycast([x, ey, z], aim).is_none_or(|t| (1.0 - t) * d < 5.0);
            }
            if wpn == "gl" {
                ok = d > 40.0;
            }
            if wpn == "frag" {
                ok = true;
            }
            if n(&ai, "supp") > 1.0 && self.rng.next_f64() < 0.7 {
                ok = false;
            }
            if n(&ai, "rushT") > 0.0 {
                ok = false;
            }
            if ok && !wpn.is_empty() && d < n(&constants()["RANGE"], wpn) {
                ai["fire"] = wpn.into();
                ai["note"] = format!("{wpn} at {} {} m", s(tgt, "kind"), js_num_str(m::round(d))).into();
            }
            ai["face"] = m::atan2(-(tx - x), -(tz - z)).into();
        }
        let (mut dest, mut pace, mut stance) = (Value::Null, "walk", "stand");
        ai.as_object_mut().unwrap().remove("sector");
        match st.as_str() {
            "move" => {
                let gx = nd(&o, "x", cx);
                let gz = nd(&o, "z", cz);
                let hx = gx - cx;
                let hz = gz - cz;
                let hl = nonzero(m::hypot2(hx, hz));
                let fx = hx / hl;
                let fz = hz / hl;
                let team = n(&ai, "team");
                let row = if team == 0.0 {
                    1.0
                } else if team == 2.0 {
                    0.0
                } else {
                    2.0
                };
                let lat = if team == 0.0 {
                    0.0
                } else if team == 1.0 {
                    -1.0
                } else {
                    1.0
                };
                let k = (n(&ai, "slot") - 1.0) % 4.0;
                let side = if team == 0.0 {
                    0.0
                } else {
                    (if k % 2.0 != 0.0 { 1.0 } else { -1.0 }) * (1.0 + (k / 2.0).floor()) * 0.5
                };
                let ahead = m::min(14.0, hl);
                dest = json!([
                    cx + fx * ahead - fx * row * 9.0 - fz * (lat * 14.0 + side * 8.0),
                    cz + fz * ahead - fz * row * 9.0 + fx * (lat * 14.0 + side * 8.0)
                ]);
                if sq["formation"] == "column" {
                    let offset = (index - (ms.len() as f64 - 1.0) / 2.0) * 5.0;
                    dest = json!([cx + fx * (ahead - offset), cz + fz * (ahead - offset)]);
                } else if sq["formation"] == "line" {
                    let offset = (index - (ms.len() as f64 - 1.0) / 2.0) * 6.0;
                    dest = json!([cx + fx * ahead - fz * offset, cz + fz * ahead + fx * offset]);
                }
                if hl < 12.0 {
                    dest = json!(self.ring_slot(sq, &ai, gx, gz, 9.0));
                }
                pace = if hl > 60.0 { "run" } else { "walk" };
                stance = "stand";
                ai["state"] = "move".into();
            }
            "defend" | "hold" => {
                let ox = nd(&o, "x", cx);
                let oz = nd(&o, "z", cz);
                let rr = nd(&o, "r", 18.0);
                let slot = self.ring_slot(sq, &ai, ox, oz, m::min(rr * 0.7, 14.0));
                if truth(&thr) && (!truth(&ai["cover"]) || time - n(&ai, "coverT") > 20.0) {
                    ai["cover"] = self.choose_cover(&member, slot[0], slot[1], 10.0, &thr, world);
                    ai["coverT"] = time.into();
                }
                let cover = Self::resolve_cover(&ai["cover"], world);
                dest = if truth(&cover) && truth(&thr) { json!([cover["x"], cover["z"]]) } else { json!(slot) };
                ai["sector"] = m::atan2(-(slot[0] - ox), -(slot[1] - oz)).into();
                pace = if truth(&thr) { "run" } else { "walk" };
                stance = if truth(&thr) {
                    if truth(&cover) && !truth(&cover["terrain"]) && n(&cover, "h") > 1.2 { "crouch" } else { "prone" }
                } else {
                    "crouch"
                };
                if !truth(&thr) {
                    ai["face"] = ai["sector"].clone();
                }
                ai["state"] = json!(if truth(&thr) { "defend: engage" } else { "perimeter" });
            }
            "contact" | "pinned" => {
                if !reacting && (!truth(&ai["cover"]) || time - n(&ai, "coverT") > 25.0) {
                    let t = if truth(&thr) {
                        thr.clone()
                    } else {
                        json!([x - m::sin(n(&member, "yaw")) * 50.0, z - m::cos(n(&member, "yaw")) * 50.0])
                    };
                    ai["cover"] = self.choose_cover(&member, x, z, if st == "pinned" { 6.0 } else { 10.0 }, &t, world);
                    ai["coverT"] = time.into();
                }
                let cover = Self::resolve_cover(&ai["cover"], world);
                dest = if reacting {
                    Value::Null
                } else if truth(&cover) {
                    json!([cover["x"], cover["z"]])
                } else {
                    Value::Null
                };
                pace = "rush";
                stance =
                    if truth(&cover) && !truth(&cover["terrain"]) && n(&cover, "h") > 1.2 { "crouch" } else { "prone" };
                if reacting {
                    stance = previous_stance.as_str();
                }
                ai["state"] = json!(if st == "pinned" {
                    "pinned"
                } else if reacting {
                    "reacting"
                } else {
                    "take cover"
                });
            }
            "fight" => {
                let goal = if o["type"] == "take" {
                    json!([o["x"], o["z"]])
                } else if truth(&thr) {
                    thr.clone()
                } else {
                    json!([cx, cz])
                };
                let team = n(&ai, "team");
                let base = team == n(sq, "base") || (team == 0.0 && !lead);
                let manoeuvre = team == n(sq, "man") || (team == 0.0 && lead);
                if base || (!manoeuvre && team != 0.0) {
                    if !truth(&ai["cover"]) || time - n(&ai, "coverT") > 30.0 {
                        let anc = if base { [x, z] } else { [cx + (x - cx) * 0.5, cz + (z - cz) * 0.5] };
                        ai["cover"] = self.choose_cover(&member, anc[0], anc[1], 14.0, &thr, world);
                        ai["coverT"] = time.into();
                    }
                    let cover = Self::resolve_cover(&ai["cover"], world);
                    dest = if truth(&cover) { json!([cover["x"], cover["z"]]) } else { Value::Null };
                    pace = "rush";
                    stance = if truth(&cover) && !truth(&cover["terrain"]) && n(&cover, "h") > 1.2 {
                        "crouch"
                    } else {
                        "prone"
                    };
                    ai["state"] = json!(if base { "base of fire" } else { "reserve" });
                } else {
                    let f = if truth(&sq["flank"])
                        && d2(cx, cz, n(&sq["flank"], "x"), n(&sq["flank"], "z")) > 15.0
                        && n(sq, "phaseT") < 30.0
                    {
                        json!([sq["flank"]["x"], sq["flank"]["z"]])
                    } else {
                        goal
                    };
                    if n(&ai, "rushT") > 0.0 {
                        ai["rushT"] = (n(&ai, "rushT") - dt).into();
                        dest = ai["rushDest"].clone();
                        pace = "rush";
                        stance = "stand";
                        ai["state"] = "rush".into();
                        if !truth(&dest) || d2(a(&dest, 0), a(&dest, 1), x, z) < 1.2 || n(&ai, "rushT") <= 0.0 {
                            ai["rushT"] = 0.into();
                            ai["waitT"] = (self.jit(2.0, 6.0) * (1.0 + n(&ai, "supp"))).into();
                        }
                    } else {
                        ai["waitT"] = (n(&ai, "waitT") - dt).into();
                        let cover = Self::resolve_cover(&ai["cover"], world);
                        dest = if truth(&cover) { json!([cover["x"], cover["z"]]) } else { Value::Null };
                        pace = "run";
                        stance = if truth(&cover) && !truth(&cover["terrain"]) && n(&cover, "h") > 1.2 {
                            "crouch"
                        } else {
                            "prone"
                        };
                        ai["state"] = "manoeuvre: down".into();
                        if n(&ai, "waitT") <= 0.0 && n(&ai, "supp") < 0.6 {
                            let dx = a(&f, 0) - x;
                            let dz = a(&f, 1) - z;
                            let dl = nonzero(m::hypot2(dx, dz));
                            let step = m::min(self.jit(12.0, 25.0), m::max(0.0, dl - 8.0));
                            if step > 3.0 {
                                let ax = x + dx / dl * step;
                                let az = z + dz / dl * step;
                                ai["cover"] = self.choose_cover(&member, ax, az, 9.0, &thr, world);
                                ai["coverT"] = time.into();
                                let cover = Self::resolve_cover(&ai["cover"], world);
                                ai["rushDest"] = if truth(&cover) {
                                    json!([cover["x"], cover["z"]])
                                } else {
                                    json!([
                                        ax + (self.rng.next_f64() - 0.5) * 6.0,
                                        az + (self.rng.next_f64() - 0.5) * 6.0
                                    ])
                                };
                                ai["rushT"] = self.jit(3.0, 5.0).into();
                            } else {
                                ai["waitT"] = self.jit(3.0, 6.0).into();
                            }
                        }
                    }
                }
            }
            "assault" => {
                let k = tgt.clone().or_else(|| truth(&thr).then(|| json!({"px":thr[0],"pz":thr[1]})));
                dest = k
                    .map(|k| {
                        json!([
                            n(&k, "px") + ((n(&ai, "slot") % 5.0) - 2.0) * 4.0,
                            n(&k, "pz") + ((n(&ai, "slot") % 3.0) - 1.0) * 4.0
                        ])
                    })
                    .unwrap_or(Value::Null);
                pace = "walk";
                stance = "stand";
                ai["state"] = "assault".into();
            }
            "withdraw" => {
                let going = ((n(sq, "stateT") + n(&ai, "slot") * 0.7) / self.jit(6.0, 8.0)).floor() % 2.0
                    == n(&ai, "team") % 2.0;
                if going || !truth(&thr) {
                    dest = json!([
                        a(&sq["rally"], 0) + m::cos(n(&ai, "slot") * 1.9) * 6.0,
                        a(&sq["rally"], 1) + m::sin(n(&ai, "slot") * 1.9) * 6.0
                    ]);
                    pace = "run";
                    stance = "stand";
                    ai["state"] = "withdraw".into();
                    if ai["fire"] != "law" {
                        ai["fire"] = Value::Null;
                    }
                } else {
                    if !truth(&ai["cover"]) || time - n(&ai, "coverT") > 15.0 {
                        ai["cover"] = self.choose_cover(&member, x, z, 10.0, &thr, world);
                        ai["coverT"] = time.into();
                    }
                    let cover = Self::resolve_cover(&ai["cover"], world);
                    dest = if truth(&cover) { json!([cover["x"], cover["z"]]) } else { Value::Null };
                    pace = "rush";
                    stance = "prone";
                    ai["state"] = "cover the withdrawal".into();
                }
            }
            _ => {}
        }
        // Own the stance text before writing ai: it may have come from its previous stance field.
        let mut stance = stance.to_owned();
        if n(&ai, "supp") > 0.7 && n(&ai, "rushT") <= 0.0 && st != "withdraw" {
            stance = "prone".into();
            if !truth(&dest) || d2(a(&dest, 0), a(&dest, 1), x, z) > 6.0 {
                dest = Value::Null;
            }
            pace = "crawl";
            ai["state"] = "pinned".into();
        }
        if matches!(s(&ai, "fire"), "law" | "gl" | "frag") && stance == "prone" {
            stance = "crouch".into();
        }
        if ai["fire"] == "frag" {
            dest = Value::Null;
        }
        if truth(&dest) && d2(a(&dest, 0), a(&dest, 1), x, z) < 1.0 {
            dest = Value::Null;
        }
        if truth(&dest)
            && matches!(pace, "rush" | "run")
            && stance != "stand"
            && d2(a(&dest, 0), a(&dest, 1), x, z) > 2.5
        {
            stance = "stand".into();
        }
        if truth(&dest) && pace == "crawl" {
            stance = "prone".into();
        }
        ai["move"] = dest;
        ai["pace"] = pace.into();
        ai["stance"] = stance.into();
        if sq["firePolicy"] == "hold" {
            ai["fire"] = Value::Null;
            ai["law"] = false.into();
            ai["frag"] = false.into();
        }
        self.member_mut(mi)["ai"] = ai;
    }
    pub fn update(&mut self, dt: f64, targets: &[Value], world: &mut dyn World) {
        self.state["time"] = (self.time() + dt).into();
        let len = self.state["squads"].as_array().unwrap().len();
        for i in 0..len {
            let mut sq = self.state["squads"][i].take();
            sq["stateT"] = (n(&sq, "stateT") + dt).into();
            sq["confuse"] = m::max(0.0, n(&sq, "confuse") - dt).into();
            self.perceive(&mut sq, dt, targets, world);
            sq["thinkT"] = (n(&sq, "thinkT") - dt).into();
            if n(&sq, "thinkT") <= 0.0 {
                sq["thinkT"] = (0.8 * self.jit(0.8, 1.4)).into();
                self.think(&mut sq, world);
            }
            for mi in members(&sq) {
                self.act(&mut sq, mi, dt, world);
            }
            self.state["squads"][i] = sq;
        }
        self.state["sounds"] = json!([]);
    }
    pub fn steer_vel(&self, mi: MemberId, speed: f64, world: &mut dyn World) -> [f64; 2] {
        let member = self.member(mi);
        let ai = &member["ai"];
        if !truth(&ai["move"]) {
            return [0.0, 0.0];
        }
        let dx = a(&ai["move"], 0) - n(member, "x");
        let dz = a(&ai["move"], 1) - n(member, "z");
        let d = m::hypot2(dx, dz);
        if d < 0.5 {
            return [0.0, 0.0];
        }
        let [ux, uz] = world.steer(n(member, "x"), n(member, "z"), dx, dz, 0.45, 4.0, 0.0);
        let speed = speed * m::min(1.0, d / 1.5);
        [ux * speed, uz * speed]
    }
    pub fn load_snapshot(&mut self, state: Value, rng: u32) {
        self.state = state;
        self.rng = Mulberry32::new(rng);
    }
}
impl Default for MarineAi {
    fn default() -> Self {
        Self::new(1980)
    }
}
pub fn pace_speed(pace: &str) -> Option<f64> {
    constants()["SPEED"][pace].as_f64()
}

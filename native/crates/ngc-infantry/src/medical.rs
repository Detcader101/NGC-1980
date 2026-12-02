//! medical.js: game wound rules, physiology, treatments and buddy movement, engine-free.
//! Public JSON state follows the oracle fields; RNG cursor is explicit and independently restorable.
use crate::items;
use ngc_core::{
    jsmath as m,
    jsutil::{js_num_str, to_fixed_num},
    rng::Mulberry32,
};
use serde_json::{Value, json};
use std::{
    f64::consts::{LN_2, PI},
    sync::OnceLock,
};
pub const REGIONS: [&str; 7] = ["head", "thorax", "stomach", "armL", "armR", "legL", "legR"];
pub fn constants() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("medical.data.json")).unwrap())
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn nd(v: &Value, k: &str, d: f64) -> f64 {
    v[k].as_f64().unwrap_or(d)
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
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}
fn unit(v: f64) -> f64 {
    clamp(v, 0.0, 1.0)
}
fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn smooth(a: f64, b: f64, v: f64) -> f64 {
    let t = unit((v - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}
fn piece(x: f64, xs: &[f64], ys: &[f64]) -> f64 {
    if x <= xs[0] {
        return ys[0];
    }
    for i in 1..xs.len() {
        if x <= xs[i] {
            return lerp(ys[i - 1], ys[i], (x - xs[i - 1]) / (xs[i] - xs[i - 1]));
        }
    }
    ys[ys.len() - 1]
}
fn limb(r: &str) -> bool {
    matches!(r, "armL" | "armR" | "legL" | "legR")
}
fn arm(r: &str) -> bool {
    matches!(r, "armL" | "armR")
}
fn leg(r: &str) -> bool {
    matches!(r, "legL" | "legR")
}
fn def_of(it: &Value) -> &'static Value {
    let id = it.as_str().unwrap_or_else(|| text(&it["id"]));
    &items::catalogue()["ITEMS"][id]
}
fn push(v: &mut Value, x: Value) {
    v.as_array_mut().unwrap().push(x);
}
fn pick_weighted(keys: &[&str], obj: &Value, r: f64) -> String {
    let s = keys.iter().fold(0.0, |s, k| s + n(obj, k));
    let mut x = r * s;
    for k in keys {
        x -= n(obj, k);
        if x <= 0.0 {
            return (*k).into();
        }
    }
    keys[0].into()
}
pub fn shock_class(loss: f64) -> usize {
    if loss < 0.15 {
        1
    } else if loss < 0.30 {
        2
    } else if loss < 0.40 {
        3
    } else {
        4
    }
}
pub fn region_of_zone(zone: &str, side: &str) -> String {
    let r = text(&constants()["ZONES"][zone]["region"]);
    if r == "arm" || r == "leg" { format!("{r}{side}") } else { r.into() }
}
pub fn normalise_hit(h: &Value, rng: &mut Mulberry32) -> Value {
    let mut o = json!({"kind":if truth(&h["kind"]){h["kind"].clone()}else{json!("bullet")}});
    for (k, v) in h.as_object().unwrap() {
        o[k] = v.clone();
    }
    if o["part"] == "neck" {
        o["part"] = "head".into();
        o["zone"] = "neck".into();
    }
    if let Some(a) = o["dir"].as_array() {
        let (x, y, z) = (a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap());
        let yaw = n(&o, "victimYaw");
        let c = m::cos(yaw);
        let s = m::sin(yaw);
        o["dir"] = json!({"x":x*c-z*s,"y":y,"z":-x*s-z*c});
    }
    if !o["dmg"].is_null() && n(&o, "dmg") <= 3.0 && o["kind"] == "bullet" {
        o["dmgScale"] = o["dmg"].clone();
        o.as_object_mut().unwrap().remove("dmg");
    }
    let rd = &items::catalogue()["ROUNDS"][text(&o["round"])];
    if rd.is_null() && !o["dmgScale"].is_null() {
        o["dmg"] = (54.0 * n(&o, "dmgScale")).into();
    }
    if !rd.is_null() {
        let f = clamp(nd(&o, "velocity", n(rd, "v0")) / n(rd, "v0"), 0.0, 1.2);
        if o["dmg"].is_null() {
            o["dmg"] = (n(rd, "dmg") * (0.55 + 0.45 * f)).into();
        }
        if o["pen"].is_null() {
            o["pen"] = (n(rd, "pen") * (0.4 + 0.6 * f)).into();
        }
        if o["bleed"].is_null() {
            o["bleed"] = rd["bleed"].clone();
        }
    }
    for (k, d) in [("dmg", 20.0), ("pen", 10.0), ("bleed", 1.0)] {
        if o[k].is_null() {
            o[k] = d.into();
        }
    }
    let mut part = text(&o["part"]).to_owned();
    let mut zone = text(&o["zone"]).to_owned();
    if !zone.is_empty() && part.is_empty() {
        let r = text(&constants()["ZONES"][&zone]["region"]);
        part = if r == "arm" || r == "leg" {
            format!(
                "{r}{}",
                if truth(&o["side"]) {
                    text(&o["side"])
                } else if rng.next_f64() < 0.5 {
                    "L"
                } else {
                    "R"
                }
            )
        } else {
            r.into()
        };
    }
    if part.is_empty() {
        part = pick_weighted(
            &REGIONS,
            &json!({"head":0.12,"thorax":0.28,"stomach":0.2,"armL":0.08,"armR":0.08,"legL":0.12,"legR":0.12}),
            rng.next_f64(),
        );
    }
    if zone.is_empty()
        || (!constants()["ZONES"][&zone].is_null() && region_of_zone(&zone, &part[part.len() - 1..]) != part)
    {
        let keys: Vec<&str> =
            constants()["zone_order"][&part].as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
        zone = pick_weighted(&keys, &constants()["REGION"][&part]["zones"], rng.next_f64());
    }
    o["part"] = part.into();
    o["zone"] = zone.into();
    let d = if truth(&o["dir"]) { o["dir"].clone() } else { json!({"x":0,"y":0,"z":-1}) };
    let (ix, iy, iz) = (-n(&d, "x"), -n(&d, "y"), -n(&d, "z"));
    o["face"] = json!(if iy > 0.75 {
        "top"
    } else if ix.abs() > iz.abs() {
        "side"
    } else if iz >= 0.0 {
        "front"
    } else {
        "back"
    });
    o
}
pub fn pen_probability(pen: f64, cls: f64, dur: f64) -> f64 {
    let eff = cls * 10.0 * (0.6 + 0.4 * dur);
    1.0 / (1.0 + m::exp(-(pen - eff) / 4.0))
}
pub fn fragment_hits(preset: &str, dist: f64, rng: &mut Mulberry32, prone: bool, dir: Option<Value>) -> Vec<Value> {
    let p = &items::catalogue()["FRAGS"][preset];
    let area = if prone { 0.2 } else { 0.5 };
    let lambda = n(p, "count") * area / (4.0 * PI * m::pow(m::max(1.0, dist), 2.0));
    let (mut count, mut prod) = (0, 1.0);
    let l = m::exp(-lambda);
    loop {
        count += 1;
        prod *= rng.next_f64();
        if !(prod > l && count < 60) {
            break;
        }
    }
    count -= 1;
    let k = m::exp(-dist / n(p, "falloff"));
    let mut out = vec![];
    for _ in 0..count {
        let mut v = json!({"kind":"fragment","dmg":n(p,"dmg")*k*(0.5+rng.next_f64()),"pen":n(p,"pen")*k*(0.7+0.6*rng.next_f64()),"bleed":0.8,"source":p["name"],"rangeM":dist});
        if let Some(dir) = &dir {
            v["dir"] = dir.clone();
        }
        out.push(v);
    }
    out
}
pub fn drag_speed(mods: &Value, casualty_kg: f64, load_kg: f64) -> f64 {
    if mods.is_null() || mods["weaponUse"] == "none" || truth(&mods["unconscious"]) {
        return 0.0;
    }
    let k = clamp(1.25 - 0.004 * (casualty_kg - 75.0) - 0.006 * m::max(0.0, load_kg - 20.0), 0.3, 1.2);
    to_fixed_num(
        0.85 * k * if mods["weaponUse"] == "one" { 0.55 } else { 1.0 } * m::min(1.0, n(mods, "speedMul") + 0.2),
        2,
    )
}
pub fn carry_speed(mods: &Value, casualty_kg: f64, load_kg: f64) -> f64 {
    if mods.is_null() || !truth(&mods["sprint"]) || mods["weaponUse"] != "both" {
        return 0.0;
    }
    to_fixed_num(1.1 * clamp(1.3 - 0.005 * (casualty_kg + load_kg - 95.0), 0.4, 1.1) * n(mods, "speedMul"), 2)
}
#[derive(Clone, Debug)]
pub struct Medical {
    pub state: Value,
    pub rng: Mulberry32,
    pub item_updates: Vec<Value>,
    v0: f64,
}
impl Medical {
    pub fn new(opts: &Value, seed: u32) -> Self {
        let mass = nd(opts, "massKg", 75.0);
        let v0 = 70.0 * mass;
        let mut out = Self {
            state: json!({"massKg":mass,"V0":v0,"skill":opts["skill"].as_str().filter(|s|!s.is_empty()).unwrap_or("rifleman"),"name":opts["name"].as_str().filter(|s|!s.is_empty()).unwrap_or("MARINE"),"t":0,"regions":{},"bleeds":[],"nextId":1,"vol":v0,"rbc":v0*0.44,"cryst":0,"crystIn":0,"iv":null,"opioidDepot":[],"opioid":0,"tablets":[],"adrenaline":0,"concussion":0,"ko":0,"ptx":null,"spo2":98,"hypoxiaT":0,"apnoeaT":0,"waterDef":0,"kcalDef":0,"nanite":null,"naniteDoses":[],"conscious":1,"unconscious":false,"dead":false,"cause":null,"action":null,"log":[],"events":[],"exertion":0}),
            rng: Mulberry32::new(seed),
            item_updates: vec![],
            v0,
        };
        out.fresh_regions();
        out
    }
    fn fresh_regions(&mut self) {
        for r in REGIONS {
            let hp = &constants()["REGION"][r]["hp"];
            self.state["regions"][r] = json!({"hp":hp,"max":hp,"pain":0,"fracture":null,"splint":0,"sling":false,"tq":[],"lost":false,"dressings":0,"wounds":0});
        }
    }
    fn get(&self, k: &str) -> f64 {
        n(&self.state, k)
    }
    fn set(&mut self, k: &str, v: impl Into<Value>) {
        self.state[k] = v.into();
    }
    fn ev(&mut self, kind: &str, props: Value) {
        let mut e = json!({"type":kind,"t":self.state["t"]});
        for (k, v) in props.as_object().unwrap() {
            e[k] = v.clone();
        }
        push(&mut self.state["events"], e.clone());
        push(&mut self.state["log"], e);
        let log = self.state["log"].as_array_mut().unwrap();
        if log.len() > 200 {
            log.remove(0);
        }
    }
    pub fn loss_frac(&self) -> f64 {
        unit(1.0 - self.get("vol") / self.v0)
    }
    pub fn hct(&self) -> f64 {
        if self.get("vol") > 1.0 { self.get("rbc") / self.get("vol") } else { 0.0 }
    }
    pub fn cls(&self) -> usize {
        shock_class(self.loss_frac())
    }
    pub fn blacked(&self, r: &str) -> bool {
        n(&self.state["regions"][r], "hp") <= 0.0
    }
    pub fn opioid_sed(&self) -> f64 {
        unit((self.get("opioid") * if self.cls() >= 3 { 1.5 } else { 1.0 } - 26.0) / (50.0 - 26.0))
    }
    pub fn analgesia(&self) -> f64 {
        let o = self.get("opioid") / (self.get("opioid") + 9.0);
        let tb = self.state["tablets"].as_array().unwrap().iter().fold(0.0, |s, x| s + n(x, "a"));
        unit(1.0 - (1.0 - o) * (1.0 - m::min(0.3, tb)))
    }
    pub fn map(&self) -> f64 {
        let mut map =
            piece(self.loss_frac(), &[0.0, 0.15, 0.30, 0.40, 0.50, 0.60], &[93.0, 92.0, 86.0, 68.0, 46.0, 25.0]);
        map -= 8.0 * self.opioid_sed();
        let p = &self.state["ptx"];
        if !p.is_null() {
            map *= 1.0 - 0.55 * smooth(0.6, 1.0, n(p, "tension"));
        }
        m::max(10.0, map)
    }
    pub fn pain_raw(&self) -> f64 {
        REGIONS.iter().fold(0.0, |s, r| s + n(&self.state["regions"][r], "pain"))
    }
    pub fn pain(&self) -> f64 {
        self.pain_raw() * (1.0 - self.analgesia()) * (1.0 - 0.5 * self.get("adrenaline"))
    }
    fn tq_occlusion(&self, r: &str) -> f64 {
        let qs = self.state["regions"][r]["tq"].as_array().unwrap();
        if qs.is_empty() {
            return 0.0;
        }
        let mut open = 1.0;
        for q in qs {
            open *= 1.0 - unit(n(q, "occl") - n(q, "slip"));
        }
        1.0 - open
    }
    fn bleed_flow(&self, b: &Value, mr: f64) -> f64 {
        if truth(&b["stopped"]) {
            return 0.0;
        }
        let mut f = n(b, "rate") / 60.0 * mr * (1.0 - n(b, "clot")) * n(b, "ctrl");
        if b["ctl"] == "tq" {
            f *= 1.0 - self.tq_occlusion(text(&b["region"]));
        }
        m::max(0.0, f)
    }
    pub fn bleed_rate(&self) -> f64 {
        let mr = self.map() / 93.0;
        self.state["bleeds"].as_array().unwrap().iter().fold(0.0, |s, b| s + self.bleed_flow(b, mr)) * 60.0
    }
    pub fn vitals(&self) -> Value {
        let lf = self.loss_frac();
        let cls = shock_class(lf);
        let map = self.map();
        let xs = [0.0, 0.15, 0.30, 0.40, 0.50, 0.60];
        let sbp = m::round(
            piece(lf, &xs, &[122.0, 120.0, 112.0, 86.0, 62.0, 38.0]) * map
                / piece(lf, &xs, &[93.0, 92.0, 86.0, 68.0, 46.0, 25.0]),
        );
        let dbp = m::round(m::max(10.0, (3.0 * map - sbp) / 2.0));
        let mut hr = piece(lf, &[0.0, 0.15, 0.30, 0.40, 0.48, 0.5], &[72.0, 99.0, 120.0, 140.0, 155.0, 60.0])
            + 22.0 * self.get("adrenaline")
            + 0.15 * self.pain()
            + 55.0 * self.get("exertion") * if lf < 0.45 { 1.0 } else { 0.0 };
        let p = &self.state["ptx"];
        if !p.is_null() {
            hr += 25.0 * n(p, "tension");
        }
        let mut rr =
            piece(lf, &[0.0, 0.15, 0.30, 0.40, 0.5], &[15.0, 19.0, 28.0, 36.0, 40.0]) + 14.0 * self.get("exertion");
        if !p.is_null() {
            rr += 10.0 * n(p, "sev") + 14.0 * n(p, "tension");
        }
        rr *= 1.0 - 0.85 * self.opioid_sed();
        let mental = if self.state["dead"] == true {
            "DEAD"
        } else if self.state["unconscious"] == true {
            "UNCONSCIOUS"
        } else {
            ["SLIGHTLY ANXIOUS", "MILDLY ANXIOUS", "ANXIOUS, CONFUSED", "CONFUSED, LETHARGIC"][cls - 1]
        };
        if self.state["dead"] == true {
            return json!({"hr":0,"sbp":0,"dbp":0,"map":0,"rr":0,"spo2":0,"cls":cls,"mental":mental,"bloodMl":m::round(self.get("vol")),"lossPct":m::round(lf*100.0),"hct":self.hct(),"bleedMlMin":0,"pain":0,"temp":37});
        }
        json!({"hr":m::round(hr),"sbp":sbp,"dbp":dbp,"map":m::round(map),"rr":m::round(rr),"spo2":m::round(self.get("spo2")),"cls":cls,"mental":mental,"bloodMl":m::round(self.get("vol")),"lossPct":m::round(lf*100.0),"hct":to_fixed_num(self.hct(),2),"bleedMlMin":m::round(self.bleed_rate()),"pain":m::round(self.pain()),"opioidMg":to_fixed_num(self.get("opioid"),1),"conscious":to_fixed_num(self.get("conscious"),2)})
    }
    fn add_pain(&mut self, r: &str, v: f64) {
        self.state["regions"][r]["pain"] = m::min(100.0, n(&self.state["regions"][r], "pain") + v).into();
    }
    pub fn damage(&mut self, r: &str, mut hp: f64, o: &Value) {
        if self.state["dead"] == true || hp <= 0.0 {
            return;
        }
        self.add_pain(r, hp * 1.1);
        let old = n(&self.state["regions"][r], "hp");
        if old > 0.0 {
            let d = m::min(old, hp);
            self.state["regions"][r]["hp"] = (old - d).into();
            hp -= d;
            if old - d <= 0.0 {
                self.state["regions"][r]["hp"] = 0.into();
                self.ev("blacked", json!({"region":r}));
            }
            if hp <= 0.001 {
                self.check_vital(r, o);
                return;
            }
        }
        let def = &constants()["REGION"][r];
        let mul = nd(def, "spill", 1.0);
        let alive: Vec<_> =
            REGIONS.into_iter().filter(|&p| p != r && n(&self.state["regions"][p], "hp") > 0.0).collect();
        if def["vital"] == true {
            self.check_vital(r, o);
            return;
        }
        let tot = alive.iter().fold(0.0, |s, r| s + n(&self.state["regions"][r], "max"));
        for p in alive {
            let reg = &mut self.state["regions"][p];
            reg["hp"] = m::max(0.0, n(reg, "hp") - hp * mul * n(reg, "max") / tot).into();
            if n(reg, "hp") <= 0.0 {
                self.ev("blacked", json!({"region":p}));
            }
            self.check_vital(p, o);
        }
    }
    fn check_vital(&mut self, r: &str, o: &Value) {
        if constants()["REGION"][r]["vital"] == true && self.blacked(r) {
            self.die(if r == "head" { "KIA: HEAD WOUND" } else { "KIA: CHEST WOUND" }, o);
        }
    }
    fn die(&mut self, cause: &str, o: &Value) {
        if self.state["dead"] == true {
            return;
        }
        self.set("dead", true);
        self.set("unconscious", true);
        self.set("conscious", 0);
        self.set("cause", cause);
        self.set("action", Value::Null);
        let mut p = json!({"cause":cause});
        if let Some(source) = o.get("source") {
            p["by"] = source.clone();
        }
        self.ev("death", p);
    }
    pub fn add_bleed(&mut self, region: &str, zone: &str, kind: &str, rate: f64, ctl: &str, name: &str) {
        let b = json!({"id":self.state["nextId"],"region":region,"zone":zone,"type":kind,"rate":rate,"ctl":ctl,"name":name,"clot":0,"ctrl":1,"t":0,"dressed":false,"packed":false,"stopped":false});
        self.set("nextId", self.get("nextId") + 1.0);
        push(&mut self.state["bleeds"], b);
        self.ev("bleed", json!({"region":region,"zone":zone,"bleed":kind,"rate":rate,"name":name}));
    }
    fn add_fracture(&mut self, r: &str, name: &str) {
        if truth(&self.state["regions"][r]["fracture"]) {
            return;
        }
        let name = if name.is_empty() { "FRACTURE" } else { name };
        self.state["regions"][r]["fracture"] = name.into();
        self.state["regions"][r]["splint"] = 0.into();
        self.add_pain(r, 35.0);
        self.ev("fracture", json!({"region":r,"name":name}));
    }
    fn concuss(&mut self, s: f64) {
        self.set("concussion", m::min(1.0, self.get("concussion") + 0.6));
        self.set("ko", m::max(self.get("ko"), s));
    }
    pub fn hit(&mut self, input: &Value, armour: &mut [Value]) -> Value {
        let h = normalise_hit(input, &mut self.rng);
        let r = text(&h["part"]);
        let zone = text(&h["zone"]);
        let z = &constants()["ZONES"][zone];
        let mut res = json!({"region":r,"zone":zone,"face":h["face"],"dmg":to_fixed_num(n(&h,"dmg"),1),"pen":to_fixed_num(n(&h,"pen"),1),"layers":[],"penetrated":true,"hp":0,"bleed":null,"fracture":null,"ptx":null,"concussion":false,"source":if truth(&h["source"]){&h["source"]}else if truth(&h["round"]){&h["round"]}else{&h["kind"]}});
        if self.state["dead"] == true {
            res["dead"] = true.into();
            return res;
        }
        let (mut dmg, mut pen, mut blunt) = (n(&h, "dmg"), n(&h, "pen"), 0.0);
        for it in armour {
            let def = def_of(it);
            let a = &def["armour"];
            if a.is_null() {
                continue;
            }
            for l in a["layers"].as_array().unwrap() {
                let cov = n(&l["zones"], zone);
                if cov == 0.0 || l["faces"].as_array().is_some_and(|fs| !fs.contains(&h["face"])) {
                    continue;
                }
                if self.rng.next_f64() > cov {
                    push(&mut res["layers"], json!({"item":def["id"],"mat":l["mat"],"covered":false}));
                    continue;
                }
                let dur_max = if n(a, "durMax") != 0.0 { n(a, "durMax") } else { 1.0 };
                if it["dur"].is_null() && !it["uid"].is_null() {
                    it["dur"] = dur_max.into();
                }
                let dur = if !it["dur"].is_null() { unit(n(it, "dur") / dur_max) } else { 1.0 };
                let cls = n(&items::catalogue()["MATS"][text(&l["mat"])], "cls");
                let p = pen_probability(pen, cls, dur);
                let stopped = self.rng.next_f64() >= p;
                if !it["dur"].is_null() {
                    it["dur"] =
                        m::max(0.0, n(it, "dur") - dmg * if stopped { 0.12 } else { 0.05 } * (1.0 + pen / 40.0)).into();
                }
                push(
                    &mut res["layers"],
                    json!({"item":def["id"],"mat":l["mat"],"cls":cls,"covered":true,"pPen":to_fixed_num(p,3),"stopped":stopped}),
                );
                if stopped {
                    res["penetrated"] = false.into();
                    blunt = dmg * n(&items::catalogue()["ARMOUR_CLASS"][js_num_str(cls)], "blunt");
                    break;
                }
                dmg *= 0.85;
                pen *= 0.75;
            }
            if res["penetrated"] == false {
                break;
            }
        }
        self.set("adrenaline", m::min(1.0, self.get("adrenaline") + 0.45));
        if res["penetrated"] == false {
            res["hp"] = to_fixed_num(blunt, 1).into();
            res["blunt"] = res["hp"].clone();
            self.damage(r, blunt, &h);
            self.add_pain(r, blunt * 0.8);
            if zone == "chest" && self.rng.next_f64() < clamp((blunt - 6.0) / 30.0, 0.0, 0.5) {
                self.add_fracture("thorax", "RIBS");
                res["fracture"] = "RIBS".into();
            }
            if zone == "cranium" && self.rng.next_f64() < clamp((blunt - 4.0) / 12.0, 0.0, 0.7) {
                res["concussion"] = true.into();
                let s = 15.0 + self.rng.next_f64() * 30.0;
                self.concuss(s);
            }
            self.ev("hit", res.clone());
            return res;
        }
        let hp = dmg * n(z, "dmgMul") * (0.85 + 0.3 * self.rng.next_f64());
        res["hp"] = to_fixed_num(hp, 1).into();
        let exit = h["kind"] == "bullet" && dmg > 45.0 && self.rng.next_f64() < 0.6;
        res["exit"] = exit.into();
        self.state["regions"][r]["wounds"] = (n(&self.state["regions"][r], "wounds") + 1.0).into();
        let k = clamp(dmg / 45.0 * n(&h, "bleed"), 0.1, 1.6);
        if dmg > 2.0 {
            if self.rng.next_f64() < n(&z["artery"], "p") * k {
                let rate = n(&z["artery"], "rate") * (0.8 + 0.4 * self.rng.next_f64());
                self.add_bleed(r, zone, "arterial", rate, text(&z["artery"]["ctl"]), text(&z["artery"]["name"]));
                res["bleed"] = "arterial".into();
            } else if self.rng.next_f64() < clamp(n(z, "heavyP") * k, 0.0, 0.8) {
                let rate = n(z, "heavy") * (0.7 + 0.6 * self.rng.next_f64());
                let ctl = if z["heavyCtl"] == "internal" && self.rng.next_f64() < 0.4 {
                    "junctional"
                } else {
                    text(&z["heavyCtl"])
                };
                self.add_bleed(r, zone, "heavy", rate, ctl, "VENOUS");
                res["bleed"] = "heavy".into();
            } else if self.rng.next_f64() < 0.9 {
                let rate = n(z, "light") * (0.6 + 0.8 * self.rng.next_f64()) * (0.4 + 0.6 * m::min(1.0, k));
                let ctl = if z["heavyCtl"] == "internal" || z["heavyCtl"] == "junctional" {
                    "surface"
                } else {
                    text(&z["heavyCtl"])
                };
                self.add_bleed(r, zone, "light", rate, ctl, "WOUND");
                res["bleed"] = "light".into();
            }
            if exit && self.rng.next_f64() < 0.7 {
                self.add_bleed(
                    r,
                    zone,
                    "light",
                    n(z, "light") * 0.8,
                    if z["heavyCtl"] == "tq" { "tq" } else { "surface" },
                    "EXIT WOUND",
                );
            }
        }
        if n(z, "bone") != 0.0 && self.rng.next_f64() < unit(n(z, "bone") * m::min(1.6, dmg / 50.0)) {
            self.add_fracture(r, text(&z["boneName"]));
            res["fracture"] = z["boneName"].clone();
        }
        if n(z, "ptx") != 0.0 && dmg > 8.0 && self.rng.next_f64() < n(z, "ptx") * m::min(1.0, dmg / 30.0) {
            let open = exit || dmg > 60.0 || self.rng.next_f64() < 0.45;
            if self.state["ptx"].is_null() {
                self.set("ptx",json!({"open":open,"sev":if open{0.45}else{0.25},"sealed":false,"vented":false,"tension":0,"decompressed":0}));
            } else {
                let p = &mut self.state["ptx"];
                p["open"] = (truth(&p["open"]) || open).into();
                p["sealed"] = (truth(&p["sealed"]) && !open).into();
            }
            res["ptx"] = json!(if open { "OPEN" } else { "CLOSED" });
            self.ev("ptx", json!({"open":open}));
        }
        if zone == "cranium" && hp < n(&self.state["regions"]["head"], "hp") && self.rng.next_f64() < 0.6 {
            res["concussion"] = true.into();
            let s = 20.0 + self.rng.next_f64() * 60.0;
            self.concuss(s);
        }
        self.damage(r, hp, &h);
        self.ev("hit", res.clone());
        res
    }
    pub fn fall(&mut self, v: f64, plf: bool) -> Option<Value> {
        let e = m::max(0.0, v - if plf { 7.0 } else { 6.0 });
        if e <= 0.0 {
            return None;
        }
        let hp = e * e * 2.2;
        for r in ["legL", "legR"] {
            let d = hp * (0.7 + 0.6 * self.rng.next_f64());
            self.damage(r, d, &json!({}));
            if self.rng.next_f64() < unit(e / 6.0) {
                let name = if self.rng.next_f64() < 0.5 { "TIBIA" } else { "ANKLE" };
                self.add_fracture(r, name);
            }
        }
        if e > 8.0 {
            self.damage("stomach", hp * 0.5, &json!({}));
        }
        if e > 12.0 {
            self.damage("head", hp * 0.4, &json!({}));
        }
        self.ev("fall", json!({"v":v}));
        Some(json!({"hp":hp}))
    }
    fn worst_bleed(&self, r: &str, mut pred: impl FnMut(&Value) -> bool) -> Option<usize> {
        let mut rows: Vec<_> = self.state["bleeds"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .filter(|(_, b)| b["region"] == r && !truth(&b["stopped"]) && pred(b))
            .collect();
        rows.sort_by(|(_, a), (_, b)| {
            (n(b, "rate") * n(b, "ctrl") - n(a, "rate") * n(a, "ctrl")).partial_cmp(&0.0).unwrap()
        });
        rows.first().map(|(i, _)| *i)
    }
    fn default_by(&self) -> Value {
        json!({"self":true,"skill":self.state["skill"]})
    }
    pub fn treat_options(&self, item: &Value, region: Option<&str>, by: Option<&Value>) -> Value {
        let default = self.default_by();
        let by = by.unwrap_or(&default);
        let own = truth(&by["self"]);
        let mut region = region.map(str::to_owned);
        let r = region.as_deref().unwrap_or("");
        let reg = &self.state["regions"][r];
        let reject = |reason: &str| json!({"ok":false,"reason":reason});
        let qs = reg["tq"].as_array();
        if item == "removeTQ" {
            if qs.is_none_or(|q| q.is_empty()) {
                return reject("NO TOURNIQUET");
            }
            return json!({"ok":true,"action":"removeTQ","time":if own{8}else{5},"label":"REMOVE TOURNIQUET"});
        }
        if item == "tightenTQ" {
            let Some(q) = qs.and_then(|q| q.last()) else { return reject("NO TOURNIQUET") };
            if q["item"] == "tq_strap" {
                return reject("STRAP: ADD A SECOND");
            }
            if q["ok"] == true && n(q, "slip") < 0.02 {
                return reject("ALREADY TIGHT");
            }
            return json!({"ok":true,"action":"tightenTQ","time":if own{15}else{10},"label":"TIGHTEN TOURNIQUET"});
        }
        let def = def_of(item);
        let med = &def["med"];
        if med.is_null() {
            return reject("NOT A MEDICAL ITEM");
        }
        if self.state["dead"] == true {
            return reject("DEAD");
        }
        if own && self.state["unconscious"] == true {
            return reject("UNCONSCIOUS");
        }
        if med["who"] == "corpsman" && by["skill"] != "corpsman" {
            return reject("CORPSMAN ONLY");
        }
        if nd(item, "uses", nd(med, "uses", 1.0)) <= 0.0 {
            return reject("EMPTY");
        }
        if own
            && ["armL", "armR"].iter().filter(|r| self.blacked(r) || truth(&self.state["regions"][r]["lost"])).count()
                >= 2
        {
            return reject("NO WORKING HANDS");
        }
        let mut action = "";
        let mut label = String::new();
        let mut why = "";
        let has_region = !reg.is_null();
        match text(&med["kind"]) {
            "dressing" => {
                if !has_region {
                    why = "PICK A BODY PART";
                } else if r == "thorax" && self.state["ptx"]["open"] == true && self.state["ptx"]["sealed"] != true {
                    action = "seal";
                    label = "SEAL CHEST WOUND (WRAPPER)".into();
                } else if let Some(i) = self.worst_bleed(r, |b| !truth(&b["dressed"]) && b["ctl"] != "internal") {
                    action = "dress";
                    label = format!("DRESS {} BLEED", text(&self.state["bleeds"][i]["type"]).to_uppercase());
                } else {
                    why = if self.state["bleeds"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|b| b["region"] == r && !truth(&b["stopped"]))
                    {
                        "INTERNAL BLEEDING"
                    } else {
                        "NO OPEN WOUND"
                    };
                }
            }
            "tourniquet" | "cravat" => {
                if !has_region {
                    why = "PICK A LIMB";
                } else if med["kind"] == "cravat" && !limb(r) {
                    why = "LIMBS ONLY";
                } else if med["kind"] == "cravat"
                    && self.worst_bleed(r, |b| b["ctl"] == "tq" && b["type"] != "light").is_none()
                {
                    if truth(&reg["fracture"]) && !truth(&reg["splint"]) && !truth(&reg["sling"]) && arm(r) {
                        action = "sling";
                        label = "SLING AND SWATHE".into();
                    } else {
                        why = if truth(&reg["fracture"]) { "NEEDS A SPLINT" } else { "NO LIMB BLEED" };
                    }
                } else if !limb(r) {
                    why = "LIMBS ONLY";
                } else if truth(&reg["lost"]) {
                    why = "LIMB LOST";
                } else if qs.unwrap().len() >= if leg(r) { 2 } else { 1 } {
                    why = "ALREADY ON";
                } else {
                    action = "tq";
                    label = if med["kind"] == "cravat" {
                        "IMPROVISED TOURNIQUET"
                    } else if !qs.unwrap().is_empty() {
                        "SECOND TOURNIQUET, ABOVE"
                    } else {
                        "TOURNIQUET HIGH AND TIGHT"
                    }
                    .into();
                }
            }
            "hemostatic" => {
                if !has_region {
                    why = "PICK A BODY PART";
                } else if let Some(i) = self.worst_bleed(r, |b| {
                    !truth(&b["packed"]) && (b["ctl"] == "tq" || b["ctl"] == "junctional") && b["type"] != "light"
                }) {
                    action = "pack";
                    label = format!("PACK {}", text(&self.state["bleeds"][i]["name"]));
                } else {
                    why = if self.state["bleeds"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|b| b["region"] == r && !truth(&b["stopped"]) && b["ctl"] == "internal")
                    {
                        "INTERNAL: NEEDS SURGERY"
                    } else {
                        "NOTHING TO PACK"
                    };
                }
            }
            "splint" => {
                if !has_region || !limb(r) {
                    why = "LIMBS ONLY";
                } else if !truth(&reg["fracture"]) {
                    why = "NO FRACTURE";
                } else if n(reg, "splint") >= n(med, "quality") {
                    why = "ALREADY SPLINTED";
                } else {
                    action = "splint";
                    label = "SPLINT".into();
                }
            }
            "chestseal" => {
                if !truth(&self.state["ptx"]["open"])
                    || (truth(&self.state["ptx"]["sealed"]) && truth(&self.state["ptx"]["vented"]))
                {
                    why = "NO OPEN CHEST WOUND";
                } else {
                    action = "seal";
                    label = "VENTED CHEST SEAL".into();
                    region = Some("thorax".into());
                }
            }
            "decompress" => {
                if self.state["ptx"].is_null() {
                    why = "NO PNEUMOTHORAX";
                } else if own && by["skill"] != "corpsman" {
                    why = "CORPSMAN ONLY";
                } else {
                    action = "decompress";
                    label = "NEEDLE DECOMPRESSION".into();
                    region = Some("thorax".into());
                }
            }
            "woundcare" => {
                if !has_region {
                    why = "PICK A BODY PART";
                } else if truth(&reg["lost"]) {
                    why = "LIMB LOST";
                } else if n(reg, "hp") >= n(reg, "max") * n(med, "hpTo") {
                    why = "NOT NEEDED";
                } else if truth(&constants()["REGION"][r]["vital"]) && n(reg, "hp") <= 0.0 {
                    why = "TOO LATE";
                } else {
                    action = "woundcare";
                    label = "WOUND CARE".into();
                }
            }
            "opioid" => {
                action = "opioid";
                label = format!("{} MG {}", js_num_str(n(med, "mg")), text(&med["route"]).to_uppercase());
                region = None;
            }
            "tablet" => {
                action = "tablet";
                label = "TAKE TABLETS".into();
                region = None;
            }
            "iv" => {
                if !self.state["iv"].is_null() {
                    why = "IV ALREADY RUNNING";
                } else {
                    action = "iv";
                    label = format!("START IV {} ML", js_num_str(n(med, "ml")));
                    if !limb(r) {
                        region = Some("armL".into());
                    }
                }
            }
            "inhalant" => {
                if self.state["unconscious"] != true || self.get("ko") <= 0.0 {
                    why = if self.state["unconscious"] == true { "WON'T HELP (SHOCK)" } else { "NOT NEEDED" };
                } else {
                    action = "rouse";
                    label = "AMMONIA INHALANT".into();
                    region = None;
                }
            }
            "nanite" => {
                action = "nanite";
                label = "INJECT NANITES".into();
                region = None;
            }
            "drink" => {
                if self.state["unconscious"] == true {
                    why = "UNCONSCIOUS";
                } else if nd(item, "water", n(def, "water")) <= 0.0 {
                    why = "EMPTY";
                } else {
                    action = "drink";
                    label = "DRINK".into();
                    region = None;
                }
            }
            "eat" => {
                if self.state["unconscious"] == true {
                    why = "UNCONSCIOUS";
                } else {
                    action = "eat";
                    label = "EAT".into();
                    region = None;
                }
            }
            _ => why = "UNKNOWN",
        }
        if action.is_empty() {
            return reject(if why.is_empty() { "CAN'T" } else { why });
        }
        let r = region.as_deref().unwrap_or("");
        let time = &med["time"];
        let mut t = if truth(time) {
            let v = &time[if own { "self" } else { "buddy" }];
            if v.is_object() { n(v, if arm(r) { "arm" } else { "leg" }) } else { v.as_f64().unwrap() }
        } else {
            10.0
        };
        if own {
            if arm(r) && matches!(action, "tq" | "splint" | "sling") && med["kind"] != "tourniquet" {
                t *= 1.6;
            }
            if ["armL", "armR"].iter().any(|r| {
                self.blacked(r)
                    || (truth(&self.state["regions"][r]["fracture"]) && !truth(&self.state["regions"][r]["splint"]))
            }) {
                t *= 1.5;
            }
            if self.cls() >= 3 {
                t *= 1.3;
            }
        }
        if by["skill"] == "corpsman" && !own {
            t *= 0.8;
        } // by.has is supplied as a recorded boolean in engine-free callers.
        if action == "eat" && med["needs"] == "p38" && by["hasP38"] == false {
            t *= 2.0;
            label.push_str(" (BAYONET AS OPENER)");
        }
        json!({"ok":true,"action":action,"time":m::round(t*10.0)/10.0,"label":label,"region":region})
    }
    pub fn start_treatment(&mut self, request: &Value) -> Value {
        if !self.state["action"].is_null() {
            return json!({"ok":false,"reason":"BUSY"});
        }
        let item = &request["item"];
        let region = request["region"].as_str();
        let by = request.get("by").cloned().unwrap_or_else(|| self.default_by());
        let o = self.treat_options(item, region, Some(&by));
        if o["ok"] != true {
            return o;
        }
        let def = def_of(item);
        let mut stored_by = by.clone();
        stored_by.as_object_mut().unwrap().remove("hasP38"); // JS function-valued callback is omitted from serialized state.
        let mut a = json!({"item":if item.is_object(){item.clone()}else{Value::Null},"kind":o["action"],"region":if !o["region"].is_null(){o["region"].clone()}else{request["region"].clone()},"t":0,"T":o["time"],"label":o["label"],"by":stored_by});
        if item.is_string() && def.is_null() {
            a["def"] = Value::Null;
        } else if !def["id"].is_null() {
            a["def"] = def["id"].clone();
        }
        if !request.as_object().unwrap().contains_key("region") && o["region"].is_null() {
            a.as_object_mut().unwrap().remove("region");
        }
        self.set("action", a);
        let mut p = json!({"action":o["action"],"time":o["time"],"label":o["label"]});
        if let Some(r) = self.state["action"].get("region") {
            p["region"] = r.clone();
        }
        self.ev("treatStart", p);
        o
    }
    pub fn cancel_treatment(&mut self) {
        if !self.state["action"].is_null() {
            self.ev("treatCancel", json!({"action":self.state["action"]["kind"]}));
            self.set("action", Value::Null);
        }
    }
    fn consume(&mut self, it: &mut Value) {
        if !it.is_object() {
            return;
        }
        if n(it, "n") > 1.0 {
            it["n"] = (n(it, "n") - 1.0).into();
            return;
        }
        let def = def_of(it);
        it["uses"] = (nd(it, "uses", nd(&def["med"], "uses", 1.0)) - 1.0).into();
        if n(it, "uses") <= 0.0 {
            it["_gone"] = true.into();
            let mut p = json!({"item":def["id"]});
            if let Some(uid) = it.get("uid") {
                p["uid"] = uid.clone();
            }
            self.ev("consumed", p);
        }
    }
    fn apply_treatment(&mut self, mut a: Value) {
        let def = def_of(&a["def"]);
        let med = &def["med"];
        let r = text(&a["region"]).to_owned();
        let kind = text(&a["kind"]).to_owned();
        match kind.as_str() {
            "dress" => {
                let Some(i) = self.worst_bleed(&r, |b| !truth(&b["dressed"]) && b["ctl"] != "internal") else { return };
                let b = &mut self.state["bleeds"][i];
                b["dressed"] = true.into();
                if b["type"] == "light" {
                    b["stopped"] = true.into();
                } else {
                    b["ctrl"] =
                        (n(b, "ctrl") * n(med, if b["type"] == "heavy" { "heavyMul" } else { "arterialMul" })).into();
                }
                for o in self.state["bleeds"].as_array_mut().unwrap() {
                    if o["region"] == r && o["type"] == "light" && o["ctl"] != "internal" {
                        o["stopped"] = true.into();
                        o["dressed"] = true.into();
                    }
                }
                self.state["regions"][&r]["dressings"] = (n(&self.state["regions"][&r], "dressings") + 1.0).into();
                self.consume(&mut a["item"]);
            }
            "seal" => {
                self.state["ptx"]["sealed"] = true.into();
                self.state["ptx"]["vented"] = truth(&med["vented"]).into();
                self.state["regions"][&r]["dressings"] = (n(&self.state["regions"][&r], "dressings") + 1.0).into();
                self.consume(&mut a["item"]);
                for o in self.state["bleeds"].as_array_mut().unwrap() {
                    if o["region"] == "thorax" && o["type"] == "light" {
                        o["stopped"] = true.into();
                    }
                }
            }
            "tq" => {
                let q = &med["tq"];
                let l = text(&constants()["REGION"][&r]["limb"]);
                let ok =
                    self.rng.next_f64() < m::min(1.0, n(&q["p"], l) + if truth(&a["by"]["self"]) { 0.0 } else { 0.08 });
                let range = &q[if ok { "occl" } else { "fail" }];
                let occl = lerp(range[0].as_f64().unwrap(), range[1].as_f64().unwrap(), self.rng.next_f64());
                push(
                    &mut self.state["regions"][&r]["tq"],
                    json!({"item":def["id"],"occl":occl,"ok":ok,"slip":0,"slipPerMin":q["slipPerMin"],"pain":q["pain"],"t":0}),
                );
                self.add_pain(&r, n(q, "pain"));
                self.consume(&mut a["item"]);
                self.ev("tqApplied", json!({"region":r,"ok":ok}));
            }
            "removeTQ" => {
                self.state["regions"][&r]["tq"].as_array_mut().unwrap().pop();
                self.ev("tqOff", json!({"region":r}));
            }
            "tightenTQ" => {
                let Some(mut q) = self.state["regions"][&r]["tq"].as_array().unwrap().last().cloned() else { return };
                let d = &items::catalogue()["ITEMS"][text(&q["item"])]["med"]["tq"];
                let l = text(&constants()["REGION"][&r]["limb"]);
                q["slip"] = 0.into();
                if !truth(&q["ok"]) && self.rng.next_f64() < m::min(1.0, n(&d["p"], l) + 0.1) {
                    q["ok"] = true.into();
                    q["occl"] =
                        lerp(d["occl"][0].as_f64().unwrap(), d["occl"][1].as_f64().unwrap(), self.rng.next_f64())
                            .into();
                }
                let ok = q["ok"].clone();
                *self.state["regions"][&r]["tq"].as_array_mut().unwrap().last_mut().unwrap() = q;
                self.add_pain(&r, 10.0);
                self.ev("tqApplied", json!({"region":r,"ok":ok,"tightened":true}));
            }
            "sling" => {
                let reg = &mut self.state["regions"][&r];
                reg["sling"] = true.into();
                reg["splint"] = m::max(n(reg, "splint"), 0.4).into();
                self.consume(&mut a["item"]);
            }
            "pack" => {
                let Some(i) = self.worst_bleed(&r, |b| {
                    !truth(&b["packed"]) && (b["ctl"] == "tq" || b["ctl"] == "junctional") && b["type"] != "light"
                }) else {
                    return;
                };
                let b = &mut self.state["bleeds"][i];
                b["packed"] = true.into();
                if self.rng.next_f64() < n(med, if b["type"] == "arterial" { "arterial" } else { "heavy" }) {
                    b["stopped"] = true.into();
                } else {
                    b["ctrl"] = (n(b, "ctrl") * 0.3).into();
                }
                self.consume(&mut a["item"]);
            }
            "splint" => {
                let reg = &mut self.state["regions"][&r];
                reg["splint"] = m::max(n(reg, "splint"), n(med, "quality")).into();
                self.consume(&mut a["item"]);
            }
            "decompress" => {
                self.state["ptx"]["tension"] = 0.into();
                self.state["ptx"]["decompressed"] = (n(&self.state["ptx"], "decompressed") + 1.0).into();
                self.consume(&mut a["item"]);
            }
            "woundcare" => {
                let reg = &mut self.state["regions"][&r];
                reg["hp"] = m::max(n(reg, "hp"), m::round(n(reg, "max") * n(med, "hpTo"))).into();
                reg["pain"] = (n(reg, "pain") * 0.7).into();
                for b in self.state["bleeds"].as_array_mut().unwrap() {
                    if b["region"] == r && b["type"] == "light" {
                        b["stopped"] = true.into();
                    }
                }
                self.consume(&mut a["item"]);
                self.ev("healed", json!({"region":r,"hp":self.state["regions"][&r]["hp"]}));
            }
            "opioid" => {
                push(
                    &mut self.state["opioidDepot"],
                    json!({"mg":med["mg"],"tau":constants()["MED"]["OPIOID_ABS_S"][text(&med["route"])].as_f64().filter(|x|*x!=0.0).unwrap_or(120.0)}),
                );
                self.consume(&mut a["item"]);
            }
            "tablet" => {
                push(&mut self.state["tablets"], json!({"a":med["analgesia"],"left":n(med,"hours")*3600.0}));
                self.consume(&mut a["item"]);
            }
            "iv" => {
                self.set("iv", json!({"left":med["ml"],"rate":n(med,"mlPerMin")/60.0,"region":a["region"]}));
                self.consume(&mut a["item"]);
            }
            "rouse" => {
                self.set("ko", 0);
                self.set("concussion", self.get("concussion") * 0.5);
                self.consume(&mut a["item"]);
            }
            "nanite" => {
                let recent = self.state["naniteDoses"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|t| self.get("t") - t.as_f64().unwrap() < 600.0)
                    .count();
                let t = self.state["t"].clone();
                push(&mut self.state["naniteDoses"], t);
                self.set("nanite", json!({"left":med["seconds"],"T":med["seconds"]}));
                self.consume(&mut a["item"]);
                if recent > 0 {
                    self.set("ko", m::max(self.get("ko"), 60.0));
                    self.ev("naniteOverdose", json!({}));
                }
            }
            "drink" => {
                let have = n(&a["item"], "water");
                let ml = m::min(n(med, "sipMl"), have);
                if !a["item"].is_null() {
                    a["item"]["water"] = (have - ml).into();
                }
                self.set("waterDef", m::max(-500.0, self.get("waterDef") - ml));
            }
            "eat" => {
                self.set("kcalDef", m::max(-1500.0, self.get("kcalDef") - n(med, "kcal")));
                self.set("waterDef", self.get("waterDef") + -n(med, "waterMl"));
                self.consume(&mut a["item"]);
            }
            _ => {}
        }
        if a["item"].is_object() {
            self.item_updates.push(a["item"].clone());
        }
        let mut p = json!({"action":a["kind"]});
        for k in ["region", "def"] {
            if let Some(v) = a.get(k) {
                p[if k == "def" { "item" } else { k }] = v.clone();
            }
        }
        self.ev("treated", p);
    }
    pub fn update(&mut self, dt: f64, ctx: &Value) -> Value {
        self.set("events", json!([]));
        if dt <= 0.0 {
            return self.state["events"].clone();
        }
        self.set("t", self.get("t") + dt);
        if self.state["dead"] == true {
            return self.state["events"].clone();
        }
        self.set("exertion", if self.state["unconscious"] == true { 0.0 } else { unit(n(ctx, "exertion")) });
        let map = self.map();
        let mr = map / 93.0;
        let moving = truth(&ctx["moving"]);
        let mut lost = 0.0;
        for i in 0..self.state["bleeds"].as_array().unwrap().len() {
            if truth(&self.state["bleeds"][i]["stopped"]) {
                continue;
            }
            let t = n(&self.state["bleeds"][i], "t") + dt;
            self.state["bleeds"][i]["t"] = t.into();
            let f = self.bleed_flow(&self.state["bleeds"][i], mr) * dt;
            lost += f;
            let b = &mut self.state["bleeds"][i];
            let clot = n(b, "clot");
            if b["type"] == "light" {
                b["clot"] = (1.0 - (1.0 - clot) * m::exp(-dt / (240.0 * if moving { 1.6 } else { 1.0 }))).into();
            } else if b["type"] == "heavy" {
                b["clot"] = (1.0
                    - (1.0 - clot)
                        * m::exp(
                            -dt / (2400.0 * if truth(&b["dressed"]) { 0.35 } else { 1.0 }
                                / if mr < 0.75 { 2.0 } else { 1.0 }),
                        ))
                .into();
            } else if mr < 0.5 {
                b["clot"] = (1.0 - (1.0 - clot) * m::exp(-dt / 900.0)).into();
            }
            if n(b, "clot") > 0.98 && b["type"] != "arterial" {
                b["stopped"] = true.into();
                let p = json!({"region":b["region"],"bleed":b["type"]});
                self.ev("bleedStop", p);
            }
        }
        if lost > 0.0 {
            let h = self.hct();
            self.set("vol", self.get("vol") - lost);
            self.set("rbc", self.get("rbc") - lost * h);
        }
        if !self.state["iv"].is_null() {
            let ml = m::min(n(&self.state["iv"], "left"), n(&self.state["iv"], "rate") * dt);
            self.state["iv"]["left"] = (n(&self.state["iv"], "left") - ml).into();
            for k in ["vol", "cryst", "crystIn"] {
                self.set(k, self.get(k) + ml);
            }
            if n(&self.state["iv"], "left") <= 0.0 {
                self.set("iv", Value::Null);
                self.ev("ivDone", json!({}));
            }
        }
        if self.get("cryst") > self.get("crystIn") * (1.0 / 3.0) {
            let leak = (self.get("cryst") - self.get("crystIn") * (1.0 / 3.0)) * dt / 1800.0;
            self.set("cryst", self.get("cryst") - leak);
            self.set("vol", self.get("vol") - leak);
        }
        let deficit = self.v0 - self.get("vol");
        if deficit > 0.0 && self.get("waterDef") < 4000.0 {
            let ml = m::min(15.0 / 60.0, deficit * 0.25 / 3600.0) * dt;
            self.set("vol", self.get("vol") + ml);
            self.set("waterDef", self.get("waterDef") + ml);
        }
        if !self.state["nanite"].is_null() {
            let t = n(&self.state["nanite"], "T");
            let k = dt / t;
            self.state["nanite"]["left"] = (n(&self.state["nanite"], "left") - dt).into();
            let left = n(&self.state["nanite"], "left");
            for b in self.state["bleeds"].as_array_mut().unwrap() {
                b["ctrl"] = (n(b, "ctrl") * m::exp(-dt / 4.0)).into();
                if n(b, "ctrl") < 0.02 {
                    b["stopped"] = true.into();
                }
            }
            for r in REGIONS {
                if self.state["regions"][r]["lost"] == true && left < t * 0.3 {
                    self.state["regions"][r]["lost"] = false.into();
                    self.ev("regrown", json!({"region":r}));
                }
                let reg = &mut self.state["regions"][r];
                if !truth(&reg["lost"]) {
                    reg["hp"] = m::min(n(reg, "max"), n(reg, "hp") + n(reg, "max") * k * 1.2).into();
                }
                if truth(&reg["fracture"]) && left < t * 0.5 {
                    reg["fracture"] = Value::Null;
                    reg["splint"] = 0.into();
                }
                reg["pain"] = (n(reg, "pain") * m::exp(-dt / 10.0)).into();
            }
            let add = m::min(self.v0 - self.get("vol"), 1200.0 * k);
            if add > 0.0 {
                self.set("vol", self.get("vol") + add);
                self.set("rbc", self.get("rbc") + add * 0.44);
            }
            if !self.state["ptx"].is_null() && left < t * 0.5 {
                self.set("ptx", Value::Null);
            }
            if left <= 0.0 {
                self.set("nanite", Value::Null);
                self.ev("naniteDone", json!({}));
            }
        }
        let mut opioid = self.get("opioid");
        for d in self.state["opioidDepot"].as_array_mut().unwrap() {
            let a = n(d, "mg") * (1.0 - m::exp(-dt / n(d, "tau")));
            d["mg"] = (n(d, "mg") - a).into();
            opioid += a;
        }
        self.state["opioidDepot"].as_array_mut().unwrap().retain(|d| n(d, "mg") > 0.05);
        self.set("opioid", opioid * m::exp(-dt * LN_2 / 9000.0));
        for tb in self.state["tablets"].as_array_mut().unwrap() {
            tb["left"] = (n(tb, "left") - dt).into();
        }
        self.state["tablets"].as_array_mut().unwrap().retain(|tb| n(tb, "left") > 0.0);
        self.set("adrenaline", self.get("adrenaline") * m::exp(-dt / 180.0));
        self.set("concussion", self.get("concussion") * m::exp(-dt / 600.0));
        if self.get("ko") > 0.0 {
            self.set("ko", m::max(0.0, self.get("ko") - dt));
        }
        for r in REGIONS {
            let count = self.state["regions"][r]["tq"].as_array().unwrap().len();
            for i in 0..count {
                let reg = &mut self.state["regions"][r];
                let q = &mut reg["tq"][i];
                q["t"] = (n(q, "t") + dt).into();
                q["slip"] = m::min(
                    n(q, "occl"),
                    n(q, "slip") + n(q, "slipPerMin") * dt / 60.0 * if moving { 2.0 } else { 1.0 },
                )
                .into();
                let age = n(q, "t");
                if age > 7200.0 && !truth(&self.state["regions"][r]["lost"]) {
                    let reg = &mut self.state["regions"][r];
                    reg["hp"] = m::max(0.0, n(reg, "hp") - n(reg, "max") * dt / (21600.0 - 7200.0)).into();
                    if !truth(&reg["tq"][i]["warned"]) {
                        reg["tq"][i]["warned"] = true.into();
                        self.ev("tqIschaemia", json!({"region":r}));
                    }
                }
                if age > 21600.0 && !truth(&self.state["regions"][r]["lost"]) {
                    self.state["regions"][r]["lost"] = true.into();
                    self.state["regions"][r]["hp"] = 0.into();
                    self.ev("limbLost", json!({"region":r}));
                }
            }
            let reg = &mut self.state["regions"][r];
            let floor = (1.0 - n(reg, "hp") / n(reg, "max")) * 30.0
                + if truth(&reg["fracture"]) { 40.0 * (1.0 - 0.7 * n(reg, "splint")) } else { 0.0 }
                + reg["tq"].as_array().unwrap().iter().fold(0.0, |s, q| s + n(q, "pain"))
                + if truth(&reg["lost"]) { 10.0 } else { 0.0 };
            reg["pain"] =
                if n(reg, "pain") > floor { floor + (n(reg, "pain") - floor) * m::exp(-dt / 300.0) } else { floor }
                    .into();
            if truth(&reg["fracture"]) && !truth(&reg["splint"]) && moving && leg(r) {
                reg["pain"] = m::min(100.0, n(reg, "pain") + 4.0 * dt).into();
            }
        }
        let p = &mut self.state["ptx"];
        if !p.is_null() {
            if truth(&p["open"]) && !truth(&p["sealed"]) {
                p["sev"] = 0.45.into();
            } else if truth(&p["sealed"]) && truth(&p["vented"]) {
                p["sev"] = m::max(0.1, n(p, "sev") - dt / 600.0).into();
                p["tension"] = m::max(0.0, n(p, "tension") - dt / 120.0).into();
            } else {
                p["sev"] = if truth(&p["open"]) { 0.15 } else { 0.25 }.into();
                p["tension"] = m::min(
                    1.0,
                    n(p, "tension")
                        + dt / 60.0
                            * if truth(&p["decompressed"]) {
                                0.008
                            } else if truth(&p["open"]) {
                                0.05
                            } else {
                                0.04
                            },
                )
                .into();
            }
        }
        self.set("waterDef", self.get("waterDef") + lerp(400.0, 1400.0, self.get("exertion")) * dt / 3600.0);
        self.set(
            "kcalDef",
            self.get("kcalDef")
                + lerp(100.0, 500.0, self.get("exertion")) * dt / 3600.0
                    * if self.blacked("stomach") { 3.0 } else { 1.0 },
        );
        let sed = self.opioid_sed();
        let p = &self.state["ptx"];
        let spo2 = 98.0
            - if !p.is_null() { 10.0 * n(p, "sev") + 42.0 * n(p, "tension") } else { 0.0 }
            - 30.0 * smooth(0.6, 1.0, sed)
            - 10.0 * smooth(0.42, 0.5, self.loss_frac());
        self.set("spo2", self.get("spo2") + (spo2 - self.get("spo2")) * (1.0 - m::exp(-dt / 20.0)));
        let c = smooth(48.0, 68.0, map) * smooth(70.0, 88.0, self.get("spo2")) * (1.0 - 0.8 * smooth(0.5, 1.0, sed));
        self.set("conscious", if self.get("ko") > 0.0 { 0.0 } else { c });
        let was_out = self.state["unconscious"] == true;
        let out = self.get("ko") > 0.0 || self.get("conscious") < if was_out { 0.4 } else { 0.25 };
        self.set("unconscious", out);
        if out && !was_out {
            self.ev("unconscious",json!({"why":if self.get("ko")>0.0{"knocked out"}else if sed>0.6{"opioids"}else if self.get("spo2")<85.0{"hypoxia"}else{"shock"}}));
            if truth(&self.state["action"]["by"]["self"]) {
                self.cancel_treatment();
            }
        }
        if !out && was_out {
            self.ev("conscious", json!({}));
        }
        if self.loss_frac() >= 0.50 {
            self.die("DIED: BLOOD LOSS", &json!({}));
        }
        self.set(
            "hypoxiaT",
            if self.get("spo2") < 60.0 { self.get("hypoxiaT") + dt } else { m::max(0.0, self.get("hypoxiaT") - dt) },
        );
        if self.get("hypoxiaT") > 120.0 {
            self.die(
                if n(&self.state["ptx"], "tension") > 0.7 {
                    "DIED: TENSION PNEUMOTHORAX"
                } else if sed > 0.8 {
                    "DIED: MORPHINE OVERDOSE"
                } else {
                    "DIED: HYPOXIA"
                },
                &json!({}),
            );
        }
        if self.get("opioid") * if self.cls() >= 3 { 1.5 } else { 1.0 } > 50.0 * 1.15 {
            self.set("apnoeaT", self.get("apnoeaT") + dt);
            if self.get("apnoeaT") > 180.0 {
                self.die("DIED: MORPHINE OVERDOSE", &json!({}));
            }
        } else {
            self.set("apnoeaT", 0);
        }
        if !self.state["action"].is_null() && self.state["dead"] != true {
            self.state["action"]["t"] = (n(&self.state["action"], "t") + dt).into();
            if n(&self.state["action"], "t") >= n(&self.state["action"], "T") {
                let a = self.state["action"].take();
                self.apply_treatment(a);
            }
        }
        self.state["events"].clone()
    }
    pub fn mods(&self) -> Value {
        let lf = self.loss_frac();
        let cls = shock_class(lf);
        let pain = self.pain();
        let sed = self.opioid_sed();
        let mut o = json!({"dead":self.state["dead"],"unconscious":self.state["unconscious"],"conscious":self.state["conscious"],"cls":cls,"pain":m::round(pain),"bleeding":self.bleed_rate(),"bloodPct":m::round((1.0-lf)*100.0),"speedMul":1,"sprint":true,"jump":true,"crawlOnly":false,"limp":0,"aimSway":1,"tremor":0,"adsTimeMul":1,"reloadMul":1,"weaponUse":"both","staminaRegenMul":1,"staminaMaxMul":1,"staminaDrainMul":1,"vision":{"tunnel":0,"grey":0,"blur":0,"blackout":0,"tint":null},"hearing":1,"breathing":0,"heartRate":0,"nanite":!self.state["nanite"].is_null()});
        if self.state["dead"] == true || self.state["unconscious"] == true {
            o["speedMul"] = 0.into();
            o["sprint"] = false.into();
            o["jump"] = false.into();
            o["weaponUse"] = "none".into();
            o["vision"]["blackout"] = 1.into();
            return o;
        }
        let regs = &self.state["regions"];
        let mut legs_out = 0;
        for r in ["legL", "legR"] {
            let reg = &regs[r];
            let mut f = 1.0;
            if n(reg, "hp") <= 0.0 || truth(&reg["lost"]) {
                f = 0.6;
                legs_out += 1;
            } else if n(reg, "hp") < n(reg, "max") * 0.5 {
                f = 0.9;
            }
            if truth(&reg["fracture"]) {
                f = m::min(f, lerp(0.5, 0.85, n(reg, "splint")));
            }
            if !reg["tq"].as_array().unwrap().is_empty() {
                f *= 0.92;
            }
            o["speedMul"] = (n(&o, "speedMul") * f).into();
            o["limp"] = m::max(n(&o, "limp"), 1.0 - f).into();
            if truth(&reg["fracture"]) || n(reg, "hp") <= 0.0 || truth(&reg["lost"]) {
                o["sprint"] = false.into();
                o["jump"] = false.into();
            }
        }
        if legs_out == 2 {
            o["crawlOnly"] = true.into();
            o["speedMul"] = m::min(n(&o, "speedMul"), 0.25).into();
        }
        if truth(&regs["stomach"]["fracture"]) {
            o["speedMul"] = (n(&o, "speedMul") * 0.6).into();
            o["sprint"] = false.into();
            o["jump"] = false.into();
        }
        let mut arms_out = 0;
        for r in ["armL", "armR"] {
            let reg = &regs[r];
            let mut s = 0.0;
            if n(reg, "hp") <= 0.0 || truth(&reg["lost"]) {
                s = 1.0;
                arms_out += 1;
            } else if truth(&reg["fracture"]) {
                s = lerp(0.9, 0.3, n(reg, "splint"));
            } else if n(reg, "hp") < n(reg, "max") * 0.5 {
                s = 0.2;
            }
            if !reg["tq"].as_array().unwrap().is_empty() {
                s += 0.25;
            }
            o["aimSway"] = (n(&o, "aimSway") + s).into();
            o["reloadMul"] = (n(&o, "reloadMul") + s * 0.6).into();
            o["adsTimeMul"] = (n(&o, "adsTimeMul") + s * 0.4).into();
            if (truth(&reg["fracture"]) && !truth(&reg["splint"])) || n(reg, "hp") <= 0.0 || truth(&reg["lost"]) {
                o["tremor"] = (n(&o, "tremor") + 0.0015).into();
            }
        }
        o["weaponUse"] = json!(if arms_out >= 2 {
            "none"
        } else if arms_out == 1 || (truth(&regs["armL"]["fracture"]) && truth(&regs["armR"]["fracture"])) {
            "one"
        } else {
            "both"
        });
        let [sp, sw, tr, reg] =
            [[1.0, 0.0, 0.0, 1.0], [0.95, 0.2, 0.001, 0.8], [0.75, 0.6, 0.004, 0.5], [0.45, 1.2, 0.008, 0.2]][cls - 1];
        o["speedMul"] = (n(&o, "speedMul") * sp).into();
        o["aimSway"] = (n(&o, "aimSway") + sw).into();
        o["tremor"] = (n(&o, "tremor") + tr).into();
        o["staminaRegenMul"] = (n(&o, "staminaRegenMul") * reg).into();
        o["staminaMaxMul"] = (n(&o, "staminaMaxMul") * lerp(1.0, 0.4, smooth(0.15, 0.45, lf))).into();
        if cls >= 3 {
            o["sprint"] = false.into();
            o["jump"] = false.into();
        }
        o["aimSway"] = (n(&o, "aimSway") + pain / 120.0).into();
        o["tremor"] = (n(&o, "tremor") + 0.0025 * smooth(25.0, 90.0, pain) + 0.0025 * self.get("adrenaline")).into();
        if pain > 85.0 {
            o["sprint"] = false.into();
            o["speedMul"] = (n(&o, "speedMul") * 0.85).into();
        }
        o["staminaRegenMul"] = (n(&o, "staminaRegenMul") * (1.0 - 0.3 * smooth(30.0, 100.0, pain))).into();
        o["aimSway"] = (n(&o, "aimSway") + 0.6 * sed).into();
        o["speedMul"] = (n(&o, "speedMul") * (1.0 - 0.25 * sed)).into();
        o["reloadMul"] = (n(&o, "reloadMul") + 0.5 * sed).into();
        let p = &self.state["ptx"];
        if !p.is_null() {
            o["staminaRegenMul"] =
                (n(&o, "staminaRegenMul") * (1.0 - 0.5 * n(p, "sev") - 0.4 * n(p, "tension"))).into();
            o["staminaMaxMul"] = (n(&o, "staminaMaxMul") * (1.0 - 0.3 * n(p, "sev"))).into();
            if n(p, "tension") > 0.5 {
                o["sprint"] = false.into();
            }
        }
        if truth(&regs["thorax"]["fracture"]) {
            o["staminaRegenMul"] = (n(&o, "staminaRegenMul") * 0.75).into();
            o["aimSway"] = (n(&o, "aimSway") + 0.15).into();
        }
        if n(&regs["thorax"], "hp") <= n(&regs["thorax"], "max") * 0.4 {
            o["staminaMaxMul"] = (n(&o, "staminaMaxMul") * 0.8).into();
        }
        let dry = smooth(1500.0, 4500.0, self.get("waterDef"));
        let hungry = smooth(2500.0, 6000.0, self.get("kcalDef"));
        o["staminaRegenMul"] = (n(&o, "staminaRegenMul") * (1.0 - 0.4 * dry - 0.3 * hungry)).into();
        o["tremor"] = (n(&o, "tremor") + 0.0015 * dry).into();
        o["aimSway"] = (n(&o, "aimSway") + 0.3 * dry).into();
        if !self.state["nanite"].is_null() {
            o["tremor"] = (n(&o, "tremor") + 0.003).into();
            o["vision"]["tint"] = json!([0.3, 0.95, 1, 0.12]);
        }
        o["vision"]["tunnel"] =
            unit(smooth(0.27, 0.48, lf) * 0.85 + smooth(90.0, 70.0, self.get("spo2")) * 0.6 + 0.3 * sed).into();
        o["vision"]["grey"] = unit(smooth(0.22, 0.46, lf)).into();
        o["vision"]["blur"] = unit(0.5 * self.get("concussion") + 0.4 * sed + 0.3 * smooth(0.38, 0.48, lf)).into();
        o["vision"]["blackout"] = unit(1.0 - smooth(0.25, 0.8, self.get("conscious"))).into();
        o["hearing"] = (1.0 - 0.6 * self.get("concussion")).into();
        o["breathing"] = unit(
            self.get("exertion") * 0.6
                + (cls as f64 - 1.0) * 0.2
                + if !p.is_null() { 0.5 * n(p, "sev") + 0.5 * n(p, "tension") } else { 0.0 },
        )
        .into();
        o["heartRate"] = self.vitals()["hr"].clone();
        o["speedMul"] = unit(n(&o, "speedMul")).into();
        o
    }
    pub fn summary(&self) -> Value {
        let mr = self.map() / 93.0;
        let mut out = json!({});
        for r in REGIONS {
            let reg = &self.state["regions"][r];
            let bl: Vec<_> = self.state["bleeds"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|b| b["region"] == r && !truth(&b["stopped"]))
                .collect();
            let worst = bl.iter().fold(0, |w, b| {
                w.max(match text(&b["type"]) {
                    "light" => 1,
                    "heavy" => 2,
                    "arterial" => 3,
                    _ => 0,
                })
            });
            let tq: Vec<_> = reg["tq"]
                .as_array()
                .unwrap()
                .iter()
                .map(|q| json!({"item":q["item"],"t":q["t"],"ok":q["ok"],"occl":unit(n(q,"occl")-n(q,"slip"))}))
                .collect();
            let bleeds:Vec<_>=bl.iter().map(|b|json!({"id":b["id"],"type":b["type"],"zone":b["zone"],"name":b["name"],"ctl":b["ctl"],"mlMin":m::round(self.bleed_flow(b,mr)*60.0),"dressed":b["dressed"],"packed":b["packed"]})).collect();
            out[r] = json!({"name":constants()["REGION"][r]["name"],"hp":reg["hp"],"max":reg["max"],"blacked":n(reg,"hp")<=0.0,"lost":reg["lost"],"fracture":reg["fracture"],"splint":reg["splint"],"sling":reg["sling"],"pain":m::round(n(reg,"pain")),"bleed":([Value::Null,json!("light"),json!("heavy"),json!("arterial")][worst]),"bleedMlMin":m::round(bl.iter().fold(0.0,|s,b|s+self.bleed_flow(b,mr))*60.0),"internal":bl.iter().any(|b|b["ctl"]=="internal"),"tq":tq,"dressed":bl.iter().any(|b|truth(&b["dressed"]))||n(reg,"dressings")>0.0,"wounds":reg["wounds"],"bleeds":bleeds});
        }
        out
    }
    fn region_urgency(&self, r: &str) -> f64 {
        let reg = &self.state["regions"][r];
        let mr = self.map() / 93.0;
        self.state["bleeds"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|b| b["region"] == r)
            .fold(0.0, |s, b| s + self.bleed_flow(b, mr))
            * 100.0
            + if truth(&reg["fracture"]) && !truth(&reg["splint"]) { 5.0 } else { 0.0 }
            + (1.0 - n(reg, "hp") / n(reg, "max"))
    }
    /// None represents either JS null or undefined; no target is actionable in either case.
    pub fn auto_target(&self, item: &Value, by: Option<&Value>) -> Option<String> {
        if def_of(item)["med"].is_null() {
            return None;
        }
        let mut order = REGIONS.to_vec();
        order.sort_by(|a, b| (self.region_urgency(b) - self.region_urgency(a)).partial_cmp(&0.0).unwrap());
        for r in std::iter::once(None).chain(order.into_iter().map(Some)) {
            let o = self.treat_options(item, r, by);
            if o["ok"] == true {
                return o["region"].as_str().or(r).map(str::to_owned);
            }
        }
        None
    }
    pub fn serialize(&self) -> Value {
        Value::Object(SAVE_KEYS.iter().map(|&k| (k.to_owned(), self.state[k].clone())).collect())
    }
    pub fn load(&mut self, o: &Value) {
        for k in SAVE_KEYS {
            if let Some(v) = o.get(k) {
                self.state[k] = v.clone();
            }
        }
        self.set("action", Value::Null);
    }
    /// Exact full-state replay, including pending action/events (unlike gameplay load which cancels treatment).
    pub fn load_snapshot(&mut self, state: Value, rng_state: u32) {
        self.state = state;
        self.rng = Mulberry32::new(rng_state);
        self.item_updates.clear();
    }
    pub fn restore(&mut self) {
        self.fresh_regions();
        for k in ["bleeds", "opioidDepot", "tablets", "naniteDoses"] {
            self.set(k, json!([]));
        }
        self.set("vol", self.v0);
        self.set("rbc", self.v0 * 0.44);
        for k in [
            "cryst",
            "crystIn",
            "opioid",
            "adrenaline",
            "concussion",
            "ko",
            "hypoxiaT",
            "apnoeaT",
            "waterDef",
            "kcalDef",
        ] {
            self.set(k, 0);
        }
        for k in ["iv", "ptx", "nanite", "cause", "action"] {
            self.set(k, Value::Null);
        }
        self.set("spo2", 98);
        self.set("conscious", 1);
        self.set("unconscious", false);
        self.set("dead", false);
        self.ev("restored", json!({}));
    }
    pub fn sync_inventory(&mut self, inv: &mut crate::inventory::Inventory) {
        for data in self.item_updates.drain(..) {
            if let Some(uid) = data.get("uid") {
                if let Some(it) = inv.items.iter_mut().find(|it| it.data["uid"] == *uid) {
                    for (k, v) in data.as_object().unwrap() {
                        it.data[k] = v.clone();
                    }
                }
            }
        }
    }
}
const SAVE_KEYS: [&str; 28] = [
    "t",
    "regions",
    "bleeds",
    "nextId",
    "vol",
    "rbc",
    "cryst",
    "crystIn",
    "iv",
    "opioidDepot",
    "opioid",
    "tablets",
    "adrenaline",
    "concussion",
    "ko",
    "ptx",
    "spo2",
    "hypoxiaT",
    "apnoeaT",
    "waterDef",
    "kcalDef",
    "nanite",
    "naniteDoses",
    "conscious",
    "unconscious",
    "dead",
    "cause",
    "skill",
];
pub const BUDDY_TREAT_RANGE_M: f64 = 1.5;
pub const BUDDY_DRAG_STAMINA_DRAIN_MUL: f64 = 2.2;
pub const BUDDY_CARRY_STAMINA_DRAIN_MUL: f64 = 3.5;
impl Medical {
    /// Share the caller's generator with weapons/care without drawing from a second stream.
    pub fn with_shared_rng<T>(&mut self, rng: &mut Mulberry32, call: impl FnOnce(&mut Self) -> T) -> T {
        std::mem::swap(&mut self.rng, rng);
        let result = call(self);
        std::mem::swap(&mut self.rng, rng);
        result
    }
    /// Refresh the pending JS item reference, step physiology/treatment, then publish item changes to its arena.
    pub fn update_with_inventory(&mut self, dt: f64, ctx: &Value, inv: &mut crate::inventory::Inventory) -> Value {
        if let Some(uid) = self.state["action"]["item"].get("uid") {
            if let Some(it) = inv.items.iter().position(|it| it.data["uid"] == *uid) {
                self.state["action"]["item"] = inv.snapshot(it);
            }
        }
        let events = self.update(dt, ctx);
        self.sync_inventory(inv);
        events
    }
    /// Armoured hit with the actual inventory instances' durability, preserving their stable handles.
    pub fn hit_with_inventory(
        &mut self,
        input: &Value,
        inv: &mut crate::inventory::Inventory,
        root: crate::inventory::ItemId,
    ) -> Value {
        let ids = inv.armour(root);
        let mut armour: Vec<_> = ids.iter().map(|&id| inv.snapshot(id)).collect();
        let result = self.hit(input, &mut armour);
        for (id, data) in ids.into_iter().zip(armour) {
            if let Some(dur) = data.get("dur") {
                inv.set(id, "dur", dur.clone());
            }
        }
        result
    }
}

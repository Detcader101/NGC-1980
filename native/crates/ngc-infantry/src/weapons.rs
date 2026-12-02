//! infantry/weapons.js. The inventory contract also supports invbridge's live magazine views.
use crate::ballistics::{self as b, MOA};
use ngc_core::{jsmath as m, jsutil::js_num_str, rng::Mulberry32};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, OnceLock};

pub fn data() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("weapons.data.json")).unwrap())
}
pub fn definition(key: &str) -> &'static Value {
    &data()["WEAPONS"][key]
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
        Value::Bool(x) => *x,
        Value::Number(x) => x.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(x) => !x.is_empty(),
        _ => true,
    }
}
fn num(v: &Value, k: &str, d: f64) -> f64 {
    v[k].as_f64().unwrap_or(d)
}
fn clamp(v: f64, a: f64, c: f64) -> f64 {
    m::min(c, m::max(a, v))
}

/// An explicit allocator carries weapons.js's module-level ITEM_ID across constructors and snapshot replay.
#[derive(Clone, Debug)]
pub struct ItemAllocator {
    pub next: u64,
}
impl Default for ItemAllocator {
    fn default() -> Self {
        Self { next: 1 }
    }
}
impl ItemAllocator {
    pub fn make_item(&mut self, fit: &str, rounds: Option<f64>, o: &Value) -> Value {
        let f = &data()["FITS"][fit];
        assert!(f.is_object(), "unknown fit {fit}");
        let id = if o["id"].is_null() {
            let id = self.next;
            self.next += 1;
            json!(id)
        } else {
            o["id"].clone()
        };
        let mut it = json!({"id":id,"kind":f["kind"],"fit":fit,"name":f["name"],"round":if truth(&o["round"]){o["round"].clone()}else{f["round"].clone()},"rounds":rounds.unwrap_or(n(f,"cap")),"cap":f["cap"],"tracerLast":n(o,"tracerLast")});
        if f.get("round").is_none() && !truth(&o["round"]) {
            it.as_object_mut().unwrap().remove("round");
        }
        if f["kind"] == "barrel" {
            it["temp"] = num(o, "temp", 21.0).into();
            it["wear"] = num(o, "wear", 0.0).into();
        }
        it
    }
}
pub fn item_mass(it: &Value) -> f64 {
    let f = &data()["FITS"][s(it, "fit")];
    if f.is_null() {
        return 0.0;
    }
    if f["kind"] == "barrel" {
        return n(f, "massEmpty");
    }
    n(f, "massEmpty") + n(it, "rounds") * (b::round(s(it, "round")).cart + n(f, "link"))
}
/// The JS inventory's object references remain identified by their ids. Live views override refresh/set_rounds.
pub trait AmmoInventory {
    fn find(&mut self, fit: &str, prefer: &str) -> Value;
    fn remove(&mut self, item: &Value) -> bool;
    fn add(&mut self, item: Value) -> bool;
    fn count(&mut self, fit: &str) -> f64;
    fn total_kg(&mut self) -> f64;
    fn step(&mut self, dt: f64);
    /// invbridge keeps the weapon object alive until its next reconciliation.
    fn weapon_removed(&mut self, _weapon: Weapon) {}
    fn refresh(&mut self, item: &Value) -> Value {
        item.clone()
    }
    fn set_rounds(&mut self, item: &mut Value, rounds: f64) {
        item["rounds"] = rounds.into();
    }
}
#[derive(Clone, Debug)]
pub struct SimpleInventory {
    pub items: Vec<Value>,
    pub extra_kg: f64,
    pub capacity: usize,
}
impl Default for SimpleInventory {
    fn default() -> Self {
        Self { items: vec![], extra_kg: 0.0, capacity: 40 }
    }
}
impl AmmoInventory for SimpleInventory {
    fn refresh(&mut self, item: &Value) -> Value {
        self.items.iter().find(|it| it["id"] == item["id"]).unwrap_or(item).clone()
    }
    fn find(&mut self, fit: &str, prefer: &str) -> Value {
        let mut best: Option<&Value> = None;
        for it in &self.items {
            if it["fit"] != fit || (it["kind"] != "barrel" && n(it, "rounds") <= 0.0 && prefer != "emptiest") {
                continue;
            }
            if best.is_none_or(|b| match prefer {
                "fullest" => n(it, "rounds") > n(b, "rounds"),
                "emptiest" => n(it, "rounds") < n(b, "rounds"),
                "coolest" => n(it, "temp") < n(b, "temp"),
                _ => false,
            }) {
                best = Some(it);
            }
        }
        best.cloned().unwrap_or(Value::Null)
    }
    fn remove(&mut self, item: &Value) -> bool {
        if let Some(k) = self.items.iter().position(|x| x["id"] == item["id"]) {
            self.items.remove(k);
            true
        } else {
            false
        }
    }
    fn add(&mut self, item: Value) -> bool {
        if self.items.len() >= self.capacity {
            false
        } else {
            self.items.push(item);
            true
        }
    }
    fn count(&mut self, fit: &str) -> f64 {
        self.items.iter().filter(|it| it["fit"] == fit).map(|it| n(it, "rounds")).sum()
    }
    fn total_kg(&mut self) -> f64 {
        self.items.iter().fold(self.extra_kg, |a, it| a + item_mass(it))
    }
    fn step(&mut self, dt: f64) {
        for it in &mut self.items {
            if it["kind"] == "barrel" {
                it["temp"] = (n(it, "temp")
                    + (21.0 - n(it, "temp")) * (1.0 - m::exp(-n(&data()["BARREL_K"], "M60") * 1.3 * dt)))
                .into();
            }
        }
    }
}
pub fn recoil_impulse(d: &Value, v: Option<f64>) -> f64 {
    let r = b::round(s(d, "round"));
    r.mass * v.unwrap_or(r.mv) + n(d, "charge") * n(d, "gasV")
}
pub fn free_recoil(d: &Value, mass: Option<f64>) -> Value {
    let j = recoil_impulse(d, None);
    let mass = mass.unwrap_or(n(d, "mass"));
    json!({"J":j,"v":j/mass,"E":j*j/(2.0*mass)})
}
pub fn sight_settings(d: &Value) -> Vec<String> {
    let s = &d["sight"];
    if let Some(a) = s["settings"].as_array() {
        return a.iter().map(|s| s["label"].as_str().unwrap().into()).collect();
    }
    let mut out = if s["kind"] == "leaf" { vec!["BATTLE".into()] } else { vec![] };
    let a = &s["ranges"];
    let mut r = a[0].as_f64().unwrap();
    while r <= a[1].as_f64().unwrap() {
        out.push(format!("{} m", js_num_str(r)));
        r += a[2].as_f64().unwrap();
    }
    out
}
pub fn sight_range(d: &Value, setting: usize) -> f64 {
    let s = &d["sight"];
    if s["settings"].is_array() {
        return n(&s["settings"][setting], "zero");
    }
    if s["kind"] == "leaf" && setting == 0 {
        return n(s, "battle");
    }
    s["ranges"][0].as_f64().unwrap()
        + (setting as f64 - if s["kind"] == "leaf" { 1.0 } else { 0.0 }) * s["ranges"][2].as_f64().unwrap()
}
// JS caches by weapon key/setting only, deliberately ignoring later atmosphere changes.
static SIGHT_CACHE: Mutex<Vec<(String, usize, f64)>> = Mutex::new(Vec::new());
/// The JS module's ordered SIGHT_CACHE entries, for isolated replay or a complete host snapshot.
pub fn sight_cache_snapshot() -> Vec<(String, f64)> {
    SIGHT_CACHE.lock().unwrap().iter().map(|(key, setting, angle)| (format!("{key}:{setting}"), *angle)).collect()
}
pub fn restore_sight_cache(entries: &[(String, f64)]) {
    *SIGHT_CACHE.lock().unwrap() = entries
        .iter()
        .map(|(key, angle)| {
            let (weapon, setting) = key.rsplit_once(':').expect("sight cache key");
            (weapon.into(), setting.parse().expect("sight setting"), *angle)
        })
        .collect();
}
pub fn sight_angle(d: &Value, setting: usize, at: Option<&b::Atmosphere>) -> f64 {
    let key = s(d, "key");
    let mut cache = SIGHT_CACHE.lock().unwrap();
    if let Some(x) = cache.iter().find(|(k, i, _)| k == key && *i == setting) {
        return x.2;
    }
    let sight = &d["sight"];
    let r = b::round(s(d, "round"));
    let a = match s(sight, "kind") {
        "aperture" | "notch" | "leaf" => b::zero_angle(
            r,
            sight_range(d, setting),
            &b::TrajectoryOptions {
                sight_height: n(sight, "height"),
                atmos: at.cloned().unwrap_or_else(b::std_atmos),
                ..Default::default()
            },
        ),
        "quadrant" | "law" => b::elevation_for(
            r,
            sight_range(d, setting),
            &b::RangeOptions { atmos: at.cloned().unwrap_or_else(b::std_atmos), ..Default::default() },
        )
        .unwrap_or(0.0),
        _ => 0.0,
    };
    cache.push((key.into(), setting, a));
    a
}
#[derive(Clone, Debug)]
pub struct Weapon {
    /// Opaque identity of the current/last source W.act object. A successful start replaces it.
    /// Snapshot hosts restoring live actions must retain/share the same Arc for the same action.
    pub action_identity: Arc<()>,
    pub state: Value,
    pub rng: Mulberry32,
    pub gl: Option<Box<Weapon>>,
    /// The original bench mutates def.malfBase. A per-weapon override avoids cross-test global mutation.
    pub malf_base: Option<f64>,
    /// Inventory weapon identity when attached by invbridge (not a JS enumerable property).
    pub binding: Option<crate::inventory::ItemId>,
}
impl Weapon {
    pub fn new(key: &str, o: &Value, alloc: &mut ItemAllocator, inv: &mut dyn AmmoInventory) -> Self {
        let d = definition(key);
        assert!(d.is_object(), "unknown weapon {key}");
        let modes = d["modes"].as_array().unwrap();
        let barrel = if key == "M60" {
            if truth(&o["barrel"]) { o["barrel"].clone() } else { alloc.make_item("M60-barrel", None, &json!({})) }
        } else {
            json!({"temp":21,"wear":0})
        };
        let mut w = Self {
            action_identity: Arc::new(()),
            state: json!({"key":key,"mode":if modes.len()>2 {1}else{modes.len()-1},"mag":o.get("mag").cloned().unwrap_or(Value::Null),"chamber":null,"bolt":"fwd","malf":null,"malfKnown":false,"barrel":barrel,"fouling":n(o,"fouling"),"roundsFired":0,"sight":n(o,"sight"),"zeroClicks":[0,0],"act":null,"trig":false,"cyc":0,"burst":0,"events":[],"dirt":0,"bipod":false,"law":if key=="M72A2"{json!("closed")}else{Value::Null},"lastInfo":null}),
            rng: b::rng_seeded(m::to_uint32(if truth(&o["seed"]) { n(o, "seed") } else { 7.0 })),
            gl: None,
            malf_base: None,
            binding: None,
        };
        if key == "M72A2" {
            w.live("M72");
        } else if truth(&w.state["mag"]) && o["chambered"] != false {
            w.refresh_mag(inv);
            if d["closedBolt"] == true && n(&w.state["mag"], "rounds") > 0.0 {
                w.mag_rounds(n(&w.state["mag"], "rounds") - 1.0, inv);
                let r = s(&w.state["mag"], "round").to_owned();
                w.live(&r);
            }
            if d["closedBolt"] != true && d["feed"] == "belt" {
                w.set("bolt", "cocked");
            }
        }
        if d["feed"] == "single" && o["loaded"] != false {
            w.live(s(d, "round"));
        }
        w.set(
            "magLoadedFull",
            truth(&w.state["mag"]) && n(&w.state["mag"], "cap") == 20.0 && n(&w.state["mag"], "rounds") >= 19.0,
        );
        w
    }
    fn get(&self, k: &str) -> f64 {
        n(&self.state, k)
    }
    fn set(&mut self, k: &str, v: impl Into<Value>) {
        self.state[k] = v.into();
    }
    pub fn def(&self) -> &'static Value {
        definition(s(&self.state, "key"))
    }
    fn ev(&mut self, name: &str, extra: Value) {
        let mut e = json!({"e":name,"w":self.state["key"]});
        if let Some(o) = extra.as_object() {
            for (k, v) in o {
                e[k] = v.clone();
            }
        }
        self.state["events"].as_array_mut().unwrap().push(e);
    }
    fn live(&mut self, r: &str) {
        self.set("chamber", json!({"round":r,"state":"live"}));
    }
    fn refresh_mag(&mut self, inv: &mut dyn AmmoInventory) {
        if truth(&self.state["mag"]) {
            self.state["mag"] = inv.refresh(&self.state["mag"]);
        }
    }
    fn mag_rounds(&mut self, n: f64, inv: &mut dyn AmmoInventory) {
        inv.set_rounds(&mut self.state["mag"], n);
        self.refresh_mag(inv);
    }
    pub fn mode_name(&self) -> &str {
        self.def()["modes"][self.get("mode") as usize].as_str().unwrap()
    }
    pub fn rounds(&self) -> f64 {
        n(&self.state["mag"], "rounds") + if self.state["chamber"]["state"] == "live" { 1.0 } else { 0.0 }
    }
    pub fn busy(&self) -> bool {
        truth(&self.state["act"])
    }
    pub fn mass(&self) -> f64 {
        let d = self.def();
        let mut mass = n(d, "mass")
            + if truth(&self.state["mag"]) { item_mass(&self.state["mag"]) } else { 0.0 }
            + if truth(&self.state["chamber"]) && self.state["chamber"]["state"] != "spent" {
                b::round(s(&self.state["chamber"], "round")).cart
            } else {
                0.0
            };
        if let Some(gl) = &self.gl {
            mass += gl.mass();
        }
        if d["key"] == "M72A2" && self.state["law"] == "spent" {
            mass = 0.0;
        }
        mass
    }
    pub fn snapshot(&self) -> Value {
        let mut o = self.state.clone();
        o["modeName"] = self.mode_name().into();
        o["rounds"] = self.rounds().into();
        o["busy"] = self.busy().into();
        o["mass"] = self.mass().into();
        if let Some(gl) = &self.gl {
            o["gl"] = gl.snapshot();
        }
        o
    }
    /// Refresh live item getters before the rifleman reads carried mass or a host reads ammunition.
    pub fn refresh_inventory(&mut self, inv: &mut dyn AmmoInventory) {
        fn refresh(v: &mut Value, inv: &mut dyn AmmoInventory) {
            if v.get("inst").and_then(|v| v.get("uid")).is_some() {
                *v = inv.refresh(v);
            } else if let Some(a) = v.as_array_mut() {
                for v in a {
                    refresh(v, inv);
                }
            } else if let Some(o) = v.as_object_mut() {
                for v in o.values_mut() {
                    refresh(v, inv);
                }
            }
        }
        refresh(&mut self.state, inv);
        if let Some(gl) = &mut self.gl {
            gl.refresh_inventory(inv);
        }
    }
    pub fn load_snapshot(&mut self, state: &Value) {
        self.state = state.clone();
        for k in ["modeName", "rounds", "busy", "mass", "gl"] {
            self.state.as_object_mut().unwrap().remove(k);
        }
        self.gl = state.get("gl").filter(|v| v.is_object()).map(|s| {
            let mut w = Self {
                action_identity: Arc::new(()),
                state: Value::Null,
                rng: self.rng.clone(),
                gl: None,
                malf_base: None,
                binding: None,
            };
            w.load_snapshot(s);
            Box::new(w)
        });
    }
    pub fn with_shared_rng<T>(&mut self, rng: &mut Mulberry32, f: impl FnOnce(&mut Self) -> T) -> T {
        std::mem::swap(&mut self.rng, rng);
        let out = f(self);
        std::mem::swap(&mut self.rng, rng);
        out
    }
    pub fn sight_elevation(&self, at: Option<&b::Atmosphere>) -> f64 {
        if self.def()["sight"]["kind"] == "law" {
            0.0
        } else {
            sight_angle(self.def(), self.get("sight") as usize, at)
                + self.state["zeroClicks"][0].as_f64().unwrap() * MOA
        }
    }
    pub fn sight_windage(&self) -> f64 {
        self.state["zeroClicks"][1].as_f64().unwrap() * MOA
    }
    pub fn law_lines(&self, at: Option<&b::Atmosphere>) -> Vec<[f64; 2]> {
        (0..sight_settings(self.def()).len())
            .map(|i| [sight_range(self.def(), i), sight_angle(self.def(), i, at)])
            .collect()
    }
    fn round_from_feed(&mut self, inv: &mut dyn AmmoInventory) -> Option<String> {
        self.refresh_mag(inv);
        let mag = &self.state["mag"];
        if !truth(mag) || n(mag, "rounds") <= 0.0 {
            return None;
        }
        let f = &data()["FITS"][s(mag, "fit")];
        let d = self.def();
        let mut r = s(mag, "round").to_owned();
        if truth(&f["tracerEvery"])
            && (n(mag, "cap") - n(mag, "rounds")) % n(f, "tracerEvery") == n(f, "tracerEvery") - 1.0
        {
            r = s(f, "tracer").into();
        } else if truth(&mag["tracerLast"]) && n(mag, "rounds") <= n(mag, "tracerLast") && truth(&d["tracerRound"]) {
            r = s(d, "tracerRound").into();
        }
        self.mag_rounds(n(mag, "rounds") - 1.0, inv);
        Some(r)
    }
    fn stoppage_chance(&self) -> f64 {
        let d = self.def();
        let b = &self.state["barrel"];
        let heat = if n(b, "temp") > 350.0 { 1.0 + (n(b, "temp") - 350.0) / 200.0 } else { 1.0 };
        let mag_f = if truth(&self.state["mag"])
            && d["feed"] == "mag"
            && n(&self.state["mag"], "cap") == 20.0
            && self.state["magLoadedFull"] == true
        {
            1.6
        } else {
            1.0
        };
        let foul = 1.0 + m::pow(self.get("fouling") / 1200.0, 2.0);
        self.malf_base.unwrap_or_else(|| n(d, "malfBase"))
            * foul
            * heat
            * mag_f
            * (1.0 + 4.0 * self.get("dirt"))
            * (1.0 + 2.0 * n(b, "wear"))
    }
    fn pick_malf(&mut self) -> String {
        let d = self.def();
        let mut r = self.rng.next_f64();
        let mut last = "";
        for k in data()["malfOrder"][s(d, "key")].as_array().unwrap() {
            last = k.as_str().unwrap();
            r -= n(&d["malfMix"], last);
            if r <= 0.0 {
                return last.into();
            }
        }
        last.into()
    }
    fn fire(&mut self, inv: &mut dyn AmmoInventory) -> bool {
        let d = self.def();
        let r = b::round(s(&self.state["chamber"], "round"));
        if self.state["chamber"]["state"] == "dud" || self.rng.next_f64() < n(d, "dud") {
            self.state["chamber"]["state"] = "dud".into();
            self.set("malf", if d["key"] == "M72A2" { "misfire" } else { "dud" });
            self.set("malfKnown", false);
            self.ev("click", Value::Null);
            return false;
        }
        let v = r.mv + b::gauss(&mut || self.rng.next_f64()) * r.mv_sd
            - m::max(0.0, n(&self.state["barrel"], "wear")) * 25.0;
        let heat_disp = 1.0 + m::max(0.0, n(&self.state["barrel"], "temp") - 200.0) / 300.0;
        let sd = n(d, "disp") * MOA * heat_disp;
        let j = r.mass * v + n(d, "charge") * n(d, "gasV");
        let dy = b::gauss(&mut || self.rng.next_f64()) * sd;
        let dx = b::gauss(&mut || self.rng.next_f64()) * sd;
        self.ev("shot",json!({"round":r.key,"v":v,"dy":dy,"dx":dx,"J":j,"rise":d["rise"],"riseYaw":d["riseYaw"],"tracer":r.tracer.is_some_and(|x|x!=0.0),"heat":self.state["barrel"]["temp"],"cookoff":truth(&self.state["_cook"])}));
        self.set("_cook", false);
        self.state["barrel"]["temp"] = (n(&self.state["barrel"], "temp") + n(d, "heatPerShot")).into();
        self.set("fouling", self.get("fouling") + 1.0);
        self.set("roundsFired", self.get("roundsFired") + 1.0);
        if n(&self.state["barrel"], "temp") > n(d, "heatFail") {
            self.state["barrel"]["wear"] = m::min(1.0, n(&self.state["barrel"], "wear") + 0.002).into();
        }
        self.state["chamber"]["state"] = "spent".into();
        if d["key"] == "M72A2" {
            self.set("law", "spent");
            self.set("chamber", Value::Null);
            self.ev("backblast", d["backblast"].clone());
            return true;
        }
        if d["feed"] == "single" {
            return true;
        }
        self.cycle(inv);
        true
    }
    fn cycle(&mut self, inv: &mut dyn AmmoInventory) {
        let d = self.def();
        let stop = self.rng.next_f64() < self.stoppage_chance();
        let kind = if stop { self.pick_malf() } else { String::new() };
        if matches!(kind.as_str(), "extract" | "stovepipe") {
            self.set("malf", kind.clone());
            self.set("malfKnown", false);
            self.ev("malf", json!({"kind":kind}));
            return;
        }
        if kind == "runaway" {
            self.set("malf", "runaway");
            self.ev("malf", json!({"kind":kind}));
        }
        self.ev("eject", json!({"round":self.state["chamber"]["round"]}));
        self.set("chamber", Value::Null);
        if matches!(kind.as_str(), "double" | "feed") {
            self.set("malf", kind.clone());
            self.set("malfKnown", false);
            if kind == "double" {
                self.round_from_feed(inv);
            }
            self.ev("malf", json!({"kind":kind}));
            return;
        }
        if let Some(r) = self.round_from_feed(inv) {
            self.live(&r);
            if kind == "oob" {
                self.set("bolt", "oob");
                self.set("malf", "oob");
                self.set("malfKnown", false);
                self.ev("malf", json!({"kind":kind}));
            }
            if kind == "fire" {
                self.state["chamber"]["state"] = "dud".into();
            }
            if d["closedBolt"] != true {
                self.set("chamber", Value::Null);
                self.mag_rounds(n(&self.state["mag"], "rounds") + 1.0, inv);
            }
        } else if d["holdOpen"] == true {
            self.set("bolt", "locked");
            self.ev("boltLock", Value::Null);
        } else if d["closedBolt"] != true {
            self.set("bolt", "fwd");
            self.ev("empty", Value::Null);
        }
    }
    fn ready(&self) -> bool {
        if self.busy() {
            return false;
        }
        if self.def()["key"] == "M72A2" {
            return self.state["law"] == "armed";
        }
        self.mode_name() != "safe"
    }
    fn pull(&mut self, inv: &mut dyn AmmoInventory) -> bool {
        let d = self.def();
        if d["key"] == "M72A2" {
            if truth(&self.state["chamber"]) {
                return self.fire(inv);
            }
            self.ev("click", Value::Null);
            return false;
        }
        if d["closedBolt"] != true {
            if self.state["bolt"] != "cocked" {
                if !truth(&self.state["_dead"]) {
                    self.ev("deadTrigger", Value::Null);
                }
                self.set("_dead", true);
                return false;
            }
            if truth(&self.state["malf"]) {
                self.ev("click", Value::Null);
                return false;
            }
            let Some(r) = self.round_from_feed(inv) else {
                self.set("bolt", "fwd");
                self.ev("click", Value::Null);
                self.ev("empty", Value::Null);
                return false;
            };
            self.live(&r);
            return self.fire(inv);
        }
        if self.state["bolt"] == "oob" || self.state["malf"] == "oob" {
            if !truth(&self.state["_dead"]) {
                self.ev("deadTrigger", Value::Null);
            }
            self.set("_dead", true);
            return false;
        }
        if self.state["bolt"] == "open" || self.state["bolt"] == "back" {
            return false;
        }
        if (truth(&self.state["malf"]) && self.state["malf"] != "dud")
            || !truth(&self.state["chamber"])
            || self.state["chamber"]["state"] == "spent"
        {
            if !truth(&self.state["_dead"]) {
                self.ev("click", Value::Null);
            }
            self.set("_dead", true);
            return false;
        }
        self.fire(inv)
    }
    /// Explicit source W.act replacement for presentation hosts/previews; never infer identity from its fields.
    pub fn replace_action(&mut self, action: Value) {
        self.action_identity = Arc::new(());
        self.state["act"] = action;
    }
    pub fn start(&mut self, name: &str, ctx: &Value, inv: &mut dyn AmmoInventory) -> bool {
        if self.busy() {
            return false;
        }
        let d = self.def();
        let a = &d["actions"][name];
        if a.is_null() {
            return false;
        }
        if (matches!(name, "speed" | "tactical") || (name == "reload" && d["feed"] != "none"))
            && !truth(&inv.find(s(d, "fit"), "fullest"))
        {
            self.ev("noAmmo", Value::Null);
            return false;
        }
        if name == "barrel" && !truth(&inv.find("M60-barrel", "coolest")) {
            self.ev("noBarrel", Value::Null);
            return false;
        }
        if (name == "extend" && self.state["law"] != "closed")
            || (matches!(name, "arm" | "collapse") && self.state["law"] != "extended")
            || (name == "checkMag" && !truth(&self.state["mag"]))
            || (name == "boltRelease" && self.state["bolt"] != "locked")
            || (name == "fa" && d["forwardAssist"] != true)
        {
            return false;
        }
        let mods = &ctx["mods"];
        let slow = 1.0 + 0.8 * n(mods, "armInjury") + 0.3 * n(mods, "pain") + n(mods, "slowHands");
        let mut keys = a["keys"].as_array().unwrap().clone();
        let mut dur = n(a, "dur");
        if matches!(name, "speed" | "tactical") {
            if self.state["bolt"] != "locked" {
                let last = keys.last().unwrap()[1].as_str().unwrap();
                if last.ends_with("Release") && last != "magRelease" {
                    keys.pop();
                    dur *= 0.88;
                }
                if !truth(&self.state["chamber"]) && d["closedBolt"] == true {
                    keys.extend([json!([0.93, "chargeBack"]), json!([0.98, "chargeFwd"])]);
                    dur *= 1.12;
                }
            }
            if !truth(&self.state["mag"]) {
                keys.retain(|k| !matches!(k[1].as_str().unwrap(), "magRelease" | "dropMag" | "stowMag"));
                dur *= 0.75;
            }
        }
        self.replace_action(json!({"name":name,"t":0,"dur":dur*slow,"keys":keys,"k":0,"data":ctx.get("data").filter(|v|v.is_object()).cloned().unwrap_or(json!({})),"ctx":ctx}));
        self.ev("action", json!({"name":name,"dur":self.state["act"]["dur"]}));
        true
    }
    pub fn cancel(&mut self) {
        if self.busy() {
            self.ev("cancel", json!({"name":self.state["act"]["name"]}));
            self.set("act", Value::Null);
        }
    }
    fn key(&mut self, name: &str, inv: &mut dyn AmmoInventory) {
        let d = self.def();
        match name {
            "magRelease" => {
                if truth(&self.state["mag"]) {
                    self.state["act"]["data"]["oldMag"] = self.state["mag"].take();
                    self.ev("magOut", Value::Null);
                }
            }
            "dropMag" => {
                if truth(&self.state["act"]["data"]["oldMag"]) {
                    self.ev("dropItem", json!({"item":self.state["act"]["data"]["oldMag"]}));
                    self.state["act"]["data"]["oldMag"] = Value::Null;
                }
            }
            "stowMag" => {
                if truth(&self.state["act"]["data"]["oldMag"]) {
                    let item = self.state["act"]["data"]["oldMag"].clone();
                    if !inv.add(item.clone()) {
                        self.ev("dropItem", json!({"item":item}));
                    } else {
                        self.ev("stow", Value::Null);
                    }
                    self.state["act"]["data"]["oldMag"] = Value::Null;
                }
            }
            "reach" => self.ev("reach", Value::Null),
            "draw" => {
                let item = inv.find(s(d, "fit"), "fullest");
                if truth(&item) && inv.remove(&item) {
                    self.state["act"]["data"]["newMag"] = item;
                    self.ev("draw", Value::Null);
                } else {
                    self.ev("noAmmo", Value::Null);
                }
            }
            "magIn" => {
                let item = if truth(&self.state["act"]["data"]["newMag"]) {
                    self.state["act"]["data"]["newMag"].clone()
                } else {
                    self.state["act"]["data"]["oldMag"].clone()
                };
                if truth(&item) {
                    self.set("mag", item.clone());
                    self.set("magLoadedFull", n(&item, "rounds") >= n(&item, "cap"));
                    self.state["act"]["data"]["newMag"] = Value::Null;
                    self.state["act"]["data"]["oldMag"] = Value::Null;
                    self.ev("magIn", Value::Null);
                }
            }
            "slap" => {
                if truth(&self.state["mag"]) {
                    self.set("magLoadedFull", false);
                    self.ev("slap", Value::Null);
                }
            }
            "boltRelease" | "slideRelease" => {
                if self.state["bolt"] == "locked" {
                    self.set("bolt", "fwd");
                    if let Some(r) = self.round_from_feed(inv) {
                        self.live(&r);
                    }
                    self.ev("boltRelease", Value::Null);
                }
            }
            "lockBolt" => {
                self.set("bolt", "locked");
                self.ev("chargeBack", Value::Null);
            }
            "chargeBack" => {
                self.ev("chargeBack", Value::Null);
                if self.state["malf"] == "extract" && self.rng.next_f64() < 0.85 {
                    self.state["act"]["data"]["stuck"] = true.into();
                    self.ev("stuck", Value::Null);
                    return;
                }
                if truth(&self.state["chamber"]) {
                    self.ev(
                        if self.state["chamber"]["state"] == "spent" { "eject" } else { "ejectLive" },
                        json!({"round":self.state["chamber"]["round"]}),
                    );
                    self.set("chamber", Value::Null);
                }
                if matches!(s(&self.state, "malf"), "stovepipe" | "dud" | "feed" | "oob" | "misfire")
                    || (self.state["malf"] == "extract" && !truth(&self.state["act"]["data"]["stuck"]))
                {
                    self.set("malf", Value::Null);
                }
                if d["closedBolt"] != true {
                    if self.state["malf"] != "double" && self.state["malf"] != "extract" {
                        self.set("bolt", "cocked");
                    }
                } else if self.state["bolt"] != "locked" {
                    self.set("bolt", "back");
                }
            }
            "chargeFwd" => {
                self.ev("chargeFwd", Value::Null);
                if d["closedBolt"] != true {
                    if self.state["malf"] == "runaway" {
                        self.set("malf", Value::Null);
                    }
                    return;
                }
                if truth(&self.state["act"]["data"]["stuck"]) {
                    self.set("malf", "double");
                    self.set("bolt", "fwd");
                    self.round_from_feed(inv);
                    self.ev("malf", json!({"kind":"double"}));
                    self.set("malfKnown", true);
                    return;
                }
                if self.state["bolt"] == "locked"
                    && !matches!(s(&self.state["act"], "name"), "remedialStuck" | "remedialDouble")
                {
                    return;
                }
                self.set("bolt", "fwd");
                if !truth(&self.state["chamber"]) && self.state["malf"] != "double" {
                    if let Some(r) = self.round_from_feed(inv) {
                        self.live(&r);
                    }
                }
                if self.rng.next_f64() < 0.03 + 0.1 * self.get("dirt") {
                    self.set("bolt", "oob");
                    self.set("malf", "oob");
                }
            }
            "pressCheck" => self.ev("chargeBack", json!({"partial":true})),
            "pressRelease" => {
                self.ev("chargeFwd", json!({"partial":true}));
                if d["forwardAssist"] == true && self.rng.next_f64() < 0.15 {
                    self.set("bolt", "oob");
                    self.set("malf", "oob");
                }
            }
            "fa" => {
                if self.state["bolt"] == "oob" {
                    self.set("bolt", "fwd");
                    if self.state["malf"] == "oob" {
                        self.set("malf", Value::Null);
                    }
                }
                self.ev("fa", Value::Null);
            }
            "observe" | "look" => {
                self.set("malfKnown", true);
                let mag =
                    if truth(&self.state["mag"]) { &self.state["mag"] } else { &self.state["act"]["data"]["oldMag"] };
                let info = json!({"chamber":if truth(&self.state["chamber"]){s(&self.state["chamber"],"state")}else{"empty"},"malf":self.state["malf"],"mag":if truth(mag){approx_count(mag)}else{"none"},"bolt":self.state["bolt"],"temp":m::round(n(&self.state["barrel"],"temp"))});
                self.set("lastInfo", info.clone());
                self.ev("info", info);
            }
            "rodIn" => self.ev("rod", Value::Null),
            "rodOut" => {
                if matches!(s(&self.state, "malf"), "extract" | "double") {
                    self.set("malf", Value::Null);
                    if truth(&self.state["chamber"]) {
                        self.set("chamber", Value::Null);
                    }
                    self.ev("cleared", Value::Null);
                }
            }
            "rack" => {
                if self.state["malf"] == "double" {
                    self.set("malf", Value::Null);
                    self.set("chamber", Value::Null);
                    self.ev("rack", Value::Null);
                }
            }
            "coverOpen" => {
                self.ev("coverOpen", Value::Null);
                self.state["act"]["data"]["cover"] = true.into();
            }
            "clearBelt" => {
                if truth(&self.state["mag"]) && self.state["act"]["name"] == "reload" {
                    let old = self.state["mag"].take();
                    if n(&old, "rounds") <= 0.0 || !inv.add(old.clone()) {
                        self.ev("dropItem", json!({"item":old}));
                    }
                }
                if matches!(s(&self.state, "malf"), "feed" | "double") {
                    self.set("malf", Value::Null);
                }
                self.ev("clearBelt", Value::Null);
            }
            "beltOn" => {
                let item = inv.find(s(d, "fit"), "fullest");
                if truth(&item) && inv.remove(&item) {
                    self.set("mag", item);
                    self.ev("beltOn", Value::Null);
                } else {
                    self.ev("noAmmo", Value::Null);
                }
            }
            "coverClose" | "barrelLatch" => self.ev(name, Value::Null),
            "barrelOut" => {
                self.state["act"]["data"]["oldBarrel"] = self.state["barrel"].take();
                self.ev("barrelOut", json!({"temp":self.state["act"]["data"]["oldBarrel"]["temp"]}));
            }
            "barrelIn" => {
                let nb = inv.find("M60-barrel", "coolest");
                let old = self.state["act"]["data"]["oldBarrel"].clone();
                if truth(&nb) && inv.remove(&nb) {
                    self.set("barrel", nb);
                    if !inv.add(old.clone()) {
                        self.ev("dropItem", json!({"item":old}));
                    }
                } else {
                    self.set("barrel", old);
                }
                self.ev("barrelIn", json!({"temp":self.state["barrel"]["temp"]}));
            }
            "twist" => {
                if self.state["malf"] == "runaway" {
                    self.set("malf", Value::Null);
                    self.set("bolt", "fwd");
                    let item = self.state["mag"].take();
                    if truth(&item) {
                        self.ev("dropItem", json!({"item":item}));
                    }
                    self.ev("beltBroken", Value::Null);
                }
            }
            "latch" => self.ev("latch", Value::Null),
            "open" => {
                self.set("bolt", "open");
                self.ev("open", Value::Null);
            }
            "ejectCase" => {
                if truth(&self.state["chamber"]) {
                    self.ev(
                        if self.state["chamber"]["state"] == "spent" { "eject" } else { "ejectLive" },
                        json!({"round":self.state["chamber"]["round"]}),
                    );
                    self.set("chamber", Value::Null);
                    if truth(&self.state["malf"]) {
                        self.set("malf", Value::Null);
                    }
                }
            }
            "insert" => {
                let item = inv.find(s(d, "fit"), "fullest");
                if truth(&item) && inv.remove(&item) {
                    self.live(s(&item, "round"));
                    self.ev("insert", Value::Null);
                } else {
                    self.ev("noAmmo", Value::Null);
                }
            }
            "close" => {
                self.set("bolt", "fwd");
                self.ev("close", Value::Null);
            }
            "pin" | "rearCover" | "sights" => self.ev(name, Value::Null),
            "extend" | "arm" | "safe" | "collapse" => {
                self.set(
                    "law",
                    match name {
                        "arm" => "armed",
                        "collapse" => "closed",
                        _ => "extended",
                    },
                );
                self.ev(name, Value::Null);
            }
            "squeeze" => {
                if self.state["malf"] == "misfire" && self.rng.next_f64() < 0.5 {
                    self.set("malf", Value::Null);
                    self.live("M72");
                    self.set("law", "armed");
                    self.fire(inv);
                } else {
                    self.ev("click", Value::Null);
                }
            }
            "turn" => self.ev("inspect", Value::Null),
            _ => {}
        }
    }
    pub fn step(&mut self, dt: f64, ctl: &Value, ctx: &Value, inv: &mut dyn AmmoInventory) -> Value {
        self.set("events", json!([]));
        let d = self.def();
        self.set("dirt", num(ctx, "dirt", self.get("dirt")));
        self.refresh_mag(inv);
        if truth(&self.state["barrel"]) {
            self.state["barrel"]["temp"] = (n(&self.state["barrel"], "temp")
                + (21.0 - n(&self.state["barrel"], "temp")) * (1.0 - m::exp(-n(d, "barrelK") * dt)))
            .into();
        }
        inv.step(dt);
        // JS action data still references an old barrel after it is put in the
        // inventory. Refresh that reference after the inventory's cooling step.
        for key in ["oldBarrel", "oldMag", "newMag"] {
            if truth(&self.state["act"]["data"][key]) {
                self.state["act"]["data"][key] = inv.refresh(&self.state["act"]["data"][key]);
            }
        }
        if self.state["chamber"]["state"] == "live"
            && d["closedBolt"] == true
            && n(&self.state["barrel"], "temp") > n(d, "cookoff")
            && self.state["bolt"] == "fwd"
            && self.rng.next_f64() < dt * (n(&self.state["barrel"], "temp") - n(d, "cookoff")) / 400.0
        {
            self.set("_cook", true);
            self.ev("cookoff", Value::Null);
            self.fire(inv);
        }
        if self.busy() {
            self.state["act"]["t"] = (n(&self.state["act"], "t") + dt).into();
            loop {
                let a = &self.state["act"];
                let k = n(a, "k") as usize;
                let keys = a["keys"].as_array().unwrap();
                if k >= keys.len() || n(a, "t") < keys[k][0].as_f64().unwrap() * n(a, "dur") {
                    break;
                }
                let key = keys[k][1].as_str().unwrap().to_owned();
                self.key(&key, inv);
                self.state["act"]["k"] = (k + 1).into();
            }
            if n(&self.state["act"], "t") >= n(&self.state["act"], "dur") {
                let name = self.state["act"]["name"].clone();
                self.set("act", Value::Null);
                self.ev("actionDone", json!({"name":name}));
            }
        }
        let t = truth(&ctl["trigger"]) && ctx["canFire"] != false;
        let runaway =
            self.state["malf"] == "runaway" && truth(&self.state["mag"]) && n(&self.state["mag"], "rounds") > 0.0;
        if !t {
            self.set("_dead", false);
            self.set("burst", 0);
        }
        if !t && !runaway {
            self.set("cyc", m::min(self.get("cyc"), 0.0));
        }
        if runaway {
            self.set("cyc", self.get("cyc") - dt);
            while self.get("cyc") <= 0.0 && truth(&self.state["mag"]) && n(&self.state["mag"], "rounds") > 0.0 {
                self.set("cyc", self.get("cyc") + 60.0 / n(d, "rpm"));
                if let Some(r) = self.round_from_feed(inv) {
                    self.live(&r);
                }
                self.fire(inv);
                self.set("malf", "runaway");
            }
            if !truth(&self.state["mag"]) || n(&self.state["mag"], "rounds") <= 0.0 {
                self.set("malf", Value::Null);
                self.set("bolt", "fwd");
                self.ev("empty", Value::Null);
            }
        } else if t && self.ready() {
            if self.mode_name() == "auto" {
                self.set("cyc", self.get("cyc") - dt);
                if !truth(&self.state["trig"]) {
                    self.set("cyc", 0);
                }
                while self.get("cyc") <= 0.0 {
                    self.set("cyc", self.get("cyc") + 60.0 / n(d, "rpm"));
                    if !self.pull(inv) {
                        self.set("cyc", 1e9);
                        break;
                    }
                    self.set("burst", self.get("burst") + 1.0);
                    if d["closedBolt"] != true
                        && (truth(&self.state["malf"])
                            || !truth(&self.state["mag"])
                            || n(&self.state["mag"], "rounds") <= 0.0)
                    {
                        break;
                    }
                }
            } else if !truth(&self.state["trig"]) && self.pull(inv) {
                self.set("burst", self.get("burst") + 1.0);
            }
        } else if t && !truth(&self.state["trig"]) && self.mode_name() == "safe" && !self.busy() {
            self.ev("safeTrigger", Value::Null);
        }
        self.set("trig", t);
        self.state["events"].clone()
    }
    pub fn cycle_mode(&mut self, dir: f64) -> String {
        let n = self.def()["modes"].as_array().unwrap().len() as f64;
        self.set("mode", (self.get("mode") + dir + n) % n);
        let mode = self.mode_name().to_owned();
        self.ev("selector", json!({"mode":mode}));
        mode
    }
    pub fn set_sight(&mut self, i: f64) {
        let n = sight_settings(self.def()).len();
        self.set("sight", clamp(i, 0.0, n as f64 - 1.0));
        self.ev(
            "sight",
            json!({"setting":self.state["sight"],"label":sight_settings(self.def())[self.get("sight") as usize]}),
        );
    }
}
fn approx_count(mag: &Value) -> &'static str {
    let f = n(mag, "rounds") / n(mag, "cap");
    if n(mag, "rounds") == 0.0 {
        "empty"
    } else if f > 0.9 {
        "full"
    } else if f > 0.6 {
        "more than half"
    } else if f > 0.35 {
        "about half"
    } else if f > 0.1 {
        "less than half"
    } else {
        "almost empty"
    }
}

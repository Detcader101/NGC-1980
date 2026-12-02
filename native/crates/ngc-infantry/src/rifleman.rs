//! infantry/rifleman.js: the body, weapons and projectiles, with inventory and world owned by the host.
use crate::{
    ballistics as b, rifleprojectile as codec,
    soldier::{Environment, Soldier},
    weapons::{self as w, AmmoInventory, ItemAllocator, SimpleInventory, Weapon},
};
use ngc_core::{jsmath as m, rng::Mulberry32};
use serde_json::{Value, json};
use std::sync::OnceLock;
pub fn data() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("rifleman.data.json")).unwrap())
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
        Value::Number(x) => x.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn fwd(y: f64, p: f64) -> [f64; 3] {
    [-m::sin(y) * m::cos(p), m::sin(p), -m::cos(y) * m::cos(p)]
}
fn up(y: f64, p: f64) -> [f64; 3] {
    [-m::sin(y) * -m::sin(p), m::cos(p), -m::cos(y) * -m::sin(p)]
}
pub trait RifleEnvironment: Environment {
    fn atmosphere(&self) -> b::Atmosphere {
        b::std_atmos()
    }
    fn raycast(&mut self, _a: [f64; 3], _z: [f64; 3], _p: &Value) -> Option<Value> {
        None
    }
    fn listener(&self) -> Option<Value> {
        None
    }
    fn dirt(&self) -> Option<f64> {
        None
    }
}
#[derive(Clone, Debug)]
pub struct Rifleman {
    pub state: Value,
    pub soldier: Soldier,
    pub slots: Vec<Weapon>,
    pub projectiles: Vec<Value>,
    pub rng: Mulberry32,
}
impl Rifleman {
    pub fn simple(o: &Value, alloc: &mut ItemAllocator) -> (Self, SimpleInventory) {
        let key = o["loadout"].as_str().unwrap_or("rifleman");
        let l = &data()["LOADOUTS"][key];
        let mut inv = SimpleInventory {
            items: l["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| alloc.make_item(s(i, "fit"), i["rounds"].as_f64(), &i["o"]))
                .collect(),
            ..Default::default()
        };
        (Self::new(o, l, alloc, &mut inv), inv)
    }
    pub fn new(o: &Value, loadout: &Value, alloc: &mut ItemAllocator, inv: &mut dyn AmmoInventory) -> Self {
        let mut slots = vec![];
        for key in loadout["slots"].as_array().unwrap() {
            let key = key.as_str().unwrap();
            let base = if key == "M16A1/M203" { "M16A1" } else { key };
            let mut opts = json!({});
            if let Some(fit) = w::definition(base)["fit"].as_str() {
                let item = inv.find(fit, "fullest");
                if truth(&item) {
                    inv.remove(&item);
                }
                opts["mag"] = item;
            }
            if key == "M60" {
                opts["barrel"] = alloc.make_item("M60-barrel", None, &json!({}));
            }
            let mut weapon = Weapon::new(base, &opts, alloc, inv);
            if key == "M16A1/M203" {
                let grenade = inv.find("40mm", "fullest");
                let loaded = truth(&grenade);
                if loaded {
                    inv.remove(&grenade);
                }
                weapon.gl = Some(Box::new(Weapon::new("M203", &json!({"loaded":loaded}), alloc, inv)));
            }
            slots.push(weapon);
        }
        Self {
            state: json!({"slot":0,"glMode":false,"id":o.get("id").cloned().unwrap_or(json!(1)),"side":o.get("side").cloned().unwrap_or(json!(1)),"kitKg":o["kitKg"].as_f64().or(loadout["kitKg"].as_f64()).unwrap_or(12.0),"swap":null,"events":[],"shots":0,"mods":{}}),
            soldier: Soldier::new(o),
            slots,
            projectiles: vec![],
            rng: b::rng_seeded(m::to_uint32(if truth(&o["seed"]) { n(o, "seed") } else { 1980.0 })),
        }
    }
    fn index(&self) -> usize {
        n(&self.state, "slot") as usize
    }
    pub fn carrier(&self) -> Option<&Weapon> {
        self.slots.get(self.index())
    }
    pub fn cur(&self) -> Option<&Weapon> {
        self.carrier().map(|w| if self.state["glMode"] == true { w.gl.as_deref().unwrap_or(w) } else { w })
    }
    pub fn cur_mut(&mut self) -> Option<&mut Weapon> {
        let i = self.index();
        let gl = self.state["glMode"] == true;
        self.slots.get_mut(i).map(|w| if gl && w.gl.is_some() { w.gl.as_deref_mut().unwrap() } else { w })
    }
    pub fn snapshot(&self) -> Value {
        let mut o = self.state.clone();
        o["projectiles"] = json!(self.projectiles);
        o["cls"] = self.cur().map(|w| s(w.def(), "cls")).unwrap_or("none").into();
        o
    }
    pub fn load_snapshot(&mut self, state: &Value, soldier: &Value, slots: &Value) {
        self.state = state.clone();
        self.projectiles = state["projectiles"].as_array().unwrap().clone();
        self.state.as_object_mut().unwrap().remove("projectiles");
        self.state.as_object_mut().unwrap().remove("cls");
        self.soldier.load_snapshot(soldier);
        self.slots = slots
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                let mut w = Weapon::new(
                    s["key"].as_str().unwrap(),
                    &json!({}),
                    &mut ItemAllocator::default(),
                    &mut SimpleInventory::default(),
                );
                w.load_snapshot(s);
                w
            })
            .collect();
    }
    fn out(&mut self, e: &str, x: Value) {
        let mut o = json!({"e":e});
        if let Some(x) = x.as_object() {
            for (k, v) in x {
                o[k] = v.clone();
            }
        }
        self.state["events"].as_array_mut().unwrap().push(o);
    }
    pub fn load_kg(&mut self, inv: &mut dyn AmmoInventory) -> f64 {
        let mut mass = inv.total_kg() + n(&self.state, "kitKg");
        for w in &self.slots {
            mass += w.mass();
        }
        mass
    }
    fn weapon_info(&self) -> Value {
        let carrier = self.carrier();
        let c = self.cur();
        json!({"mass":carrier.map_or(0.0,|w|w.mass()),"cls":c.map_or("none",|w|s(w.def(),"cls")),"adsTime":c.map_or(0.3,|w|n(w.def(),"ads")),"bipod":carrier.is_some_and(|w|w.def()["bipod"]==true),"busy":c.is_some_and(|w|w.busy())||truth(&self.state["swap"])})
    }
    fn action(&mut self, a: &str, ctx: &Value, inv: &mut dyn AmmoInventory) {
        if a.len() == 5 && a.starts_with("slot") && a.as_bytes()[4].is_ascii_digit() {
            let i = (a.as_bytes()[4] - b'0') as usize;
            let Some(i) = i.checked_sub(1) else {
                return;
            };
            if i < self.slots.len() && i != self.index() && !truth(&self.state["swap"]) {
                if let Some(w) = self.cur_mut() {
                    if w.busy() {
                        w.cancel();
                    }
                }
                let out_dur = self.carrier().map_or(0.0, |w| w.def()["swap"][1].as_f64().unwrap());
                self.state["swap"] = json!({"t":0,"from":self.index(),"to":i,"dur":out_dur+self.slots[i].def()["swap"][0].as_f64().unwrap(),"outDur":out_dur});
                self.state["glMode"] = false.into();
                self.out("swap", json!({"to":self.slots[i].state["key"]}));
            }
            return;
        }
        if self.cur().is_none() || truth(&self.state["swap"]) {
            return;
        }
        if a == "gl" {
            let carrier = self.carrier().unwrap();
            if carrier.gl.as_ref().is_some_and(|g| !g.busy()) && !carrier.busy() {
                self.state["glMode"] = (self.state["glMode"] != true).into();
                self.out("glMode", json!({"on":self.state["glMode"]}));
            }
            return;
        }
        let w = self.cur_mut().unwrap();
        let d = w.def();
        let action = match a {
            "reload" | "reloadSpeed" => {
                if d["feed"] == "single" || d["feed"] == "belt" {
                    "reload"
                } else if d["feed"] == "none" {
                    return;
                } else if a == "reloadSpeed" || (w.state["bolt"] == "locked" && n(&w.state["mag"], "rounds") == 0.0) {
                    "speed"
                } else {
                    "tactical"
                }
            }
            "ia" => {
                if d["key"] == "M60" && w.state["malf"] == "runaway" {
                    "breakBelt"
                } else {
                    "ia"
                }
            }
            "remedial" => {
                if w.state["malf"] == "double" {
                    "remedialDouble"
                } else {
                    "remedialStuck"
                }
            }
            "law" => {
                if w.state["law"] == "closed" {
                    "extend"
                } else if w.state["law"] == "extended" {
                    "arm"
                } else {
                    return;
                }
            }
            "lawCollapse" => "collapse",
            "charge" | "fa" | "boltRelease" | "checkMag" | "checkChamber" | "inspect" | "barrel" | "breakBelt" => a,
            "mode" => {
                if !w.busy() {
                    w.cycle_mode(1.0);
                }
                return;
            }
            "sightUp" | "sightDown" => {
                w.set_sight(n(&w.state, "sight") + if a == "sightUp" { 1.0 } else { -1.0 });
                return;
            }
            "zeroUp" | "zeroDown" | "zeroLeft" | "zeroRight" => {
                let i = if matches!(a, "zeroUp" | "zeroDown") { 0 } else { 1 };
                let v = w.state["zeroClicks"][i].as_f64().unwrap()
                    + if matches!(a, "zeroUp" | "zeroRight") { 1.0 } else { -1.0 };
                w.state["zeroClicks"][i] = v.into();
                let clicks = w.state["zeroClicks"].clone();
                self.out("zero", json!({"clicks":clicks}));
                return;
            }
            _ => return,
        };
        w.start(action, ctx, inv);
    }
    fn spawn(&mut self, shot: &Value, index: usize, gl: bool, at: &b::Atmosphere) {
        let w = if gl { self.slots[index].gl.as_deref().unwrap() } else { &self.slots[index] };
        let d = w.def();
        let elev = w.sight_elevation(Some(at));
        let wind = w.sight_windage();
        let ads = n(&self.soldier.state, "ads") > 0.6;
        let ss = &self.soldier.state;
        let pitch = n(ss, "aimPitch") + elev + n(shot, "dy");
        let yaw = n(ss, "aimYaw") - wind + n(shot, "dx");
        let f = fwd(n(ss, "aimYaw"), n(ss, "aimPitch"));
        let u = up(n(ss, "aimYaw"), n(ss, "aimPitch"));
        let rx = m::cos(n(ss, "aimYaw"));
        let rz = -m::sin(n(ss, "aimYaw"));
        let hip = data()["HIP"].get(s(d, "cls")).unwrap_or(&data()["HIP"]["rifle"]);
        let k = if ads { 0.0 } else { 1.0 };
        let sh = n(&d["sight"], "height") + 0.0;
        let xr = truth(&self.state["xrAim"]);
        let off = if xr {
            [0.0, 0.0, 0.05]
        } else {
            [
                hip[0].as_f64().unwrap() * k,
                if ads { -sh } else { hip[1].as_f64().unwrap() },
                if ads { 0.05 } else { hip[2].as_f64().unwrap() },
            ]
        };
        let eye = if xr { &self.state["xrAim"]["origin"] } else { &ss["eye"] };
        let ox = n(eye, "x") + rx * off[0] + u[0] * off[1] + f[0] * off[2];
        let oy = n(eye, "y") + u[1] * off[1] + f[1] * off[2];
        let oz = n(eye, "z") + rz * off[0] + u[2] * off[1] + f[2] * off[2];
        let dir = fwd(yaw, pitch);
        let id = n(&self.state, "shots") + 1.0;
        self.state["shots"] = id.into();
        let p = b::create_projectile(
            b::round(s(shot, "round")),
            [ox, oy, oz],
            dir,
            shot["v"].as_f64(),
            b::ProjectileOptions { side: n(&self.state, "side") as u32, id: id as u64, ..Default::default() },
        );
        let mut p = codec::projectile(&p);
        p["owner"] = self.state["id"].clone();
        self.projectiles.push(p);
        let weapon = if gl {
            self.slots[index].gl.as_ref().unwrap().state["key"].clone()
        } else {
            self.slots[index].state["key"].clone()
        };
        self.out("shot",json!({"id":id,"weapon":weapon,"round":shot["round"],"x":ox,"y":oy,"z":oz,"dir":dir,"v":shot["v"],"tracer":shot["tracer"],"cookoff":shot["cookoff"],"J":shot["J"]}));
        if d["cls"] != "law" {
            self.soldier.with_shared_rng(&mut self.rng, |s| s.recoil(shot));
        }
    }
    fn explosion(&mut self, p: &b::Projectile, owner: &Value, h: &Value) {
        let e = b::explosion_info(p, [n(h, "x"), n(h, "y"), n(h, "z")]);
        self.out("explode",json!({"info":{"kind":e.kind,"round":e.round,"name":e.name,"point":e.point,"dud":e.dud,"radius":e.radius,"radiusMax":e.radius_max,"armourDamage":e.armour_damage,"ownerId":owner,"side":e.side},"x":h["x"],"y":h["y"],"z":h["z"],"nx":h["nx"],"ny":h["ny"],"nz":h["nz"]}));
    }
    fn body_hit(&mut self, p: &mut b::Projectile, owner: &Value, h: &Value) -> Option<f64> {
        let mut armour = vec![];
        let mut stopped = false;
        if let Some(layers) = h["body"]["armour"].as_array() {
            for a in layers {
                let t = b::penetration(&p.round, p.v, material(&a["material"]));
                if t < n(a, "thickness") {
                    stopped = true;
                    let mut a = a.clone();
                    a["stopped"] = true.into();
                    armour.push(a);
                    break;
                }
                armour.push(a.clone());
                p.v *= 1.0 - n(a, "thickness") / t;
                let len = m::hypot3(p.vx, p.vy, p.vz);
                p.vx *= p.v / len;
                p.vy *= p.v / len;
                p.vz *= p.v / len;
            }
        }
        let r = &p.round;
        let info = json!({"kind":"bullet","round":r.key,"name":r.name,"calibre":r.cal,"velocity":p.v,"dmg":r.dmg.filter(|v|*v!=0.0).unwrap_or(1.0)*m::min(1.1,p.v/r.mv),"dir":[p.vx/p.v,p.vy/p.v,p.vz/p.v],"point":[h["x"],h["y"],h["z"]],"range":p.dist,"part":h["body"]["part"],"armour":armour,"stopped":stopped,"tracer":r.tracer.is_some_and(|v|v!=0.0),"ownerId":owner,"side":p.side,"time":p.t});
        self.out("hit", json!({"id":p.id,"t":p.t,"hit":info,"target":h["body"]["target"]}));
        if p.round.explosive {
            p.alive = false;
            let mut h = h.clone();
            h["nx"] = 0.into();
            h["ny"] = 1.into();
            h["nz"] = 0.into();
            self.explosion(p, owner, &h);
            return None;
        }
        let pen = if stopped { 0.0 } else { b::penetration(&p.round, p.v, b::material("flesh")) };
        let part = s(&h["body"], "part");
        let path = if part == "head" {
            180.0
        } else if part.starts_with("arm") || part.starts_with("leg") {
            140.0
        } else {
            300.0
        };
        if pen > path {
            p.v *= 1.0 - path / pen;
            let len = m::hypot3(p.vx, p.vy, p.vz);
            p.vx *= p.v / len;
            p.vy *= p.v / len;
            p.vz *= p.v / len;
            p.pens += 1;
        } else {
            p.alive = false;
        }
        Some(path / 1000.0 + 0.08)
    }
    fn fly_all(&mut self, dt: f64, env: &mut dyn RifleEnvironment) {
        let at = env.atmosphere();
        let lis = env.listener();
        for i in (0..self.projectiles.len()).rev() {
            let owner = self.projectiles[i]["owner"].clone();
            let mut ignore = self.projectiles[i].get("ignore").cloned();
            let mut p = codec::parse_projectile(&self.projectiles[i]);
            b::step_projectile(&mut p, dt, &at, 1.0 / 400.0);
            let mut guard = 0;
            while p.alive && guard < 4 {
                guard += 1;
                let mut view = codec::projectile(&p);
                view["owner"] = owner.clone();
                if let Some(ignore) = &ignore {
                    view["ignore"] = ignore.clone();
                }
                let Some(h) = env.raycast([p.px, p.py, p.pz], [p.x, p.y, p.z], &view) else {
                    break;
                };
                let skip = if truth(&h["body"]) {
                    let skip = self.body_hit(&mut p, &owner, &h);
                    ignore = Some(h["body"]["target"].clone());
                    skip.unwrap_or(f64::NAN)
                } else {
                    let mat = if truth(&h["material"]) { h["material"].clone() } else { json!("soil") };
                    let r = b::impact(
                        &mut p,
                        [n(&h, "nx"), n(&h, "ny"), n(&h, "nz")],
                        material(&mat),
                        h["thickness"].as_f64().unwrap_or(1e9),
                        &mut || self.rng.next_f64(),
                    );
                    self.out("impact",json!({"id":p.id,"t":p.t,"owner":owner,"x":h["x"],"y":h["y"],"z":h["z"],"nx":h["nx"],"ny":h["ny"],"nz":h["nz"],"material":mat,"result":r.result,"round":p.round.key,"v":r.v0,"target":h.get("target").cloned().unwrap_or(Value::Null),"dist":p.dist}));
                    if r.result == "detonate" {
                        self.explosion(&p, &owner, &h);
                    }
                    0.02
                };
                if !p.alive {
                    break;
                }
                let len = m::hypot3(p.vx, p.vy, p.vz);
                let len = if len != 0.0 { len } else { 1.0 };
                let rem = m::max(0.0, (1.0 - n(&h, "t")) * m::hypot3(p.x - p.px, p.y - p.py, p.z - p.pz) - skip);
                p.px = n(&h, "x") + p.vx / len * skip;
                p.py = n(&h, "y") + p.vy / len * skip;
                p.pz = n(&h, "z") + p.vz / len * skip;
                p.x = p.px + p.vx / len * rem;
                p.y = p.py + p.vy / len * rem;
                p.z = p.pz + p.vz / len * rem;
            }
            if let Some(lis) = &lis {
                if p.alive && p.v > if at.c != 0.0 { at.c } else { 340.0 } && owner != lis["id"] {
                    let sx = p.x - p.px;
                    let sy = p.y - p.py;
                    let sz = p.z - p.pz;
                    let l2 = sx * sx + sy * sy + sz * sz;
                    if l2 > 0.0 {
                        let u = m::max(
                            0.0,
                            m::min(
                                1.0,
                                ((n(lis, "x") - p.px) * sx + (n(lis, "y") - p.py) * sy + (n(lis, "z") - p.pz) * sz)
                                    / l2,
                            ),
                        );
                        if u > 0.0 && u < 1.0 {
                            let cx = p.px + sx * u - n(lis, "x");
                            let cy = p.py + sy * u - n(lis, "y");
                            let cz = p.pz + sz * u - n(lis, "z");
                            let md = m::hypot3(cx, cy, cz);
                            if md < 12.0 {
                                self.out("crack",json!({"miss":md,"v":p.v,"round":p.round.key,"x":p.px+sx*u,"y":p.py+sy*u,"z":p.pz+sz*u}));
                            }
                        }
                    }
                }
            }
            if p.y < -200.0 || !p.alive || p.t > p.max_t {
                self.projectiles.remove(i);
            } else {
                let mut v = codec::projectile(&p);
                v["owner"] = owner;
                if let Some(ignore) = ignore {
                    v["ignore"] = ignore;
                }
                self.projectiles[i] = v;
            }
        }
    }
    pub fn step(
        &mut self,
        dt: f64,
        input: &Value,
        env: &mut dyn RifleEnvironment,
        mods: &Value,
        inv: &mut dyn AmmoInventory,
    ) -> Value {
        self.state["events"] = json!([]);
        crate::statecopy::mirror(&mut self.state["mods"], mods);
        for w in &mut self.slots {
            w.refresh_inventory(inv);
        }
        self.soldier.state["load"] = self.load_kg(inv).into();
        if let Some(actions) = input["actions"].as_array().filter(|a| !a.is_empty()) {
            let ctx = json!({"mods":mods,"data":{}});
            for a in actions {
                self.action(a.as_str().unwrap(), &ctx, inv);
            }
        }
        if truth(&self.state["swap"]) {
            self.state["swap"]["t"] = (n(&self.state["swap"], "t") + dt).into();
            if self.state["swap"]["phase"] != "in" && n(&self.state["swap"], "t") >= n(&self.state["swap"], "outDur") {
                self.state["swap"]["phase"] = "in".into();
                self.state["slot"] = self.state["swap"]["to"].clone();
                self.out("drawn", json!({"weapon":self.slots[self.index()].state["key"]}));
            }
            if n(&self.state["swap"], "t") >= n(&self.state["swap"], "dur") {
                self.state["swap"] = Value::Null;
            }
        }
        let info = self.weapon_info();
        let bevs = self.soldier.with_shared_rng(&mut self.rng, |s| s.step(dt, input, env, mods, Some(&info)));
        let xr = &input["xrAim"];
        let d = &xr["direction"];
        let p = &xr["origin"];
        let valid = [&d["x"], &d["y"], &d["z"], &p["x"], &p["y"], &p["z"]]
            .iter()
            .all(|n| n.as_f64().is_some_and(f64::is_finite))
            && m::hypot3(n(d, "x"), n(d, "y"), n(d, "z")) > 0.5;
        self.state["xrAim"] = if valid { xr.clone() } else { Value::Null };
        if valid {
            self.soldier.state["aimYaw"] = m::atan2(-n(d, "x"), -n(d, "z")).into();
            self.soldier.state["aimPitch"] = m::atan2(n(d, "y"), m::hypot2(n(d, "x"), n(d, "z"))).into();
        }
        for e in bevs.as_array().unwrap() {
            self.out("body", json!({"ev":e}));
        }
        let can_fire = self.soldier.state["canFire"] == true
            && !truth(&self.state["swap"])
            && !(n(&self.soldier.state, "ads") < 0.5 && self.cur().is_some_and(|w| w.def()["cls"] == "law"));
        let current = self.index();
        let gl_mode = self.state["glMode"] == true;
        let at = env.atmosphere();
        // Native action contexts own their captured copy; this frame context can reuse its allocation across slots.
        let mut ctx = json!({"mods":mods,"canFire":false});
        for i in 0..self.slots.len() {
            let has_gl = self.slots[i].gl.is_some();
            for gl in [false, true] {
                if gl && !has_gl {
                    continue;
                }
                let active = i == current && (gl == gl_mode || (!has_gl && !gl));
                let weapon = if gl { self.slots[i].gl.as_deref_mut().unwrap() } else { &mut self.slots[i] };
                ctx["canFire"] = (active && can_fire).into();
                if let Some(dirt) = env.dirt() {
                    ctx["dirt"] = dirt.into();
                } else {
                    ctx.as_object_mut().unwrap().remove("dirt");
                }
                let evs = weapon.with_shared_rng(&mut self.rng, |w| {
                    w.step(dt, &json!({"trigger":active&&input["fire"]==true}), &ctx, inv)
                });
                let key = weapon.state["key"].clone();
                for e in evs.as_array().unwrap() {
                    if e["e"] == "shot" {
                        self.spawn(e, i, gl, &at);
                    } else if e["e"] == "dropItem" {
                        self.out("drop", json!({"item":e["item"]}));
                    }
                    self.out("wpn", json!({"ev":e,"weapon":key}));
                }
            }
        }
        for i in (0..self.slots.len()).rev() {
            if self.slots[i].state["key"] == "M72A2" && self.slots[i].state["law"] == "spent" && !self.slots[i].busy() {
                self.out("drop", json!({"item":{"kind":"tube","fit":"M72A2","name":"empty M72 tube"}}));
                let removed = self.slots.remove(i);
                inv.weapon_removed(removed);
                if self.index() >= self.slots.len() {
                    self.state["slot"] = 0.into();
                }
                if i == self.index() || self.index() >= self.slots.len() {
                    self.state["slot"] = 0.into();
                }
                self.state["swap"] =
                    json!({"t":0,"from":i,"to":0,"dur":self.slots[0].def()["swap"][0],"outDur":0,"phase":"in"});
            }
        }
        self.fly_all(dt, env);
        self.state["events"].clone()
    }
    pub fn status(&self, inv: &mut dyn AmmoInventory) -> Value {
        let w = self.cur();
        json!({"weapon":w.map(|w|w.state["key"].clone()),"mode":w.map(|w|w.mode_name()),"sight":w.map(|w|w::sight_settings(w.def())[n(&w.state,"sight") as usize].clone()),"busy":w.filter(|w|w.busy()).map(|w|w.state["act"]["name"].clone()),"known":w.map(|w|w.state["lastInfo"].clone()),"malfKnown":w.filter(|w|w.state["malfKnown"]==true).map(|w|w.state["malf"].clone()),"heat":w.filter(|w|truth(&w.state["barrel"])).map(|w|m::round(n(&w.state["barrel"],"temp"))),"load":self.soldier.state["load"],"stamina":self.soldier.stamina_frac(),"hr":m::round(n(&self.soldier.state,"hr")),"breath":if self.soldier.state["holdBreath"]==true{"held"}else{"free"},"stance":self.soldier.state["stance"],"glMode":self.state["glMode"],"mags":w.and_then(|w|w.def()["fit"].as_str()).map_or(0.0,|fit|inv.count(fit))})
    }
    pub fn with_shared_rng<T>(&mut self, rng: &mut Mulberry32, f: impl FnOnce(&mut Self) -> T) -> T {
        std::mem::swap(&mut self.rng, rng);
        let out = f(self);
        std::mem::swap(&mut self.rng, rng);
        out
    }
}
fn material(v: &Value) -> b::Material {
    if let Some(s) = v.as_str() {
        b::material(s)
    } else if v.is_object() {
        b::Material { res: n(v, "res"), ricochet: n(v, "ricochet"), keep: n(v, "keep") }
    } else {
        b::material("soil")
    }
}

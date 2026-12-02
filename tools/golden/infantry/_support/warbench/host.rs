#![allow(dead_code)]
use super::body::TestBody;
use ngc_core::{jsmath as m, rng::Mulberry32};
use ngc_infantry::{carepose, inventory::Inventory, marineai as ai, medical, richmarine};
use ngc_war::{
    groundwar::groundsim::*,
    runaway::{
        rwworld::{Cover, Taken, World},
        squadai::{KnowId, Order, OrderType, Sound},
    },
};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};
pub fn kid(k: &KnowId) -> Value {
    match k {
        KnowId::Id(i) => json!(i),
        KnowId::Snd(s) => json!(s),
    }
}
fn nk(v: &Value) -> Option<KnowId> {
    if let Some(i) = v.as_u64() {
        Some(KnowId::Id(i))
    } else {
        v.as_str().map(|s| KnowId::Snd(s.into()))
    }
}
pub fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn truth(v: &Value) -> bool {
    !v.is_null() && v != false
}
pub fn order(o: &Order) -> Value {
    let mut v = json!({"type":match o.ty{OrderType::Take=>"take",OrderType::Defend=>"defend",OrderType::Patrol=>"patrol",OrderType::Retreat=>"retreat",OrderType::Hold=>"hold"}});
    for (k, x) in [("x", o.x), ("z", o.z), ("r", o.r)] {
        if let Some(x) = x {
            v[k] = x.into();
        }
    }
    if !o.points.is_empty() {
        v["points"] = json!(o.points);
    }
    v
}
pub fn ai_out(a: &Value) -> MarAi {
    MarAi {
        mv: a["move"]
            .as_array()
            .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]),
        pace: a["pace"].as_str().unwrap().into(),
        pace_v: a["paceV"].as_f64(),
        stance: a["stance"].as_str().unwrap().into(),
        face: a["face"].as_f64(),
        aim: a["aim"].as_array().map(|p| {
            [
                p[0].as_f64().unwrap(),
                p[1].as_f64().unwrap(),
                p[2].as_f64().unwrap(),
            ]
        }),
        aim_id: nk(&a["aimId"]),
        fire: a["fire"].as_str().map(str::to_owned),
        law: truth(&a["law"]),
        frag: truth(&a["frag"]),
        supp: n(a, "supp"),
        state: a["state"].as_str().unwrap().into(),
    }
}
pub fn sync_ai(a: &mut Value, v: &MarAi) {
    a["move"] = json!(v.mv);
    a["pace"] = v.pace.clone().into();
    a["stance"] = v.stance.clone().into();
    a["aim"] = json!(v.aim);
    a["aimId"] = v.aim_id.as_ref().map(kid).unwrap_or(Value::Null);
    a["fire"] = json!(v.fire);
    a["supp"] = v.supp.into();
    a["state"] = v.state.clone().into();
    for (k, v) in [("face", v.face), ("paceV", v.pace_v)] {
        if let Some(v) = v {
            a[k] = v.into();
        } else {
            a.as_object_mut().unwrap().remove(k);
        }
    }
    if !v.frag && a.get("frag").is_some() {
        a["frag"] = Value::Null;
    }
    if !v.law && a.get("law").is_some() {
        a["law"] = Value::Null;
    }
}
#[derive(Debug)]
pub struct Ai {
    pub core: ai::MarineAi,
    pub members: Vec<(u64, usize)>,
    pub covers: Vec<CachedCover>,
}
impl Ai {
    fn new(seed: u32) -> Self {
        Self {
            core: ai::MarineAi::new(seed),
            members: vec![],
            covers: vec![],
        }
    }
    pub fn sync_in(&mut self, units: &[GsUnit]) {
        for u in units {
            let Some(p) = &u.mar else {
                continue;
            };
            let member = if let Some((_, i)) = self.members.iter().find(|(id, _)| *id == u.id) {
                *i
            } else {
                let i = self.core.insert_member(json!({"id":u.id,"ai":null}));
                self.members.push((u.id, i));
                i
            };
            let a = self.core.member_mut(member);
            for (k, v) in [
                ("x", json!(u.x)),
                ("y", json!(u.y)),
                ("z", json!(u.z)),
                ("yaw", json!(u.yaw)),
                ("alive", json!(u.alive)),
                ("able", json!(p.able)),
                ("role", json!(p.role)),
                ("laws", json!(p.laws)),
                ("gl", json!(p.gl)),
                ("frags", json!(p.frags)),
                ("side", json!(u.side)),
            ] {
                a[k] = v;
            }
            if let Some(v) = &p.ai {
                sync_ai(&mut a["ai"], v);
            }
        }
    }
    pub fn sync_out(&self, units: &mut [GsUnit]) {
        for u in units {
            if let Some((_, i)) = self.members.iter().find(|(id, _)| *id == u.id) {
                let a = &self.core.member(*i)["ai"];
                if !a.is_null() {
                    u.mar_mut().ai = Some(ai_out(a));
                }
            }
        }
    }
}
#[derive(Debug)]
pub struct AiAdapter(pub Rc<RefCell<Ai>>);
impl MarineAi for AiAdapter {
    fn add_squad(&mut self, id: &str, side: u8, ids: &[u64], order0: &Order, units: &mut [GsUnit]) {
        let mut a = self.0.borrow_mut();
        a.sync_in(units);
        let ms = ids
            .iter()
            .map(|id| a.members.iter().find(|(k, _)| k == id).unwrap().1)
            .collect::<Vec<_>>();
        a.core
            .add_squad(json!(id), Some(json!(side)), &ms, Some(order(order0)));
        a.sync_out(units);
    }
    fn add_member(&mut self, id: &str, m: u64, units: &mut [GsUnit]) {
        let mut a = self.0.borrow_mut();
        a.sync_in(units);
        let m = a.members.iter().find(|(id, _)| *id == m).unwrap().1;
        a.core.add_member(&json!(id), m);
        a.sync_out(units);
    }
    fn order(&mut self, id: &str, o: &Order, units: &mut [GsUnit]) {
        let mut a = self.0.borrow_mut();
        a.sync_in(units);
        a.core.order(&json!(id), order(o));
        a.sync_out(units);
    }
    fn hear(&mut self, s: &Sound) {
        self.0.borrow_mut().core.hear(json!({"x":s.x,"y":s.y,"z":s.z,"loud":s.loud,"side":s.side,"kind":s.kind,"src":s.src.as_ref().map(kid),"t":s.t}));
    }
    fn near_miss(&mut self, id: u64, k: f64, units: &mut [GsUnit]) {
        let mut a = self.0.borrow_mut();
        a.sync_in(units);
        a.core.near_miss(&json!(id), k);
        a.sync_out(units);
    }
    fn casualty(&mut self, id: u64, kind: &str, units: &mut [GsUnit]) {
        let mut a = self.0.borrow_mut();
        a.sync_in(units);
        a.core.casualty(&json!(id), kind);
        a.sync_out(units);
    }
    fn update(&mut self, dt: f64, targets: &[GsTarget], units: &mut [GsUnit], world: &World) {
        let mut a = self.0.borrow_mut();
        a.sync_in(units);
        let targets=targets.iter().map(|t|{let mut o=json!({"id":kid(&t.id),"side":t.side,"kind":t.kind,"x":t.x,"y":t.y,"z":t.z,"h":t.h,"alive":t.alive});for(k,v)in [("vx",t.vx),("vz",t.vz),("firing",t.firing),("cover",t.cover)]{if let Some(v)=v{o[k]=v.into();}}o}).collect::<Vec<_>>();
        let Ai { core, covers, .. } = &mut *a;
        let mut w = WorldBridge {
            world,
            cache: covers,
        };
        w.sync();
        core.update(dt, &targets, &mut w);
        w.flush();
        a.sync_out(units);
    }
    fn steer_vel(&mut self, id: u64, speed: f64, units: &[GsUnit], world: &World) -> [f64; 2] {
        let mut a = self.0.borrow_mut();
        a.sync_in(units);
        let mi = a.members.iter().find(|(k, _)| *k == id).unwrap().1;
        let Ai { core, covers, .. } = &mut *a;
        let mut w = WorldBridge {
            world,
            cache: covers,
        };
        w.sync();
        let v = core.steer_vel(mi, speed, &mut w);
        w.flush();
        v
    }
}
#[derive(Debug)]
pub struct CachedCover {
    ptr: usize,
    ob: usize,
    cp: usize,
    data: Value,
}
struct WorldBridge<'a, 'w> {
    world: &'a World<'w>,
    cache: &'a mut Vec<CachedCover>,
}
impl std::fmt::Debug for WorldBridge<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("war world")
    }
}
fn cover_json(c: &Cover) -> Value {
    let mut v = json!({"x":c.x,"z":c.z,"y":c.y,"h":c.h,"nx":c.nx,"nz":c.nz});
    match c.taken.get() {
        Taken::None => {}
        Taken::Id(id) => v["taken"] = id.into(),
        Taken::Tf => v["taken"] = "tf".into(),
    };
    if let Some(t) = c.taken_t.get() {
        v["takenT"] = t.into();
    }
    v
}
impl WorldBridge<'_, '_> {
    fn sync(&mut self) {
        for c in self.cache.iter_mut() {
            if let Some(cp) = self
                .world
                .obstacles
                .get(c.ob)
                .and_then(|o| o.cover.get(c.cp))
            {
                if cp as *const Cover as usize == c.ptr {
                    c.data = cover_json(cp);
                }
            }
        }
    }
    fn flush(&mut self) {
        for c in self.cache.iter() {
            if let Some(cp) = self
                .world
                .obstacles
                .get(c.ob)
                .and_then(|o| o.cover.get(c.cp))
            {
                if cp as *const Cover as usize == c.ptr {
                    cp.taken.set(if let Some(id) = c.data["taken"].as_u64() {
                        Taken::Id(id)
                    } else if c.data["taken"] == "tf" {
                        Taken::Tf
                    } else {
                        Taken::None
                    });
                    cp.taken_t.set(c.data["takenT"].as_f64());
                }
            }
        }
    }
}
impl ai::World for WorldBridge<'_, '_> {
    fn height(&mut self, x: f64, z: f64) -> f64 {
        self.world.h(x, z)
    }
    fn los(&mut self, a: [f64; 3], b: [f64; 3]) -> bool {
        self.world.los(a[0], a[1], a[2], b[0], b[1], b[2])
    }
    fn is_water(&mut self, x: f64, z: f64) -> bool {
        self.world.is_water(x, z)
    }
    fn cover_points(&mut self, x: f64, z: f64, r: f64) -> Vec<usize> {
        self.flush();
        let mut out = vec![];
        for (ob, k) in self.world.cover_points(x, z, r) {
            let cp = &self.world.obstacles[ob].cover[k];
            let ptr = cp as *const Cover as usize;
            let id = if let Some(i) = self.cache.iter().position(|c| c.ptr == ptr) {
                self.cache[i].data = cover_json(cp);
                i
            } else {
                self.cache.push(CachedCover {
                    ptr,
                    ob,
                    cp: k,
                    data: cover_json(cp),
                });
                self.cache.len() - 1
            };
            out.push(id);
        }
        out
    }
    fn cover_score(&mut self, id: usize, t: [f64; 3], low: f64, high: f64) -> ai::CoverScore {
        let c = &self.cache[id];
        let cp = &self.world.obstacles[c.ob].cover[c.cp];
        let s = self.world.cover_score(cp, t[0], t[1], t[2], low, high);
        ai::CoverScore {
            hidden: s.hidden,
            can_fire: s.can_fire,
            facing: s.facing,
        }
    }
    fn cover_point(&self, id: usize) -> &Value {
        &self.cache[id].data
    }
    fn cover_point_mut(&mut self, id: usize) -> &mut Value {
        &mut self.cache[id].data
    }
    fn raycast(&mut self, a: [f64; 3], b: [f64; 3]) -> Option<f64> {
        self.world
            .raycast(a[0], a[1], a[2], b[0], b[1], b[2])
            .map(|r| r.t)
    }
    fn steer(
        &mut self,
        x: f64,
        z: f64,
        dx: f64,
        dz: f64,
        r: f64,
        look: f64,
        grade: f64,
    ) -> [f64; 2] {
        self.world.steer(x, z, dx, dz, r, look, grade)
    }
}
#[derive(Debug, Default)]
pub struct Shared {
    pub inventory: Inventory,
    pub cost_ms: f64,
    pub cost_steps: u64,
    pub alloc: ngc_infantry::weapons::ItemAllocator,
    pub ais: Vec<(u64, Rc<RefCell<Ai>>)>,
    pub rich: Vec<(u64, Rc<RefCell<richmarine::RichMarine>>)>,
    pub external: Vec<ngc_infantry::fieldcare::CareUnit>,
    pub care: Rc<RefCell<super::care::State>>,
}
#[derive(Clone, Debug, Default)]
pub struct Host {
    pub shared: Rc<RefCell<Shared>>,
}

impl MarineHost for Host {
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
        Box::new(TestBody::create(id, role, x, z, yaw, seed, env))
    }
    fn ai(&mut self, island: u64, seed: f64) -> Box<dyn MarineAi> {
        let a = Rc::new(RefCell::new(Ai::new(m::to_uint32(seed))));
        self.shared.borrow_mut().ais.push((island, a.clone()));
        Box::new(AiAdapter(a))
    }
    fn rich(&mut self, u: &GsUnit, inv: u64) -> Box<dyn RichMarine> {
        Box::new(super::rich::Adapter::new(u, inv, self.shared.clone()))
    }
    fn field_care(&mut self) -> Box<dyn FieldCare> {
        Box::new(super::care::Adapter::new(self.shared.clone()))
    }
    fn fragment_hits(
        &mut self,
        preset: &str,
        dist: f64,
        rng: &mut Mulberry32,
        prone: bool,
    ) -> Vec<RichHit> {
        medical::fragment_hits(preset, dist, rng, prone, None)
            .into_iter()
            .map(|v| RichHit {
                kind: v["kind"].as_str().unwrap_or("").into(),
                part: v["part"].as_str().map(str::to_owned),
                dmg: n(&v, "dmg"),
                pen: v["pen"].as_f64(),
                bleed: v["bleed"].as_f64(),
                dir: v["dir"].as_array().map(|a| {
                    [
                        a[0].as_f64().unwrap(),
                        a[1].as_f64().unwrap(),
                        a[2].as_f64().unwrap(),
                    ]
                }),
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
        ngc_war::groundwar::infantry::drill_at(t, thr)
    }
    fn role_kit(&self, role: &str) -> Option<String> {
        richmarine::role_kit(role).map(str::to_owned)
    }
    fn pace_speed(&self, pace: &str) -> Option<f64> {
        ai::pace_speed(pace)
    }
    fn release_t(&self) -> f64 {
        carepose::ai_release_t()
    }
    fn cook_s(&self) -> f64 {
        1.0
    }
}

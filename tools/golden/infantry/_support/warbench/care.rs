//! Fixed, fully baked sandbox integration fixture. Production adapters must use their live battle/map context.
use super::{
    host::{Shared, ai_out, n, sync_ai},
    rich,
};
use ngc_infantry::{
    fieldcare as fc,
    inventory::{Inventory, ItemId},
    richmarine,
};
use ngc_war::runaway::sandbox::Ev;
use ngc_war::{
    groundwar::{
        groundsim::*,
        gwmap::{IslandMaps, Isle},
    },
    runaway::rwworld::{sandbox_height, sandbox_island},
};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};
#[derive(Debug, Default)]
pub struct State {
    pub fc: fc::FieldCare,
    pub battles: Vec<fc::CareBattle>,
    pub units: Vec<fc::CareUnit>,
}
#[derive(Debug)]
pub struct Adapter {
    shared: Rc<RefCell<Shared>>,
    state: Rc<RefCell<State>>,
    world: SandboxWorld,
}
impl Adapter {
    pub fn new(shared: Rc<RefCell<Shared>>) -> Self {
        let state = shared.borrow().care.clone();
        Self {
            shared,
            state,
            world: SandboxWorld::new(),
        }
    }
}
#[derive(Debug)]
struct SandboxWorld {
    maps: IslandMaps,
}
impl SandboxWorld {
    fn new() -> Self {
        let mut maps = IslandMaps::new(
            vec![Isle {
                x: 0.0,
                z: 0.0,
                r: 215.0,
            }],
            None,
            None,
        );
        maps.get(0);
        maps.bake_all(&sandbox_height);
        maps.set_obstacles(0, sandbox_island(1980.0).0);
        Self { maps }
    }
    fn at(&self, x: f64, z: f64) -> Option<&ngc_war::groundwar::gwmap::IslandMap> {
        self.maps
            .at(x, z)
            .and_then(|i| self.maps.map(i))
            .filter(|m| m.ready)
    }
}
impl fc::CareWorld for SandboxWorld {
    fn height(&mut self, x: f64, z: f64) -> f64 {
        h_at(&self.maps, &sandbox_height, x, z)
    }
    fn is_water(&mut self, x: f64, z: f64) -> bool {
        self.height(x, z) < 0.15
    }
    fn los(&mut self, a: [f64; 3], b: [f64; 3]) -> bool {
        self.at((a[0] + b[0]) / 2.0, (a[2] + b[2]) / 2.0)
            .is_none_or(|m| {
                m.with_world(&sandbox_height, |w| {
                    w.los(a[0], a[1], a[2], b[0], b[1], b[2])
                })
            })
    }
    fn cover_points(&mut self, x: f64, z: f64, r: f64) -> Vec<Value> {
        self.at(x, z)
            .map(|m| {
                m.with_world(&sandbox_height, |w| {
                    w.cover_points(x, z, r)
                        .iter()
                        .map(|(i, j)| {
                            let c = &w.obstacles[*i].cover[*j];
                            json!({"x":c.x,"y":c.y,"z":c.z,"h":c.h,"nx":c.nx,"nz":c.nz,"ob":i})
                        })
                        .collect()
                })
            })
            .unwrap_or_default()
    }
    fn cover_score(&mut self, c: &Value, t: [f64; 3], eye: f64, high: f64) -> Value {
        self.at(n(c, "x"), n(c, "z"))
            .map(|m| {
                m.with_world(&sandbox_height, |w| {
                    let cp = w
                        .obstacles
                        .iter()
                        .flat_map(|o| &o.cover)
                        .find(|p| p.x == n(c, "x") && p.z == n(c, "z"))
                        .unwrap();
                    let s = w.cover_score(cp, t[0], t[1], t[2], eye, high);
                    json!({"hidden":s.hidden,"canFire":s.can_fire,"facing":s.facing})
                })
            })
            .unwrap_or(json!({"hidden":false,"canFire":true,"facing":0}))
    }
}
fn cid(units: &[fc::CareUnit], id: u64) -> usize {
    units
        .iter()
        .position(|u| u.state["id"].as_u64() == Some(id))
        .unwrap()
}
fn refresh(u: &mut fc::CareUnit, v: &GsUnit) {
    let p = v.mar();
    for (k, v0) in rich::unit(v).as_object().unwrap() {
        u.state[k] = v0.clone();
    }
    if let Some(a) = &p.ai {
        if !u.state["ai"].is_object() {
            u.state["ai"] = json!({});
        }
        sync_ai(&mut u.state["ai"], a);
    }
    if let Some(r) = &mut u.rich {
        rich::write(r, p.rich.as_ref().unwrap().st());
    }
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
}
fn flush(units: &[fc::CareUnit], gs: &mut dyn CareHost) {
    for v in gs.units_mut() {
        if v.mar.is_none() {
            continue;
        }
        let Some(u) = units.iter().find(|u| u.state["id"].as_u64() == Some(v.id)) else {
            continue;
        };
        let p = v.mar_mut();
        if u.state["ai"].is_object() {
            p.ai = Some(ai_out(&u.state["ai"]));
        }
        let c = &u.state["cas"];
        p.cas = if c.is_object() {
            Some(Cas {
                held: !c["held"].is_null() && c["held"] != false,
                carry: c["carry"].as_u64(),
                to_huey: c["toHuey"]
                    .as_array()
                    .map(|a| [a[0].as_f64().unwrap(), a[1].as_f64().unwrap()]),
                walk_ccp: c["walkCCP"] == true,
            })
        } else {
            None
        };
        let c = &u.state["crawl"];
        p.crawl = if c.is_object() {
            Some(Crawl {
                vx: n(c, "vx"),
                vz: n(c, "vz"),
                walk: c["walk"] == true,
            })
        } else {
            None
        };
    }
}
struct Callbacks<'a> {
    gs: &'a mut dyn CareHost,
    island: u64,
    external: Vec<usize>,
}
impl Callbacks<'_> {
    fn id(units: &[fc::CareUnit], i: usize) -> u64 {
        units[i].state["id"].as_u64().unwrap()
    }
    fn done(&mut self, units: &mut [fc::CareUnit], id: u64) {
        if let Some(v) = self.gs.units_mut().iter().find(|v| v.id == id) {
            refresh(&mut units[cid(units, id)], v);
        }
    }
}
fn ev(v: &Value) -> Ev {
    match v {
        Value::Null => Ev::Null,
        Value::Bool(b) => Ev::B(*b),
        Value::Number(n) => Ev::N(n.as_f64().unwrap()),
        Value::String(s) => Ev::S(s.clone()),
        Value::Array(a) => Ev::A(a.iter().map(|v| v.as_f64().unwrap()).collect()),
        _ => panic!("care event object {v}"),
    }
}
fn key(s: &str) -> &'static str {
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
        _ => panic!("care event key {s}"),
    }
}
impl fc::CareHost for Callbacks<'_> {
    fn kill(&mut self, id: usize, why: &str, units: &mut [fc::CareUnit]) {
        flush(units, self.gs);
        let id = Self::id(units, id);
        self.gs.kill(id, why);
        self.done(units, id);
    }
    fn rtd(&mut self, id: usize, k: f64, units: &mut [fc::CareUnit]) -> bool {
        flush(units, self.gs);
        let id = Self::id(units, id);
        let ok = self.gs.rtd(id, k);
        self.done(units, id);
        ok
    }
    fn drag(&mut self, id: usize, x: f64, z: f64, yaw: f64, units: &mut [fc::CareUnit]) {
        flush(units, self.gs);
        let id = Self::id(units, id);
        self.gs.drag(id, x, z, yaw);
        self.done(units, id);
    }
    fn carry(
        &mut self,
        id: usize,
        m: Option<usize>,
        from: Option<usize>,
        units: &mut [fc::CareUnit],
    ) {
        flush(units, self.gs);
        let id = Self::id(units, id);
        self.gs.carry(
            id,
            m.map(|i| Self::id(units, i)),
            from.map(|i| Self::id(units, i)),
        );
        self.done(units, id);
    }
    fn ev(&mut self, e: &'static str, p: Value) {
        self.gs.ev(
            e,
            p.as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (key(k), ev(v)))
                .collect(),
        );
    }
    fn kit_of(
        &mut self,
        id: usize,
        units: &mut [fc::CareUnit],
        inventory: &mut Inventory,
    ) -> Option<ItemId> {
        if units[id].state["ext"] == true {
            return units[id].inventory_root;
        }
        let uid = Self::id(units, id);
        let v = self
            .gs
            .units_mut()
            .iter_mut()
            .find(|u| u.id == uid)
            .unwrap();
        let p = v.mar_mut();
        let root = p
            .kit
            .map(|i| i as usize)
            .or_else(|| units[id].rich.as_ref().map(|r| r.bridge.root))
            .unwrap_or_else(|| {
                inventory.loadout(richmarine::role_kit(&p.role).unwrap_or("rifleman"))
            });
        p.kit = Some(root as u64);
        units[id].inventory_root = Some(root);
        Some(root)
    }
    fn patients(&mut self, _: &fc::CareBattle, _: &mut Vec<fc::CareUnit>) -> Vec<usize> {
        self.gs.patients(self.island);
        self.external.clone()
    }
}
impl FieldCare for Adapter {
    fn step(&mut self, b: usize, island: u64, dt: f64, gs: &mut dyn CareHost) {
        let mut shared = self.shared.borrow_mut();
        let ai = shared
            .ais
            .iter()
            .find(|(i, _)| *i == island)
            .unwrap()
            .1
            .clone();
        let mut state = self.state.borrow_mut();
        while state.battles.len() <= b {
            state.battles.push(fc::CareBattle {
                state: json!({"I":{"id":island,"pad":{"x":0,"z":30}}}),
                squads: vec![],
            });
        }
        {
            let mut a = ai.borrow_mut();
            a.sync_in(gs.units_mut());
            for v in gs.units_mut().iter().filter(|u| u.mar.is_some()) {
                let i = state
                    .units
                    .iter()
                    .position(|u| u.state["id"].as_u64() == Some(v.id))
                    .unwrap_or_else(|| {
                        state.units.push(fc::CareUnit {
                            state: json!({}),
                            rich: None,
                            medical: None,
                            inventory_root: None,
                        });
                        state.units.len() - 1
                    });
                let u = &mut state.units[i];
                if let Some((_, r)) = shared.rich.iter().find(|(id, _)| *id == v.id) {
                    u.rich = Some(r.borrow().clone());
                }
                if let Some((_, m)) = a.members.iter().find(|(id, _)| *id == v.id) {
                    u.state["ai"] = a.core.member(*m)["ai"].clone();
                }
                refresh(u, v);
            }
            let sqs = a.core.state["squads"].as_array().unwrap();
            for (si, s) in sqs.iter().enumerate() {
                let members = s["members"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|i| {
                        cid(
                            &state.units,
                            a.core.member(i.as_u64().unwrap() as usize)["id"]
                                .as_u64()
                                .unwrap(),
                        )
                    })
                    .collect::<Vec<_>>();
                if state.battles[b].squads.len() <= si {
                    state.battles[b].squads.push(fc::CareSquad {
                        state: s.clone(),
                        members: vec![],
                        jobs: vec![],
                        care: None,
                        jobs_set: false,
                        care_set: false,
                    });
                }
                let sq = &mut state.battles[b].squads[si];
                sq.state = s.clone();
                sq.members = members;
            }
        }
        let mut external = vec![];
        for ext in &shared.external {
            let i = state
                .units
                .iter()
                .position(|u| u.state["id"] == ext.state["id"])
                .unwrap_or_else(|| {
                    state.units.push(ext.clone());
                    state.units.len() - 1
                });
            state.units[i] = ext.clone();
            external.push(i);
        }
        let mut rng = gs.rng().clone();
        let State { fc, battles, units } = &mut *state;
        let mut cb = Callbacks {
            gs,
            island,
            external,
        };
        fc.step(
            &mut battles[b],
            dt,
            units,
            &mut shared.inventory,
            &mut rng,
            &mut self.world,
            &mut cb,
        );
        *cb.gs.rng() = rng;
        flush(units, cb.gs);
        {
            let mut a = ai.borrow_mut();
            for (si, sq) in battles[b].squads.iter().enumerate() {
                let members = a.core.squad(si)["members"].clone();
                *a.core.squad_mut(si) = sq.state.clone();
                a.core.squad_mut(si)["members"] = members;
            }
            for (id, m) in a.members.clone() {
                if let Some(u) = units.iter().find(|u| u.state["id"].as_u64() == Some(id)) {
                    a.core.member_mut(m)["ai"] = u.state["ai"].clone();
                }
            }
        }
        for u in units.iter() {
            if let Some(r) = &u.rich {
                let id = u.state["id"].as_u64().unwrap();
                if let Some((_, out)) = shared.rich.iter().find(|(i, _)| *i == id) {
                    *out.borrow_mut() = r.clone();
                }
            }
        }
        for ext in &mut shared.external {
            if let Some(u) = units.iter().find(|u| u.state["id"] == ext.state["id"]) {
                *ext = u.clone();
            }
        }
    }
}
// Preserve all care fields for assertions, instead of the native war's intentionally narrow Cas view.
pub fn casualty(shared: &Shared, id: u64) -> Value {
    let s = shared.care.borrow();
    s.units
        .iter()
        .find(|u| u.state["id"].as_u64() == Some(id))
        .map(|u| u.state["cas"].clone())
        .unwrap_or(Value::Null)
}
pub fn ccp(shared: &Shared) -> Value {
    let mut s = shared.care.borrow_mut();
    let State { fc, battles, .. } = &mut *s;
    fc.ccp(&mut battles[0], None, &mut SandboxWorld::new())
}

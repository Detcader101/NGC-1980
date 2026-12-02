use ngc_core::{jsmath as m, rng::Mulberry32};
use ngc_golden::{Acc, Golden, Tol, f64_of};
use ngc_infantry::{
    fieldcare::{CareBattle, CareHost, CareId, CareJob, CareRich, CareSquad, CareUnit, CareWorld, FieldCare},
    inventory::Inventory,
    medical::Medical,
    richmarine::{RichMarine, soldier_mods},
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
struct World {
    spec: Value,
    calls: Vec<Value>,
}
impl World {
    fn h(&self, x: f64, z: f64) -> f64 {
        n(&self.spec, "slopeX") * x + n(&self.spec, "slopeZ") * z
    }
    fn record(&mut self, f: &str, a: Value, r: Value) -> Value {
        self.calls.push(json!({"f":f,"a":a,"r":r}));
        r
    }
}
impl CareWorld for World {
    fn height(&mut self, x: f64, z: f64) -> f64 {
        let h = self.h(x, z);
        self.record("height", json!([x, z]), json!(h));
        h
    }
    fn is_water(&mut self, x: f64, z: f64) -> bool {
        let r = self.spec["water"] == true && x > 0.0;
        self.record("isWater", json!([x, z]), json!(r));
        r
    }
    fn los(&mut self, a: [f64; 3], b: [f64; 3]) -> bool {
        let r = self.spec["hidden"] != true;
        self.record("los", json!([a[0], a[1], a[2], b[0], b[1], b[2]]), json!(r));
        r
    }
    fn cover_points(&mut self, x: f64, z: f64, r: f64) -> Vec<Value> {
        self.record(
            "coverPoints",
            json!([x, z, r, []]),
            json!([{"x":x+1.0,"z":z+1.0,"h":0.8},{"x":x-3.0,"z":z-1.0,"h":1.2}]),
        )
        .as_array()
        .unwrap()
        .clone()
    }
    fn cover_score(&mut self, cp: &Value, thr: [f64; 3], eye: f64, w: f64) -> Value {
        self.record(
            "coverScore",
            json!([cp, thr[0], thr[1], thr[2], eye, w]),
            json!({"hidden":self.spec["hidden"]==true}),
        )
    }
}
struct Host {
    calls: Vec<Value>,
    spec: Value,
    shared: Vec<Rc<RefCell<RichMarine>>>,
}
impl Host {
    fn assert_callback_borrows_are_free(&self) {
        for r in &self.shared {
            drop(r.borrow_mut());
        }
    }
}
impl<R: CareRich> CareHost<R> for Host {
    fn kill(&mut self, id: CareId, why: &str, units: &mut [CareUnit<R>]) {
        self.assert_callback_borrows_are_free();
        self.calls.push(json!({"f":"kill","a":[units[id].state["id"],why]}));
        units[id].state["alive"] = false.into();
        units[id].state["able"] = false.into();
        units[id].state["body"]["alive"] = false.into();
    }
    fn rtd(&mut self, id: CareId, k: f64, units: &mut [CareUnit<R>]) -> bool {
        self.assert_callback_borrows_are_free();
        self.calls.push(json!({"f":"rtd","a":[units[id].state["id"],k]}));
        let hp = &units[id].state["body"]["hp"];
        let tot =
            ["head", "thorax", "stomach", "armL", "armR", "legL", "legR"].into_iter().fold(0.0, |a, p| a + n(hp, p))
                / 440.0;
        let ok = tot > k && n(hp, "legL") > 0.0 && n(hp, "legR") > 0.0;
        if ok {
            units[id].state["able"] = true.into();
            units[id].state["body"]["able"] = true.into();
        }
        ok
    }
    fn drag(&mut self, id: CareId, x: f64, z: f64, yaw: f64, units: &mut [CareUnit<R>]) {
        self.assert_callback_borrows_are_free();
        self.calls.push(json!({"f":"drag","a":[units[id].state["id"],x,z,yaw]}));
        units[id].state["x"] = x.into();
        units[id].state["z"] = z.into();
        units[id].state["yaw"] = yaw.into();
        units[id].state["y"] = (n(&self.spec, "slopeX") * x + n(&self.spec, "slopeZ") * z).into();
    }
    fn carry(&mut self, id: CareId, medic: Option<CareId>, from: Option<CareId>, units: &mut [CareUnit<R>]) {
        self.assert_callback_borrows_are_free();
        self.calls.push(json!({"f":"carry","a":[units[id].state["id"],medic.map(|i|units[i].state["id"].clone()),from.map(|i|units[i].state["id"].clone())]}));
        if let Some(p) = medic.or(from) {
            units[id].state["x"] = (n(&units[p].state, "x") + 0.2).into();
            units[id].state["z"] = (n(&units[p].state, "z") + 0.2).into();
            units[id].state["y"] = (n(&units[p].state, "y") + if medic.is_some() { 0.7 } else { 0.0 }).into();
        }
    }
    fn ev(&mut self, e: &'static str, props: Value) {
        self.assert_callback_borrows_are_free();
        self.calls.push(json!({"f":"ev","a":[e,props]}));
    }
    fn kit_of(&mut self, id: CareId, units: &mut [CareUnit<R>], inv: &mut Inventory) -> Option<usize> {
        self.assert_callback_borrows_are_free();
        if units[id].inventory_root.is_none() {
            units[id].inventory_root =
                Some(inv.loadout(if units[id].state["role"] == "doc" { "corpsman" } else { "rifleman" }));
        }
        let root = units[id].inventory_root.unwrap();
        self.assert_callback_borrows_are_free();
        self.calls.push(json!({"f":"kitOf","a":[units[id].state["id"]],"r":inv.items[root].data["uid"]}));
        Some(root)
    }
    fn patients(&mut self, _b: &CareBattle, units: &mut Vec<CareUnit<R>>) -> Vec<CareId> {
        self.assert_callback_borrows_are_free();
        self.calls.push(json!({"f":"patients","a":[0]}));
        units.iter().enumerate().filter_map(|(i, u)| if u.state["ext"] == true { Some(i) } else { None }).collect()
    }
}
fn job(v: &Value) -> Option<CareJob> {
    if v.is_null() {
        None
    } else {
        Some(CareJob {
            medic: v["medic"].as_u64().unwrap() as usize,
            patient: v["patient"].as_u64().unwrap() as usize,
            state: v["state"].clone(),
        })
    }
}
fn job_json(j: &CareJob) -> Value {
    json!({"medic":j.medic,"patient":j.patient,"state":j.state})
}
fn snapshot(
    fc: &FieldCare,
    b: &CareBattle,
    units: &[CareUnit],
    inv: &Inventory,
    rng: &Mulberry32,
    allocation: u64,
    host: &Host,
    world: &World,
    last: &Value,
) -> Value {
    json!({"units":units.iter().map(|u|{let mut state=u.state.clone();let body=state.as_object_mut().unwrap().remove("body").unwrap_or(Value::Null);let med=u.medical();json!({"state":state,"body":body,"medical":med.map(|m|&m.state),"rich":u.rich.as_ref().map(|r|json!({"mods":r.state["mods"],"rng":r.rifleman.rng.state()})),"inventory":u.inventory_root.map(|i|inv.snapshot(i)),"rng":if u.state["ext"]==true{u.medical.as_ref().map(|m|m.rng.state())}else{None}})}).collect::<Vec<_>>(),"battle":{"state":b.state,"squads":b.squads.iter().map(|s|json!({"state":s.state,"members":s.members,"jobs":s.jobs.iter().map(job_json).collect::<Vec<_>>(),"care":s.care.as_ref().map(job_json),"jobsSet":s.jobs_set,"careSet":s.care_set})).collect::<Vec<_>>()},"fc":fc.state,"rng":rng.state(),"allocation":[inv.allocation,allocation],"calls":host.calls,"worldCalls":world.calls,"last":last})
}
fn restore(s: &Value) -> (FieldCare, CareBattle, Vec<CareUnit>, Inventory, Mulberry32, u64) {
    let mut inv = Inventory::default();
    let mut units = vec![];
    for u in s["units"].as_array().unwrap() {
        let root = if u["inventory"].is_null() { None } else { Some(inv.restore(&u["inventory"])) };
        let mut state = u["state"].clone();
        if !u["body"].is_null() {
            state["body"] = u["body"].clone();
        }
        let (mut rich, mut medical) = (None, None);
        if !u["rich"].is_null() {
            let mut r = RichMarine::new(&state, &mut Inventory::default(), None, &mut ItemAllocator::default());
            r.bridge.root = root.unwrap();
            r.state["mods"] = u["rich"]["mods"].clone();
            r.rifleman.rng = Mulberry32::new(u["rich"]["rng"].as_u64().unwrap() as u32);
            r.medical.load_snapshot(u["medical"].clone(), r.rifleman.rng.state());
            rich = Some(r);
        } else if !u["medical"].is_null() {
            let mut m = Medical::new(&json!({"massKg":u["medical"]["massKg"]}), 0);
            m.load_snapshot(u["medical"].clone(), u["rng"].as_u64().unwrap() as u32);
            medical = Some(m);
        }
        units.push(CareUnit { state, rich, medical, inventory_root: root });
    }
    inv.allocation = s["allocation"][0].as_u64().unwrap();
    let b = CareBattle {
        state: s["battle"]["state"].clone(),
        squads: s["battle"]["squads"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| CareSquad {
                state: s["state"].clone(),
                members: s["members"].as_array().unwrap().iter().map(|i| i.as_u64().unwrap() as usize).collect(),
                jobs: s["jobs"].as_array().unwrap().iter().map(|j| job(j).unwrap()).collect(),
                care: job(&s["care"]),
                jobs_set: s["jobsSet"] == true,
                care_set: s["careSet"] == true,
            })
            .collect(),
    };
    let mut fc = FieldCare::new();
    fc.state = s["fc"].clone();
    fc.pause = fc.state["pause"] == true;
    (fc, b, units, inv, Mulberry32::new(s["rng"].as_u64().unwrap() as u32), s["allocation"][1].as_u64().unwrap())
}
#[test]
fn whole_fieldcare_isolated_states_and_callback_sequence() {
    replay_fieldcare(false);
}
#[test]
fn shared_fieldcare_isolated_states_and_reentrant_callback_sequence() {
    replay_fieldcare(true);
}
fn replay_fieldcare(shared: bool) {
    let mut restored = Acc::new("fieldcare constructors/isolated restore", Tol::EXACT);
    let mut out = Acc::new("fieldcare whole loop/state/world/callbacks", Tol::DEFAULT);
    let mut steps = 0;
    for c in Golden::load("infantry/fieldcare.reference.json").cases() {
        let initial = &c["steps"][0]["state"]["fc"];
        restored.json(&FieldCare::new().state, initial, &format!("{} constructor", c["name"]));
        for (i, step) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{}/{i}", c["name"]);
            let state = &step["state"];
            let (mut fc, mut battle, mut units, mut inv, mut rng, allocation) = restore(state);
            let spec = c["input"].get("world").cloned().unwrap_or(json!({}));
            let mut host =
                Host { spec: spec.clone(), calls: state["calls"].as_array().unwrap().clone(), shared: Vec::new() };
            let mut world = World { spec, calls: state["worldCalls"].as_array().unwrap().clone() };
            let mut last = state["last"].clone();
            restored.json(
                &snapshot(&fc, &battle, &units, &inv, &rng, allocation, &host, &world, &last),
                state,
                &format!("{at} restore"),
            );
            host.calls.clear();
            world.calls.clear();
            let cmd = &step["input"];
            match cmd["op"].as_str() {
                Some("advance") => {
                    let dt = f64_of(&cmd["dt"]);
                    for u in &mut units {
                        let moving = u.state["moving"] == true;
                        if let Some(r) = &mut u.rich {
                            r.medical.with_shared_rng(&mut r.rifleman.rng, |m| {
                                m.update_with_inventory(dt, &json!({"moving":moving}), &mut inv)
                            });
                            soldier_mods(&r.medical, &mut r.state["mods"]);
                        } else if let Some(m) = &mut u.medical {
                            m.update_with_inventory(dt, &json!({"moving":moving}), &mut inv);
                        }
                        if let Some(root) = u.inventory_root {
                            inv.prune(root);
                        }
                        if u.state["able"] == true && u.state["ai"]["move"].is_array() {
                            let target = &u.state["ai"]["move"];
                            let dx = f64_of(&target[0]) - n(&u.state, "x");
                            let dz = f64_of(&target[1]) - n(&u.state, "z");
                            let l = m::hypot2(dx, dz);
                            if l > 0.1 {
                                let v = m::min(u.state["ai"]["paceV"].as_f64().unwrap_or(2.0), l / dt);
                                u.state["x"] = (n(&u.state, "x") + dx / l * v * dt).into();
                                u.state["z"] = (n(&u.state, "z") + dz / l * v * dt).into();
                            }
                        }
                        if u.state["crawl"].is_object() {
                            u.state["x"] = (n(&u.state, "x") + n(&u.state["crawl"], "vx") * dt).into();
                            u.state["z"] = (n(&u.state, "z") + n(&u.state["crawl"], "vz") * dt).into();
                        }
                    }
                    last = Value::Null;
                }
                Some("patch") => {
                    if let Some(p) = cmd["medical"].as_array() {
                        for entry in p {
                            let i = entry[0].as_u64().unwrap() as usize;
                            let m = units[i].medical_mut().unwrap();
                            for (k, v) in entry[1].as_object().unwrap() {
                                m.state[k] = v.clone();
                            }
                        }
                    }
                    if let Some(p) = cmd["units"].as_array() {
                        for entry in p {
                            let i = entry[0].as_u64().unwrap() as usize;
                            for (k, v) in entry[1].as_object().unwrap() {
                                units[i].state[k] = v.clone();
                            }
                        }
                    }
                    if let Some(p) = cmd["squad"].as_object() {
                        for (k, v) in p {
                            battle.squads[0].state[k] = v.clone();
                        }
                    }
                    if let Some(p) = cmd["cas"].as_array() {
                        for entry in p {
                            let i = entry[0].as_u64().unwrap() as usize;
                            if !units[i].state["cas"].is_object() {
                                units[i].state["cas"] = json!({});
                            }
                            for (k, v) in entry[1].as_object().unwrap() {
                                units[i].state["cas"][k] = v.clone();
                            }
                        }
                    }
                    if let Some(pause) = cmd["pause"].as_bool() {
                        fc.pause = pause;
                        fc.state["pause"] = pause.into();
                    }
                    last = Value::Null;
                }
                Some("jobs") => {
                    battle.squads[0].jobs = cmd["jobs"].as_array().unwrap().iter().map(|j| job(j).unwrap()).collect();
                    battle.squads[0].jobs_set = true;
                    last = Value::Null;
                }
                Some("selfTreatment") => {
                    let i = cmd["unit"].as_u64().unwrap() as usize;
                    let root = units[i].inventory_root.unwrap();
                    let it = inv.find(root, |_, it, _| it.data["id"] == "dressing_field").unwrap();
                    let request =
                        json!({"item":inv.snapshot(it),"region":"legL","by":{"self":true,"skill":"rifleman"}});
                    last = if let Some(r) = &mut units[i].rich {
                        r.medical.with_shared_rng(&mut r.rifleman.rng, |m| m.start_treatment(&request))
                    } else {
                        units[i].medical.as_mut().unwrap().start_treatment(&request)
                    };
                }
                Some("ccp") => {
                    let sq = if cmd["noSquad"] == true { None } else { Some(battle.squads[0].clone()) };
                    last = fc.ccp(&mut battle, sq.as_ref(), &mut world);
                }
                _ => {
                    if shared {
                        let mut borrowed: Vec<CareUnit<Rc<RefCell<RichMarine>>>> = std::mem::take(&mut units)
                            .into_iter()
                            .map(|u| CareUnit {
                                state: u.state,
                                rich: u.rich.map(|r| Rc::new(RefCell::new(r))),
                                medical: u.medical,
                                inventory_root: u.inventory_root,
                            })
                            .collect();
                        host.shared = borrowed.iter().filter_map(|u| u.rich.clone()).collect();
                        let identities: Vec<_> = host.shared.iter().map(Rc::as_ptr).collect();
                        fc.step(
                            &mut battle,
                            f64_of(&cmd["dt"]),
                            &mut borrowed,
                            &mut inv,
                            &mut rng,
                            &mut world,
                            &mut host,
                        );
                        assert_eq!(
                            identities,
                            host.shared.iter().map(Rc::as_ptr).collect::<Vec<_>>(),
                            "care retains actual host models"
                        );
                        host.assert_callback_borrows_are_free();
                        host.shared.clear();
                        units = borrowed
                            .into_iter()
                            .map(|u| CareUnit {
                                state: u.state,
                                rich: u.rich.map(|r| {
                                    Rc::try_unwrap(r).expect("care must not retain a hidden model handle").into_inner()
                                }),
                                medical: u.medical,
                                inventory_root: u.inventory_root,
                            })
                            .collect();
                    } else {
                        fc.step(&mut battle, f64_of(&cmd["dt"]), &mut units, &mut inv, &mut rng, &mut world, &mut host);
                    }
                    last = Value::Null;
                }
            }
            out.json(&snapshot(&fc, &battle, &units, &inv, &rng, allocation, &host, &world, &last), &step["next"], &at);
            steps += 1;
        }
    }
    println!("{steps} independently restored field-care operations");
    assert!(restored.report());
    assert!(out.report());
}

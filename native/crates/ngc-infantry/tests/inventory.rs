use ngc_golden::{Golden, Tol, Value, compare, f64_of};
use ngc_infantry::{
    inventory::{self as i, Inventory, ItemId, Place, Stored},
    items,
};
use serde_json::json;

fn tree(label: &str, got: &Value, want: &Value, numbers: &mut (Vec<f64>, Vec<f64>)) {
    match want {
        Value::Number(_) => {
            assert!(got.is_number(), "{label}: expected number, got {got}");
            numbers.0.push(f64_of(got));
            numbers.1.push(f64_of(want));
        }
        Value::Array(values) => {
            let actual = got.as_array().unwrap_or_else(|| panic!("{label}: expected array, got {got}"));
            assert_eq!(actual.len(), values.len(), "{label}: array length");
            for (i, (actual, expected)) in actual.iter().zip(values).enumerate() {
                tree(&format!("{label}/{i}"), actual, expected, numbers);
            }
        }
        Value::Object(values) => {
            let actual = got.as_object().unwrap_or_else(|| panic!("{label}: expected object, got {got}"));
            assert_eq!(actual.keys().collect::<Vec<_>>(), values.keys().collect::<Vec<_>>(), "{label}: keys");
            for (k, v) in values {
                tree(&format!("{label}/{k}"), &actual[k], v, numbers);
            }
        }
        _ => assert_eq!(got, want, "{label}"),
    }
}
fn checked(label: &str, got: Value, want: &Value, tol: Tol, total: &mut (Vec<f64>, Vec<f64>)) {
    let mut values = (Vec::new(), Vec::new());
    tree(label, &got, want, &mut values);
    compare(label, &values.0, &values.1, tol).assert_ok();
    total.0.extend(values.0);
    total.1.extend(values.1);
}
fn report(label: &str, values: &(Vec<f64>, Vec<f64>), tol: Tol) {
    let stats = compare(label, &values.0, &values.1, tol);
    println!("{}", stats.summary());
    stats.assert_ok();
}
#[test]
fn items_all_golden_inputs() {
    let mut exact = (vec![], vec![]);
    let mut trig = (vec![], vec![]);
    for c in Golden::load("infantry/items.reference.json").cases() {
        let args = &c["input"]["args"];
        let f = c["input"]["fn"].as_str().unwrap();
        let got = match f {
            "approxVelocity" => Value::from(items::approx_velocity(args[0].as_str().unwrap(), f64_of(&args[1]), None)),
            "hasTag" => Value::from(items::has_tag(&args[0], args[1].as_str().unwrap())),
            other => items::catalogue()[other].clone(),
        };
        if f == "approxVelocity" {
            checked(c["name"].as_str().unwrap(), got, &c["output"], Tol::DEFAULT, &mut trig);
        } else {
            checked(c["name"].as_str().unwrap(), got, &c["output"], Tol::EXACT, &mut exact);
        }
    }
    report("item declarations and tags", &exact, Tol::EXACT);
    report("item velocity", &trig, Tol::DEFAULT);
}
struct Replay {
    inv: Inventory,
    root: ItemId,
    loose: Vec<ItemId>,
    last: Value,
}
impl Replay {
    fn restore(v: &Value) -> Self {
        let mut inv = Inventory::default();
        let root = inv.restore(&v["root"]);
        let loose = v["loose"].as_array().unwrap().iter().map(|v| inv.restore(v)).collect();
        inv.allocation = v["allocation"].as_u64().unwrap();
        Self { inv, root, loose, last: v["last"].clone() }
    }
    fn read(&self) -> Value {
        let parents: Vec<_> = self
            .inv
            .walk(self.root)
            .iter()
            .map(|&it| {
                let p = self.inv.items[it].parent.as_ref().unwrap();
                let mut v =
                    json!({"uid":self.inv.items[it].data["uid"],"parent":self.inv.items[p.container].data["uid"]});
                match &p.place {
                    Place::Slot(s) => v["slot"] = s.clone().into(),
                    Place::Grid(g) => v["grid"] = (*g).into(),
                }
                v
            })
            .collect();
        json!({"root":self.inv.snapshot(self.root),"loose":self.loose.iter().map(|&o|self.inv.snapshot(o)).collect::<Vec<_>>(),"last":self.last,"allocation":self.inv.allocation,"weight":self.inv.weight(self.root),"parents":parents})
    }
    fn step(&mut self, c: &Value) {
        let gun = self.inv.slot(self.root, "primary").unwrap();
        self.last=match c["op"].as_str().unwrap(){
 "load"=>self.inv.load_mag(self.loose[1],self.loose[if c["tracer"]==true{2}else{0}],f64_of(&c["n"])),
 "pop"=>self.inv.mag_pop(self.loose[1]).map(Value::from).unwrap_or(Value::Null),
 "unload"=>{let(stacks,seconds)=self.inv.unload_mag(self.loose[1]);let v=json!({"stacks":stacks.iter().map(|&o|self.inv.snapshot(o)).collect::<Vec<_>>(),"seconds":seconds});self.loose.extend(stacks);v},
 "store"=>{let index=c["index"].as_u64().unwrap()as usize;let got=self.inv.auto_store(self.root,self.loose[index],None);let v=match got{None=>Value::Null,Some(Stored::Merged(o))=>json!({"merged":self.inv.snapshot(o)}),Some(Stored::Slot(s))=>json!({"slot":s}),Some(Stored::Container(o,f))=>json!({"container":self.inv.snapshot(o),"g":f.g,"x":f.x,"y":f.y,"r":f.r})};if !v.is_null(){self.loose.remove(index);}v},
 "reload"=>self.inv.reload(self.root,gun).map(|r|json!({"mag":self.inv.snapshot(r.mag),"old":r.old.map(|o|self.inv.snapshot(o)),"dropped":r.dropped.map(|o|self.inv.snapshot(o))})).unwrap_or(Value::Null),
 "bind"=>{let k=c["key"].as_u64().unwrap()as usize;self.inv.bind_quick(self.root,k,Some(gun));self.inv.quick(self.root,k).map(|o|self.inv.items[o].data["uid"].clone()).unwrap_or(Value::Null)},
 "split"=>{let it=self.inv.split(self.loose[0],f64_of(&c["n"]));if let Some(it)=it{self.loose.push(it);}it.map(|o|self.inv.snapshot(o)).unwrap_or(Value::Null)},
 "hide"=>{self.inv.hide_contents(self.inv.slot(self.root,"pack").unwrap());Value::Null},
 "search"=>Value::from(self.inv.search_step(self.inv.slot(self.root,"pack").unwrap(),f64_of(&c["dt"]))),
 "cycle"=>Value::from(self.inv.place_error(self.inv.slot(self.root,"pack").unwrap(),0,self.root,0.0,0.0,0.0)),_=>panic!("unknown inventory step")};
    }
}
#[test]
fn inventory_isolated_steps() {
    let mut exact = (vec![], vec![]);
    let mut steps = 0;
    for case in Golden::load("infantry/inventory.reference.json").cases() {
        if let Some(states) = case["steps"].as_array() {
            for (index, step) in states.iter().enumerate() {
                let mut replay = Replay::restore(&step["state"]);
                checked("restore", replay.read(), &step["state"], Tol::EXACT, &mut exact);
                replay.step(&step["input"]);
                checked(&format!("{}/{index}", case["name"]), replay.read(), &step["next"], Tol::EXACT, &mut exact);
                steps += 1;
            }
            let state = &states[0]["state"];
            let mut inv = Inventory { allocation: state["root"]["uid"].as_u64().unwrap(), ..Inventory::default() };
            let root = inv.loadout(case["input"]["loadout"].as_str().unwrap());
            checked("fresh loadout", inv.snapshot(root), &state["root"], Tol::EXACT, &mut exact);
        } else {
            let a = &case["input"]["args"];
            let got = match case["input"]["fn"].as_str().unwrap() {
                "encumbrance" => i::encumbrance(f64_of(&a[0]), f64_of(&a[1])),
                "pandolfWatts" => Value::from(i::pandolf_watts(
                    f64_of(&a[0]),
                    f64_of(&a[1]),
                    f64_of(&a[2]),
                    f64_of(&a[3]),
                    f64_of(&a[4]),
                )),
                _ => panic!(),
            };
            checked(case["name"].as_str().unwrap(), got, &case["output"], Tol::EXACT, &mut exact);
        }
    }
    assert_eq!(steps, 52);
    report("inventory isolated state, parents and weight", &exact, Tol::EXACT);
}
#[test]
fn seeded_loot_and_rw() {
    use ngc_core::rng::Mulberry32;
    let mut exact = (vec![], vec![]);
    for case in Golden::load("infantry/inventory-more.reference.json").cases() {
        let a = &case["input"];
        let mut inv = Inventory::default();
        let mut rng = Mulberry32::new(a["seed"].as_u64().unwrap() as u32);
        let kind = a["kind"].as_str().unwrap();
        let root = if kind == "rw" {
            inv.loadout_rw(|| rng.next_f64())
        } else {
            inv.fill_crate(kind, || rng.next_f64(), a["hidden"].as_bool().unwrap())
        };
        let uid = |o: ItemId| inv.items[o].data["uid"].clone();
        let got = json!({"root":inv.snapshot(root),"allocation":inv.allocation,"rng":rng.state(),"queries":{"weight":inv.weight(root),"rounds":(["556","762n","45","rw"].map(|c|inv.count_rounds(root,c))),"containers":inv.containers(root).into_iter().map(uid).collect::<Vec<_>>(),"armour":inv.armour(root).into_iter().map(uid).collect::<Vec<_>>()}});
        checked(case["name"].as_str().unwrap(), got, &case["output"], Tol::EXACT, &mut exact);
    }
    report("seeded inventory construction", &exact, Tol::EXACT);
}
// tools/medinvbench.mjs sections 5 and 6, with the source thresholds unchanged.
// The two assertions calling createMedical/BUDDY stay with the medical batch.
#[test]
fn medinvbench_inventory_assertions() {
    let mut inv = Inventory::default();
    let e = json!({});
    for (id, w) in [("m16a1", 2.89), ("m60", 10.5), ("m72a2", 2.3), ("m67", 0.4)] {
        let it = inv.new_item(id, &e);
        assert_eq!(inv.weight(it), w);
    }
    let mag = inv.new_item("mag_m16_20", &json!({"fill":"M193","rounds":20}));
    assert!((inv.weight(mag) - 0.318).abs() < 0.02);
    let full = inv.new_item("canteen_1qt", &e);
    assert!((inv.weight(full) - 1.08).abs() < 0.05);
    for (name, lo, hi, flo, fhi) in [
        ("rifleman", 25.0, 35.0, 15.0, 23.0),
        ("grenadier", 24.0, 35.0, 15.0, 24.0),
        ("corpsman", 22.0, 33.0, 14.0, 23.0),
        ("mg", 30.0, 45.0, 22.0, 32.0),
    ] {
        let s = inv.loadout(name);
        let kg = inv.weight(s) + 3.6;
        let pack = inv.slot(s, "pack").map(|o| inv.weight(o)).unwrap_or(0.0);
        let sec = inv.slot(s, "secondary").map(|o| inv.weight(o)).unwrap_or(0.0);
        let fight = kg - pack - sec;
        assert!(kg >= lo && kg <= hi, "{name}: {kg}");
        assert!(fight >= flo && fight <= fhi, "{name}: {fight}");
    }
    let w = i::pandolf_watts(75.0, 30.0, 1.34, 0.0, 1.0);
    assert!(w > 380.0 && w < 480.0);
    let en = i::encumbrance(30.0, 75.0);
    assert_eq!(en["state"], "APPROACH LOAD");
    assert_eq!(en["canSprint"], true);
    let pouch = inv.new_item("pouch_ammo", &e);
    let mut placed = vec![];
    for _ in 0..4 {
        let mag = inv.new_item("mag_m16_20", &json!({"fill":"M193","rounds":20}));
        let f = inv.find_free(pouch, mag, true, None);
        placed.push(f.is_some_and(|f| inv.place_in(pouch, f.g, mag, f.x, f.y, f.r).is_empty()));
    }
    assert_eq!(placed, [true, true, true, false]);
    let gr = inv.new_item("m67", &e);
    assert_eq!(inv.find_free(pouch, gr, true, None).unwrap().g, 3);
    let dressing = inv.new_item("dressing_field", &e);
    assert!(inv.find_free(pouch, dressing, true, None).is_none());
    let pack = inv.new_item("alice_medium", &e);
    let rifle = inv.new_item("m16a1", &e);
    assert!(inv.place_in(pack, 0, rifle, 0.0, 0.0, 0.0).is_empty());
    let law = inv.new_item("m72a2", &e);
    assert!(!inv.place_error(pack, 1, law, 0.0, 0.0, 1.0).is_empty());
    let mag = inv.new_item("mag_m16_30", &e);
    assert!(inv.place_in(pack, 1, mag, 0.0, 0.0, 1.0).is_empty() && inv.dims(mag).0 == 2.0);
    let pack2 = inv.new_item("alice_medium", &e);
    assert_eq!(inv.place_error(pack, 0, pack2, 0.0, 2.0, 0.0), "DOESN'T FIT HERE");
    let ifak = inv.new_item("ifak", &e);
    inv.place_in(pack, 0, ifak, 0.0, 2.0, 0.0);
    let tq = inv.new_item("tq_cat", &e);
    assert!(inv.place_in(ifak, 0, tq, 0.0, 0.0, 0.0).is_empty() && inv.is_within(tq, pack));
    assert!(
        inv.place_error(ifak, 0, ifak, 1.0, 0.0, 0.0) == "INSIDE ITSELF"
            || inv.place_error(ifak, 0, pack, 0.0, 0.0, 0.0) == "INSIDE ITSELF"
    );
    let st = inv.new_item("r_m193", &json!({"n":60}));
    let half = inv.split(st, 25.0).unwrap();
    assert!(inv.num(st, "n") == 35.0 && inv.num(half, "n") == 25.0);
    inv.merge(half, st);
    assert!(inv.num(st, "n") == 60.0 && inv.num(half, "n") == 0.0);
    let m1 = inv.new_item("mag_m16_20", &e);
    let m2 = inv.new_item("mag_m16_20", &e);
    let loose = inv.new_item("r_m193", &json!({"n":60}));
    let band = inv.new_item("bando_m193", &e);
    let t1 = f64_of(&inv.load_mag(m1, loose, f64::INFINITY)["seconds"]);
    let t2 = f64_of(&inv.load_mag(m2, band, f64::INFINITY)["seconds"]);
    assert!(t1 > t2 * 2.5);
    let mag = inv.new_item("mag_m16_20", &e);
    inv.mag_push(mag, "M193", 17.0);
    inv.mag_push(mag, "M196", 3.0);
    assert_eq!(inv.mag_pop(mag).as_deref(), Some("M196"));
    assert_eq!(inv.mag_count(mag), 19.0);
    let mag = inv.new_item("mag_m16_20", &e);
    let src = inv.new_item("r_m80", &json!({"n":10}));
    assert_eq!(inv.load_mag(mag, src, f64::INFINITY)["error"], "WRONG CALIBRE");
    let s = inv.loadout("rifleman");
    let w0 = inv.weight(s);
    let saved = serde_json::to_string(&inv.snapshot(s)).unwrap();
    let loaded = inv.restore(&serde_json::from_str(&saved).unwrap());
    assert!((inv.weight(loaded) - w0).abs() < 1e-9);
    let weapon = inv.slot(s, "primary").unwrap();
    let mag = inv.slot(weapon, "mag").unwrap();
    for _ in 0..20 {
        inv.mag_pop(mag);
    }
    let r = inv.reload(s, weapon).unwrap();
    assert_eq!(inv.mag_count(inv.slot(weapon, "mag").unwrap()), 20.0);
    assert!(inv.items[r.old.unwrap()].parent.is_some() && r.dropped.is_none());
    let mut rng = ngc_core::rng::Mulberry32::new(3);
    let c = inv.fill_crate("crate_med", || rng.next_f64(), true);
    let n = inv.walk(c).len();
    let mut t = 0.0;
    while inv.search_step(c, 0.1) > 0 {
        t += 0.1;
    }
    assert!(inv.items[c].data["searched"] == true && t > n as f64 * 0.6);
    let c = inv.loadout("corpsman");
    let bag = inv.walk(c).into_iter().find(|&o| inv.items[o].data["id"] == "unit1_bag").unwrap();
    assert!(inv.walk(bag).len() >= 10);
    assert_eq!(inv.walk(c).into_iter().filter(|&o| inv.items[o].data["id"] == "morphine").count(), 2);
}

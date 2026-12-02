use ngc_core::rng::Mulberry32;
use ngc_golden::{Golden, Tol, Value, compare, f64_of};
use ngc_infantry::medical::{self as m, Medical};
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
fn read(m: &Medical) -> Value {
    json!({"medical":m.state,"rng":m.rng.state(),"derived":{"vitals":m.vitals(),"mods":m.mods(),"summary":m.summary()}})
}
#[test]
fn medical_all_golden_inputs() {
    let mut arithmetic = (vec![], vec![]);
    let mut transcendental = (vec![], vec![]);
    let mut count = 0;
    for case in Golden::load("infantry/medical.reference.json").cases() {
        let name = case["name"].as_str().unwrap();
        if let Some(steps) = case["steps"].as_array() {
            let init = &case["input"];
            let seed = init["seed"].as_u64().unwrap() as u32;
            let mut fresh = Medical::new(init, seed);
            if !init["hit"].is_null() {
                fresh.hit(&init["hit"], &mut []);
            }
            checked("initial medical", read(&fresh), &steps[0]["state"], Tol::DEFAULT, &mut transcendental);
            for (index, s) in steps.iter().enumerate() {
                let mut med = Medical::new(init, seed);
                med.load_snapshot(s["state"]["medical"].clone(), s["state"]["rng"].as_u64().unwrap() as u32);
                checked("restore", read(&med), &s["state"], Tol::DEFAULT, &mut transcendental);
                let c = &s["input"];
                if !c["treatment"].is_null() {
                    med.start_treatment(&c["treatment"]);
                }
                med.update(f64_of(&c["dt"]), &json!({"exertion":c["exertion"].as_f64().unwrap_or(0.0)}));
                checked(&format!("{name}/{index}"), read(&med), &s["next"], Tol::DEFAULT, &mut transcendental);
                count += 1;
            }
        } else {
            let i = &case["input"];
            let a = &i["args"];
            let f = i["fn"].as_str().unwrap();
            let mut rng = Mulberry32::new(i["rng"].as_u64().unwrap_or(0) as u32);
            let got = match f {
                "MED" | "REGION" | "ZONES" => m::constants()[f].clone(),
                "shockClass" => json!(m::shock_class(f64_of(&a[0]))),
                "penProbability" => json!(m::pen_probability(f64_of(&a[0]), f64_of(&a[1]), f64_of(&a[2]))),
                "normaliseHit" => {
                    let hit = m::normalise_hit(&a[0], &mut rng);
                    json!({"hit":hit,"rng":rng.state()})
                }
                "fragmentHits" => {
                    let hits = m::fragment_hits(
                        a[0].as_str().unwrap(),
                        f64_of(&a[1]),
                        &mut rng,
                        a[2]["prone"].as_bool().unwrap(),
                        None,
                    );
                    json!({"hits":hits,"rng":rng.state()})
                }
                "BUDDY.dragSpeed" => json!(m::drag_speed(&a[0], f64_of(&a[1]), f64_of(&a[2]))),
                "BUDDY.carrySpeed" => json!(m::carry_speed(&a[0], f64_of(&a[1]), f64_of(&a[2]))),
                _ => panic!("{f}"),
            };
            let trans = matches!(f, "penProbability" | "normaliseHit" | "fragmentHits");
            checked(
                name,
                got,
                &case["output"],
                if trans { Tol::DEFAULT } else { Tol::EXACT },
                if trans { &mut transcendental } else { &mut arithmetic },
            );
        }
    }
    assert_eq!(count, 41);
    report("medical arithmetic", &arithmetic, Tol::EXACT);
    report("medical stepped and transcendental", &transcendental, Tol::DEFAULT);
}
fn more_read(m: &Medical, item: &Value, last: &Value) -> Value {
    let mut v = read(m);
    v["item"] = item.clone();
    v["last"] = last.clone();
    v
}
#[test]
fn medical_all_treatments_isolated() {
    let mut values = (vec![], vec![]);
    let mut count = 0;
    for case in Golden::load("infantry/medical-more.reference.json").cases() {
        let init = &case["input"];
        for (index, s) in case["steps"].as_array().unwrap().iter().enumerate() {
            let name = format!("{}/{index}", case["name"].as_str().unwrap());
            let state = &s["state"];
            let mut med = Medical::new(init, 0);
            med.load_snapshot(state["medical"].clone(), state["rng"].as_u64().unwrap() as u32);
            let mut item = state["item"].clone();
            checked("restore", more_read(&med, &item, &state["last"]), state, Tol::DEFAULT, &mut values);
            let c = &s["input"];
            let mut by =
                json!({"self":c["self"].as_bool().unwrap_or(false),"skill":c["skill"].as_str().unwrap_or("corpsman")});
            if let Some(has) = c.get("hasP38") {
                by["hasP38"] = has.clone();
            }
            let last=match c["op"].as_str().unwrap(){
"options"=>med.treat_options(&item,c["region"].as_str(),Some(&by)),"target"=>med.auto_target(&item,Some(&by)).map(Value::from).unwrap_or(Value::Null),"start"=>med.start_treatment(&json!({"item":item,"region":c["region"],"by":by})),"special"=>med.start_treatment(&json!({"item":c["item"],"region":c["region"],"by":by})),"update"=>med.update(f64_of(&c["dt"]),&json!({"exertion":c["exertion"].as_f64().unwrap_or(0.5),"moving":c["moving"].as_bool().unwrap_or(true)})),"cancel"=>{med.cancel_treatment();Value::Null},"fall"=>med.fall(f64_of(&c["v"]),c["plf"].as_bool().unwrap_or(false)).unwrap_or(Value::Null),"hit"=>{let mut armour=c["armour"].as_array().cloned().unwrap_or_default();{let hit=med.hit(&c["hit"],&mut armour);json!({"hit":hit,"armour":armour})}},"restore"=>{med.restore();Value::Null},"load"=>{med.load(&med.serialize());Value::Null},_=>panic!()};
            for updated in med.item_updates.drain(..) {
                if updated["uid"] == item["uid"] {
                    item = updated;
                }
            }
            checked(&name, more_read(&med, &item, &last), &s["next"], Tol::DEFAULT, &mut values);
            count += 1;
        }
    }
    println!("medical-more steps {count}");
    report("medical all treatment/armour isolated states", &values, Tol::DEFAULT);
}
#[test]
fn external_rng_and_inventory_armour() {
    let golden = Golden::load("infantry/medical.reference.json");
    let case = golden.cases().find(|c| c["name"] == "hit/legR").unwrap();
    let mut med = Medical::new(&case["input"], 999);
    let mut rng = Mulberry32::new(17);
    med.with_shared_rng(&mut rng, |m| m.hit(&case["input"]["hit"], &mut []));
    let expected = &case["steps"][0]["state"];
    let mut values = (vec![], vec![]);
    checked("external RNG medical state", med.state.clone(), &expected["medical"], Tol::DEFAULT, &mut values);
    assert_eq!(rng.state() as u64, expected["rng"].as_u64().unwrap());
    // All full-armour first hits from the reference tape also run through actual arena handles.
    for case in Golden::load("infantry/medical-more.reference.json").cases() {
        if !case["name"].as_str().unwrap().starts_with("armour/") {
            continue;
        }
        let step = &case["steps"][1];
        let mut inv = ngc_infantry::inventory::Inventory::default();
        let root = inv.new_soldier();
        for (s, id) in [("vest", "m69_vest"), ("helmet", "m1_helmet")] {
            let data = step["input"]["armour"].as_array().unwrap().iter().find(|a| a["id"] == id).unwrap();
            let it = inv.restore(data);
            assert!(inv.slot_in(root, s, it).is_empty());
        }
        // The JS input order is vest then helmet; inventory.armour orders helmet then vest.
        // Their covered zones are disjoint here, so no RNG ordering changes.
        let mut med = Medical::new(&case["input"], 0);
        med.load_snapshot(step["state"]["medical"].clone(), step["state"]["rng"].as_u64().unwrap() as u32);
        let got = med.hit_with_inventory(&step["input"]["hit"], &mut inv, root);
        checked("inventory armoured hit", got, &step["next"]["last"]["hit"], Tol::DEFAULT, &mut values);
        for item in step["next"]["last"]["armour"].as_array().unwrap() {
            let it = inv.find(root, |_, it, _| it.data["id"] == item["id"]).unwrap();
            checked("inventory armour wear", inv.items[it].data["dur"].clone(), &item["dur"], Tol::EXACT, &mut values);
        }
    }
    report("external medical interfaces", &values, Tol::DEFAULT);
}

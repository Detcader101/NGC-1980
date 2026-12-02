use ngc_golden::{Golden, Tol, Value, compare, f64_of};
use ngc_infantry::{
    fieldcare::{AidItem, pick_aid},
    inventory::Inventory,
    medical::Medical,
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
fn pick_aid_all_recorded_medical_and_inventory_inputs() {
    let mut exact = (vec![], vec![]);
    let mut cases = 0;
    for c in Golden::load("infantry/pickaid.reference.json").cases() {
        let i = &c["input"];
        let mut inv = Inventory::default();
        let roots: Vec<_> = i["inventories"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| if v.is_null() { None } else { Some(inv.restore(v)) })
            .collect();
        let mut med = Medical::new(&json!({}), 0);
        med.load_snapshot(i["medical"].clone(), 0);
        let got = pick_aid(Some(&med), &inv, &roots, &i["by"])
            .map(|aid| {
                let item = match aid.item {
                    AidItem::Inventory(it) => json!({"uid":inv.items[it].data["uid"]}),
                    AidItem::Special(s) => json!({"special":s}),
                };
                json!({"item":item,"region":aid.region,"label":aid.label,"time":aid.time})
            })
            .unwrap_or(Value::Null);
        checked(c["name"].as_str().unwrap(), got, &c["output"], Tol::EXACT, &mut exact);
        cases += 1;
    }
    assert_eq!(cases, 630);
    assert!(pick_aid(None, &Inventory::default(), &[], &json!({})).is_none());
    report("field care treatment selection", &exact, Tol::EXACT);
}
// tools/buddyaidbench.mjs section 1, unchanged source assertions and thresholds.
#[test]
fn buddyaidbench_treatment_chooser_and_survival() {
    fn femoral(m: &mut Medical, r: &str) {
        m.state["bleeds"].as_array_mut().unwrap().push(json!({"id":900,"region":r,"zone":"thigh","type":"arterial","rate":500,"ctl":"tq","name":"FEMORAL A.","clot":0,"ctrl":1,"t":0,"dressed":false,"packed":false,"stopped":false}));
        m.state["regions"][r]["hp"] = (f64_of(&m.state["regions"][r]["hp"]) - 40.0).max(1.0).into();
    }
    let mut inv = Inventory::default();
    let mut med = Medical::new(&json!({}), 5);
    femoral(&mut med, "legL");
    let doc = inv.loadout("corpsman");
    let pt = inv.loadout("rifleman");
    let by = json!({"self":false,"skill":"corpsman"});
    let aid = pick_aid(Some(&med), &inv, &[Some(pt), Some(doc)], &by).unwrap();
    let AidItem::Inventory(item) = aid.item else { panic!("expected a kit tourniquet") };
    let id = inv.items[item].data["id"].as_str().unwrap();
    assert!(aid.region.as_deref() == Some("legL") && (id.contains("tq") || id.contains("cravat")));
    assert!(inv.is_within(item, pt));
    let mut med2 = Medical::new(&json!({}), 5);
    med2.state["vol"] = (f64_of(&med2.state["vol"]) * 0.6).into();
    med2.state["rbc"] = (f64_of(&med2.state["rbc"]) * 0.6).into();
    let a2 = pick_aid(Some(&med2), &inv, &[Some(doc)], &by).unwrap();
    let AidItem::Inventory(it) = a2.item else { panic!() };
    assert_eq!(inv.items[it].data["id"], "iv_lr");
    let a3 = pick_aid(Some(&med2), &inv, &[Some(doc)], &json!({"self":false,"skill":"rifleman"}));
    assert!(!a3.is_some_and(|a| matches!(a.item,AidItem::Inventory(i) if inv.items[i].data["id"]=="iv_lr")));
    let mut m = Medical::new(&json!({}), 9);
    femoral(&mut m, "legR");
    let kit = inv.loadout("corpsman");
    let own = inv.loadout("rifleman");
    let mut t = 15.0;
    m.update(15.0, &json!({}));
    while t < 1800.0 && m.state["dead"] != true {
        if m.state["action"].is_null() {
            if let Some(aid) = pick_aid(Some(&m), &inv, &[Some(own), Some(kit)], &by) {
                let item = match aid.item {
                    AidItem::Inventory(i) => inv.snapshot(i),
                    AidItem::Special(s) => s.into(),
                };
                m.start_treatment(&json!({"item":item,"region":aid.region,"by":by}));
            }
        }
        m.update_with_inventory(0.5, &json!({}), &mut inv);
        t += 0.5;
        inv.prune(own);
        inv.prune(kit);
    }
    assert!(m.state["dead"] != true && m.bleed_rate() < 30.0);
}

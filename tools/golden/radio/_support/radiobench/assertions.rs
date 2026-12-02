//! Original tools/radiooperationsbench.mjs assertions and thresholds, on the actual native fleet/research.
use super::host::Host;
use ngc_radio::{
    commandnet::Execution,
    operations::{Order, RadioOperations},
};
use ngc_war::techtree::Econ;
use serde_json::{Value, json};
fn setup() -> (Host, RadioOperations) {
    (
        Host::new(&json!({})),
        RadioOperations::new([10000, 10001, 10002, 10003]),
    )
}
fn find(h: &mut Host, r: &RadioOperations, call: &str, body: &str) -> Order {
    r.targets(h)
        .into_iter()
        .find(|t| t.station.data["call"] == call)
        .unwrap()
        .orders
        .into_iter()
        .find(|o| o.data["body"] == body)
        .unwrap()
}
fn watch(h: &mut Host, r: &RadioOperations, e: &Execution) -> Value {
    r.watch(e.watch.as_ref().unwrap(), h).unwrap().unwrap()
}
fn ok(e: &Execution) -> bool {
    e.value["ok"] == true
}
fn check(value: bool, name: &str) {
    assert!(value, "{name}");
    println!("PASS {name}");
}
fn number(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
#[test]
fn original_quotes_guards_and_live_patrol() {
    let (mut h, r) = setup();
    let before = json!([h.store, h.fleet_json()["n"]]);
    let targets = r.targets(&mut h);
    check(
        targets.len() == 4
            && targets
                .iter()
                .all(|t| !t.orders.is_empty() && !t.status(&mut h).is_empty()),
        "four controllers expose live stations, status and requests",
    );
    check(
        targets
            .iter()
            .all(|t| t.orders.iter().all(|o| o.data["requiresReadback"] == true)),
        "resource requests all require readback and live validation",
    );
    check(
        r.targets(&mut h)[0].station.identity == targets[0].station.identity,
        "controller identity survives roster refresh",
    );
    check(
        json!([h.store, h.fleet_json()["n"]]) == before && h.units.is_empty(),
        "listing/quoting orders cannot spend or launch",
    );
    let o = find(
        &mut h,
        &r,
        "Air Boss",
        "Request combat air patrol over SANDBAR",
    );
    check(
        o.data["label"] == "Request combat air patrol"
            && o.data["destination"] == "SANDBAR"
            && number(&o.data["cost"]) == 30.0,
        "composer separates the order, destination and actual sortie cost",
    );
    h.flags["denied"] = json!(["escort"]);
    check(
        r.validate(&o, &mut h).contains("RESEARCH")
            && !ok(&r.execute(&o, &mut h).unwrap())
            && number(&h.store["mat"]) == 500.0,
        "research refusal persists through execution",
    );
    h.flags["denied"] = json!([]);
    h.store["mat"] = json!(29);
    check(
        !ok(&r.execute(&o, &mut h).unwrap()) && h.pending.is_empty(),
        "resource changes after readback are revalidated",
    );
    h.store["mat"] = json!(500);
    h.flags["carrierLost"] = json!(true);
    h.apply(&json!({}));
    check(
        !ok(&r.execute(&o, &mut h).unwrap()) && number(&h.store["mat"]) == 500.0,
        "carrier loss prevents launch",
    );
    let (mut h, r) = setup();
    let o = find(
        &mut h,
        &r,
        "Air Boss",
        "Request combat air patrol over Albatross",
    );
    let e = r.execute(&o, &mut h).unwrap();
    let u = h.pending[0];
    check(
        ok(&e) && number(&h.store["mat"]) == 470.0 && watch(&mut h, &r, &e)["state"] == "active",
        "CAP dispatch charges existing launch API and remains active in the deck queue",
    );
    h.pending.clear();
    h.units.push(u);
    h.objects.get_mut(&u).unwrap()["deckE"] = Value::Null;
    h.objects.get_mut(&u).unwrap()["ai"]["state"] = json!("cap");
    let w = watch(&mut h, &r, &e);
    check(
        w["state"] == "active" && w["detail"].as_str().unwrap().contains("on patrol"),
        "airborne patrol is not incorrectly called complete",
    );
    h.objects.get_mut(&u).unwrap()["ai"]["state"] = json!("rtb");
    check(
        watch(&mut h, &r, &e)["detail"]
            .as_str()
            .unwrap()
            .contains("returning"),
        "task follows return to carrier",
    );
    let unit = h.objects.get_mut(&u).unwrap();
    unit["ai"]["recovered"] = json!(true);
    unit["dead"] = json!(true);
    unit["stowed"] = json!(true);
    h.units.clear();
    check(
        watch(&mut h, &r, &e)["state"] == "complete",
        "actual recovery completes a patrol even after unit stow",
    );
    let lost = r.execute(&o, &mut h).unwrap();
    let v = h.pending[0];
    h.objects.get_mut(&v).unwrap()["dead"] = json!(true);
    check(
        watch(&mut h, &r, &lost)["state"] == "failed",
        "lost flight does not report mission completion",
    );
    h.apply(&json!({"pending":[{"type":"escort"},{"type":"escort"},{"type":"escort"}]}));
    check(
        !ok(&r.execute(&o, &mut h).unwrap()),
        "deck queue counts toward existing three-flight limit",
    );
}
#[test]
fn original_troops_and_heavy_drop() {
    let (mut h, r) = setup();
    for (body, name) in [
        (
            "Request troop lift to HOME ISLAND",
            "troop lift refuses friendly islands without an enemy landing",
        ),
        (
            "Request troop lift to CINDER",
            "troop lift cannot bypass cave objectives",
        ),
    ] {
        let o = find(&mut h, &r, "Transport", body);
        check(!ok(&r.execute(&o, &mut h).unwrap()), name);
    }
    h.flags["presence"] = json!(3);
    let home = find(&mut h, &r, "Transport", "Request troop lift to HOME ISLAND");
    check(
        r.validate(&home, &mut h).is_empty(),
        "friendly island under attack accepts reinforcement",
    );
    h.flags["credit"] = json!(20);
    let o = find(&mut h, &r, "Transport", "Request troop lift to SANDBAR");
    let e = r.execute(&o, &mut h).unwrap();
    let u = h.units[0];
    check(
        number(&o.data["cost"]) == 20.0 && ok(&e) && number(&h.store["mat"]) == 480.0,
        "recovered Marine credit uses the existing troop-lift price",
    );
    h.objects.get_mut(&u).unwrap()["rot"]["AI"]["phase"] = json!("ground");
    let w = watch(&mut h, &r, &e);
    check(
        w["state"] == "active" && w["detail"].as_str().unwrap().contains("Unloading"),
        "touchdown alone does not complete troop delivery",
    );
    h.objects.get_mut(&u).unwrap()["rot"]["deployed"] = json!(true);
    h.objects.get_mut(&u).unwrap()["squadUnit"] = json!({});
    check(
        watch(&mut h, &r, &e)["state"] == "complete"
            && number(&h.objects[&h.islands[1]]["owner"]) == 0.0,
        "disembarkation completes transport without claiming objective capture",
    );
    let e2 = r.execute(&o, &mut h).unwrap();
    let u2 = h.units[1];
    h.objects.get_mut(&u2).unwrap()["stowed"] = json!(true);
    check(
        watch(&mut h, &r, &e2)["state"] == "failed",
        "aborted lift returning with troops reports failure",
    );
    let (mut h, r) = setup();
    let o = find(
        &mut h,
        &r,
        "Transport",
        "Request air drop jeep at HOME ISLAND",
    );
    let n = h.fleet.n_of("m151").unwrap();
    let e = r.execute(&o, &mut h).unwrap();
    let run = h.runs[0];
    check(
        ok(&e) && number(&h.store["mat"]) == 490.0 && h.fleet.n_of("m151") == Some(n - 1.0),
        "heavy drop spends one reserve and the ten-materiel sortie",
    );
    h.objects.get_mut(&run).unwrap()["phase"] = json!("down");
    let w = watch(&mut h, &r, &e);
    check(
        w["state"] == "active" && w["detail"].as_str().unwrap().contains("de-rigging"),
        "landed load waits for the ground crew",
    );
    h.objects.get_mut(&run).unwrap()["phase"] = json!("ready");
    h.objects.get_mut(&run).unwrap()["vehicle"] = json!({});
    check(
        watch(&mut h, &r, &e)["state"] == "complete",
        "real de-rigged vehicle completes heavy drop",
    );
    h.objects.get_mut(&run).unwrap()["vehicle"] = Value::Null;
    check(
        watch(&mut h, &r, &e)["state"] == "failed",
        "vehicle creation failure is not reported as successful delivery",
    );
    let bad = find(&mut h, &r, "Transport", "Request air drop truck at SANDBAR");
    check(
        !ok(&r.execute(&bad, &mut h).unwrap()) && h.runs.len() == 1,
        "logistics heavy drop requires a friendly destination",
    );
    let home = h.islands[0];
    h.objects.get_mut(&home).unwrap()["owner"] = json!(2);
    check(
        !ok(&r.execute(&o, &mut h).unwrap()) && h.fleet.n_of("m151") == Some(n - 1.0),
        "captured destination cannot consume a reserve after readback",
    );
}
#[test]
fn original_purchase_rollback_and_late_presentation_failure() {
    let (mut h, r) = setup();
    h.apply(&json!({"fleet":{"n":{"m35":0}}}));
    let o = find(
        &mut h,
        &r,
        "Transport",
        "Request air drop truck at HOME ISLAND",
    );
    let e = r.execute(&o, &mut h).unwrap();
    check(
        number(&o.data["cost"]) == 30.0
            && ok(&e)
            && number(&h.store["mat"]) == 470.0
            && h.fleet.n_of("m35") == Some(0.0)
            && number(&h.fleet_json()["bought"]["m35"]) == 1.0,
        "no reserve charges vehicle purchase plus sortie once",
    );
    h.apply(
        &json!({"fleet":{"n":{"m35":0},"log":(0..80).map(|i|json!({"i":i})).collect::<Vec<_>>()}}),
    );
    let before = json!([
        h.store,
        h.fleet_json()["n"],
        h.fleet_json()["bought"],
        h.fleet_json()["log"]
    ]);
    h.flags["dispatch"] = json!("refuse");
    let e = r.execute(&o, &mut h).unwrap();
    check(
        !ok(&e)
            && json!([
                h.store,
                h.fleet_json()["n"],
                h.fleet_json()["bought"],
                h.fleet_json()["log"]
            ]) == before,
        "refused drop rolls back purchase, reserves and capped ledger history",
    );
    h.flags["dispatch"] = json!("throw");
    let e = r.execute(&o, &mut h).unwrap();
    check(
        !ok(&e)
            && json!([
                h.store,
                h.fleet_json()["n"],
                h.fleet_json()["bought"],
                h.fleet_json()["log"]
            ]) == before,
        "launch exception before creation cannot spend resources",
    );
    h.flags["dispatch"] = json!("lateThrow");
    let late = r.execute(&o, &mut h).unwrap();
    check(
        ok(&late) && number(&h.store["mat"]) == 440.0 && h.fleet.n_of("m35") == Some(0.0),
        "late presentation exception cannot create an unpaid flight",
    );
    let run = *h.runs.last().unwrap();
    h.objects.get_mut(&run).unwrap()["phase"] = json!("lost");
    check(
        watch(&mut h, &r, &late)["state"] == "failed" && number(&h.store["mat"]) == 440.0,
        "lost load remains spent rather than silently refunding",
    );
}
#[test]
fn original_construction_replacements_research_and_logistics() {
    let (mut h, r) = setup();
    let o = find(&mut h, &r, "Supply", "Request air defense at HOME ISLAND");
    let e = r.execute(&o, &mut h).unwrap();
    let home = h.islands[0];
    let gun = h.structures[&home][0];
    check(
        ok(&e) && number(&h.store["mat"]) == 470.0 && watch(&mut h, &r, &e)["state"] == "active",
        "AA request starts actual paid construction",
    );
    h.objects.get_mut(&gun).unwrap()["building"] = json!(0);
    check(
        watch(&mut h, &r, &e)["state"] == "complete",
        "AA completion waits for construction",
    );
    h.objects.get_mut(&gun).unwrap()["side"] = json!(2);
    check(
        watch(&mut h, &r, &e)["state"] == "failed",
        "lost construction cannot be acknowledged as friendly",
    );
    h.apply(&json!({"islands":[{"structs":[{},{},{},{}]}]}));
    let mat = number(&h.store["mat"]);
    check(
        !ok(&r.execute(&o, &mut h).unwrap()) && number(&h.store["mat"]) == mat,
        "full island build slots refuse without spending",
    );
    let spare = find(&mut h, &r, "Supply", "Request replacement Huey");
    let n = h.fleet.n_of("heli").unwrap();
    check(
        ok(&r.execute(&spare, &mut h).unwrap())
            && h.fleet.n_of("heli") == Some(n + 1.0)
            && number(&h.store["mat"]) == mat - 60.0,
        "replacement requisition pays the real fleet ledger",
    );
    h.flags["denied"] = json!(["tomcat"]);
    let spare = find(&mut h, &r, "Supply", "Request replacement Tomcat");
    check(
        !ok(&r.execute(&spare, &mut h).unwrap()),
        "replacement request cannot bypass equipment research",
    );
    let (mut h, r) = setup();
    let node = h
        .tech
        .nodes
        .iter()
        .find(|n| {
            h.tech
                .can_research(
                    n.id,
                    Some(&Econ {
                        mat: 500.0,
                        fuel: 100.0,
                    }),
                )
                .is_ok()
        })
        .copied()
        .unwrap();
    let o = find(
        &mut h,
        &r,
        "Operations",
        &format!("Request research {}", node.name),
    );
    let e = r.execute(&o, &mut h).unwrap();
    check(
        ok(&e)
            && number(&h.store["mat"]) == 500.0 - node.cost_mat
            && watch(&mut h, &r, &e)["state"] == "active",
        "research request pays the existing technology ledger",
    );
    h.tech.update(node.time / 2.0);
    check(
        watch(&mut h, &r, &e)["detail"]
            .as_str()
            .unwrap()
            .contains("50 percent"),
        "research reports live progress",
    );
    h.tech.update(node.time / 2.0);
    check(
        watch(&mut h, &r, &e)["state"] == "complete" && h.tech.has(node.id),
        "research completion follows actual technology unlock",
    );
    let node = h
        .tech
        .nodes
        .iter()
        .find(|n| {
            h.tech
                .can_research(
                    n.id,
                    Some(&Econ {
                        mat: number(&h.store["mat"]),
                        fuel: number(&h.store["fuel"]),
                    }),
                )
                .is_ok()
        })
        .copied()
        .unwrap();
    let o = find(
        &mut h,
        &r,
        "Operations",
        &format!("Request research {}", node.name),
    );
    let other = r.execute(&o, &mut h).unwrap();
    let mut econ = Econ {
        mat: number(&h.store["mat"]),
        fuel: number(&h.store["fuel"]),
    };
    h.tech.cancel(Some(&mut econ)).unwrap();
    h.store = json!({"mat":econ.mat,"fuel":econ.fuel});
    check(
        watch(&mut h, &r, &other)["state"] == "failed",
        "cancelled research does not remain permanently active",
    );
    let sky = h.tech.node("p.sky").unwrap();
    for id in sky.requires {
        if !h.tech.done.contains(id) {
            h.tech.done.push(id);
        }
    }
    let fuel = find(
        &mut h,
        &r,
        "Operations",
        &format!("Request research {}", sky.name),
    );
    h.store["fuel"] = json!(39);
    check(
        number(&fuel.data["fuelCost"]) == 40.0 && !ok(&r.execute(&fuel, &mut h).unwrap()),
        "fuel costs are quoted and enforced as well as materiel",
    );
    let (mut h, r) = setup();
    let o = find(&mut h, &r, "Supply", "Request fuel and field repair");
    h.flags["logisticsWhy"] = json!("Land first.");
    check(
        !ok(&r.execute(&o, &mut h).unwrap()) && number(&h.flags["requests"]) == 0.0,
        "field support uses the active craft logistics gate",
    );
    h.flags["logisticsWhy"] = json!("");
    let e = r.execute(&o, &mut h).unwrap();
    check(
        ok(&e) && number(&h.flags["requests"]) == 1.0 && watch(&mut h, &r, &e)["state"] == "active",
        "field support dispatches once and tracks the supplied job",
    );
    h.flags["logisticsPhase"] = json!("complete");
    check(
        watch(&mut h, &r, &e)["state"] == "complete",
        "field support completes only when the existing controller says so",
    );
}

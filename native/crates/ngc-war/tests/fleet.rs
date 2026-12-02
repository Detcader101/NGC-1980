//! units/commander/fleet.js against the JS: native/golden/war/fleet.json (tools/golden/war/fleet.mjs); techbench's
//! FLEET_TYPES check.
use ngc_golden::{Golden, Value};
use ngc_war::fleet::{FLEET_TYPES, Fleet};
use ngc_war::techtree::GATES;

#[test]
fn types_and_scripts_match() {
    let g = Golden::load("war/fleet.json");
    let types = g.case("types")["output"]["types"].as_array().unwrap().clone();
    assert_eq!(types.len(), FLEET_TYPES.len());
    for (t, w) in FLEET_TYPES.iter().zip(&types) {
        assert_eq!(t.id, w["id"].as_str().unwrap());
        assert_eq!(t.label, w["label"].as_str().unwrap());
        assert_eq!(t.short, w["short"].as_str().unwrap());
        assert_eq!(t.cost, w["cost"].as_f64().unwrap());
        assert_eq!(t.start, w["start"].as_f64().unwrap());
        assert_eq!(t.at.to_vec(), w["at"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect::<Vec<_>>());
        assert_eq!(t.kind, w["kind"].as_str().unwrap());
        assert_eq!(t.support, w["support"].as_bool().unwrap());
        assert_eq!(t.note, w["note"].as_str().unwrap());
    }
    let mut n = 0;
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("script.")) {
        let mut f = Fleet::new(FLEET_TYPES);
        for (i, s) in c["output"]["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{} step {i} {}", c["name"], s["op"]);
            let id = s["id"].as_str().unwrap_or("");
            match s["op"].as_str().unwrap() {
                "take" => assert_eq!(f.take(id), s["out"].as_bool().unwrap(), "{at}"),
                "give" => f.give(id, s["k"].as_f64().unwrap()),
                "lose" => f.lose(id, s["why"].as_str().unwrap()),
                "buy" => {
                    let mut mat = s["mat"].as_f64().unwrap();
                    assert_eq!(f.buy(id, &mut mat), s["out"].as_str().unwrap(), "{at}");
                    assert_eq!(mat, s["after"].as_f64().unwrap(), "{at}");
                }
                "query" => {
                    let alive: Vec<String> =
                        s["alive"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().into()).collect();
                    let cnt = s["cnt"].clone();
                    assert_eq!(f.spent(&|x| alive.iter().any(|a| a == x)), s["spent"].as_bool().unwrap(), "{at}");
                    let strip = f.strip(&|x| cnt[x].as_f64().unwrap_or(0.0));
                    for (st, w) in strip.iter().zip(s["strip"].as_array().unwrap()) {
                        assert_eq!(
                            (st.id, st.short, st.n, st.out, st.lost),
                            (
                                w["id"].as_str().unwrap(),
                                w["short"].as_str().unwrap(),
                                w["n"].as_f64().unwrap(),
                                w["out"].as_f64().unwrap(),
                                w["lost"].as_f64().unwrap()
                            ),
                            "{at}"
                        );
                    }
                    assert_eq!(f.total(), s["total"].as_f64().unwrap(), "{at}");
                    assert_eq!(f.losses(), s["losses"].as_f64().unwrap(), "{at}");
                }
                "reset" => f.reset(),
                o => panic!("{o}"),
            }
            for (k, t) in FLEET_TYPES.iter().enumerate() {
                assert_eq!(f.n[k], s["n"][t.id].as_f64().unwrap(), "{at} n.{}", t.id);
                assert_eq!(f.lost[k], s["lost"][t.id].as_f64().unwrap(), "{at} lost.{}", t.id);
                assert_eq!(f.bought[k], s["bought"][t.id].as_f64().unwrap(), "{at} bought.{}", t.id);
            }
            assert_eq!(f.log.len() as u64, s["logLen"].as_u64().unwrap(), "{at} log");
            if let (Some(l), w) = (f.log.last(), &s["last"])
                && !w.is_null()
            {
                assert_eq!((l.e, l.id.as_str()), (w["e"].as_str().unwrap(), w["id"].as_str().unwrap()), "{at} last");
                assert_eq!(l.why.as_deref(), w.get("why").and_then(Value::as_str), "{at} last.why");
            }
            n += 1;
        }
    }
    println!("fleet: {n} operations, every ledger value equal");
}

/// techbench: "fleet ids gated by the board exist in FLEET_TYPES".
#[test]
fn techbench_fleet_ids_exist() {
    let bad: Vec<&str> = GATES
        .iter()
        .filter(|g| g.r#where[0].ends_with("fleet.js"))
        .map(|g| g.key)
        .filter(|k| !FLEET_TYPES.iter().any(|t| t.id == *k))
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
}

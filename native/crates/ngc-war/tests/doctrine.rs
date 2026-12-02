//! sim/doctrine.js and sim/policy.js against the JS: native/golden/war/doctrine.json (tools/golden/war/doctrine.mjs).
use ngc_golden::{Golden, Value};
use ngc_war::doctrine::{BLUE, Doctrine, Knob, RED, doctrine, tweak};
use ngc_war::policy::{ResearchPolicy, install_research};
use ngc_war::techtree::{Econ, Mode, Situation, Snapshot, Start, Tech};

/// The doctrine as the JS object (keys the JS has; optional ones only when present).
fn check_doc(d: &Doctrine, w: &Value, at: &str) {
    let n = |k: &str| w[k].as_f64();
    assert_eq!(d.name, w["name"].as_str().unwrap(), "{at}");
    assert_eq!(d.builtin, w["builtin"].as_bool().unwrap_or(false), "{at} builtin");
    assert_eq!(Some(d.aggression), n("aggression"), "{at} aggression");
    assert_eq!(Some(d.expansion), n("expansion"), "{at} expansion");
    assert_eq!(Some(d.defence), n("defence"), "{at} defence");
    assert_eq!(Some(d.reserve), n("reserve"), "{at} reserve");
    assert_eq!(Some(d.risk), n("risk"), "{at} risk");
    assert_eq!(d.mix.air, w["mix"]["air"].as_f64().unwrap(), "{at} mix.air");
    assert_eq!(d.mix.ground, w["mix"]["ground"].as_f64().unwrap(), "{at} mix.ground");
    assert_eq!(d.mix.naval, w["mix"]["naval"].as_f64().unwrap(), "{at} mix.naval");
    assert_eq!(d.research_order, w["research"]["order"].as_str().unwrap(), "{at} research.order");
    assert_eq!(d.research_spend, w["research"]["spend"].as_f64(), "{at} research.spend");
    assert_eq!(d.target, w["target"].as_str().unwrap(), "{at} target");
    assert_eq!(d.strike_every, n("strikeEvery"), "{at} strikeEvery");
    assert_eq!(d.escorts, n("escorts"), "{at} escorts");
    assert_eq!(d.sky, n("sky"), "{at} sky");
    assert_eq!(d.carrier_forward, w["carrierForward"].as_bool().unwrap_or(false), "{at} carrierForward");
    assert_eq!(d.desc, w["desc"].as_str().unwrap(), "{at} desc");
}

#[test]
fn tables_and_lookup_match() {
    let g = Golden::load("war/doctrine.json");
    let o = &g.case("tables")["output"];
    for (tab, key) in [(BLUE, "blue"), (RED, "red")] {
        let rows = o[key].as_array().unwrap();
        assert_eq!(rows.len(), tab.len());
        for (d, w) in tab.iter().zip(rows) {
            assert_eq!(d.key, w[0].as_str().unwrap());
            check_doc(&Doctrine::from(d), &w[1], d.key);
        }
    }
    for row in g.case("doctrine")["output"]["rows"].as_array().unwrap() {
        let side = row["side"].as_u64().unwrap() as u8;
        let got = doctrine(side, row["name"].as_str());
        match (&got, row.get("err")) {
            (Err(e), Some(w)) => assert_eq!(e, w.as_str().unwrap()),
            (Ok(d), None) => check_doc(d, &row["d"], &format!("{row}")),
            _ => panic!("{row}: got {got:?}"),
        }
    }
    for row in g.case("tweak")["output"]["rows"].as_array().unwrap() {
        let side = row["side"].as_u64().unwrap() as u8;
        let base = doctrine(side, row["base"].as_str()).unwrap();
        let o: Vec<(String, Knob)> = row["o"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                let v = match &e[1] {
                    Value::Number(x) => Knob::Num(x.as_f64().unwrap()),
                    Value::String(s) => Knob::Str(s.clone()),
                    Value::Bool(b) => Knob::Bool(*b),
                    v => panic!("{v}"),
                };
                (e[0].as_str().unwrap().to_string(), v)
            })
            .collect();
        let o2: Vec<(&str, Knob)> = o.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
        check_doc(&tweak(&base, &o2), &row["d"], &format!("{row}"));
    }
}

fn start_of(s: &str) -> Start {
    Start::from_name(s)
}

#[test]
fn research_policy_matches() {
    let g = Golden::load("war/doctrine.json");
    let (mut n, mut picks) = (0, 0);
    for row in g.case("policy")["output"]["rows"].as_array().unwrap() {
        let side = row["side"].as_u64().unwrap() as u8;
        let w = &row["d"];
        let mut d = doctrine(side, w["name"].as_str()).unwrap();
        d.research_spend = w["research"]["spend"].as_f64();
        let tree = Tech::new(side, start_of(row["start"].as_str().unwrap()));
        let (order, pol) = install_research(Some(&tree), &d).unwrap();
        assert_eq!(order, row["order"].as_str().unwrap());
        assert_eq!(pol != ResearchPolicy::None, row["has"].as_bool().unwrap(), "{row}");
        for c in row["calls"].as_array().unwrap() {
            n += 1;
            // the tree as it stood at the call (the exporter's own dice moved it between calls)
            let done: Vec<String> = c["done"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().into()).collect();
            let mut t = Tech::new(side, Start::None);
            let cur = c["current"].as_str().map(|id| (id.to_string(), 0.0, t.node(id).unwrap().time));
            t.restore(&Snapshot { side, mode: Mode::List, done, current: cur, clock: 0.0 });
            let econ = Econ { mat: c["econ"]["mat"].as_f64().unwrap(), fuel: c["econ"]["fuel"].as_f64().unwrap() };
            let s = &c["sit"];
            let sit = Situation {
                time: s["time"].as_f64().unwrap(),
                reserve: s["reserve"].as_f64(),
                foe_air: s["foeAir"].as_f64().unwrap(),
                foe_armour: s["foeArmour"].as_f64().unwrap(),
                foe_ships: s["foeShips"].as_f64().unwrap(),
                mine: 0.0,
            };
            let doc = c["doc"].as_str().unwrap();
            let pk = pol.pick(&t, &econ, &sit, doc);
            assert_eq!(pk, c["pick"].as_str(), "{c}");
            picks += pk.is_some() as u32;
            let pl = pol.plan(&t, &sit, doc);
            match (&pl, &c["plan"]) {
                (None, Value::Null) => {}
                (Some(p), w) => {
                    assert_eq!(p.id, w["id"].as_str().unwrap(), "{c}");
                    assert_eq!(p.mat, w["mat"].as_f64().unwrap(), "{c}");
                    assert_eq!(p.fuel, w["fuel"].as_f64().unwrap(), "{c}");
                }
                _ => panic!("{c}: plan {pl:?}"),
            }
        }
    }
    println!("policy: {n} calls, {picks} picks, all equal");
}

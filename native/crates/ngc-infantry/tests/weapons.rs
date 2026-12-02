use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol, f64_of};
use ngc_infantry::weapons::{self as w, AmmoInventory, ItemAllocator, SimpleInventory, Weapon};
use serde_json::{Value, json};
fn snapshot(weapon: &Weapon, inv: &SimpleInventory, rng: &Mulberry32, allocation: u64) -> Value {
    json!({"weapon":weapon.snapshot(),"inventory":{"items":inv.items,"extraKg":inv.extra_kg},"rng":rng.state(),"allocation":allocation})
}
#[test]
fn weapon_definitions_sights_and_isolated_cycles() {
    let mut arithmetic = Acc::new("weapons definitions/recoil/ranges", Tol::EXACT);
    let mut angles = Acc::new("weapon sight angles", Tol::DEFAULT);
    let mut replay = Acc::new("weapon isolated state/action/RNG", Tol::DEFAULT);
    let mut steps = 0;
    for c in Golden::load("infantry/weapons.reference.json").cases() {
        let name = c["name"].as_str().unwrap();
        let input = &c["input"];
        if let Some(states) = c["steps"].as_array() {
            let state = &states[0]["state"];
            let mut alloc = ItemAllocator { next: state["inventory"]["items"][0]["id"].as_u64().unwrap() };
            let mut inv = SimpleInventory {
                items: vec![
                    alloc.make_item("M16-20", Some(18.0), &json!({})),
                    alloc.make_item("M1911-7", None, &json!({})),
                    alloc.make_item("M60-belt", None, &json!({})),
                    alloc.make_item("40mm", None, &json!({})),
                    alloc.make_item("M60-barrel", None, &json!({})),
                ],
                ..Default::default()
            };
            let key = input["key"].as_str().unwrap();
            let d = w::definition(key);
            let mut opts = json!({});
            if let Some(fit) = d["fit"].as_str() {
                opts["mag"] = alloc.make_item(fit, None, &json!({}));
            }
            let mut weapon = Weapon::new(key, &opts, &mut alloc, &mut inv);
            if input["auto"] == true {
                weapon.state["mode"] = d["modes"].as_array().unwrap().iter().position(|v| v == "auto").unwrap().into();
            }
            if let Some(patch) = input["patch"].as_object() {
                for (k, v) in patch {
                    weapon.state[k] = v.clone();
                }
            }
            let rng = Mulberry32::new(input["seed"].as_u64().unwrap() as u32);
            replay.json(&snapshot(&weapon, &inv, &rng, alloc.next), state, &format!("{name} constructor"));
            for (i, step) in states.iter().enumerate() {
                let state = &step["state"];
                let at = format!("{name}/{i}");
                weapon.load_snapshot(&state["weapon"]);
                let mut rng = Mulberry32::new(state["rng"].as_u64().unwrap() as u32);
                inv.items = state["inventory"]["items"].as_array().unwrap().clone();
                inv.extra_kg = f64_of(&state["inventory"]["extraKg"]);
                let allocation = state["allocation"].as_u64().unwrap();
                replay.json(&snapshot(&weapon, &inv, &rng, allocation), state, &format!("{at} restored"));
                let cmd = &step["input"];
                let ctx = json!({"canFire":cmd["canFire"]!=false,"mods":cmd.get("mods").cloned().unwrap_or(json!({})),"dirt":cmd.get("dirt").cloned().unwrap_or(json!(0))});
                weapon.with_shared_rng(&mut rng, |weapon| {
                    if let Some(action) = cmd["action"].as_str() {
                        weapon.start(action, &ctx, &mut inv);
                    }
                    if cmd["selector"] == true {
                        weapon.cycle_mode(1.0);
                    }
                    weapon.step(f64_of(&cmd["dt"]), &json!({"trigger":cmd["trigger"]==true}), &ctx, &mut inv);
                });
                replay.json(&snapshot(&weapon, &inv, &rng, allocation), &step["next"], &at);
                steps += 1;
            }
        } else {
            let a = &input["args"];
            let d = &a[0];
            let got = match input["fn"].as_str().unwrap() {
                "WEAPONS" => w::data()["WEAPONS"].clone(),
                "FITS" => w::data()["FITS"].clone(),
                "freeRecoil" => w::free_recoil(d, None),
                "sightSettings" => json!(w::sight_settings(d)),
                "sightRange" => json!(w::sight_range(d, a[1].as_u64().unwrap() as usize)),
                "sightAngle" => {
                    angles.val(w::sight_angle(d, a[1].as_u64().unwrap() as usize, None), &c["output"], || name.into());
                    continue;
                }
                _ => panic!(),
            };
            arithmetic.json(&got, &c["output"], name);
        }
    }
    println!("{steps} isolated weapon steps");
    assert!(arithmetic.report());
    assert!(angles.report());
    assert!(replay.report());
}
#[test]
fn inventory_reference_contract() {
    let mut ids = ItemAllocator::default();
    let first = ids.make_item("M16-20", Some(4.0), &json!({}));
    let second = ids.make_item("M16-20", Some(18.0), &json!({}));
    let mut inv = SimpleInventory { items: vec![first.clone(), second.clone()], capacity: 2, ..Default::default() };
    assert_eq!(inv.find("M16-20", "fullest"), second);
    assert_eq!(inv.find("M16-20", "emptiest"), first);
    assert_eq!(inv.count("M16-20"), 22.0);
    assert!(!inv.add(first.clone()));
    assert!(inv.remove(&first));
    assert!(!inv.remove(&first));
    assert!(inv.add(first));
}
#[test]
fn remaining_manual_actions_and_hot_weapons() {
    let mut a = Acc::new("weapons all manual actions/hot cycles", Tol::DEFAULT);
    let mut steps = 0;
    for c in Golden::load("infantry/weapons-more.reference.json").cases() {
        for (i, step) in c["steps"].as_array().unwrap().iter().enumerate() {
            let state = &step["state"];
            let at = format!("{}/{i}", c["name"]);
            let mut inv = SimpleInventory {
                items: state["inventory"]["items"].as_array().unwrap().clone(),
                extra_kg: f64_of(&state["inventory"]["extraKg"]),
                ..Default::default()
            };
            let mut weapon =
                Weapon::new(c["input"]["key"].as_str().unwrap(), &json!({}), &mut ItemAllocator::default(), &mut inv);
            weapon.load_snapshot(&state["weapon"]);
            let mut rng = Mulberry32::new(state["rng"].as_u64().unwrap() as u32);
            let allocation = state["allocation"].as_u64().unwrap();
            a.json(&snapshot(&weapon, &inv, &rng, allocation), state, &format!("{at} restore"));
            let cmd = &step["input"];
            let ctx = json!({"canFire":cmd["canFire"]!=false,"mods":cmd.get("mods").cloned().unwrap_or(json!({})),"dirt":cmd.get("dirt").cloned().unwrap_or(json!(0))});
            weapon.with_shared_rng(&mut rng, |w| {
                if let Some(patch) = cmd["patch"].as_object() {
                    for (k, v) in patch {
                        w.state[k] = v.clone();
                    }
                }
                if let Some(action) = cmd["action"].as_str() {
                    w.start(action, &ctx, &mut inv);
                }
                if cmd["cancel"] == true {
                    w.cancel();
                }
                if let Some(sight) = cmd["sight"].as_f64() {
                    w.set_sight(sight);
                }
                if let Some(dir) = cmd["selector"].as_f64() {
                    w.cycle_mode(dir);
                }
                w.step(f64_of(&cmd["dt"]), &json!({"trigger":cmd["trigger"]==true}), &ctx, &mut inv);
            });
            a.json(&snapshot(&weapon, &inv, &rng, allocation), &step["next"], &at);
            steps += 1;
        }
    }
    println!("{steps} additional isolated weapon steps");
    assert!(a.report());
}

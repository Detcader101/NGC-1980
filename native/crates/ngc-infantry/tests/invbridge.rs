mod common;
use common::invbridge::*;
use ngc_golden::{Acc, Golden, Tol, f64_of};
use ngc_infantry::{invbridge as ib, rifleman::RifleEnvironment, soldier::Environment, weapons::AmmoInventory};
use serde_json::{Value, json};
struct Env;
impl Environment for Env {
    fn ground_y(&mut self, _x: f64, _z: f64) -> Option<f64> {
        Some(0.0)
    }
    fn headroom(&mut self, _p: [f64; 3]) -> Option<f64> {
        Some(3.0)
    }
}
impl RifleEnvironment for Env {}
#[test]
fn bridge_live_rounds_sync_resupply_and_isolated_steps() {
    let mut a = Acc::new("invbridge live identity/reload/gear/resupply", Tol::DEFAULT);
    let mut steps = 0;
    for c in Golden::load("infantry/invbridge.reference.json").cases() {
        for (i, step) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{}/{i}", c["name"]);
            let (mut r, mut b, mut inv, mut alloc) = restore(&step["state"]);
            let mut last = step["state"]["last"].clone();
            a.json(&snapshot(&r, &b, &inv, &alloc, &last), &step["state"], &format!("{at} restored"));
            let cmd = &step["input"];
            match cmd["op"].as_str() {
                Some("resupply") => {
                    last = json!(ib::resupply(&mut inv, b.root));
                    b.sync(&mut r, &mut inv, &mut alloc);
                }
                Some("view") => {
                    let item = inv.find(b.root, |_, it, _| it.data["id"] == cmd["item"]);
                    let mut view = b.view(&inv, item);
                    if !view.is_null() {
                        for rounds in cmd["rounds"].as_array().unwrap() {
                            b.access(&mut inv).set_rounds(&mut view, f64_of(rounds));
                        }
                    }
                    last = view;
                }
                Some("find") => {
                    last = b.access(&mut inv).find(cmd["fit"].as_str().unwrap(), cmd["prefer"].as_str().unwrap());
                }
                Some("drop") => {
                    if let Some(it) = inv.slot(b.root, cmd["slot"].as_str().unwrap()) {
                        inv.detach(it);
                    }
                    b.sync(&mut r, &mut inv, &mut alloc);
                    last = Value::Null;
                }
                Some("add") => {
                    let it = inv.new_item(cmd["item"].as_str().unwrap(), &json!({}));
                    inv.slot_in(b.root, cmd["slot"].as_str().unwrap(), it);
                    b.sync(&mut r, &mut inv, &mut alloc);
                    last = Value::Null;
                }
                Some("gearMag") => {
                    let w = inv.slot(b.root, "primary").unwrap();
                    let mag = b.access(&mut inv).find("M16-20", "fullest");
                    if !mag.is_null() {
                        let mag = id(&inv, &mag["inst"]["uid"]).unwrap();
                        inv.detach(mag);
                        if let Some(old) = inv.slot(w, "mag") {
                            inv.detach(old);
                        }
                        inv.slot_in(w, "mag", mag);
                    }
                    b.sync(&mut r, &mut inv, &mut alloc);
                    last = Value::Null;
                }
                _ => {
                    r.step(
                        f64_of(&cmd["dt"]),
                        &cmd["input"],
                        &mut Env,
                        &cmd.get("mods").cloned().unwrap_or(json!({})),
                        &mut b.access(&mut inv),
                    );
                    b.sync(&mut r, &mut inv, &mut alloc);
                    last = r.status(&mut b.access(&mut inv));
                }
            }
            b.refresh(&mut r, &mut inv);
            a.json(&snapshot(&r, &b, &inv, &alloc, &last), &step["next"], &at);
            steps += 1;
        }
    }
    println!("{steps} isolated inventory bridge steps");
    assert!(a.report());
}

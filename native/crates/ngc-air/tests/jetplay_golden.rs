//! ngc-air's HORNET player layer against the JS: native/golden/air/jetplay.json.gz (exporter
//! tools/golden/air/jetplay.mjs). Every record is one call of the layer's API (update, key, cmd, click, launch,
//! respot, stow, hurt, stoppedOnDeck) from the layer's recorded state, with the recorded host: the test compares the
//! state after it (the layer's and the flight model's), the result, every host call in order with its arguments, the
//! dice drawn and the countermeasures dropped. `cargo test -p ngc-air --test jetplay_golden -- --nocapture`

#![recursion_limit = "512"]

mod jetlayer;
use jetlayer::*;
use jetlayer::{common, play};
use ngc_golden::{Golden, Tol};
use play::{RecWorld, hud_world};

#[test]
fn every_recorded_call() {
    let g = Golden::load("air/jetplay.json");
    let mut acc = Acc::new("jetplay (state after, results, host calls)", Tol::DEFAULT);
    let (mut n, mut by_fn) = (0usize, std::collections::BTreeMap::<String, usize>::new());
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        let dt = f64_of(&case["input"]["dt"]);
        for (k, c) in case["calls"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let f = c["fn"].as_str().unwrap();
            *by_fn.entry(f.to_string()).or_default() += 1;
            let at = format!("{name}#{k} {f}");
            let mut p = load(&c["before"]);
            let mut w = RecWorld::new(c, name.starts_with("deckops"), acc, at.clone());
            let args = c["args"].as_array().unwrap();
            let now = f64_of(&c["in"]["now"]);
            let ret: Value = match f {
                "update" => {
                    let inp = JetInput {
                        keys: play::keys(&c["in"]["keys"]),
                        hotas: play::hotas(&c["in"]["ctl"]),
                        fire: args[1]["fire"].as_bool().unwrap(),
                        now,
                        autopilot: if c["before"]["autopilot"].as_bool().unwrap() {
                            Some(common::ctl_of(&c["after"]["ctl"]))
                        } else {
                            None
                        },
                    };
                    assert_eq!(f64_of(&args[0]), dt);
                    p.update(&mut w, dt, &inp);
                    Value::Null
                }
                "key" => json!(p.key(&mut w, args[0].as_str().unwrap())),
                "cmd" => {
                    p.cmd(&mut w, args[0].as_str().unwrap());
                    Value::Null
                }
                "click" => {
                    p.click(&mut w, args[0].as_str().unwrap());
                    Value::Null
                }
                "launch" => json!(p.launch(&mut w)),
                "respot" => {
                    p.respot(&mut w);
                    Value::Null
                }
                "stow" => {
                    p.stow();
                    Value::Null
                }
                "hurt" => {
                    p.hurt(&mut w, f64_of(&args[0]), args[1].as_str().unwrap(), now);
                    Value::Null
                }
                "stoppedOnDeck" => json!(p.stopped_on_deck(&w)),
                o => panic!("fn {o}"),
            };
            acc = w.finish();
            acc.json(&ret, &c["ret"], &format!("{at} ret"));
            let mut want = c["after"].clone();
            let wj = want.as_object_mut().unwrap().remove("J").unwrap();
            want.as_object_mut().unwrap().remove("autopilot");
            acc.json(&state_json(&p), &want, &at);
            jet_cmp(&mut acc, &p.j, &wj, &at);
        }
    }
    println!("{n} recorded calls: {by_fn:?}");
    assert!(acc.report(), "jetplay differs from the JS");
}

fn opt_v(x: Option<ngc_core::three::Vector3>) -> Value {
    x.map_or(Value::Null, v)
}
fn carrier_json(c: &Option<ngc_air::playkit::CarrierInfo>) -> Value {
    c.as_ref().map_or(
        Value::Null,
        |c| json!({ "pos": v(c.pos), "dist": c.dist, "brg": c.brg, "icls": c.icls.map(|i| json!([i.gs, i.loc])) }),
    )
}
/// `hudState`'s fields in the shape of jethud.mjs's `hudJson`.
fn hud_json(h: &JetHud) -> Value {
    json!({
        "power": h.power, "battPower": h.batt_power, "batt": h.batt, "apu": h.apu, "crank": h.crank,
        "cautLights": h.caut_lights, "ddiCautions": h.ddi_cautions, "ufcOpt": h.ufc_opt, "flicker": h.flicker,
        "mode": h.mode.as_str(), "arm": h.arm, "agl": h.agl, "bingo": h.bingo, "avionics": h.dmg.avionics,
        "fcsOk": h.dmg.mods.fcs_ok,
        "tgt": h.tgt.as_ref().map(|t| json!({ "u": t.u, "name": t.name, "pos": v(t.pos), "range": t.range, "lock": t.lock,
            "shoot": t.shoot, "off": t.off })),
        "seeker": h.seeker.map(|s| json!({ "dir": v(s.dir), "locked": s.locked })),
        "pipper": opt_v(h.pipper), "ccip": opt_v(h.ccip), "carrier": carrier_json(&h.carrier),
        "radar": { "range": h.radar_range, "contacts": h.contacts.iter().map(|k| json!({ "u": k.u, "range": k.range, "az": k.az,
            "ship": k.ship, "alt": k.alt, "locked": k.locked })).collect::<Vec<_>>() },
        "wpt": h.wpt.as_ref().map(|w| json!({ "name": w.name, "brg": w.brg, "dist": w.dist })),
        "cautions": h.cautions, "masterCaution": h.master_caution, "fire": h.fire, "lights": h.lights, "pbrake": h.pbrake,
        "warn": h.warn, "hover": h.hover, "cm": [h.cm.0, h.cm.1, h.cm.2], "ufc": h.ufc,
    })
}

#[test]
fn hud_state() {
    let g = Golden::load("air/jethud.json");
    let mut acc = Acc::new("jethud (hudState, gunPipper, ccip, carrierInfo)", Tol::DEFAULT);
    let (mut n, mut huds) = (0usize, 0usize);
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        for (k, r) in case["recs"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let at = format!("{name}#{k} t={}", r["t"]);
            let p = load(&r["state"]);
            let mut w = hud_world(r, acc, at.clone());
            let hp = &r["helpers"];
            if hp["pipper"] != "throws" {
                let got = v(p.gun_pipper(&w));
                w.acc.json(&got, &hp["pipper"], &format!("{at} gunPipper"));
            }
            let got = opt_v(p.ccip(&w));
            w.acc.json(&got, &hp["ccip"], &format!("{at} ccip"));
            let got = carrier_json(&p.carrier_info(&w));
            w.acc.json(&got, &hp["carrier"], &format!("{at} carrierInfo"));
            let h = p.hud_state(&w, r["hover"].as_str());
            if !r["hud"].is_null() {
                huds += 1;
                w.acc.json(&hud_json(&h), &r["hud"], &format!("{at} hudState"));
            }
            acc = w.finish();
        }
    }
    println!("{n} HUD records, {huds} hudState");
    assert!(acc.report(), "the HORNET's HUD helpers differ from the JS");
}

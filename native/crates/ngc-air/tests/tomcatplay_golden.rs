//! ngc-air's TOMCAT player layer against the JS: native/golden/air/tomcatplay.json.gz (exporter
//! tools/golden/air/tomcatplay.mjs). Every record is one call of the layer's API (update, key, cmd, click, launch,
//! respot, stow, hurt, stoppedOnDeck, setSeat, shutdown) from the layer's recorded state with the recorded host; the
//! test compares the state after it (the layer's, the flight director's, the flight model's), the result, every host
//! call in order with its arguments, the dice and the countermeasures dropped.
//! `cargo test -p ngc-air --test tomcatplay_golden -- --nocapture`
#![recursion_limit = "512"]

mod tomcatlayer;
use ngc_golden::{Golden, Tol};
use tomcatlayer::play::RecWorld;
use tomcatlayer::*;
use tomcatlayer::{common, play};

#[test]
fn every_recorded_call() {
    let g = Golden::load("air/tomcatplay.json");
    let mut acc = Acc::new("tomcatplay (state after, results, host calls)", Tol::DEFAULT);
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
                    let inp = TomcatInput {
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
                "shutdown" => {
                    p.shutdown();
                    Value::Null
                }
                "setSeat" => json!(p.set_seat(&mut w, args[0].as_u64().unwrap() as usize)),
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
            jet_cmp(&mut acc, &p.a, &wj, &at);
        }
    }
    println!("{n} recorded calls: {by_fn:?}");
    assert!(acc.report(), "tomcatplay differs from the JS");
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
/// `hudState`'s fields in the shape of tomcathud.mjs's `hudJson`.
fn hud_json(h: &TomcatHud) -> Value {
    json!({
        "seat": h.seat, "power": h.power, "ess": h.ess,
        "ss": { "thrOff": h.ss.thr_off, "crank": crank_name(h.ss.crank), "gen": h.ss.gen_sw },
        "sasCh": h.sas_ch, "dump": h.dump, "flicker": h.flicker, "avionics": h.avionics, "mode": h.mode, "arm": h.arm,
        "wpn": h.wpn.as_str(), "count": h.count, "agl": h.agl, "bingo": h.bingo,
        "tgt": h.tgt.as_ref().map(|t| json!({ "u": t.u, "pos": v(t.pos), "range": t.range, "lock": t.lock, "shoot": t.shoot,
            "name": t.name })),
        "seeker": h.seeker.map(|s| json!({ "dir": v(s.dir), "locked": s.locked })),
        "pipper": opt_v(h.pipper), "carrier": carrier_json(&h.carrier),
        "tracks": h.tracks.iter().map(|t| json!({ "u": t.u, "n": t.n, "brg": t.brg, "range": t.range, "az": t.az, "el": t.el,
            "ship": t.ship, "vrel": [t.vrel_hdg, t.vrel_spd], "alt": t.alt, "name": t.name, "hooked": t.hooked,
            "locked": t.locked })).collect::<Vec<_>>(),
        "lock": h.lock, "tidRange": h.tid_range,
        "wpt": h.wpt.as_ref().map(|w| json!({ "name": w.name, "brg": w.brg, "dist": w.dist })),
        "cautions": h.cautions, "masterCaution": h.master_caution, "fire": h.fire, "lights": h.lights, "pbrake": h.pbrake,
        "hover": h.hover,
        "sweep": { "mode": h.sweep.mode, "cmd": h.sweep.cmd, "handle": h.sweep.handle, "thumb": h.sweep.thumb },
        "afcs": ap_name(h.afcs), "sas": h.sas, "hsdMode": h.hsd_mode, "gmax": h.gmax, "gmin": h.gmin,
        "rwr": h.rwr.iter().map(|o| json!({ "brg": o.brg, "r": o.r, "sym": o.sym, "lock": o.lock, "launch": o.launch }))
            .collect::<Vec<_>>(),
        "rwrLaunch": h.rwr_launch, "cm": [h.cm.0, h.cm.1], "wheels": h.wheels, "altLow": h.alt_low, "shaker": h.shaker,
        "stalled": h.stalled, "stallCue": h.stall_cue, "stbyOff": h.stby_off,
    })
}

#[test]
fn hud_state() {
    let g = Golden::load("air/tomcathud.json");
    let mut acc = Acc::new("tomcathud (hudState, gunPipper, carrierInfo)", Tol::DEFAULT);
    let mut n = 0usize;
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        for (k, r) in case["recs"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let at = format!("{name}#{k} t={}", r["t"]);
            let p = load(&r["state"]);
            let mut w = play::hud_world(r, acc, at.clone());
            let hp = &r["helpers"];
            let got = v(p.gun_pipper(&w));
            w.acc.json(&got, &hp["pipper"], &format!("{at} gunPipper"));
            let got = carrier_json(&p.carrier_info(&w));
            w.acc.json(&got, &hp["carrier"], &format!("{at} carrierInfo"));
            let h = p.hud_state(&w, r["hover"].as_str());
            w.acc.json(&hud_json(&h), &r["hud"], &format!("{at} hudState"));
            acc = w.finish();
        }
    }
    println!("{n} HUD records");
    assert!(acc.report(), "the TOMCAT's HUD helpers differ from the JS");
}

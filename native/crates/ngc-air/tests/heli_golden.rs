//! ngc-air's helicopter control layer against the JS: native/golden/air/heli.json (exporter tools/golden/air/heli.mjs).
//! Every record is one `read(dt, H, opts)` (with the toggleSas / setCollective calls made just before it) from the
//! input's recorded state, with the recorded keys, HOTAS state and flight-model state; the test compares the result,
//! the state after it and the messages said. `cargo test -p ngc-air --test heli_golden -- --nocapture`

use ngc_air::heli::{Actions, AssistI, CollSrc, HeliCtl, HeliInput, HotasState, Keys, Pressed};
use ngc_air::huey::{HueySim, Mods};
use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};

fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
fn flag(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}
fn load(s: &Value) -> HeliInput {
    let kb = &s["kb"];
    let i = &s["I"];
    HeliInput {
        sas: s["sas"].as_bool().unwrap(),
        sas_by_user: s["sasByUser"].as_bool().unwrap(),
        coll_kb: f64_of(&s["collKb"]),
        coll_src: match s["collSrc"].as_str().unwrap() {
            "kb" => CollSrc::Kb,
            "hotas" => CollSrc::Hotas,
            o => panic!("collSrc {o}"),
        },
        last_hw: opt(&s["lastHw"]),
        kb: [f64_of(&kb["x"]), f64_of(&kb["y"]), f64_of(&kb["p"])],
        i: AssistI {
            lon: f64_of(&i["lon"]),
            lat: f64_of(&i["lat"]),
            ped: f64_of(&i["ped"]),
            th: f64_of(&i["th"]),
            ph: f64_of(&i["ph"]),
        },
        stick_used: s["stickUsed"].as_bool().unwrap(),
        assist_tune: ngc_air::heli::AssistTune::SOURCE,
    }
}
fn nums(h: &HeliInput) -> Vec<f64> {
    vec![h.coll_kb, h.last_hw.unwrap_or(-9.0), h.kb[0], h.kb[1], h.kb[2], h.i.lon, h.i.lat, h.i.ped, h.i.th, h.i.ph]
}
fn flags(h: &HeliInput) -> (bool, bool, CollSrc, bool, bool) {
    (h.sas, h.sas_by_user, h.coll_src, h.last_hw.is_some(), h.stick_used)
}
fn hotas(c: &Value) -> Option<HotasState> {
    if c.is_null() {
        return None;
    }
    let stick = if c["stick"].is_object() { Some((opt(&c["stick"]["x"]), opt(&c["stick"]["y"]))) } else { None };
    let a = &c["actions"];
    let p = &c["pressed"];
    Some(HotasState {
        throttle: opt(&c["throttle"]),
        stick,
        rudder: opt(&c["rudder"]),
        has_pedals: flag(&c["hasPedals"]),
        source: c["source"].as_str().map(String::from),
        actions: if a.is_object() {
            Some(Actions {
                fire: flag(&a["fire"]),
                pickle: flag(&a["pickle"]),
                airbrake: flag(&a["airbrake"]),
                missile: flag(&a["missile"]),
                bomb: flag(&a["bomb"]),
                wheelbrake: flag(&a["wheelbrake"]),
                ..Actions::default()
            })
        } else {
            None
        },
        hat_x: opt(&c["hatX"]),
        hat_y: opt(&c["hatY"]),
        pressed: if p.is_object() {
            Some(Pressed {
                gear: flag(&p["gear"]),
                flaps: flag(&p["flaps"]),
                hook: flag(&p["hook"]),
                view: flag(&p["view"]),
                ..Pressed::default()
            })
        } else {
            None
        },
        ..HotasState::default()
    })
}
fn out_nums(o: &HeliCtl) -> Vec<f64> {
    vec![o.cx, o.cy, o.pedal, o.coll, o.hat_x, o.hat_y, o.raw.0, o.raw.1, o.raw.2]
}
type OutFlags = (bool, bool, bool, bool, bool, String, Option<bool>, Option<(bool, bool, bool, bool)>);
fn out_flags(o: &HeliCtl) -> OutFlags {
    (
        o.sas,
        o.fire,
        o.winch,
        o.rocket,
        o.bomb,
        o.source.clone(),
        o.starter,
        o.press.map(|p| (p.sas, p.trim, p.light, p.view)),
    )
}
fn out_of(o: &Value) -> HeliCtl {
    let p = &o["press"];
    HeliCtl {
        cx: f64_of(&o["cx"]),
        cy: f64_of(&o["cy"]),
        pedal: f64_of(&o["pedal"]),
        coll: f64_of(&o["coll"]),
        sas: o["sas"].as_bool().unwrap(),
        fire: o["fire"].as_bool().unwrap(),
        winch: o["winch"].as_bool().unwrap(),
        rocket: o["rocket"].as_bool().unwrap(),
        bomb: o["bomb"].as_bool().unwrap(),
        hat_x: f64_of(&o["hatX"]),
        hat_y: f64_of(&o["hatY"]),
        source: o["source"].as_str().unwrap().into(),
        raw: (f64_of(&o["raw"]["cx"]), f64_of(&o["raw"]["cy"]), f64_of(&o["raw"]["pedal"])),
        starter: o["starter"].as_bool(),
        press: if p.is_object() {
            Some(ngc_air::heli::Press {
                sas: p["sas"].as_bool().unwrap(),
                trim: p["trim"].as_bool().unwrap(),
                light: p["light"].as_bool().unwrap(),
                view: p["view"].as_bool().unwrap(),
            })
        } else {
            None
        },
    }
}
fn said(v: &Value) -> Vec<(String, f64)> {
    v.as_array().unwrap().iter().map(|s| (s[0].as_str().unwrap().to_string(), f64_of(&s[1]))).collect()
}

#[test]
fn every_recorded_read() {
    let g = Golden::load("air/heli.json");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let (mut n, mut assisted) = (0, 0);
    for case in g.cases() {
        let dt = f64_of(&case["input"]["dt"]);
        let name = case["name"].as_str().unwrap();
        for (k, c) in case["calls"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let at = format!("{name}#{k}");
            let mut hi = load(&c["before"]);
            // toggleSas / setCollective just before the read
            let mut act_said = Vec::new();
            for a in c["act"].as_array().unwrap() {
                match a[0].as_str().unwrap() {
                    "toggleSas" => hi.toggle_sas(&mut |t, s| act_said.push((t.to_string(), s))),
                    "setCollective" => hi.set_collective(f64_of(&a[1])),
                    o => panic!("{o}"),
                }
            }
            assert_eq!(act_said, said(&c["actSaid"]), "{at}: toggle messages");
            let kv = &c["keys"];
            let keys = Keys {
                right: flag(&kv["right"]),
                left: flag(&kv["left"]),
                back: flag(&kv["back"]),
                fwd: flag(&kv["fwd"]),
                ped_r: flag(&kv["ped_r"]),
                ped_l: flag(&kv["ped_l"]),
                winch: flag(&kv["winch"]),
                coll_up: flag(&kv["coll_up"]),
                coll_dn: flag(&kv["coll_dn"]),
            };
            let st = hotas(&c["ctl"]);
            let hw = c["hw"].as_bool().unwrap();
            let o = &c["opts"];
            let trim = o["trim"].as_bool().unwrap_or(true);
            let mods = if o["mods"].is_object() {
                Some(Mods { hyd_ok: o["mods"]["hydOk"].as_bool().unwrap(), ..Mods::default() })
            } else {
                None
            };
            let h = if c["H"].is_object() {
                let hs = &c["H"];
                let mut s = HueySim::new(9.81);
                let q = f64s(&hs["q"]);
                s.q = Quaternion::new(q[0], q[1], q[2], q[3]);
                let w = f64s(&hs["w"]);
                s.w = Vector3::new(w[0], w[1], w[2]);
                let v = f64s(&hs["vel"]);
                s.vel = Vector3::new(v[0], v[1], v[2]);
                s.landed = hs["landed"].as_bool().unwrap();
                Some(s)
            } else {
                None
            };
            let mut msgs = Vec::new();
            let was_sas = hi.sas;
            let out = hi.read(dt, h.as_ref(), &keys, st.as_ref(), hw, trim, mods.as_ref(), &mut |t, s| {
                msgs.push((t.to_string(), s))
            });
            if was_sas && hi.sas && h.is_some() && mods.is_none_or(|m| m.hyd_ok) {
                assisted += 1;
            }
            assert_eq!(msgs, said(&c["said"]), "{at}: messages");
            let wo = out_of(&c["out"]);
            assert_eq!(out_flags(&out), out_flags(&wo), "{at}: result flags");
            got.extend(out_nums(&out));
            want.extend(out_nums(&wo));
            let wa = load(&c["after"]);
            assert_eq!(flags(&hi), flags(&wa), "{at}: state flags");
            got.extend(nums(&hi));
            want.extend(nums(&wa));
        }
    }
    println!("{n} recorded reads ({assisted} with the stability assist)");
    compare("heli read / assist (result, state after)", &got, &want, Tol::DEFAULT).assert_ok();
}

#[test]
fn toggles() {
    // toggleSas / setCollective as heli.js has them
    let mut hi = HeliInput::new();
    let mut said = Vec::new();
    hi.toggle_sas(&mut |t, s| said.push((t.to_string(), s)));
    hi.toggle_sas(&mut |t, s| said.push((t.to_string(), s)));
    assert!(hi.sas && hi.sas_by_user);
    assert_eq!(said[0].0, ngc_air::heli::SAY_SAS_OFF);
    assert_eq!(said[1].0, ngc_air::heli::SAY_SAS_ON);
    hi.coll_src = CollSrc::Hotas;
    hi.set_collective(0.42);
    assert_eq!((hi.coll_kb, hi.coll_src), (0.42, CollSrc::Kb));
    assert_eq!(HeliInput::new().i, AssistI { lon: 0.0, lat: 0.0, ped: -0.2, th: 0.07, ph: -0.02 });
}

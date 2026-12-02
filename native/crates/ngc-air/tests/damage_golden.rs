//! ngc-air's stand-alone damage models against the JS: native/golden/air/damage.json (exporter
//! tools/golden/air/damage.mjs): the Hornet's (jetdamage.js) and the CH-46's (ch46damage.js). Every record is one call
//! from a recorded state with the dice the JS drew. `cargo test -p ngc-air --test damage_golden -- --nocapture`

use ngc_air::jetdamage::{JPARTS, JetDamage, jpart};
use ngc_air::rotary::ch46::Mods;
use ngc_air::rotary::ch46damage::{CH46_DMG_PARTS, Ch46Damage, Ch46Hp, Ch46Sys, DmgEvent, part};
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};

fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
fn dice_of(c: &Value) -> Vec<f64> {
    c["dice"].as_array().unwrap().iter().map(f64_of).collect()
}

#[test]
fn jet_damage() {
    let g = Golden::load("air/damage.json");
    let case = g.case("jet");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let mut n = 0;
    for (i, c) in case["calls"].as_array().unwrap().iter().enumerate() {
        n += 1;
        let at = format!("jet#{i}");
        let load = |s: &Value| {
            let hp = f64s(&s["hp"]);
            JetDamage {
                hp: std::array::from_fn(|k| hp[k]),
                fire: [s["fire"][0].as_bool().unwrap(), s["fire"][1].as_bool().unwrap()],
                bottles: [f64_of(&s["bottles"][0]), f64_of(&s["bottles"][1])],
            }
        };
        let mut d = load(&c["before"]);
        let dice = dice_of(c);
        let mut used = 0;
        let mut rnd = || {
            used += 1;
            dice[used - 1]
        };
        let a = c["args"].as_array().unwrap();
        let out = &c["out"];
        match c["m"].as_str().unwrap() {
            "hit" => {
                let p = a[1].as_str().map(jpart);
                let r = d.hit(f64_of(&a[0]), p, &mut rnd);
                assert_eq!(JPARTS[r].0, out.as_str().unwrap(), "{at}: part hit");
            }
            "extinguish" => assert_eq!(d.extinguish(a[0].as_u64().unwrap() as usize), out.as_str().unwrap(), "{at}"),
            "update" => {
                got.push(d.update(f64_of(&a[0])));
                want.push(f64_of(out));
            }
            "repair" => d.repair(f64_of(&a[0])),
            "reset" => d.reset(),
            m => panic!("{m}"),
        }
        assert_eq!(used, dice.len(), "{at}: dice");
        let w = load(&c["after"]);
        assert_eq!((d.fire, d.bottles), (w.fire, w.bottles), "{at}: fires and bottles");
        got.extend(d.hp);
        want.extend(w.hp);
        let m = d.mods();
        let wm = &c["mods"];
        assert_eq!(
            (m.mods.fcs_ok, m.mods.gear_ok, m.mods.hook_ok),
            (wm["fcsOk"].as_bool().unwrap(), wm["gearOk"].as_bool().unwrap(), wm["hookOk"].as_bool().unwrap()),
            "{at}: mods"
        );
        got.extend([m.mods.eng[0], m.mods.eng[1], m.mods.hyd, m.avionics]);
        want.extend([f64_of(&wm["eng"][0]), f64_of(&wm["eng"][1]), f64_of(&wm["hyd"]), f64_of(&wm["avionics"])]);
        let wc: Vec<&str> = c["cautions"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
        assert_eq!(d.cautions(), wc, "{at}: cautions");
        assert_eq!(d.damaged(), c["damaged"].as_bool().unwrap(), "{at}: damaged");
    }
    println!("jetdamage: {n} calls");
    compare("jetdamage", &got, &want, Tol::EXACT).assert_ok();
}

struct Ch46State {
    d: Ch46Damage,
    hp: Ch46Hp,
    sys: Ch46Sys,
    mods: Option<Mods>,
    rpm: f64,
    torque: f64,
}
fn event(e: &Value) -> DmgEvent {
    let name: &'static str = match e["e"].as_str().unwrap() {
        "fire" => "fire",
        "fireOut" => "fireOut",
        "seized" => "seized",
        "syncFail" => "syncFail",
        "afcsFail" => "afcsFail",
        o => panic!("event {o}"),
    };
    let id: Option<&'static str> = e["id"].as_str().map(|s| CH46_DMG_PARTS[part(s)].id);
    DmgEvent { e: name, k: e["k"].as_u64().map(|k| k as usize), id }
}
fn ch46_load(s: &Value) -> Ch46State {
    let hp = f64s(&s["hp"]);
    let m = &s["mods"];
    Ch46State {
        d: Ch46Damage {
            fire: [f64_of(&s["fire"][0]), f64_of(&s["fire"][1])],
            fire_t: [f64_of(&s["fireT"][0]), f64_of(&s["fireT"][1])],
            bottles: f64_of(&s["bottles"]),
            events: s["events"].as_array().unwrap().iter().map(event).collect(),
            sync_gone: s["syncGone"].as_bool().unwrap(),
        },
        hp: std::array::from_fn(|k| hp[k]),
        sys: Ch46Sys {
            ecl: [f64_of(&s["sys"]["ecl"][0]), f64_of(&s["sys"]["ecl"][1])],
            afcs: s["sys"]["afcs"].as_bool().unwrap(),
            sas: s["sys"]["sas"].as_bool().unwrap(),
        },
        mods: if m.is_object() {
            Some(Mods { eng_k: [opt(&m["engK0"]), opt(&m["engK1"])], vib: opt(&m["vib"]), ..Mods::default() })
        } else {
            None
        },
        rpm: f64_of(&s["rpm"]),
        torque: opt(&s["torque"]).unwrap_or(f64::NAN),
    }
}

#[test]
fn ch46_damage() {
    let g = Golden::load("air/damage.json");
    let case = g.case("ch46");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let mut n = 0;
    for (i, c) in case["calls"].as_array().unwrap().iter().enumerate() {
        n += 1;
        let at = format!("ch46#{i}");
        let mut s = ch46_load(&c["before"]);
        let dice = dice_of(c);
        let mut used = 0;
        let mut rnd = || {
            used += 1;
            dice[used - 1]
        };
        let a = c["args"].as_array().unwrap();
        let out = &c["out"];
        match c["m"].as_str().unwrap() {
            "after" => s.d.after(part(a[0].as_str().unwrap()), &s.hp, &mut rnd),
            "ignite" => s.d.ignite(a[0].as_u64().unwrap() as usize),
            "extinguish" => assert_eq!(s.d.extinguish(&mut s.sys, &mut rnd), out.as_str().unwrap(), "{at}"),
            "update" => {
                let ev = s.d.update(f64_of(&a[0]), &mut s.hp, &mut s.sys, s.rpm, s.torque, &mut s.mods, &mut rnd);
                let we: Vec<DmgEvent> = out.as_array().unwrap().iter().map(event).collect();
                assert_eq!(ev, we, "{at}: events");
            }
            "repair" => s.d.repair(),
            "reset" => s.d.reset(),
            m => panic!("{m}"),
        }
        assert_eq!(used, dice.len(), "{at}: dice");
        let w = ch46_load(&c["after"]);
        assert_eq!(
            (s.d.fire, s.d.bottles, s.d.sync_gone, &s.d.events, s.sys.afcs, s.sys.sas),
            (w.d.fire, w.d.bottles, w.d.sync_gone, &w.d.events, w.sys.afcs, w.sys.sas),
            "{at}: state"
        );
        assert_eq!(s.mods.is_some(), w.mods.is_some(), "{at}: S.mods");
        got.extend(s.hp);
        want.extend(w.hp);
        got.extend(s.d.fire_t);
        want.extend(w.d.fire_t);
        got.extend(s.sys.ecl);
        want.extend(w.sys.ecl);
        if let (Some(a), Some(b)) = (s.mods, w.mods) {
            assert_eq!(
                (a.eng_k.map(|x| x.is_some()), a.vib.is_some()),
                (b.eng_k.map(|x| x.is_some()), b.vib.is_some())
            );
            got.extend(a.eng_k.into_iter().flatten().chain(a.vib));
            want.extend(b.eng_k.into_iter().flatten().chain(b.vib));
        }
        got.push(Ch46Damage::boost(&s.hp));
        want.push(f64_of(&c["boost"]));
        assert_eq!(s.d.damaged(), c["damaged"].as_bool().unwrap(), "{at}: damaged");
    }
    println!("ch46damage: {n} calls");
    compare("ch46damage", &got, &want, Tol::EXACT).assert_ok();
}

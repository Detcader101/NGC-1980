//! ngc-air's sling load against the JS: native/golden/air/sling.json (exporter tools/golden/air/sling.mjs). One
//! `S.step` from every recorded state; `hookExt`'s callback from recorded helicopter states (with `downwashAt`);
//! `hookCheck`, `loadOf`, `coupledPeriod`, `pendulumPeriod`. `cargo test -p ngc-air --test sling_golden -- --nocapture`

use ngc_air::airlift::sling::{
    CH46E_HOOK, CH53D_HOOK, HookSeen, Load, Sling, SlingEnv, SlingHook, UH1H_HOOK, coupled_period, downwash_at,
    hook_check, load, load_of,
};
use ngc_air::huey::HueySim;
use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};

fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
fn a3(v: &Value) -> [f64; 3] {
    let a = f64s(v);
    [a[0], a[1], a[2]]
}
fn spec(v: &Value) -> Load {
    let a = a3(&v["A"]);
    Load {
        label: "",
        mass: f64_of(&v["mass"]),
        a,
        cg: f64_of(&v["cg"]),
        apex: f64_of(&v["apex"]),
        strop: f64_of(&v["strop"]),
        v_kt: f64_of(&v["vKt"]),
    }
}
fn load_state(s: &mut Sling, v: &Value) {
    s.p = a3(&v["p"]);
    s.v = a3(&v["v"]);
    s.f = a3(&v["F"]);
    let sw = f64s(&v["swing"]);
    s.swing = [sw[0], sw[1]];
    let n = |k: &str| f64_of(&v[k]);
    let b = |k: &str| v[k].as_bool().unwrap();
    s.t = n("T");
    s.tg = n("Tg");
    s.tpeak = n("Tpeak");
    s.taut = b("taut");
    s.ground = b("ground");
    s.wet = b("wet");
    s.depth = n("depth");
    s.g_n = n("gN");
    s.impact = n("impact");
    s.swing_deg = n("swingDeg");
    s.yaw = n("yaw");
    s.osc_ph = n("oscPh");
    s.air = n("air");
    s.wash = n("wash");
    s.parted = b("parted");
    s.over = n("over");
}
fn nums(s: &Sling) -> (Vec<f64>, (bool, bool, bool, bool)) {
    let mut v = s.p.to_vec();
    v.extend(s.v);
    v.extend(s.f);
    v.extend(s.swing);
    v.extend([s.t, s.tg, s.tpeak, s.depth, s.g_n, s.impact, s.swing_deg, s.yaw, s.osc_ph, s.air, s.wash, s.over]);
    (v, (s.taut, s.ground, s.wet, s.parted))
}
/// Run `f` with the sling env a record describes.
fn with_env<R>(e: &Value, f: impl FnOnce(&SlingEnv) -> R) -> R {
    let g = f64_of(&e["g"]);
    let ground = move |_: f64, _: f64| g;
    let wet = e["water"].as_bool();
    let water = move |_: f64, _: f64| wet.unwrap_or(false);
    let env = SlingEnv {
        ground: &ground,
        water: if wet.is_some() { Some(&water) } else { None },
        wind: e["wind"].as_array().map(|w| [f64_of(&w[0]), f64_of(&w[1])]),
        wash: opt(&e["wash"]).unwrap_or(0.0),
        hook_yaw: opt(&e["hookYaw"]),
        limit: opt(&e["limit"]),
        ult: opt(&e["ult"]),
        free: e["free"].as_bool().unwrap_or(false),
    };
    f(&env)
}

#[test]
fn every_recorded_step() {
    let g = Golden::load("air/sling.json");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let mut n = 0;
    for case in g.cases() {
        let Some(steps) = case["steps"].as_array() else { continue };
        let name = case["name"].as_str().unwrap();
        let sp = spec(&case["input"]["spec"]);
        for (k, st) in steps.iter().enumerate() {
            n += 1;
            let mut s = Sling::new(sp);
            load_state(&mut s, &st["before"]);
            let f = with_env(&st["env"], |env| s.step(f64_of(&st["h"]), a3(&st["hp"]), a3(&st["hv"]), env));
            let mut w = Sling::new(sp);
            load_state(&mut w, &st["after"]);
            let (gv, gf) = nums(&s);
            let (wv, wf) = nums(&w);
            assert_eq!(gf, wf, "{name}#{k}: flags");
            got.extend(gv);
            want.extend(wv);
            got.extend(f);
            want.extend(a3(&st["F"]));
        }
    }
    println!("{n} sling steps");
    compare("sling steps", &got, &want, Tol::DEFAULT).assert_ok();
}

#[test]
fn hook_ext_on_the_huey() {
    let g = Golden::load("air/sling.json");
    let case = g.case("hookExt");
    let (mut got, mut want) = (Vec::new(), Vec::new());
    let mut n = 0;
    for c in case["calls"].as_array().unwrap() {
        n += 1;
        let b = &c["before"];
        let mut hh = HueySim::new(9.81);
        let q = f64s(&b["q"]);
        hh.q = Quaternion::new(q[0], q[1], q[2], q[3]);
        let v = |k: &str| {
            let a = a3(&b[k]);
            Vector3::new(a[0], a[1], a[2])
        };
        hh.w = v("w");
        hh.pos = v("pos");
        hh.vel = v("vel");
        hh.li = f64_of(&b["li"]);
        hh.omega = f64_of(&b["omega"]);
        let mut s = Sling::new(spec(&b["spec"]));
        load_state(&mut s, &b["S"]);
        let e = c["env"].clone();
        let mut washes = Vec::new();
        let hook = SlingHook::new(
            UH1H_HOOK.at.unwrap(),
            Some(s),
            Box::new(|hh: &HueySim, s: &Sling, f: &mut dyn FnMut(&SlingEnv)| {
                // the bench's envOf: the downwash at the load, the hook's heading 0
                let wash = downwash_at(hh, ngc_air::huey::uh1h::R, s.p[0], s.p[2]);
                washes.push(wash);
                let mut ev = e.clone();
                ev["wash"] = Value::from(wash);
                with_env(&ev, |env| f(env));
            }),
        );
        let mut fw = v("Fw");
        let mut tw = v("Tw");
        hook.ext(f64_of(&c["h"]), &hh, &mut fw, &mut tw);
        let a = &c["after"];
        let s = hook.sling.borrow().clone().unwrap();
        let mut ws = s.clone();
        load_state(&mut ws, &a["S"]);
        let (gv, gf) = nums(&s);
        let (wv, wf) = nums(&ws);
        assert_eq!(gf, wf);
        got.extend(gv);
        want.extend(wv);
        got.extend([fw.x, fw.y, fw.z, tw.x, tw.y, tw.z]);
        want.extend(a3(&a["Fw"]).into_iter().chain(a3(&a["Tw"])));
        let seen: HookSeen = *hook.seen.borrow();
        got.extend(seen.hp.into_iter().chain(seen.hv));
        want.extend(a3(&a["hp"]).into_iter().chain(a3(&a["hv"])));
        drop(hook);
        got.push(washes[0]);
        want.push(opt(&c["env"]["wash"]).unwrap_or(0.0));
    }
    println!("{n} hookExt calls");
    compare("hookExt (sling, Fw, Tw, hook, downwash)", &got, &want, Tol::DEFAULT).assert_ok();
}

#[test]
fn pure_functions() {
    let g = Golden::load("air/sling.json");
    let o = &g.case("pure")["output"];
    for r in o["hookCheck"].as_array().unwrap() {
        let hook = match r[0].as_str().unwrap() {
            "uh1h" => UH1H_HOOK,
            "ch46e" => CH46E_HOOK,
            "ch53d" => CH53D_HOOK,
            h => panic!("{h}"),
        };
        assert_eq!(hook_check(&hook, &load(r[1].as_str().unwrap()).unwrap()), r[2].as_str().unwrap());
    }
    let (mut got, mut want) = (Vec::new(), Vec::new());
    for r in o["loadOf"].as_array().unwrap() {
        let ms = f64_of(&r[1]);
        got.push(load_of(r[0].as_str().unwrap(), if ms != 0.0 { Some(ms) } else { None }).mass);
        want.push(f64_of(&r[2]));
    }
    for r in o["coupled"].as_array().unwrap() {
        let a = f64s(r);
        got.push(coupled_period(a[0], a[1], a[2]));
        want.push(a[3]);
    }
    for r in o["period"].as_array().unwrap() {
        got.push(Sling::new(load(r[0].as_str().unwrap()).unwrap()).pendulum_period());
        want.push(f64_of(&r[1]));
    }
    compare("loadOf, coupledPeriod, pendulumPeriod", &got, &want, Tol::DEFAULT).assert_ok();
}

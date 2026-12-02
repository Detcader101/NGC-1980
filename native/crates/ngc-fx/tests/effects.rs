//! ngc-fx effects.rs against the JS: native/golden/fx/effects.json (exporter tools/golden/fx/effects.mjs):
//! renderkit/effects.js's presets, createParticleSystem's buffers, uniforms and rules, and renderkit/gamefx.js's
//! systems as a fresh RenderKit fx builds them.

use ngc_fx::effects::{
    Kind, Options, PARTICLE_PRESETS, ParticleSystem, burst_slot, create_particle_system, embers_slot, fire_slot,
    motion, wash_dust, wash_spray,
};
use ngc_golden::{Acc, Golden, Tol};
use serde_json::Value;

fn hex(v: &Value) -> Vec<f32> {
    let s = v.as_str().unwrap().as_bytes();
    let nib = |c: u8| (c as char).to_digit(16).unwrap() as u8;
    let bytes: Vec<u8> = s.chunks(2).map(|p| nib(p[0]) << 4 | nib(p[1])).collect();
    bytes.chunks(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}

fn options(v: &Value) -> Options {
    let mut o = Options::default();
    if let Some(k) = v["kind"].as_str() {
        o.kind = Kind::parse(k).expect("kind");
    }
    let f = |k: &str| v[k].as_f64();
    if let Some(c) = f("count") {
        o.count = c;
    }
    if let Some(s) = f("seed") {
        o.seed = s;
    }
    if let Some(s) = f("spread") {
        o.spread = s;
    }
    if v["spread"].as_str() == Some("Infinity") {
        o.spread = f64::INFINITY;
    }
    if let Some(l) = v["loop"].as_bool() {
        o.looping = l;
    }
    o.color = v["color"].as_u64().map(|c| c as u32);
    o.end_color = v["endColor"].as_u64().map(|c| c as u32);
    o.size = f("size");
    o.speed = f("speed");
    o.gravity = f("gravity");
    o.life = f("life");
    o.opacity = f("opacity");
    o.additive = v["additive"].as_bool();
    o.stretch = f("stretch");
    o
}

/// The uniforms: the colours through three's sRGB-to-linear `pow` (`Tol::DEFAULT`), the rest exact; the buffers are `f32` stores of
/// `+ - * /` (createParticleSystem) or of sines and cosines (the slots' and the wash's overrides): `Tol::F32`.
fn check(acc: &mut Acc, buf: &mut Acc, at: &str, s: &ParticleSystem, w: &Value) {
    acc.eq(s.kind as u64, w["kind"].as_u64().unwrap(), || format!("{at}.kind"));
    acc.eq(s.count as u64, w["count"].as_u64().unwrap(), || format!("{at}.count"));
    acc.eq(s.additive, w["additive"].as_bool().unwrap(), || format!("{at}.additive"));
    acc.eq(s.fog, w["fog"].as_bool().unwrap(), || format!("{at}.fog"));
    acc.eq(s.render_order as i64, w["renderOrder"].as_i64().unwrap(), || format!("{at}.renderOrder"));
    for (k, g) in [
        ("life", s.life),
        ("gravity", s.gravity),
        ("size", s.size),
        ("stretch", s.stretch),
        ("loop", s.looping),
        ("opacity", s.opacity),
        ("softness", s.softness),
        ("near", s.near),
        ("far", s.far),
    ] {
        acc.val(g, &w[k], || format!("{at}.{k}"));
    }
    for (k, c) in [("color", s.color), ("endColor", s.end_color)] {
        for (j, g) in [c.r, c.g, c.b].into_iter().enumerate() {
            acc.val(g, &w[k][j], || format!("{at}.{k}[{j}]"));
        }
    }
    for (k, g) in [("origin", &s.origin), ("velocity", &s.velocity), ("seed", &s.seed)] {
        let want = hex(&w[k]);
        acc.eq(g.len(), want.len(), || format!("{at}.{k}.length"));
        for (i, (g, w)) in g.iter().zip(&want).enumerate() {
            buf.num(*g as f64, *w as f64, || format!("{at}.{k}[{i}]"));
        }
    }
}

#[test]
fn presets_and_systems_match_the_js() {
    let g = Golden::load("fx/effects.json");
    // the colours come through three's sRGB-to-linear Math.pow: Tol::DEFAULT (counts, kinds and flags compare exactly)
    let mut acc = Acc::new("effects: rules, uniforms, colours", Tol::DEFAULT);
    let mut buf = Acc::new("effects: per-particle buffers", Tol::F32);

    let p = &g.case("presets")["output"];
    for k in Kind::ALL {
        let (w, r) = (&p[k.name()], PARTICLE_PRESETS[k as usize]);
        acc.eq(r.color as u64, w["color"].as_u64().unwrap(), || format!("{}.color", k.name()));
        acc.eq(r.end_color as u64, w["endColor"].as_u64().unwrap(), || format!("{}.endColor", k.name()));
        for (f, v) in
            [("size", r.size), ("speed", r.speed), ("gravity", r.gravity), ("life", r.life), ("opacity", r.opacity)]
        {
            acc.val(v, &w[f], || format!("{}.{f}", k.name()));
        }
        acc.eq(r.additive, w["additive"].as_bool().unwrap_or(false), || format!("{}.additive", k.name()));
        acc.eq(r.stretch, w["stretch"].as_f64(), || format!("{}.stretch", k.name()));
    }
    acc.eq(Kind::ALL.len(), p.as_object().unwrap().len(), || "preset count".into());

    let c = g.case("create");
    for (i, (o, w)) in c["input"].as_array().unwrap().iter().zip(c["output"].as_array().unwrap()).enumerate() {
        let s = create_particle_system(&options(o)).expect("valid");
        check(&mut acc, &mut buf, &format!("create[{i}]"), &s, w);
    }

    let c = g.case("validation");
    for (i, (o, w)) in c["input"].as_array().unwrap().iter().zip(c["output"].as_array().unwrap()).enumerate() {
        let got = match o["kind"].as_str() {
            Some(k) if Kind::parse(k).is_none() => "RangeError", // an unknown kind (the enum cannot carry one)
            _ => match create_particle_system(&options(o)) {
                Ok(_) => "ok",
                Err(_) => "RangeError",
            },
        };
        acc.eq(got, w.as_str().unwrap(), || format!("validation[{i}] {o}"));
    }

    let w = &g.case("gamefx")["output"];
    for i in 0..10 {
        check(&mut acc, &mut buf, &format!("fires[{i}]"), &fire_slot(i), &w["fires"][i]);
        check(&mut acc, &mut buf, &format!("embers[{i}]"), &embers_slot(i), &w["embers"][i]);
    }
    for i in 0..8 {
        check(&mut acc, &mut buf, &format!("bursts[{i}]"), &burst_slot(i), &w["bursts"][i]);
    }
    check(&mut acc, &mut buf, "washDust", &wash_dust(), &w["washDust"]);
    check(&mut acc, &mut buf, "washSpray", &wash_spray(), &w["washSpray"]);
    let ok = acc.report() & buf.report();
    assert!(ok);
}

/// The transcribed motion's own corners: a looping particle wraps its age; a one-shot one holds at the end of its life.
#[test]
fn transcribed_motion_corners() {
    let s = burst_slot(0);
    let (c0, a0) = motion(&s, 3, 0.0);
    assert_eq!(a0, 0.0);
    assert_eq!(c0, [s.origin[9] as f64, s.origin[10] as f64, s.origin[11] as f64]);
    let (_, a_end) = motion(&s, 3, 5.0);
    assert_eq!(a_end, 1.0, "a one-shot burst holds at age 1");
    let f = fire_slot(0);
    let (_, a) = motion(&f, 0, 1000.0 * f.life);
    assert!((0.0..1.0).contains(&a), "a looping flame wraps: {a}");
}

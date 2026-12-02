//! The player on foot heard (`onfoot`: the program's binding of the Marine's events to the infantry module, a host,
//! not a port: no golden). What it must do: each event of CDX-20261114-034's table makes its call with its
//! arguments, in the source's order; what has no sound in the source makes none; the JS's way has no weight and no
//! pan; the calls survive the recorded list; and played, they sound (and the breath stops when he leaves his feet).

use ngc_audio::board::{FOOT_LOAD, foot_script};
use ngc_audio::infantryaudio::BodyIn;
use ngc_audio::mix::Master;
use ngc_audio::onfoot::{FootCall, FootFacts, OnFoot, bind, bind_effect, mech_of};
use ngc_audio::sfx::Sfx;
use ngc_audio::weight::{Place, Weight};
use ngc_audio::{AudioCtx, Limits, Renderer};
use serde_json::{Value, json};

fn calls(v: &[FootCall]) -> Vec<Value> {
    v.iter().map(FootCall::to_json).collect()
}

fn facts(native: bool) -> FootFacts {
    FootFacts { eye: [0.0, 1.6, 0.0], right: [1.0, 0.0, 0.0], native, ..Default::default() }
}

#[test]
fn every_event_makes_its_call_in_order() {
    let ev = vec![
        json!({"e":"shot","weapon":"M16A1","x":0,"y":1.5,"z":0,"dir":[0,0,-1]}),
        json!({"e":"impact","x":3,"y":1.6,"z":-4,"material":"soil","result":"stop"}),
        json!({"e":"impact","x":0,"y":1.6,"z":-10,"material":"steel","result":"ricochet"}),
        json!({"e":"hit","hit":{"point":[0,1.6,-6],"part":"head"}}),
        json!({"e":"explode","x":0,"y":1.6,"z":-40,"info":{"dud":false,"round":"M433"}}),
        json!({"e":"explode","x":0,"y":1.6,"z":-40,"info":{"dud":true}}),
        json!({"e":"crack","miss":1.2}),
        json!({"e":"crack"}),
        json!({"e":"drop","item":{"inst":1}}),
        json!({"e":"swap"}),
        json!({"e":"body","ev":{"e":"footstep","surface":"concrete","gait":"walk","load":24.5,"stance":"stand"}}),
        json!({"e":"body","ev":{"e":"stance","to":"crouch"}}),
        json!({"e":"body","ev":{"e":"breath","hold":false,"gasp":true}}),
        json!({"e":"body","ev":{"e":"breath","hold":true,"gasp":true}}),
        json!({"e":"body","ev":{"e":"breath","hold":false,"gasp":false}}),
        json!({"e":"body","ev":{"e":"blown"}}),
        json!({"e":"body","ev":{"e":"bipod"}}),
        json!({"e":"walker","ev":{"e":"splash"}}),
        json!({"e":"walker","ev":{"e":"land","v":2.5}}),
        json!({"e":"walker","ev":{"e":"land","v":8.0}}),
        json!({"e":"walker","ev":{"e":"land","v":20.0}}),
        json!({"e":"walker","ev":{"e":"ladder","name":"STERN LADDER"}}),
        json!({"e":"walker","ev":{"e":"rung"}}),
        json!({"e":"wpn","weapon":"M16A1","ev":{"e":"action","name":"tactical"}}),
        json!({"e":"wpn","weapon":"M16A1","ev":{"e":"magOut"}}),
        json!({"e":"wpn","weapon":"M16A1","ev":{"e":"eject"}}),
        json!({"e":"wpn","weapon":"M16A1","ev":{"e":"boltLock"}}),
        json!({"e":"wpn","weapon":"M60","ev":{"e":"coverOpen"}}),
        json!({"e":"wpn","weapon":"M16A1","ev":{"e":"safeTrigger"}}),
        json!({"e":"wpn","ev":{"e":"chargeBack"}}),
        json!({"e":"cancel"}),
    ];
    let med = vec![json!({"type":"treatStart","action":"tq"}), json!({"type":"bleed","bleed":"heavy"})];
    let mut out = Vec::new();
    bind(&ev, &med, &facts(false), &mut out);
    let got = calls(&out);
    let d = |x: f64, y: f64, z: f64| ngc_core::jsmath::hypot3(x, y - 1.6, z);
    let want = vec![
        json!({"call":"shot","weapon":"M16A1","place":"open"}),
        json!({"call":"impact","material":"soil","dist":d(3.0,1.6,-4.0),"pan":0.0,"result":"stop"}),
        json!({"call":"impact","material":"steel","dist":10.0,"pan":0.0,"result":"ricochet"}),
        json!({"call":"impact","material":"flesh","dist":6.0,"pan":0.0,"result":"stop"}),
        json!({"call":"explosion","dist":40.0,"pan":0.0,"size":1.0}),
        json!({"call":"explosion","dist":40.0,"pan":0.0,"size":0.2}),
        json!({"call":"crack","miss":1.2}),
        json!({"call":"crack","miss":3.0}),
        json!({"call":"mech","name":"drop","weapon":"M16A1"}),
        json!({"call":"mech","name":"chargeFwd","weapon":"M1911A1"}),
        json!({"call":"footstep","surface":"concrete","gait":"walk","load":24.5,"stance":"stand"}),
        json!({"call":"mech","name":"stance","weapon":"M16A1"}),
        json!({"call":"gasp"}),
        json!({"call":"mech","name":"bipod","weapon":"M16A1"}),
        json!({"call":"sfx.thump","v":0.25}),
        json!({"call":"sfx.thump","v":8.0 * 0.04}),
        json!({"call":"sfx.thump","v":0.5}),
        json!({"call":"footstep","surface":"metal","gait":"walk","load":10.0,"stance":"stand"}),
        json!({"call":"rung"}),
        json!({"call":"mech","name":"magOut","weapon":"M16A1"}),
        json!({"call":"mech","name":"coverOpen","weapon":"M60"}),
        json!({"call":"mech","name":"click","weapon":"M16A1"}),
        json!({"call":"mech","name":"chargeBack","weapon":"M16A1"}),
        json!({"call":"aid","kind":"tq"}),
    ];
    assert_eq!(got, want);
}

#[test]
fn mech_table_is_the_sources() {
    for n in [
        "magOut",
        "magIn",
        "slap",
        "chargeBack",
        "chargeFwd",
        "boltRelease",
        "fa",
        "selector",
        "click",
        "coverOpen",
        "coverClose",
        "beltOn",
        "barrelLatch",
        "barrelOut",
        "barrelIn",
        "open",
        "close",
        "insert",
        "extend",
        "arm",
        "pin",
        "deadTrigger",
    ] {
        assert_eq!(mech_of(n), Some(n));
    }
    assert_eq!(mech_of("safeTrigger"), Some("click"));
    for n in
        ["eject", "shot", "boltLock", "empty", "stoppage", "sight", "info", "noAmmo", "backblast", "action", "brass"]
    {
        assert_eq!(mech_of(n), None, "{n} has no sound in the source");
    }
}

#[test]
fn floor_surface_is_marine_js() {
    let mut f = facts(false);
    let step = |f: &FootFacts, s: &str| {
        let mut out = Vec::new();
        bind(&[json!({"e":"body","ev":{"e":"footstep","surface":s}})], &[], f, &mut out);
        out[0].to_json()["surface"].as_str().unwrap().to_string()
    };
    assert_eq!(step(&f, "grass"), "grass");
    assert_eq!(step(&f, "metal"), "metal");
    // undefined: the module's default
    let mut out = Vec::new();
    bind(&[json!({"e":"body","ev":{"e":"footstep"}})], &[], &f, &mut out);
    assert_eq!(
        out[0].to_json(),
        json!({"call":"footstep","surface":"grass","gait":"walk","load":20.0,"stance":"stand"})
    );
    // a floor above the ground (a porch): boards
    (f.y, f.terrain_h) = (3.0, 2.5);
    assert_eq!(step(&f, "concrete"), "wood");
    (f.y, f.terrain_h) = (2.6, 2.5);
    assert_eq!(step(&f, "concrete"), "concrete");
    // a ship's deck rings
    f.plat = true;
    assert_eq!(step(&f, "grass"), "metal");
    // in the air (not on the ground) the porch rule does not apply
    (f.plat, f.on_ground, f.y, f.terrain_h) = (false, false, 3.0, 2.5);
    assert_eq!(step(&f, "sand"), "sand");
    // a road: the JS's ground does not know it (the zone's grass); natively the road's own surface, never over water
    (f.on_ground, f.y, f.terrain_h, f.road) = (true, 3.0, 3.0, Some("road"));
    assert_eq!(step(&f, "grass"), "grass");
    f.native = true;
    assert_eq!(step(&f, "grass"), "concrete");
    assert_eq!(step(&f, "water"), "water");
    f.road = Some("dirt");
    assert_eq!(step(&f, "grass"), "dirt");
    f.plat = true;
    assert_eq!(step(&f, "grass"), "metal");
}

#[test]
fn the_native_pans_and_the_js_does_not() {
    let ev = [json!({"e":"impact","x":5,"y":1.6,"z":0,"material":"wood"})];
    let mut js = Vec::new();
    bind(&ev, &[], &facts(false), &mut js);
    let mut nat = Vec::new();
    bind(&ev, &[], &facts(true), &mut nat);
    assert_eq!(js[0].to_json()["pan"], 0.0);
    assert_eq!(nat[0].to_json()["pan"], 1.0);
    // the place rides on the shot (the weight layer's, natively)
    let mut f = facts(true);
    f.place = Place::Deck;
    let mut out = Vec::new();
    bind(&[json!({"e":"shot","weapon":"M60"})], &[], &f, &mut out);
    assert_eq!(out[0].to_json(), json!({"call":"shot","weapon":"M60","place":"deck"}));
}

#[test]
fn effects_and_the_recorded_list() {
    let mut out = Vec::new();
    assert!(bind_effect("infantry.swim", &json!([0.35]), &mut out));
    assert!(bind_effect("sfx.boom", &json!([0.2]), &mut out));
    assert!(bind_effect("sfx.hit", &json!([]), &mut out));
    assert!(bind_effect("sfx.thump", &json!([0.25]), &mut out));
    assert!(!bind_effect("fx.water.add", &json!([{}]), &mut out));
    out.push(FootCall::Body(BodyIn { phase: 1.0, depth: 0.7, rate: 31.0, held: false, hr: 160.0 }));
    out.push(FootCall::Quiet);
    out.push(FootCall::Rung);
    out.push(FootCall::Gasp);
    out.push(FootCall::Explosion { dist: 12.0, pan: -0.5, size: 0.2 });
    for c in &out {
        let j = c.to_json();
        let back = FootCall::from_json(&j).expect("reads back");
        assert_eq!(back.to_json(), j);
    }
    assert_eq!(out[0].to_json(), json!({"call":"swim","strong":0.35}));
}

struct Rig {
    sfx: Sfx,
    r: Renderer,
    weight: Option<Weight>,
    out: Vec<f32>,
}

impl Rig {
    fn new(native: bool) -> Rig {
        let (ctx, r) = AudioCtx::with_renderer(48000.0, Limits::default(), true);
        let mut ctx = Some(ctx);
        let mut sfx = Sfx::new();
        sfx.init(|| {
            let mut c = ctx.take().unwrap();
            c.record = false;
            c
        });
        let weight = native.then(|| {
            let m = Master::install(&mut sfx);
            Weight::new(&mut sfx, m.space_in())
        });
        Rig { sfx, r, weight, out: Vec::new() }
    }
    fn frames(&mut self, n: usize, mut step: impl FnMut(&mut Sfx, Option<&mut Weight>, usize)) {
        let mut buf = vec![0.0f32; 1600];
        for k in 0..n {
            step(&mut self.sfx, self.weight.as_mut(), k);
            self.sfx.ctx.as_mut().unwrap().poll();
            self.r.render(&mut buf);
            self.out.extend(buf.chunks(2).map(|f| 0.5 * (f[0] + f[1])));
        }
    }
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

#[test]
fn played_it_sounds_and_counts() {
    for native in [false, true] {
        let mut rig = Rig::new(native);
        let master = rig.sfx.master;
        let mut f = OnFoot::new(rig.sfx.ctx.as_mut().unwrap(), master);
        let shot = FootCall::Shot { weapon: "M16A1".into(), place: Place::Open };
        rig.frames(30, |sfx, w, k| {
            if k == 2 {
                f.play(sfx, w, &shot);
            }
        });
        let loud = rms(&rig.out[48000 * 2 / 60..]);
        assert!(loud > 1e-3, "a shot is heard ({native}): rms {loud}");
        assert_eq!(f.tally.calls["shot M16A1 open"], 1);
        assert_eq!(f.tally.weight[0], u64::from(native), "the weight layer only natively");
    }
}

#[test]
fn the_breath_follows_the_body_and_stops_on_leaving() {
    let mut rig = Rig::new(true);
    let master = rig.sfx.master;
    let mut f = OnFoot::new(rig.sfx.ctx.as_mut().unwrap(), master);
    // 2 s of hard breathing (depth 0.9, 40 a minute), then he gets into a craft: one Quiet, 2 s more
    rig.frames(240, |sfx, w, k| {
        if k < 120 {
            let t = k as f64 / 60.0;
            let b = BodyIn {
                phase: t * 40.0 / 60.0 * std::f64::consts::TAU,
                depth: 0.9,
                rate: 40.0,
                held: false,
                hr: 120.0,
            };
            f.play(sfx, w, &FootCall::Body(b));
        } else if k == 120 {
            f.play(sfx, w, &FootCall::Quiet);
        }
    });
    let n = rig.out.len();
    let breathing = rms(&rig.out[n / 4..n / 2]);
    let after = rms(&rig.out[n * 3 / 4..]);
    assert!(breathing > 1e-3, "the breath is heard: {breathing}");
    assert!(after < breathing * 0.05, "the breath stops: {after} against {breathing}");
    assert_eq!(f.tally.body.frames, 120);
    assert!(f.tally.body.audible > 100);
}

#[test]
fn the_boards_foot_scenarios() {
    let count = |name: &str, secs: f64| {
        let mut all = Vec::new();
        let mut t = 0.0;
        while t < secs {
            all.extend(foot_script(name, t, 1.0 / 60.0));
            t += 1.0 / 60.0;
        }
        all
    };
    let walk = count("foot-walk-grass", 10.0);
    let steps: Vec<_> = walk.iter().filter(|c| c.name() == "footstep").collect();
    assert_eq!(steps.len(), 16, "8 s at a footstep every 0.503 s");
    assert_eq!(steps[0].to_json()["load"], FOOT_LOAD);
    assert!(count("foot-walk-deck", 10.0).iter().any(|c| c.to_json()["surface"] == "metal"));
    let mag = count("foot-mag", 14.0);
    assert_eq!(mag.iter().filter(|c| c.name() == "shot").count(), 18);
    let mech: Vec<String> =
        mag.iter().filter(|c| c.name() == "mech").map(|c| c.to_json()["name"].as_str().unwrap().into()).collect();
    assert_eq!(mech, ["click", "magOut", "drop", "magIn", "boltRelease"]);
}

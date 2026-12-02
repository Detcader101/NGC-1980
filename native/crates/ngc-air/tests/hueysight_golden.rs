//! The sight's numbers against the JS: native/golden/air/hueysight.json (exporter tools/golden/air/hueysight.mjs).
//! sightLine at six eyes and three harmonies, the sight line's frame and the mount's placement at six eyes, and two
//! sequences of toggle / lampToggle / brighter / update(dt, frame), each call from the recorded state before it.
//! `cargo test -p ngc-air --test hueysight_golden -- --nocapture`

use ngc_air::hueysight::{Harmony, MIL, SIGHT_HARMONY, STOW, Sight, SightPose, sight_frame, sight_line};
use ngc_core::three::{Euler, Matrix3, Matrix4, Order, Quaternion, Vector3};
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};

fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
fn vnum(acc: &mut Acc, got: Vector3, want: &Value, at: &str) {
    let w = f64s(want);
    for (i, (g, w)) in [got.x, got.y, got.z].iter().zip(w).enumerate() {
        acc.num(*g, w, || format!("{at}[{i}]"));
    }
}
fn load(s: &Value) -> Sight {
    Sight {
        deployed: s["deployed"].as_bool().unwrap(),
        k: f64_of(&s["k"]),
        lamp: s["lamp"].as_bool().unwrap(),
        bril: f64_of(&s["bril"]),
    }
}

#[test]
fn hueysight_golden() {
    let g = Golden::load("air/hueysight.json");
    let mut acc = Acc::new("hueysight.js (sqrt, + - * /: exact)", Tol::EXACT);
    let mut tl = Acc::new("hueysight.js uToLocal (the frame from sin / cos)", Tol::DEFAULT);
    let c = g.case("sightLine");
    acc.num(MIL, f64_of(&c["output"]["mil"]), || "MIL".into());
    let hj = &c["output"]["harmony"];
    acc.num(SIGHT_HARMONY.range, f64_of(&hj["range"]), || "range".into());
    acc.num(SIGHT_HARMONY.v, f64_of(&hj["v"]), || "v".into());
    acc.num(SIGHT_HARMONY.g, f64_of(&hj["g"]), || "g".into());
    for (i, x) in f64s(&hj["launch"]).iter().enumerate() {
        acc.num(SIGHT_HARMONY.launch[i], *x, || "launch".into());
    }
    let eyes: Vec<Vector3> = c["input"]["eyes"].as_array().unwrap().iter().map(v3).collect();
    for (hi, h) in c["input"]["harmonies"].as_array().unwrap().iter().enumerate() {
        let l = f64s(&h["launch"]);
        let hm =
            Harmony { range: f64_of(&h["range"]), v: f64_of(&h["v"]), g: f64_of(&h["g"]), launch: [l[0], l[1], l[2]] };
        for (ei, e) in eyes.iter().enumerate() {
            vnum(&mut acc, sight_line(*e, &hm), &c["output"]["lines"][hi][ei], &format!("sightLine h{hi} e{ei}"));
        }
    }
    for (i, f) in g.case("frames")["output"]["frames"].as_array().unwrap().iter().enumerate() {
        let fr = sight_frame(v3(&f["eye"]));
        vnum(&mut acc, fr.bore, &f["bore"], &format!("frame {i} bore"));
        vnum(&mut acc, fr.bore, &f["sBore"], &format!("frame {i} s.bore"));
        vnum(&mut acc, fr.right, &f["right"], &format!("frame {i} right"));
        vnum(&mut acc, fr.up, &f["up"], &format!("frame {i} up"));
        vnum(&mut acc, fr.root, &f["root"], &format!("frame {i} root"));
        acc.num(STOW, f64_of(&f["armZ"]), || format!("frame {i} STOW"));
        acc.eq(Sight::new(), load(&f["state"]), || format!("frame {i} state"));
    }
    let mut n = 0;
    for name in ["scripted", "random"] {
        // what the model shows before the first update: the arm stowed, the lamp switch untouched, the lamp dark
        let mut pose = SightPose { arm_z: STOW, lamp_sw_x: 0.0, lamp: 0.0, to_local: Matrix3::IDENTITY };
        for (i, s) in g.case(name)["steps"].as_array().unwrap().iter().enumerate() {
            n += 1;
            let at = |k: &str| format!("{name}[{i}] {k}");
            let mut sight = load(&s["before"]);
            let st = &s["st"];
            match st["op"].as_str().unwrap() {
                "update" => {
                    let f = f64s(&st["f"]);
                    let q = Quaternion::from_euler(Euler::new(f[0], f[1], f[2], Order::XYZ));
                    let m = Matrix4::compose(Vector3::new(f[3], f[4], f[5]), q, Vector3::new(1.0, 1.0, 1.0));
                    pose = sight.update(f64_of(&st["dt"]), &m);
                }
                "toggle" => {
                    let r = sight.toggle(st["v"].as_bool());
                    acc.eq(r, s["ret"].as_bool().unwrap(), || at("ret"));
                }
                "lampToggle" => {
                    let r = sight.lamp_toggle();
                    acc.eq(r, s["ret"].as_bool().unwrap(), || at("ret"));
                }
                "brighter" => {
                    let r = sight.brighter();
                    acc.num(r, f64_of(&s["ret"]), || at("ret"));
                }
                o => panic!("{o}"),
            }
            let w = load(&s["state"]);
            acc.eq((sight.deployed, sight.lamp), (w.deployed, w.lamp), || at("flags"));
            acc.num(sight.k, w.k, || at("k"));
            acc.num(sight.bril, w.bril, || at("bril"));
            acc.num(pose.arm_z, f64_of(&s["armZ"]), || at("armZ"));
            acc.num(pose.lamp_sw_x, f64_of(&s["lampSwX"]), || at("lampSwX"));
            acc.num(pose.lamp, f64_of(&s["lamp"]), || at("uLamp"));
            for (j, x) in f64s(&s["toLocal"]).iter().enumerate() {
                tl.num(pose.to_local.elements[j], *x, || at(&format!("uToLocal[{j}]")));
            }
        }
    }
    println!("hueysight: {n} steps");
    let ok = acc.report() && tl.report();
    assert!(ok);
}

/// The same numbers as the cockpit model's port (ngc_models_air::hueysight), which builds them into the mesh.
#[test]
fn same_as_the_cockpit_model() {
    use ngc_models_air::hueysight as mh;
    assert_eq!(MIL, mh::MIL);
    let e = Vector3::new(0.55, 0.16, -1.95);
    assert_eq!(sight_line(e, &SIGHT_HARMONY), mh::sight_line(e, &mh::SIGHT_HARMONY));
}

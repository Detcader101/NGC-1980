//! units/air/gaugekit.js against the JS (tools/golden/models/gaugekit.mjs): the pure helpers, then every drawing
//! function's tape, call for call. The worked example of a canvas port.

use ngc_canvas::Ctx2d;
use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_models_air::gaugekit as k;

#[test]
fn pure() {
    let g = Golden::load("models/gaugekit.json");
    let out = &g.case("pure")["output"];
    let mut acc = Acc::new("gaugekit: P2, lin, clamp", Tol::DEFAULT);
    for (i, row) in out["p2"].as_array().unwrap().iter().enumerate() {
        let a = f64s(&row["a"]);
        let (three, five) = (k::p2(a[0], a[1], a[2]), k::p2_at(a[1], a[2], a[3], a[4]));
        for j in 0..2 {
            acc.val(three[j], &row["three"][j], || format!("p2[{i}].three[{j}]"));
            acc.val(five[j], &row["five"][j], || format!("p2[{i}].five[{j}]"));
        }
    }
    for (i, row) in out["lin"].as_array().unwrap().iter().enumerate() {
        let a = f64s(&row["a"]);
        acc.val(k::lin(a[0], a[1], a[2], a[3], a[4]), &row["v"], || format!("lin[{i}]"));
    }
    for (i, row) in out["clamp"].as_array().unwrap().iter().enumerate() {
        let a = f64s(&row["a"]);
        acc.val(k::clamp(a[0], a[1], a[2]), &row["v"], || format!("clamp[{i}]"));
    }
    acc.val(k::TAU, &out["TAU"], || "TAU".into());
    acc.val(k::D2R, &out["D2R"], || "D2R".into());
    acc.eq(k::SANS, out["SANS"].as_str().unwrap(), || "SANS".into());
    acc.eq(k::MONO, out["MONO"].as_str().unwrap(), || "MONO".into());
    assert!(acc.report());
}

fn font(name: &str) -> &'static str {
    match name {
        "SANS" => k::SANS,
        "MONO" => k::MONO,
        other => panic!("font {other}"),
    }
}

#[test]
fn tapes() {
    let g = Golden::load("models/gaugekit.json");
    let mut acc = Acc::new("gaugekit: tapes", Tol::DEFAULT);
    let mut seen = std::collections::BTreeMap::<String, usize>::new();
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        if name == "pure" {
            continue;
        }
        let input = &case["input"];
        let f = input["fn"].as_str().unwrap();
        let a = input["args"].as_array().cloned().unwrap_or_default();
        let n = |i: usize| f64_of(&a[i]);
        let s = |i: usize| a[i].as_str().unwrap().to_string();
        let mut c = Ctx2d::new(input["w"].as_u64().unwrap() as u32, input["h"].as_u64().unwrap() as u32);
        match f {
            "txt" => k::txt(&mut c, &s(0), n(1), n(2), &s(3), n(4)),
            "txtFull" => {
                k::txt_full(&mut c, &s(0), n(1), n(2), &s(3), n(4), &s(5), font(&s(6)), a[7].as_bool().unwrap())
            }
            "faceBg" => k::face_bg(&mut c, n(0), "#0c0d0e"),
            "faceBgCol" => k::face_bg(&mut c, n(0), &s(1)),
            "band" => k::band(&mut c, n(0), n(1), n(2), &s(3), n(4), n(5)),
            "radial" => k::radial(&mut c, n(0), n(1), &s(2), n(3), n(4), n(5)),
            "needle" => k::needle(&mut c, n(0), n(1), n(2)),
            "needleFull" => k::needle_full(&mut c, n(0), n(1), n(2), &s(3), n(4), n(5), n(6), n(7)),
            "hub" => k::hub(&mut c, n(0), 0.09),
            "hubR" => k::hub(&mut c, n(0), n(1)),
            "offFlag" => k::off_flag(&mut c, n(0), "OFF", 0.3, 0.62, -0.35),
            "offFlagFull" => k::off_flag(&mut c, n(0), &s(1), n(2), n(3), n(4)),
            "barber" => k::barber(&mut c, n(0), n(1), n(2), n(3)),
            "drum" => k::drum(&mut c, n(0), n(1), n(2), n(3), n(4), n(5) as usize, "#f2f2ea", "#050505"),
            "drumCol" => k::drum(&mut c, n(0), n(1), n(2), n(3), n(4), n(5) as usize, &s(6), &s(7)),
            "dialFace" => {
                let (o, mp) = (&input["o"], f64s(&input["map"]));
                let map = move |v: f64| k::lin(mp[0], mp[1], mp[2], mp[3], v);
                let list = |key: &str| o[key].as_array().cloned().unwrap_or_default();
                let bands: Vec<(f64, f64, String)> = list("bands")
                    .iter()
                    .map(|b| (f64_of(&b[0]), f64_of(&b[1]), b[2].as_str().unwrap().into()))
                    .collect();
                let bands: Vec<(f64, f64, &str)> = bands.iter().map(|b| (b.0, b.1, b.2.as_str())).collect();
                let reds: Vec<f64> = list("reds").iter().map(f64_of).collect();
                let labels: Vec<(f64, String)> =
                    list("labels").iter().map(|l| (f64_of(&l[0]), l[1].as_str().unwrap().into())).collect();
                let labels: Vec<(f64, &str)> = labels.iter().map(|l| (l.0, l.1.as_str())).collect();
                let opt = |key: &str| o.get(key).filter(|v: &&Value| !v.is_null()).map(f64_of);
                k::dial_face(
                    &mut c,
                    input["w"].as_f64().unwrap(),
                    &k::DialFace {
                        map: &map,
                        v0: f64_of(&o["v0"]),
                        v1: f64_of(&o["v1"]),
                        minor: f64_of(&o["minor"]),
                        major: f64_of(&o["major"]),
                        bands: &bands,
                        reds: &reds,
                        labels: &labels,
                        lr: opt("lr"),
                        ls: opt("ls"),
                        title: o.get("title").and_then(Value::as_str),
                        ty: opt("ty"),
                        ts: opt("ts"),
                    },
                );
            }
            other => panic!("{name}: no port of {other}"),
        }
        *seen.entry(f.to_string()).or_default() += 1;
        acc.json(&c.into_tape().to_json(), &case["output"], name);
    }
    println!("gaugekit: {} functions over {} cases: {seen:?}", seen.len(), seen.values().sum::<usize>());
    assert!(acc.report());
    assert_eq!(seen.len(), 16, "every exported function was replayed");
}

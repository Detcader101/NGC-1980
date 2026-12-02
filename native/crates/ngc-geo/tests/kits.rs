//! The geometry halves of the model kits against the JS: native/golden/geo/kits.json (exporter:
//! tools/golden/geo/kits.mjs): units/air/meshkit.js (src/airkit.rs) and units/wheeled/modelkit.js (src/wheelkit.rs).

mod common;

use common::{Tally, check_geometry};
use ngc_core::three::{Vector2, Vector3};
use ngc_geo::airkit;
use ngc_geo::wheelkit::{self as wk, BuildMat, Builder, Wear, WheelOpts};
use ngc_geo::{BufferGeometry, primitives};
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s, pairs, triples};
use std::collections::BTreeMap;

fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
fn rings(v: &Value) -> Vec<Vec<[f64; 3]>> {
    v.as_array().unwrap().iter().map(triples).collect()
}
fn wear_of(v: &Value) -> Wear {
    let mut w = Wear::default();
    let g = |k: &str| v.get(k).map(f64_of);
    if let Some(x) = g("dust") {
        w.dust = x;
    }
    if let Some(x) = g("mud") {
        w.mud = x;
    }
    if let Some(x) = g("grime") {
        w.grime = x;
    }
    if let Some(x) = g("yDust") {
        w.y_dust = x;
    }
    if let Some(x) = g("yMud") {
        w.y_mud = x;
    }
    if let Some(x) = g("dustColor") {
        w.dust_color = x;
    }
    if let Some(x) = g("mudColor") {
        w.mud_color = x;
    }
    w
}
fn deck() -> Vec<[f64; 2]> {
    vec![[-1.0, -2.0], [1.0, -2.0], [1.0, 2.0], [-1.0, 2.0]]
}
fn merge_inputs() -> Vec<BufferGeometry> {
    vec![
        wk::box_(1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        wk::cyl_x(0.2, 1.0, 0.0, 0.0, 0.0, 8.0, 0.2),
        wk::extrude_y(&deck(), 0.0, 0.1),
        primitives::plane_geometry(1.0, 1.0, 1.0, 1.0).to_non_indexed(),
    ]
}

/// The geometry a case describes, and the extra values it exports (pose, frame).
fn build(c: &Value) -> (BufferGeometry, Vec<(&'static str, Vec<f64>)>) {
    let i = &c["input"];
    let n = |k: &str| f64_of(&i[k]);
    let args = || f64s(&i["args"]);
    let mut extra = Vec::new();
    let g = match i["kind"].as_str().unwrap() {
        "air.soup" => {
            let mut pos = f64s(&i["pos"]);
            let groups: Option<Vec<(usize, usize, usize)>> = i.get("groups").map(|gr| {
                gr.as_array()
                    .unwrap()
                    .iter()
                    .map(|x| {
                        let a = f64s(x);
                        (a[0] as usize, a[1] as usize, a[2] as usize)
                    })
                    .collect()
            });
            airkit::soup(&mut pos, groups.as_deref())
        }
        "air.slab" => {
            let poly: Vec<airkit::SlabPt> = i["poly"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| {
                    let a = f64s(p);
                    airkit::SlabPt { a: a[0], b: a[1], thick: a[2], below: a.get(3).copied() }
                })
                .collect();
            airkit::slab(&poly, |a, b, w| [w, b, -a])
        }
        "air.loft" => {
            let r = rings(&i["rings"]);
            let cap = n("cap");
            let mat = |_: usize, k: usize| {
                if k < 3 {
                    0
                } else if k < 6 {
                    2
                } else {
                    3
                }
            };
            airkit::loft(&r, mat, if cap >= 0.0 { Some(cap as usize) } else { None })
        }
        "air.merge" => {
            let mut s = vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0];
            let soup = airkit::soup(&mut s, None);
            let mut geos = vec![
                airkit::box_g(1.0, 2.0, 3.0, 0.5, 0.0, 0.0),
                airkit::cyl_z(0.2, 0.3, 1.5, 10.0, false),
                soup,
                airkit::box_g(0.2, 0.2, 0.2, 0.0, 0.0, 0.0),
            ];
            airkit::merge(&mut geos)
        }
        "air.cylZ" => {
            let a = args();
            airkit::cyl_z(a[0], a[1], a[2], a[3], i["args"][4].as_bool().unwrap())
        }
        "air.boxG" => {
            let a = args();
            airkit::box_g(a[0], a[1], a[2], a[3], a[4], a[5])
        }
        "air.tube" => airkit::tube(&triples(&i["pts"]), n("r"), n("seg") as usize),
        "air.wheel" => {
            let (t, h) = airkit::wheel(n("r"), n("w"));
            if n("part") == 0.0 { t } else { h }
        }
        "air.rod" => {
            let (g, pos, q) = airkit::rod(v3(&i["a"]), v3(&i["b"]), n("w"));
            extra.push(("pos", pos.to_array().to_vec()));
            extra.push(("quat", q.to_array().to_vec()));
            g
        }
        "air.hinged" => {
            let o = f64s(&i["off"]);
            let mut g = airkit::box_g(1.0, 0.05, 0.4, o[0], o[1], o[2]);
            let frame = airkit::hinged(&mut g, v3(&i["p0"]), v3(&i["p1"]));
            extra.push(("frame", frame.to_array().to_vec()));
            g
        }
        "w.box" => {
            let a = args();
            let at = |k: usize| a.get(k).copied().unwrap_or(0.0);
            wk::box_(a[0], a[1], a[2], at(3), at(4), at(5), at(6), at(7), at(8))
        }
        "w.cylX" | "w.cylY" | "w.cylZ" => {
            let a = args();
            let f = match i["kind"].as_str().unwrap() {
                "w.cylX" => wk::cyl_x,
                "w.cylY" => wk::cyl_y,
                _ => wk::cyl_z,
            };
            f(a[0], a[1], a[2], a[3], a[4], a[5], a[6])
        }
        "w.sphere" => {
            let a = args();
            wk::sphere(a[0], a[1], a[2], a[3], a[4], a[5])
        }
        "w.rod" => wk::rod(v3(&i["a"]), v3(&i["b"]), n("w"), n("seg")),
        "w.tube" => {
            let pts: Vec<Vector3> = triples(&i["pts"]).iter().map(|p| Vector3::new(p[0], p[1], p[2])).collect();
            wk::tube(&pts, n("r"), n("seg") as usize, n("rad") as usize, i["closed"].as_bool().unwrap())
        }
        "w.extrudeX" => wk::extrude_x(&pairs(&i["prof"]), n("a"), n("b")),
        "w.extrudeY" => wk::extrude_y(&pairs(&i["prof"]), n("a"), n("b")),
        "w.extrudeZ" => wk::extrude_z(&pairs(&i["prof"]), n("a"), n("b")),
        "w.mirrorX" => wk::mirror_x(&wk::extrude_x(&pairs(&i["prof"]), n("a"), n("b"))),
        "w.loft" => wk::loft(&rings(&i["rings"]), i["capA"].as_bool().unwrap(), i["capB"].as_bool().unwrap()),
        "w.merge" => wk::merge(&mut merge_inputs()),
        "w.wear" => {
            let mut g = wk::merge(&mut merge_inputs());
            wk::wear(&mut g, n("base"), &wear_of(&i["w"]));
            g
        }
        "w.builder" => {
            let mats: Vec<BuildMat> = i["mats"]
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
                .map(|(k, m)| BuildMat {
                    id: k,
                    color: f64_of(&m["hex"]) as u32,
                    vertex_colors: m["vc"].as_bool().unwrap(),
                    no_wear: m["noWear"].as_bool().unwrap(),
                })
                .collect();
            let mut b = Builder::new(Some(wear_of(&i["wear"])));
            for p in i["plan"].as_array().unwrap() {
                let mi = f64_of(&p[0]) as usize;
                let g = if p[1] == "box" {
                    wk::box_(0.5, 0.2, 0.3, mi as f64, 0.0, 0.0, 0.0, 0.0, 0.0)
                } else {
                    wk::cyl_x(0.1, 0.5, 0.0, mi as f64, 0.0, 8.0, 0.1)
                };
                b.add(g, mats[mi]);
            }
            let out = b.build();
            out.into_iter().nth(n("i") as usize).unwrap().1
        }
        "w.wheelGeo" => {
            let o = &i["o"];
            let s = |k: &str, d: &'static str| o.get(k).and_then(|v| v.as_str()).unwrap_or(d).to_string();
            let (rim, tread) = (s("rim", "mil"), s("tread", "ndt"));
            let opts = WheelOpts {
                r: f64_of(&o["r"]),
                w: f64_of(&o["w"]),
                rim: &rim,
                tread: &tread,
                rim_r: o.get("rimR").map(f64_of),
                studs: o.get("studs").map_or(6, |v| f64_of(v) as usize),
                seg: o.get("seg").map_or(22.0, f64_of),
            };
            let (t, r) = wk::wheel_geo(&opts);
            if i["part"] == "tyre" { t } else { r }
        }
        k => panic!("unknown kind {k}"),
    };
    (g, extra)
}

#[test]
fn kits_match_js() {
    let gold = Golden::load("geo/kits.json");
    let mut by: BTreeMap<String, Tally> = BTreeMap::new();
    for c in gold.cases() {
        let name = c["name"].as_str().unwrap();
        let exact = c["input"]["exact"].as_bool().unwrap();
        if c["input"]["kind"] == "air.arch" {
            let mut v = Vec::new();
            for (z, t, hw, b, n) in [(0.5, 1.2, 0.5, 0.7, 9), (-1.0, 2.0, 1.0, 0.0, 5), (3.0, 0.4, 0.2, 0.1, 13)] {
                v.extend(airkit::arch(z, t, hw, b, n).into_iter().flatten());
            }
            compare(name, &v, &f64s(&c["output"]["v"]), Tol::DEFAULT).assert_ok();
            continue;
        }
        let (g, extra) = build(c);
        let t = check_geometry(name, &g, &c["output"]["geo"], exact);
        for (k, v) in extra {
            compare(&format!("{name}.{k}"), &v, &f64s(&c["output"][k]), Tol::EXACT).assert_ok();
        }
        let group = format!("{}{}", name.split('/').next().unwrap(), if exact { " (exact)" } else { "" });
        by.entry(group).or_default().add(t);
    }
    for (k, t) in &by {
        println!("{}", t.summary(k));
    }
    let _ = Vector2::ZERO;
}

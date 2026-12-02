//! The hi-fi UH-1H's kits (hueygeo.js geometry half, stationtable.js) against tools/golden/models/hueygeo.mjs.

mod common;

use common::{Count, GeoTally, check_geometry_full};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use ngc_geo::loftkit::FrontRow;
use ngc_geo::primitives::{BoxParams, box_geometry_with, cylinder_geometry, plane_geometry};
use ngc_geo::{BufferAttribute, BufferGeometry};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_air::hueygeo::{self as h, AirfoilOpts, Axis, Line, Station};
use ngc_models_air::{stationtable as st, uh1trace};

fn g() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/hueygeo.json"))
}

fn keys(v: &Value) -> Vec<Vec<f64>> {
    v.as_array().unwrap().iter().map(f64s).collect()
}

fn nums(c: &mut Count, label: &str, got: &[f64], want: &Value, tol: Tol) {
    let w = f64s(want);
    assert_eq!(got.len(), w.len(), "{label}: length");
    for (i, (x, y)) in got.iter().zip(&w).enumerate() {
        c.num(&format!("{label}[{i}]"), *x, *y, tol);
    }
}

#[test]
fn stationtable_samplers_and_lists() {
    let c = g().case("samplers");
    let mut n = Count::default();
    let top = st::sampler(&uh1trace::side_cols(true), 0.12, None);
    let bot = st::sampler(&uh1trace::side_cols(false), 0.2, None);
    let hw = st::sampler(&uh1trace::top_cols(), 0.12, None);
    let rows: Vec<FrontRow> = uh1trace::FRONT.iter().map(|&(y, left, right)| FrontRow { y, left, right }).collect();
    let fr = st::front_sampler(&rows, 0.1, None);
    let zs = f64s(&c["input"]["zs"]);
    let ys = f64s(&c["input"]["ys"]);
    let at = |s: &st::Sampler, v: &[f64]| v.iter().map(|&z| s.at(z).unwrap()).collect::<Vec<_>>();
    nums(&mut n, "top", &at(&top, &zs), &c["output"]["top"], Tol::EXACT);
    nums(&mut n, "bottom", &at(&bot, &zs), &c["output"]["bottom"], Tol::EXACT);
    nums(&mut n, "hw", &at(&hw, &zs), &c["output"]["hw"], Tol::EXACT);
    nums(&mut n, "front", &at(&fr, &ys), &c["output"]["front"], Tol::EXACT);
    let c = g().case("stationList");
    for (i, l) in c["input"]["lists"].as_array().unwrap().iter().enumerate() {
        let ranges: Vec<[f64; 3]> = l[0].as_array().unwrap().iter().map(|r| f64s(r).try_into().unwrap()).collect();
        nums(
            &mut n,
            &format!("stationList{i}"),
            &st::station_list(&ranges, &f64s(&l[1])),
            &c["output"]["out"][i],
            Tol::EXACT,
        );
    }
    let c = g().case("pl-smooth01");
    let pts: Vec<[f64; 2]> =
        c["input"]["pts"].as_array().unwrap().iter().map(|p| f64s(p).try_into().unwrap()).collect();
    let zs = f64s(&c["input"]["zs"]);
    nums(&mut n, "pl", &zs.iter().map(|&z| st::pl(&pts, z)).collect::<Vec<_>>(), &c["output"]["pl"], Tol::EXACT);
    nums(
        &mut n,
        "smooth01",
        &zs.iter().map(|&z| st::smooth01(-3.72, -2.95, z)).collect::<Vec<_>>(),
        &c["output"]["smooth01"],
        Tol::EXACT,
    );
    println!("stationtable: {}", n.share());
    assert_eq!(n.identical, n.values);
}

#[test]
fn sections_and_surfaces() {
    let mut n = Count::default();
    let c = g().case("secPt");
    let mut got = Vec::new();
    for r in c["input"]["rows"].as_array().unwrap() {
        let a = f64s(r);
        let (x, y) = h::sec_pt(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8]);
        got.push(x);
        got.push(y);
    }
    let w: Vec<f64> = c["output"]["out"].as_array().unwrap().iter().flat_map(f64s).collect();
    for (i, (x, y)) in got.iter().zip(&w).enumerate() {
        n.num(&format!("secPt[{i}]"), *x, *y, Tol::DEFAULT);
    }
    println!("secPt: {}", n.share());
    for kn in ["k9", "k6"] {
        let c = g().case(&format!("surface-{kn}"));
        let s = h::body_surface(&keys(&c["input"]["keys"]));
        let mut k = Count::default();
        let pts: Vec<[f64; 2]> =
            c["input"]["pts"].as_array().unwrap().iter().map(|p| f64s(p).try_into().unwrap()).collect();
        let flat =
            |f: &dyn Fn(f64, f64) -> Vector3| pts.iter().flat_map(|&[z, p]| f(z, p).to_array()).collect::<Vec<_>>();
        let wflat = |v: &Value| {
            Value::Array(v.as_array().unwrap().iter().flat_map(|x| x.as_array().unwrap().clone()).collect())
        };
        nums(&mut k, "at", &flat(&|z, p| s.at(z, p)), &wflat(&c["output"]["at"]), Tol::DEFAULT);
        nums(&mut k, "normal", &flat(&|z, p| s.normal(z, p)), &wflat(&c["output"]["normal"]), Tol::DEFAULT);
        let params: Vec<f64> = pts[..40].iter().flat_map(|&[z, _]| s.params(z)).collect();
        nums(&mut k, "params", &params, &wflat(&c["output"]["params"]), Tol::EXACT);
        let ys = f64s(&c["input"]["ys"]);
        let yp: Vec<f64> = (0..40).map(|i| s.y_to_phi(pts[i][0], ys[i], if i % 2 == 1 { 1.0 } else { -1.0 })).collect();
        nums(&mut k, "yToPhi", &yp, &c["output"]["yToPhi"], Tol::DEFAULT);
        let xs = f64s(&c["input"]["xs"]);
        let xp: Vec<f64> = (0..40)
            .map(|i| s.x_to_phi(pts[40 + i][0], xs[i], i % 3 != 0, if i % 2 == 1 { 1.0 } else { -1.0 }))
            .collect();
        nums(&mut k, "xToPhi", &xp, &c["output"]["xToPhi"], Tol::DEFAULT);
        assert_eq!(s.z0, c["output"]["z0"].as_f64().unwrap());
        println!("surface {kn}: {}", k.share());
    }
    let c = g().case("arcSpace");
    let s = h::body_surface(&keys(&c["input"]["keys"]));
    let a = h::arc_space(&s);
    let mut k = Count::default();
    k.num("pmax", a.pmax, c["output"]["pmax"].as_f64().unwrap(), Tol::DEFAULT);
    let uvq: Vec<[f64; 2]> = c["input"]["uv"].as_array().unwrap().iter().map(|p| f64s(p).try_into().unwrap()).collect();
    let uv: Vec<f64> = uvq.iter().flat_map(|&[z, p]| a.uv(z, p)).collect();
    let wuv: Vec<f64> = c["output"]["uv"].as_array().unwrap().iter().flat_map(f64s).collect();
    for (i, (x, y)) in uv.iter().zip(&wuv).enumerate() {
        k.num(&format!("uv[{i}]"), *x, *y, Tol::DEFAULT);
    }
    let cols = f64s(&c["input"]["cols"]);
    let vs = f64s(&c["input"]["vs"]);
    for (i, &z) in cols.iter().enumerate() {
        let mut row = vec![a.column(z)];
        row.extend(vs.iter().map(|&v| a.phi_at(v).unwrap_or(-1.0)));
        nums(&mut k, &format!("phiAt{i}"), &row, &c["output"]["phiAt"][i], Tol::DEFAULT);
    }
    println!("arcSpace: {}", k.share());
}

#[test]
fn steps_stations_grids() {
    let c = g().case("steps");
    let mut n = Count::default();
    for (i, s) in c["input"]["st"].as_array().unwrap().iter().enumerate() {
        let got =
            h::steps(s[0].as_f64().unwrap(), s[1].as_f64().unwrap(), s[2].as_u64().unwrap() as usize, &f64s(&s[3]));
        nums(&mut n, &format!("steps{i}"), &got, &c["output"]["steps"][i], Tol::EXACT);
    }
    for (i, l) in c["input"]["sn"].as_array().unwrap().iter().enumerate() {
        let ranges: Vec<[f64; 3]> = l[0].as_array().unwrap().iter().map(|r| f64s(r).try_into().unwrap()).collect();
        nums(
            &mut n,
            &format!("stations{i}"),
            &h::stations(&ranges, &f64s(&l[1])),
            &c["output"]["stations"][i],
            Tol::EXACT,
        );
    }
    assert_eq!(n.identical, n.values);
    let mut t = GeoTally::default();
    for name in ["grid-default", "grid-arc", "grid-off-keep", "grid-flip"] {
        let c = g().case(name);
        let s = h::body_surface(&keys(&c["input"]["keys"]));
        let a = h::arc_space(&s);
        let zs = f64s(&c["input"]["zs"]);
        let ph = f64s(&c["input"]["phis"]);
        let uvf = |z: f64, p: f64| a.uv(z, p);
        let keep = |i: usize, j: usize| !(i * 7 + j * 3).is_multiple_of(5);
        let o = match name {
            "grid-default" => h::GridOpts::default(),
            "grid-arc" => h::GridOpts { uv: Some(&uvf), ..Default::default() },
            "grid-off-keep" => h::GridOpts { off: -0.04, keep: Some(&keep), ..Default::default() },
            _ => h::GridOpts { flip: true, off: 0.016, ..Default::default() },
        };
        check_geometry_full(name, &h::grid_geo(&s, &zs, &ph, &o), &c["output"]["geo"], &mut t);
    }
    println!("{}", t.summary("grids"));
}

const POLY: [[f64; 2]; 5] = [[-2.74, -0.44], [-1.97, -0.44], [-1.97, 0.27], [-2.36, 0.27], [-2.74, -0.38]];

#[test]
fn contours_strips_sweeps() {
    let c = g().case("contours");
    let s = h::body_surface(&keys(&c["input"]["keys"]));
    let f = |z: f64, ph: f64| {
        let p = s.at(z, ph);
        let cc = m::cos(ph);
        let mut d = m::min(1.0, h::sd_box(p.x.abs() - 0.6, z + 2.06, 0.33, 0.30, 0.07));
        if cc.abs() < 0.92 {
            d = m::min(d, h::sd_poly(z, p.y, &POLY, 0.0));
        }
        d
    };
    let lines = h::contours(&f, -3.7, 1.0, 0.0, h::TAU, 120, 360);
    let wl = c["output"]["lines"].as_array().unwrap();
    assert_eq!(lines.len(), wl.len(), "number of contour lines");
    let mut n = Count::default();
    for (i, (l, w)) in lines.iter().zip(wl).enumerate() {
        assert_eq!(l.closed, w["closed"].as_bool().unwrap(), "line {i} closed");
        let flat: Vec<f64> = l.pts.iter().flat_map(|p| *p).collect();
        nums(&mut n, &format!("line{i}"), &flat, &w["pts"], Tol::DEFAULT);
    }
    println!("contours: {} lines, {}", lines.len(), n.share());
    let prof = h::strip_profile(0.05, 0.016, 0.03, 6);
    let prof_b = h::strip_profile(0.07, 0.02, 0.01, 6);
    let mut k = Count::default();
    nums(
        &mut k,
        "prof",
        &prof.iter().flatten().copied().collect::<Vec<_>>(),
        &flatten(&c["output"]["prof"]),
        Tol::DEFAULT,
    );
    nums(
        &mut k,
        "profB",
        &prof_b.iter().flatten().copied().collect::<Vec<_>>(),
        &flatten(&c["output"]["profB"]),
        Tol::DEFAULT,
    );
    let mut t = GeoTally::default();
    for (i, l) in lines.iter().enumerate() {
        let geo =
            h::surf_strip(&s, l, if i % 2 == 1 { &prof_b } else { &prof }, 0.04, if i % 3 != 0 { 0.0 } else { 0.002 });
        check_geometry_full(&format!("strip{i}"), &geo, &c["output"]["strips"][i], &mut t);
    }
    println!("{}", t.summary("surface strips"));
    // resample
    let c = g().case("resample");
    let pts: Vec<Vector3> = lines[0].pts.iter().map(|&[z, ph]| s.at(z, ph)).collect();
    let fl = |v: Vec<Vector3>| v.iter().flat_map(|p| p.to_array()).collect::<Vec<_>>();
    nums(&mut k, "open", &fl(h::resample(&pts, false, 0.05)), &flatten(&c["output"]["open"]), Tol::DEFAULT);
    nums(&mut k, "closed", &fl(h::resample(&pts, true, 0.05)), &flatten(&c["output"]["closed"]), Tol::DEFAULT);
    nums(&mut k, "one", &fl(h::resample(&pts[..1], false, 0.05)), &flatten(&c["output"]["one"]), Tol::DEFAULT);
    println!("profiles, resample: {}", k.share());
    let c = g().case("sweep");
    let v3s = |v: &Value| v.as_array().unwrap().iter().map(|p| Vector3::from_array(&f64s(p), 0)).collect::<Vec<_>>();
    let path = v3s(&c["input"]["path"]);
    let nrm = v3s(&c["input"]["nrm"]);
    let prof: Vec<[f64; 2]> =
        c["input"]["prof"].as_array().unwrap().iter().map(|p| f64s(p).try_into().unwrap()).collect();
    let mut t = GeoTally::default();
    check_geometry_full("sweep-open", &h::sweep(&path, &nrm, &prof, false), &c["output"]["open"], &mut t);
    check_geometry_full("sweep-closed", &h::sweep(&path, &nrm, &prof, true), &c["output"]["closed"], &mut t);
    println!("{}", t.summary("sweeps"));
    let _ = Line { pts: vec![], closed: false };
}

fn flatten(v: &Value) -> Value {
    Value::Array(v.as_array().unwrap().iter().flat_map(|x| x.as_array().unwrap().clone()).collect())
}

fn axis(v: Option<&Value>, def: Axis) -> Axis {
    match v.and_then(|x| x.as_str()) {
        Some("x") => Axis::X,
        Some("y") => Axis::Y,
        Some("z") => Axis::Z,
        None => def,
        Some(a) => panic!("axis {a}"),
    }
}

#[test]
fn airfoils_and_solids() {
    let c = g().case("airfoil");
    let mut t = GeoTally::default();
    for (i, set) in c["input"]["sets"].as_array().unwrap().iter().enumerate() {
        let sts: Vec<Station> = set[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                let o = |k: &str| s.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
                Station {
                    s: o("s"),
                    le: o("le"),
                    chord: o("chord"),
                    t: o("t"),
                    twist: o("twist"),
                    off: o("off"),
                    pivot: o("pivot"),
                }
            })
            .collect();
        let op = &set[1];
        let d = AirfoilOpts::default();
        let o = AirfoilOpts {
            span: axis(op.get("span"), d.span),
            chord: axis(op.get("chord"), d.chord),
            thick: axis(op.get("thick"), d.thick),
            n: op.get("n").and_then(|v| v.as_u64()).map_or(d.n, |v| v as usize),
            camber: op.get("camber").and_then(|v| v.as_f64()).unwrap_or(0.0),
            cap_a: op.get("capA").and_then(|v| v.as_bool()).unwrap_or(d.cap_a),
            cap_b: op.get("capB").and_then(|v| v.as_bool()).unwrap_or(d.cap_b),
            flip: op.get("flip").and_then(|v| v.as_bool()).unwrap_or(false),
        };
        check_geometry_full(&format!("airfoil{i}"), &h::airfoil_loft(&sts, &o), &c["output"]["geos"][i], &mut t);
    }
    let mut n = Count::default();
    let naca: Vec<f64> = (0..50).map(|i| h::naca(i as f64 / 49.0, 0.12)).collect();
    nums(&mut n, "naca", &naca, &c["output"]["naca"], Tol::DEFAULT);
    println!("naca: {}", n.share());

    let c = g().case("rbox");
    for (i, a) in c["input"]["rb"].as_array().unwrap().iter().enumerate() {
        let a = f64s(a);
        check_geometry_full(
            &format!("rbox{i}"),
            &h::rbox(a[0], a[1], a[2], a[3], a[4] as usize),
            &c["output"]["geos"][i],
            &mut t,
        );
    }
    let c = g().case("smoothGeo");
    let bx = box_geometry_with(BoxParams {
        width: 0.3,
        height: 0.2,
        depth: 0.1,
        width_segments: 2.0,
        ..BoxParams::default()
    });
    check_geometry_full("smooth-box", &h::smooth_geo(&bx, 1e-4), &c["output"]["box"], &mut t);
    check_geometry_full(
        "smooth-cyl",
        &h::smooth_geo(&cylinder_geometry(0.1, 0.2, 0.3, 7.0), 1e-4),
        &c["output"]["cyl"],
        &mut t,
    );
    let c = g().case("lathe");
    for (i, l) in c["input"]["lathes"].as_array().unwrap().iter().enumerate() {
        let p: Vec<[f64; 2]> = l[0].as_array().unwrap().iter().map(|p| f64s(p).try_into().unwrap()).collect();
        check_geometry_full(
            &format!("lathe{i}"),
            &h::lathe(&p, l[1].as_u64().unwrap() as usize),
            &c["output"]["geos"][i],
            &mut t,
        );
    }
    let c = g().case("rod");
    for (i, r) in c["input"]["rods"].as_array().unwrap().iter().enumerate() {
        let a = Vector3::from_array(&f64s(&r[0]), 0);
        let b = Vector3::from_array(&f64s(&r[1]), 0);
        let rr = r[2].as_f64().unwrap();
        let r2 = r.get(4).and_then(|v| v.as_f64()).unwrap_or(rr);
        check_geometry_full(
            &format!("rod{i}"),
            &h::rod2(a, b, rr, r[3].as_u64().unwrap() as usize, r2),
            &c["output"]["geos"][i],
            &mut t,
        );
    }
    let c = g().case("tube");
    for (i, tb) in c["input"]["tubes"].as_array().unwrap().iter().enumerate() {
        let p: Vec<[f64; 3]> = tb[0].as_array().unwrap().iter().map(|p| f64s(p).try_into().unwrap()).collect();
        let geo =
            h::tube(&p, tb[1].as_f64().unwrap(), tb[2].as_u64().unwrap() as usize, tb[3].as_u64().unwrap() as usize);
        check_geometry_full(&format!("tube{i}"), &geo, &c["output"]["geos"][i], &mut t);
    }
    let mg = || {
        vec![
            h::rbox(0.2, 0.1, 0.1, 0.02, 2),
            h::lathe(&[[0.1, 0.0], [0.12, 0.1]], 8),
            h::rod([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.02, 6),
        ]
    };
    let with_uv = || {
        vec![
            box_geometry_with(BoxParams { width: 0.1, height: 0.2, depth: 0.3, ..BoxParams::default() }),
            plane_geometry(0.5, 0.5, 1.0, 1.0),
            h::lathe(&[[0.1, 0.0], [0.12, 0.1]], 8),
        ]
    };
    let no_normal = || {
        let mut g = BufferGeometry::new();
        g.set_attribute(
            "position",
            BufferAttribute::from_f64(
                &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.5, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0],
                3,
            ),
        );
        g
    };
    let c = g().case("merge");
    check_geometry_full("merge-a", &h::merge(mg()), &c["output"]["a"], &mut t);
    check_geometry_full("merge-uv", &h::merge(with_uv()), &c["output"]["uv"], &mut t);
    check_geometry_full(
        "merge-ni",
        &h::merge(vec![no_normal(), h::rbox(0.1, 0.1, 0.1, 0.01, 2)]),
        &c["output"]["nonIndexed"],
        &mut t,
    );
    let c = g().case("mirrorX");
    check_geometry_full("mirror-indexed", &h::mirror_x(&h::merge(mg())), &c["output"]["indexed"], &mut t);
    check_geometry_full(
        "mirror-lathe",
        &h::mirror_x(&h::lathe(&[[0.1, 0.0], [0.12, 0.1], [0.05, 0.2]], 9)),
        &c["output"]["lathe"],
        &mut t,
    );
    check_geometry_full("mirror-soup", &h::mirror_x(&no_normal()), &c["output"]["soup"], &mut t);
    let c = g().case("triCount");
    assert_eq!(h::tri_count(&h::rbox(0.2, 0.1, 0.1, 0.02, 2)), c["output"]["a"].as_f64().unwrap());
    assert_eq!(h::tri_count(&no_normal()), c["output"]["b"].as_f64().unwrap());
    println!("{}", t.summary("airfoils, solids, merges"));

    let c = g().case("sdf");
    let pts: Vec<[f64; 2]> =
        c["input"]["pts"].as_array().unwrap().iter().map(|p| f64s(p).try_into().unwrap()).collect();
    let mut k = Count::default();
    let v = |f: &dyn Fn(f64, f64) -> f64| pts.iter().map(|&[x, y]| f(x, y)).collect::<Vec<_>>();
    nums(&mut k, "boxes", &v(&|x, y| h::sd_box(x + 2.0, y + 0.4, 0.33, 0.3, 0.07)), &c["output"]["boxes"], Tol::EXACT);
    nums(&mut k, "boxes0", &v(&|x, y| h::sd_box(x, y, 0.98, 0.73, 0.0)), &c["output"]["boxes0"], Tol::EXACT);
    nums(&mut k, "poly", &v(&|x, y| h::sd_poly(x, y, &POLY, 0.0)), &c["output"]["poly"], Tol::EXACT);
    nums(&mut k, "polyR", &v(&|x, y| h::sd_poly(x, y, &POLY, 0.02)), &c["output"]["polyR"], Tol::EXACT);
    println!("sdf: {}", k.share());
}

//! The ALBATROSS interior against the JS (native/golden/models/naval-interior.json, exporter
//! tools/golden/models/naval-interior.mjs): shipint.js's plan (walls, floors, fittings, people, doors, ladders,
//! punches, zones), its queries (zoneOf, floorAt, stairAt, boxes) and shipgeo.js's geometry (with bridgeStatic) and
//! the wheel.

mod common;

use common::Count;
use ngc_geo::worldkit::GeoBuild;
use ngc_golden::{Golden, Tol, Value, f64s, sha256_hex};
use ngc_models_naval::shipgeo::{build_ship_geo, helm_wheel_geo};
use ngc_models_naval::shipint::create_alb_interior;

fn geo_check(label: &str, b: &GeoBuild, want: &Value) {
    let verts = b.pos.len() / 3;
    assert_eq!(verts as u64, want["verts"].as_u64().unwrap(), "{label}: vertices");
    assert_eq!(b.tris as u64, want["tris"].as_u64().unwrap(), "{label}: triangles");
    let pos: Vec<u8> = b.pos.iter().flat_map(|v| v.to_le_bytes()).collect();
    let nrm: Vec<u8> = b.nrm.iter().map(|&v| v as u8).collect();
    for (name, bytes) in [("pos", &pos), ("nrm", &nrm), ("col", &b.col), ("srf", &b.srf)] {
        if sha256_hex(bytes) != want[name]["sha"].as_str().unwrap() {
            let mut msg = format!("{label}: {name} differs");
            if name == "pos" {
                for (k, blk) in pos.chunks(3072 * 4).enumerate() {
                    if sha256_hex(blk)[..16] != *want["blocks"][k].as_str().unwrap() {
                        msg += &format!(" (first in block {k}: vertices {}..)", k * 1024);
                        break;
                    }
                }
            }
            panic!("{msg}");
        }
    }
}

fn opt_str(v: &Value) -> Option<&str> {
    v.as_str()
}

#[test]
fn the_interior_plan_is_the_js_plan() {
    let gold = Golden::load("models/naval-interior.json");
    let o = &gold.case("plan")["output"];
    let p = create_alb_interior();
    let mut c = Count::default();
    let ex = |c: &mut Count, l: &str, g: f64, w: &Value| c.num(l, g, w.as_f64().unwrap(), Tol::DEFAULT);
    // walls
    let ww = o["walls"].as_array().unwrap();
    assert_eq!(p.walls.len(), ww.len(), "walls");
    for (i, (w, j)) in p.walls.iter().zip(ww).enumerate() {
        for (k, v) in w.b.iter().enumerate() {
            ex(&mut c, &format!("wall {i} b{k}"), *v, &j["b"][k]);
        }
        assert_eq!(w.c as u64, j["c"].as_u64().unwrap(), "wall {i} c");
        assert_eq!(w.no_draw, j["noDraw"].as_bool().unwrap_or(false), "wall {i} noDraw");
        assert_eq!(w.no_draw_out, j["noDrawOut"].as_bool().unwrap_or(false), "wall {i} noDrawOut");
        assert_eq!(w.under, j["under"].as_bool().unwrap_or(false), "wall {i} under");
        assert_eq!(w.furn, j["furn"].as_bool().unwrap_or(false), "wall {i} furn");
        assert_eq!(w.crew, j["crew"].as_bool().unwrap_or(false), "wall {i} crew");
        assert_eq!(w.hangar_side.map(|s| s as i64), j["hangarSide"].as_i64(), "wall {i} hangarSide");
        match (w.glass, j.get("glass")) {
            (None, None) => {}
            (Some(g), Some(jg)) => assert_eq!(g.to_vec(), f64s(jg), "wall {i} glass"),
            _ => panic!("wall {i} glass"),
        }
    }
    // floors
    let wf = o["floors"].as_array().unwrap();
    assert_eq!(p.floors.len(), wf.len(), "floors");
    for (i, (f, j)) in p.floors.iter().zip(wf).enumerate() {
        for (k, v) in [("x0", f.x0), ("x1", f.x1), ("z0", f.z0), ("z1", f.z1), ("y", f.y)] {
            ex(&mut c, &format!("floor {i} {k}"), v, &j[k]);
        }
        assert_eq!(f.c as u64, j["c"].as_u64().unwrap(), "floor {i} c");
        assert_eq!(f.ry.map(|r| r.to_vec()), j.get("ry").map(f64s), "floor {i} ry");
        for (k, v) in [
            ("stair", f.stair),
            ("hangar", f.hangar),
            ("sill", f.sill),
            ("deck", f.deck),
            ("roof", f.roof),
            ("noCeil", f.no_ceil),
            ("hatch", f.hatch),
        ] {
            assert_eq!(v, j[k].as_bool().unwrap_or(false), "floor {i} {k}");
        }
        assert_eq!(f.wing.map(|s| s as i64), j["wing"].as_i64(), "floor {i} wing");
    }
    // fittings
    let wu = o["furn"].as_array().unwrap();
    assert_eq!(p.furn.len(), wu.len(), "furn");
    for (i, (f, j)) in p.furn.iter().zip(wu).enumerate() {
        assert_eq!(f.k, j["k"].as_str().unwrap(), "furn {i}");
        for (k, v) in [
            ("x", f.x),
            ("y", f.y),
            ("z", f.z),
            ("yaw", f.yaw),
            ("z0", f.z0),
            ("z1", f.z1),
            ("y0", f.y0),
            ("y1", f.y1),
            ("w", f.w),
            ("h", f.h),
        ] {
            if j.get(k).is_some() {
                ex(&mut c, &format!("furn {i} {k}"), v, &j[k]);
            }
        }
        assert_eq!(f.ow, j["o"]["w"].as_f64(), "furn {i} o.w");
    }
    // the people
    let wc = o["crew"].as_array().unwrap();
    assert_eq!(p.crew.len(), wc.len(), "crew");
    for (i, (m, j)) in p.crew.iter().zip(wc).enumerate() {
        assert_eq!((m.kind, m.pose), (j["kind"].as_str().unwrap(), j["pose"].as_str().unwrap()), "crew {i}");
        for (k, v) in [("x", m.x), ("y", m.y), ("z", m.z), ("yaw", m.yaw)] {
            ex(&mut c, &format!("crew {i} {k}"), v, &j[k]);
        }
        assert_eq!(m.jersey, opt_str(&j["jersey"]), "crew {i} jersey");
        assert_eq!(m.arms, opt_str(&j["arms"]), "crew {i} arms");
        assert_eq!(m.look, opt_str(&j["look"]), "crew {i} look");
        assert_eq!(m.hat, opt_str(&j["hat"]), "crew {i} hat");
        assert_eq!(m.seat_h, j["seatH"].as_f64(), "crew {i} seatH");
        assert_eq!(m.aside.map(|a| a.to_vec()), j.get("aside").map(f64s), "crew {i} aside");
    }
    // doors, ladders, punches, zones
    let wd = o["doors"].as_array().unwrap();
    assert_eq!(p.doors.len(), wd.len());
    for (i, (d, j)) in p.doors.iter().zip(wd).enumerate() {
        for (k, v) in
            [("u", d.u), ("v", d.v), ("y", d.y), ("w", d.w), ("h", d.h), ("hinge", d.hinge), ("swing", d.swing)]
        {
            ex(&mut c, &format!("door {i} {k}"), v, &j[k]);
        }
        assert_eq!(d.ax.to_string(), j["ax"].as_str().unwrap());
        assert_eq!(d.kind, j["kind"].as_str().unwrap());
        assert_eq!(d.c as u64, j["c"].as_u64().unwrap());
        assert_eq!(d.out, j["out"].as_f64(), "door {i} out");
        assert_eq!(d.horizontal, j["horizontal"].as_bool().unwrap_or(false));
    }
    let l = &p.ladders[0];
    let wl = &o["ladders"][0];
    assert_eq!(l.name, wl["name"].as_str().unwrap());
    for (k, v) in [("lx", l.lx), ("lz", l.lz), ("yaw", l.yaw), ("y0", l.y0), ("y1", l.y1), ("w", l.w)] {
        ex(&mut c, "ladder", v, &wl[k]);
    }
    let wp = o["punches"].as_array().unwrap();
    assert_eq!(p.punches.len(), wp.len());
    for (i, (pu, j)) in p.punches.iter().zip(wp).enumerate() {
        for (k, v) in [("x", pu.x), ("z", pu.z), ("y0", pu.y0), ("y1", pu.y1), ("w", pu.w), ("nx", pu.nx)] {
            ex(&mut c, &format!("punch {i} {k}"), v, &j[k]);
        }
        let di = j["door"].as_i64().unwrap();
        assert_eq!(pu.door, if di < 0 { None } else { Some(p.doors[di as usize].key) }, "punch {i} door");
    }
    let z = &o["zones"];
    for (k, v) in ["x0", "x1", "z0", "z1", "y0"].iter().zip(p.island_zone) {
        ex(&mut c, "island zone", v, &z["island"][*k]);
    }
    for (k, v) in ["x0", "x1", "z0", "z1", "y0", "y1"].iter().zip(p.hangar_zone) {
        ex(&mut c, "hangar zone", v, &z["hangar"][*k]);
    }
    for (k, v) in p.wheel_at.iter().enumerate() {
        ex(&mut c, "wheelAt", *v, &o["wheelAt"][k]);
    }
    println!(
        "interior plan: {} walls, {} floors, {} fittings, {} people, {} doors: {}",
        p.walls.len(),
        p.floors.len(),
        p.furn.len(),
        p.crew.len(),
        p.doors.len(),
        c.share()
    );
}

#[test]
fn the_interior_geometry_and_queries_are_the_js_ones() {
    let gold = Golden::load("models/naval-interior.json");
    let p = create_alb_interior();
    let g = &gold.case("geometry")["output"];
    let t0 = std::time::Instant::now();
    let ship = build_ship_geo(&p).build();
    let wheel = helm_wheel_geo().build();
    println!(
        "interior geometry built in {:.1} ms: {} vertices, {} triangles; wheel {} triangles",
        t0.elapsed().as_secs_f64() * 1e3,
        ship.pos.len() / 3,
        ship.tris,
        wheel.tris
    );
    geo_check("ship interior", &ship, &g["ship"]);
    geo_check("helm wheel", &wheel, &g["wheel"]);
    let q = gold.case("queries");
    let pts: Vec<Vec<f64>> = q["input"]["pts"].as_array().unwrap().iter().map(f64s).collect();
    let mut c = Count::default();
    for (key, hatch_a) in [("shut", 0.0), ("hatchOpen", 1.0)] {
        for (i, pt) in pts.iter().enumerate() {
            let w = &q["output"][key][i];
            assert_eq!(p.zone_of(pt[0], pt[1], pt[2]), w[0].as_str(), "zoneOf({pt:?})");
            let f = p.floor_at(pt[0], pt[1], pt[2], hatch_a);
            match (f, &w[1]) {
                (None, Value::Null) => {}
                (Some(v), Value::String(s)) if s == "ninf" => assert_eq!(v, f64::NEG_INFINITY, "floorAt({pt:?})"),
                (Some(v), wv) => c.num("floorAt", v, wv.as_f64().unwrap(), Tol::EXACT),
                (g, wv) => panic!("floorAt({pt:?}): {g:?} vs {wv}"),
            }
            assert_eq!(p.stair_at(pt[0], pt[1], pt[2]), w[2].as_bool().unwrap(), "stairAt({pt:?})");
        }
    }
    for (key, lift2, a) in [("boxesShut", 8.0, 0.0), ("boxesOpen", 4.25, 1.0)] {
        let b = p.boxes(&|i| if i == 2 { lift2 } else { 8.0 }, &|_| a);
        let wb = q["output"][key].as_array().unwrap();
        assert_eq!(b.len(), wb.len(), "{key}: count");
        for (bb, wbb) in b.iter().zip(wb) {
            for (k, v) in bb.iter().enumerate() {
                c.num(key, *v, wbb[k].as_f64().unwrap(), Tol::DEFAULT);
            }
        }
    }
    println!("interior queries: {} points x 2: {}", pts.len(), c.share());
}

#[test]
fn the_bridge_live_parts_are_the_js_ones() {
    use common::{TexMap, Walk, check_walk};
    use ngc_models_naval::shipgeo::create_bridge_live;
    let gold = Golden::load("models/naval-interior.json");
    let o = &gold.case("bridgeLive")["output"];
    let mut b = create_bridge_live();
    let mut w = Walk::default();
    let list = check_walk("bridge-gear", &mut b.model, &o["objects"], &o["materials"], &mut TexMap::default(), &mut w);
    println!("{}", w.summary("bridge-gear"));
    assert!(w.diffs.is_empty(), "{:?}", w.diffs);
    let at = |x| list.iter().position(|&q| q == x).unwrap() as i64;
    for (i, p) in b.eot.iter().enumerate() {
        assert_eq!(at(*p), o["eot"][i].as_i64().unwrap(), "eot {i}");
    }
    let wf = o["faces"].as_array().unwrap();
    assert_eq!(b.faces.len(), wf.len());
    for (f, j) in b.faces.iter().zip(wf) {
        assert_eq!(at(f.mesh), j[1].as_i64().unwrap(), "{} place", f.name);
        assert_eq!(
            (f.width as u64, f.height as u64),
            (j[2].as_u64().unwrap(), j[3].as_u64().unwrap()),
            "{} size",
            f.name
        );
    }
    let mut c = Count::default();
    let root = b.model.root;
    for (s, want) in
        gold.case("bridgeLive")["input"]["steps"].as_array().unwrap().iter().zip(o["steps"].as_array().unwrap())
    {
        b.update(s[0].as_f64().unwrap(), s[1].as_f64().unwrap_or(0.0));
        b.model.graph.update_matrix_world(root, true);
        for (j, &x) in b.model.graph.subtree(root).iter().enumerate() {
            for (q, v) in b.model.graph[x].matrix_world.elements.iter().enumerate() {
                c.num("bridge pose", *v, want["world"][j][q].as_f64().unwrap(), Tol::DEFAULT);
            }
        }
    }
    println!("bridge-gear update: {}", c.share());
}

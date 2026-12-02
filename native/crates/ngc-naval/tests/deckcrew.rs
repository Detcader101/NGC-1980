//! deckcrew.js against the JS: native/golden/naval/deckcrew.json (exporter tools/golden/naval/deckcrew.mjs). The
//! ALBATROSS's own crew: createCrew's draws and first frame, then scripts of the ship's tick (near and far) with
//! aircraft coming down, people on foot, vehicles, deck ops placing the directors; every pose() and every member's
//! state after each frame. `cargo test -p ngc-naval --test deckcrew -- --nocapture`

mod common;
use common::*;
use ngc_core::jsmath::hypot2;
use ngc_golden::{Acc, Golden, Tol, Value, f64s};
use ngc_naval::albatross::Albatross;
use ngc_naval::deckcrew::{Avoid, CrewMember, CrewMode, Pose};

fn cmp_poses(acc: &mut Acc, got: &[Pose], want: &Value, at: &str) {
    let w = want.as_array().unwrap();
    acc.eq(got.len(), w.len(), || format!("{at}.poses.len"));
    for (i, (p, w)) in got.iter().zip(w).enumerate() {
        let w = f64s(w);
        // pose(i, x, y, z, yaw, lean, drop, aL, aR, aLz, aRz, lL, lR)
        acc.eq(w[0] as usize, i, || format!("{at}.pose[{i}].i"));
        for (k, g) in
            [p.x, p.y, p.z, p.yaw, p.lean, p.drop, p.a_l, p.a_r, p.a_lz, p.a_rz, p.l_l, p.l_r].iter().enumerate()
        {
            acc.num(*g, w[k + 1], || format!("{at}.pose[{i}][{}]", k + 1));
        }
    }
}
fn cmp_members(acc: &mut Acc, m: &[CrewMember], want: &Value, at: &str) {
    for (i, (p, w)) in m.iter().zip(want.as_array().unwrap()).enumerate() {
        for (k, g) in [
            ("ph", p.ph),
            ("look", p.look),
            ("lookT", p.look_t),
            ("s", p.s),
            ("speed", p.speed),
            ("y", p.y),
            ("yaw", p.yaw),
            ("yaw0", p.yaw0),
        ] {
            acc.val(g, &w[k], || format!("{at}.m[{i}].{k}"));
        }
        if p.mode != CrewMode::Seated {
            for (k, g) in [("x", p.x), ("z", p.z), ("x0", p.x0), ("z0", p.z0)] {
                acc.val(g, &w[k], || format!("{at}.m[{i}].{k}"));
            }
        } else {
            acc.val(p.y_seat, &w["ySeat"], || format!("{at}.m[{i}].ySeat"));
        }
        acc.eq(p.seg as u64, w["seg"].as_u64().unwrap(), || format!("{at}.m[{i}].seg"));
        acc.num(p.fled, opt(&w["fled"]).unwrap_or(0.0), || format!("{at}.m[{i}].fled"));
        acc.eq(p.yaw_s.is_some(), !w["yawS"].is_null(), || format!("{at}.m[{i}].yawS?"));
        if let Some(y) = p.yaw_s {
            acc.val(y, &w["yawS"], || format!("{at}.m[{i}].yawS"));
        }
        acc.eq(p.mode, CrewMode::of(w["mode"].as_str()), || format!("{at}.m[{i}].mode"));
        acc.eq(p.director.map(|d| d as u64), w["director"].as_u64(), || format!("{at}.m[{i}].director"));
        acc.eq((p.hands, p.jersey), (w["hands"].as_bool().unwrap(), w["jersey"].as_str().unwrap()), || {
            format!("{at}.m[{i}].hands/jersey")
        });
    }
}

#[test]
fn deck_crew() {
    let g = Golden::load("naval/deckcrew.json");
    let mut acc = Acc::new("deckcrew: creation, poses and members after every frame (Tol::DEFAULT)", Tol::DEFAULT);
    let mut n = 0;
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let mut a = Albatross::new(false);
        {
            let crew = a.crew.as_ref().unwrap();
            cmp_members(&mut acc, &crew.members, &c["input"]["created"]["members"], &format!("{name}.created"));
            cmp_poses(&mut acc, &crew.poses, &c["input"]["created"]["poses"], &format!("{name}.created"));
        }
        for (k, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}#{k}");
            // deck ops place the directors
            let dirs = s["dirs"].as_array().unwrap();
            let crew = a.crew.as_mut().unwrap();
            for (m, d) in crew.members.iter_mut().filter(|m| m.director.is_some()).zip(dirs) {
                if m.x.to_bits() != num(&d["x"]).to_bits()
                    || m.mode != CrewMode::of(d["mode"].as_str())
                    || m.yaw != num(&d["yaw"])
                {
                    m.x = num(&d["x"]);
                    m.x0 = m.x;
                    m.z = num(&d["z"]);
                    m.z0 = m.z;
                    m.yaw = num(&d["yaw"]);
                    m.mode = CrewMode::of(d["mode"].as_str());
                }
            }
            let av = &s["avoid"];
            let (hx, hz) = (opt(&av["hx"]).unwrap_or(0.0), opt(&av["hz"]).unwrap_or(0.0));
            let hard = move |x: f64, z: f64| -> Option<[f64; 2]> {
                let (dx, dz) = (x - hx, z - hz);
                let r = hypot2(dx, dz);
                if r < 9.0 { Some([if dx == 0.0 || dx.is_nan() { 0.1 } else { dx }, dz]) } else { None }
            };
            let rr = opt(&av["R"]).unwrap_or(0.0);
            let soft = move |x: f64, z: f64| -> Option<[f64; 2]> {
                let (dx, dz) = (x - hx, z - hz);
                let r = hypot2(dx, dz);
                if r < rr { Some([if dx == 0.0 || dx.is_nan() { 0.01 } else { dx }, dz]) } else { None }
            };
            let avoid = match av["kind"].as_str() {
                Some("hard") => Some(Avoid { f: &hard, soft: None }),
                Some("soft") => Some(Avoid { f: &soft, soft: Some(rr) }),
                _ => None,
            };
            a.tick(num(&s["dt"]), num(&s["dist"]), avoid.as_ref());
            let crew = a.crew.as_ref().unwrap();
            if !s["poses"].as_array().unwrap().is_empty() {
                cmp_poses(&mut acc, &crew.poses, &s["poses"], &at);
            }
            cmp_members(&mut acc, &crew.members, &s["members"], &at);
            acc.val(a.tug.s, &s["tug"]["s"], || format!("{at}.tug.s"));
            acc.val(a.tug.yaw, &s["tug"]["yaw"], || format!("{at}.tug.yaw"));
            n += 1;
        }
    }
    println!("deckcrew: {n} frames");
    assert!(acc.report());
}

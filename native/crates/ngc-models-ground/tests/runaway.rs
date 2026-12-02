//! The RUNAWAY's ground machines (stridermodel.js, hovertankmodel.js, mbtmodel.js) against
//! tools/golden/models/ground-runaway.mjs: per model the tree, every mesh's geometry and material, the constants the
//! model reads, then `update` in sequence (the STRIDER from the poses strider.js gave) and the material table.

mod common;

use common::{
    Count, Pairing, TexMap, check_anim_materials, check_geometries, check_paired_materials, check_tree, totals,
};
use ngc_core::three::ObjId;
use ngc_geo::Model;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_ground::runaway::{
    ArmJoints, HoverLook, LegJoints, MbtLook, MbtType, StriderLook, StriderWeapon, build_hover_tank, build_mbt,
    build_strider, rw7, strider_dims,
};

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/ground-runaway.json"))
}
fn v3(v: &Value) -> [f64; 3] {
    let a = f64s(v);
    [a[0], a[1], a[2]]
}

fn strider_look(i: &Value) -> StriderLook {
    let p = &i["pose"];
    let leg = |l: &Value| LegJoints {
        hip: v3(&l["hip"]),
        knee: v3(&l["knee"]),
        hock: v3(&l["hock"]),
        toe: v3(&l["toe"]),
        foot_f: v3(&l["footF"]),
        n: v3(&l["n"]),
    };
    let arm = |a: &Value| ArmJoints { sh: v3(&a["sh"]), elbow: v3(&a["elbow"]), hand: v3(&a["hand"]) };
    StriderLook {
        ground: p["ground"].as_f64().unwrap(),
        pelvis: v3(&p["pelvis"]),
        basis_f: v3(&p["basis"]["f"]),
        basis_u: v3(&p["basis"]["u"]),
        torso_f: v3(&p["torso"]["f"]),
        torso_u: v3(&p["torso"]["u"]),
        head: v3(&p["head"]),
        legs: [leg(&p["legs"][0]), leg(&p["legs"][1])],
        arms: [arm(&p["arms"][0]), arm(&p["arms"][1])],
        gun_pos: v3(&p["gun"]["pos"]),
        gun_f: v3(&p["gun"]["f"]),
        gun_u: v3(&p["gun"]["u"]),
        up: i["up"].as_bool().unwrap(),
        head_yaw: i["headYaw"].as_f64().unwrap(),
        head_pitch: i["headPitch"].as_f64().unwrap(),
        armed: i["armed"].as_bool().unwrap(),
        hp_weapon: i["hpWeapon"].as_f64().unwrap(),
        c: v3(&i["c"]),
        alive: i["alive"].as_bool().unwrap(),
        dmg_taken: i["dmgTaken"].as_f64().unwrap(),
        glitch_gyro: i["glitch"]["gyro"].as_f64().unwrap(),
        glitch_arms: i["glitch"]["arms"].as_f64().unwrap(),
        id: i["id"].as_f64().unwrap(),
    }
}

/// The build case: tree, geometries; returns the pairing.
fn check_build(key: &str, model: &mut Model, k: &mut Count) -> Pairing {
    let b = &golden().case(&format!("{key}-build"))["output"];
    let mut pairing = Pairing::default();
    let ow = b["objects"].as_array().unwrap();
    let objs: Vec<ObjId> = check_tree(key, model, ow, true, &[], &mut pairing, k);
    let t = check_geometries(&objs, model, ow, b["geometries"].as_array().unwrap());
    println!("{key}: {} objects, {}", ow.len(), t.summary("geometry"));
    println!("{key} totals: {}", totals(model, &[]));
    pairing
}

fn check_materials(key: &str, model: &Model, pairing: &Pairing, tags: &[&str]) {
    let mw = &golden().case(&format!("{key}-materials"))["output"];
    let mut tex = TexMap::default();
    let (np, mc) = check_paired_materials(model, pairing, &mw["materials"], &mut tex);
    let tw = mw["textures"].as_array().unwrap();
    assert_eq!(tw.len(), tags.len(), "{key}: textures");
    for t in tags {
        assert!(tex.js_of(t).is_some(), "{key}: texture {t} paired");
    }
    println!("{key} materials: {np} paired, {}", mc.share());
}

fn updates(key: &str) -> Vec<&'static Value> {
    let g = golden();
    (0..).map_while(|i| g.cases().find(|c| c["name"].as_str() == Some(&format!("{key}-update-{i}")))).collect()
}

#[test]
fn strider_against_the_js() {
    let g = golden();
    let mut k = Count::default();
    let sd = &g.case("strider-build")["output"]["STRIDER"];
    for (n, x) in [
        ("THIGH", strider_dims::THIGH),
        ("SHIN", strider_dims::SHIN),
        ("HOCK_UP", strider_dims::HOCK_UP),
        ("HOCK_BACK", strider_dims::HOCK_BACK),
    ] {
        k.num(n, x, sd[n].as_f64().unwrap(), Tol::EXACT);
    }
    for (key, weapon, tag) in
        [("strider", StriderWeapon::Xm7, Some("RW1-07")), ("strider-coil", StriderWeapon::Coil, None)]
    {
        let mut s = build_strider(weapon, tag);
        let mut p = check_build(key, &mut s.model, &mut k);
        let (mut kk, mut mc) = (Count::default(), Count::default());
        for cs in updates(key) {
            let inp = &cs["input"];
            s.update(&strider_look(inp), inp["dt"].as_f64().unwrap(), inp["time"].as_f64().unwrap());
            check_tree(key, &mut s.model, cs["output"]["objects"].as_array().unwrap(), false, &[], &mut p, &mut kk);
            check_anim_materials(key, &s.model, &p, cs["output"]["materials"].as_array().unwrap(), &mut mc);
        }
        let tags: Vec<&str> = s.tag.iter().map(String::as_str).collect();
        check_materials(key, &s.model, &p, &tags);
        println!("{key} updates: objects {}; materials {}", kk.share(), mc.share());
    }
    println!("constants and build matrices: {}", k.share());
}

#[test]
fn hover_tank_against_the_js() {
    let g = golden();
    let mut k = Count::default();
    let rw = &g.case("hovertank-build")["output"]["RW7"];
    for (n, x) in [("L", rw7::L), ("W", rw7::W), ("SKIRT_Y", rw7::SKIRT_Y)] {
        k.num(n, x, rw[n].as_f64().unwrap(), Tol::EXACT);
    }
    for (c, w) in rw7::CELLS.iter().zip(rw["CELLS"].as_array().unwrap()) {
        for (x, y) in c.iter().zip(f64s(w)) {
            k.num("CELLS", *x, y, Tol::EXACT);
        }
    }
    let mut h = build_hover_tank(Some("RW7-03"));
    let mut p = check_build("hovertank", &mut h.model, &mut k);
    let sw = &g.case("hovertank-build")["output"]["shadow"];
    let mut sp = Pairing::default();
    let so =
        check_tree("hovertank-shadow", &mut h.shadow, sw["objects"].as_array().unwrap(), true, &[], &mut sp, &mut k);
    check_geometries(&so, &h.shadow, sw["objects"].as_array().unwrap(), sw["geometries"].as_array().unwrap());
    let (mut kk, mut mc) = (Count::default(), Count::default());
    for cs in updates("hovertank") {
        let i = &cs["input"];
        let t = &i["T"];
        let q = f64s(&t["q"]);
        let f = f64s(&t["fan"]);
        let look = HoverLook {
            p: v3(&t["p"]),
            q: [q[0], q[1], q[2], q[3]],
            turret_yaw: t["turretYaw"].as_f64().unwrap(),
            gun_pitch: t["gunPitch"].as_f64().unwrap(),
            fan: [f[0], f[1], f[2], f[3]],
            alive: t["alive"].as_bool().unwrap(),
            yaw: t["yaw"].as_f64().unwrap(),
        };
        h.update(
            &look,
            i["dt"].as_f64().unwrap(),
            i["time"].as_f64().unwrap(),
            i.get("groundY").and_then(Value::as_f64),
        );
        let out = &cs["output"];
        check_tree("hovertank", &mut h.model, out["objects"].as_array().unwrap(), false, &[], &mut p, &mut kk);
        check_tree("hovertank-shadow", &mut h.shadow, out["shadow"].as_array().unwrap(), false, &[], &mut sp, &mut kk);
        check_anim_materials("hovertank", &h.model, &p, out["materials"].as_array().unwrap(), &mut mc);
    }
    check_materials("hovertank", &h.model, &p, &[h.tag.as_deref().unwrap()]);
    println!("hovertank updates: objects {}; materials {}; constants and build {}", kk.share(), mc.share(), k.share());
}

#[test]
fn mbts_against_the_js() {
    let g = golden();
    for (ty, tag) in [(MbtType::M1a2, "RW-A1 4"), (MbtType::T90m, "RW-T9 5")] {
        let key = ty.name();
        let mut k = Count::default();
        let d = ty.dims();
        let w = &g.case(&format!("{key}-build"))["output"]["MBT"];
        for (n, x) in [
            ("hullL", d.hull_l),
            ("W", d.w),
            ("clearance", d.clearance),
            ("trackW", d.track_w),
            ("gauge", d.gauge),
            ("contactL", d.contact_l),
            ("wheels", d.wheels as f64),
            ("wheelR", d.wheel_r),
            ("gunL", d.gun_l),
            ("gunY", d.gun_y),
            ("gunZ", d.gun_z),
        ] {
            k.num(n, x, w[n].as_f64().unwrap(), Tol::EXACT);
        }
        for (x, y) in d.turret_ring.iter().zip(f64s(&w["turretRing"])) {
            k.num("turretRing", *x, y, Tol::EXACT);
        }
        let mut m = build_mbt(ty, Some(tag));
        let mut p = check_build(key, &mut m.model, &mut k);
        let (mut kk, mut mc) = (Count::default(), Count::default());
        for cs in updates(key) {
            let i = &cs["input"];
            let t = &i["T"];
            let dr = &t["drive"];
            let ws = f64s(&dr["wheelSpin"]);
            let look = MbtLook {
                p: v3(&dr["p"]),
                yaw: dr["yaw"].as_f64().unwrap(),
                pitch: dr["pitch"].as_f64().unwrap(),
                roll: dr["roll"].as_f64().unwrap(),
                wheel_spin: [ws[0], ws[1]],
                turret_yaw: t["turretYaw"].as_f64().unwrap(),
                gun_pitch: t["gunPitch"].as_f64().unwrap(),
                alive: t["alive"].as_bool().unwrap(),
            };
            m.update(&look, i["dt"].as_f64().unwrap(), i["time"].as_f64().unwrap());
            let out = &cs["output"];
            check_tree(key, &mut m.model, out["objects"].as_array().unwrap(), false, &[], &mut p, &mut kk);
            check_anim_materials(key, &m.model, &p, out["materials"].as_array().unwrap(), &mut mc);
        }
        check_materials(key, &m.model, &p, &[m.tag.as_deref().unwrap()]);
        println!("{key} updates: objects {}; materials {}; constants and build {}", kk.share(), mc.share(), k.share());
    }
}

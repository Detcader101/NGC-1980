//! buildHueyHiFi (game/js/hueyhifi.js) against tools/golden/models/hueyhifi.mjs: the whole tree, every mesh's
//! geometry and material, the handles, the statistics, the skin surface, and the animation.

mod common;

use common::{Count, GeoTally, TexMap, check_geometry_full, check_material};
use ngc_core::three::{ObjId, Vector3};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_air::hueyhifi::{HueyHiFi, HueyLook, Lod, TEXTURES, build_huey_hifi, huey_skin_surface};
use ngc_models_air::hueymodel::HUEY;
use std::collections::HashMap;

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/hueyhifi.json"))
}

const CREW: [&str; 3] = ["pilot", "gunnerBody", "crewChiefBody"];

/// JS material index <-> Rust material key, kept consistent both ways; JS LOD-uniform id <-> Rust band tag.
#[derive(Default)]
struct Pairing {
    mat: HashMap<u64, String>,
    key: HashMap<String, u64>,
}

impl Pairing {
    fn pair(&mut self, label: &str, js: u64, rs: &str) {
        let a = self.mat.entry(js).or_insert_with(|| rs.to_string()).clone();
        let b = *self.key.entry(rs.to_string()).or_insert(js);
        assert!(a == rs && b == js, "{label}: material JS #{js} paired with {rs}, but earlier with {a} / #{b}");
    }
}

fn walk(h: &HueyHiFi) -> Vec<ObjId> {
    h.model.graph.subtree(h.model.root)
}

fn mesh_mats(h: &HueyHiFi, o: ObjId) -> Vec<String> {
    h.model.mesh_materials(o).into_iter().map(str::to_string).collect()
}

fn js_mats(v: &Value) -> Vec<u64> {
    match v {
        Value::Array(a) => a.iter().map(|x| x.as_u64().unwrap()).collect(),
        x => vec![x.as_u64().unwrap()],
    }
}

/// Objects: names, visibility, world matrices (and on the build: types, parents, render order, geometry, materials).
fn check_objects(label: &str, h: &mut HueyHiFi, want: &[Value], full: bool, pairing: &mut Pairing, c: &mut Count) {
    let root = h.model.root;
    h.model.graph.update_matrix_world(root, true);
    let objs = walk(h);
    assert_eq!(objs.len(), want.len(), "{label}: object count");
    let index: HashMap<ObjId, usize> = objs.iter().enumerate().map(|(i, o)| (*o, i)).collect();
    for (i, (&o, w)) in objs.iter().zip(want).enumerate() {
        let ob = &h.model.graph[o];
        let name = w["name"].as_str().unwrap();
        let l = format!("{label}#{i} {name}");
        assert_eq!(ob.name, name, "{l}: name");
        assert_eq!(ob.visible, w["visible"].as_bool().unwrap(), "{l}: visible");
        let mw = ob.matrix_world.to_array();
        for (k, (x, y)) in mw.iter().zip(f64s(&w["m"])).enumerate() {
            c.num(&format!("{l}.matrixWorld[{k}]"), *x, y, Tol::DEFAULT);
        }
        let is_mesh = h.model.scene.meshes.contains_key(&o);
        let crew = CREW.contains(&name);
        if full {
            let ty = w["type"].as_str().unwrap();
            if crew {
                assert_eq!(ty, "Mesh", "{l}: a crew figure");
                assert!(!is_mesh, "{l}: the crew place is an empty object");
            } else {
                assert_eq!(if is_mesh { "Mesh" } else { "Group" }, ty, "{l}: type");
            }
            let parent = ob.parent().map_or(-1, |p| index[&p] as i64);
            assert_eq!(parent, w["parent"].as_i64().unwrap(), "{l}: parent");
            if is_mesh {
                let ro = h.model.scene.meshes[&o].render_order;
                assert_eq!(ro, w["renderOrder"].as_f64().unwrap(), "{l}: renderOrder");
                assert!(name != "lodProbe" || !h.model.scene.meshes[&o].eligible, "{l}: the probe is never merged");
                assert_eq!(w["frustumCulled"].as_bool().unwrap(), name != "lodProbe", "{l}: frustumCulled");
            }
        }
        if is_mesh && !crew {
            let jm = js_mats(&w["mat"]);
            let rm = mesh_mats(h, o);
            assert_eq!(jm.len(), rm.len(), "{l}: material count");
            for (a, b) in jm.iter().zip(&rm) {
                pairing.pair(&l, *a, b);
            }
        }
    }
}

#[test]
fn huey_hifi_build_against_the_js() {
    let g = golden();
    let b = &g.case("build")["output"];
    let t0 = std::time::Instant::now();
    let mut h = build_huey_hifi(&HUEY);
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    let mut pairing = Pairing::default();
    let mut c = Count::default();
    let objs_w = b["objects"].as_array().unwrap();
    check_objects("build", &mut h, objs_w, true, &mut pairing, &mut c);
    println!("build: {} objects, {:.0} ms; world matrices {}", objs_w.len(), ms, c.share());
    // geometry: every mesh against its digest
    let geos_w = b["geometries"].as_array().unwrap();
    let objs = walk(&h);
    // (hash-equal, or value by value at Tol::F32 where the hash differs: the meshes are printed)
    let mut t = GeoTally::default();
    let (mut verts, mut tris) = (0usize, 0.0);
    for (i, (&o, w)) in objs.iter().zip(objs_w).enumerate() {
        let Some(part) = h.model.scene.meshes.get(&o) else { continue };
        let gi = w["geo"].as_u64().unwrap() as usize;
        check_geometry_full(&format!("#{i} {}", w["name"].as_str().unwrap()), &part.geometry, &geos_w[gi], &mut t);
        verts += part.geometry.vertex_count();
        tris += ngc_models_air::hueygeo::tri_count(&part.geometry);
    }
    println!("{}; {verts} vertices, {tris} triangles", t.summary("geometry"));
    let (np, mc) = check_materials(&h, &pairing);
    println!(
        "materials: {np} paired (of {} in the JS), {}",
        g.case("materials")["output"]["materials"].as_array().unwrap().len(),
        mc.share()
    );
    // handles
    let hw = &b["handles"];
    let n = |o: ObjId| h.model.graph[o].name.clone();
    let p = &h.parts;
    assert_eq!(n(p.mast), hw["mast"].as_str().unwrap());
    assert_eq!(n(p.spin), hw["spin"].as_str().unwrap());
    assert_eq!(n(p.teeter), hw["teeter"].as_str().unwrap());
    assert_eq!(n(p.stab), hw["stab"].as_str().unwrap());
    assert_eq!(n(p.disc), hw["disc"].as_str().unwrap());
    assert_eq!(n(p.swash), hw["swash"].as_str().unwrap());
    assert_eq!(n(p.tail_rotor), hw["tailRotor"].as_str().unwrap());
    assert_eq!(n(p.elevator), hw["elevator"].as_str().unwrap());
    assert_eq!(n(p.gun), hw["gun"].as_str().unwrap());
    assert_eq!(n(p.gunner), hw["gunner"].as_str().unwrap());
    assert_eq!(n(p.beam), hw["beam"].as_str().unwrap());
    let lods: Vec<String> = p.lod.iter().map(|o| n(*o)).collect();
    assert_eq!(lods, hw["lod"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect::<Vec<_>>());
    let doors: Vec<String> = p.doors.iter().map(|o| n(*o)).collect();
    assert_eq!(
        doors,
        hw["doors"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect::<Vec<_>>()
    );
    for (k, bl) in p.blades.iter().enumerate() {
        let w: Vec<&str> = hw["blades"][k].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!(vec![n(bl.flap), n(bl.pitch), n(bl.body), n(bl.tip)], w);
    }
    assert_eq!(p.shell.iter().map(|o| n(*o)).collect::<Vec<_>>(), vec!["shell".to_string()]);
    assert_eq!(p.crew.len(), b["crewMeshes"].as_u64().unwrap() as usize);
    // statistics (the JS counts the crew figures in the near band; the port has none)
    let st = &b["stats"];
    let crew_tris = b["crewTris"].as_f64().unwrap();
    let crew_n = b["crewMeshes"].as_u64().unwrap() as usize;
    assert_eq!(h.stats.n.tris + crew_tris, st["n"]["tris"].as_f64().unwrap(), "near triangles");
    assert_eq!(h.stats.n.draws + crew_n, st["n"]["draws"].as_u64().unwrap() as usize, "near draws");
    assert_eq!(h.stats.m.tris, st["m"]["tris"].as_f64().unwrap(), "mid triangles");
    assert_eq!(h.stats.m.draws, st["m"]["draws"].as_u64().unwrap() as usize, "mid draws");
    assert_eq!(h.stats.f.tris, st["f"]["tris"].as_f64().unwrap(), "far triangles");
    assert_eq!(h.stats.f.draws, st["f"]["draws"].as_u64().unwrap() as usize, "far draws");
    println!("stats (without the crew): {:?}", h.stats);
}

#[test]
fn huey_skin_surface_against_the_js() {
    let c = golden().case("skin");
    let s = huey_skin_surface();
    let mut k = Count::default();
    let pts: Vec<[f64; 2]> =
        c["input"]["pts"].as_array().unwrap().iter().map(|p| f64s(p).try_into().unwrap()).collect();
    for (i, ([z, ph], w)) in pts.iter().zip(c["output"]["at"].as_array().unwrap()).enumerate() {
        let p = s.at(*z, *ph);
        for (j, (x, y)) in [p.x, p.y, p.z].iter().zip(f64s(w)).enumerate() {
            k.num(&format!("at[{i}][{j}]"), *x, y, Tol::DEFAULT);
        }
    }
    for (i, w) in c["output"]["params"].as_array().unwrap().iter().enumerate() {
        let z = pts[i * 7][0];
        for (j, (x, y)) in s.params(z).iter().zip(f64s(w)).enumerate() {
            k.num(&format!("params[{i}][{j}]"), *x, y, Tol::EXACT);
        }
    }
    assert_eq!(s.z0, c["output"]["z0"].as_f64().unwrap());
    assert_eq!(s.z1, c["output"]["z1"].as_f64().unwrap());
    println!("HUEY_SKIN: {}", k.share());
}

fn look(v: &Value) -> HueyLook {
    let f = |k: &str| v.get(k).and_then(|x| x.as_f64());
    let b = |k: &str| v.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
    HueyLook {
        nr: f("nr").unwrap_or(0.0),
        tx: f("tx").unwrap_or(0.0),
        ty: f("ty").unwrap_or(0.0),
        coll: f("coll").unwrap_or(0.0),
        cone: f("cone"),
        rotor_hp: f("rotorHp"),
        tail_lost: b("tailLost"),
        ped: f("ped").unwrap_or(0.0),
        cargo_door: f("cargoDoor"),
        aim: v.get("aim").map(|a| Vector3::from_array(&f64s(a), 0)),
        firing: b("firing"),
        rockets: f("rockets"),
        light: b("light"),
        run: b("run"),
        n1: f("n1").unwrap_or(0.0),
    }
}

#[test]
fn huey_hifi_animation_against_the_js() {
    let g = golden();
    let mut h = build_huey_hifi(&HUEY);
    let mut pairing = Pairing::default();
    let mut c = Count::default();
    check_objects(
        "build",
        &mut h,
        g.case("build")["output"]["objects"].as_array().unwrap(),
        false,
        &mut pairing,
        &mut c,
    );
    let mut k = 0;
    let mut mc = Count::default();
    while let Some(case) = g.cases().find(|x| x["name"] == format!("anim-{k}")) {
        let inp = &case["input"];
        h.probe(Vector3::new(0.0, 0.0, inp["cam"].as_f64().unwrap()));
        h.animate(
            &look(&inp["S"]),
            inp["dt"].as_f64().unwrap(),
            inp["time"].as_f64().unwrap(),
            inp["inside"].as_bool().unwrap(),
        );
        let out = &case["output"];
        check_objects(&format!("anim-{k}"), &mut h, out["objects"].as_array().unwrap(), false, &mut pairing, &mut c);
        // colour / opacity of every material the meshes use
        for (ji, key) in pairing.mat.clone() {
            let w = &out["materials"][ji as usize];
            let m = h.model.material(&key).unwrap();
            let col = f64s(&w["color"]);
            for (j, (x, y)) in [m.color.r, m.color.g, m.color.b].iter().zip(col).enumerate() {
                mc.num(&format!("anim-{k} {key}.color[{j}]"), *x, y, Tol::DEFAULT);
            }
            mc.num(&format!("anim-{k} {key}.opacity"), m.opacity, w["opacity"].as_f64().unwrap(), Tol::DEFAULT);
        }
        // the LOD dissolve bands in use (JS ids 0.. = the bands of the first materials seen: n, m, f, mf)
        let lu = out["lodU"].as_array().unwrap();
        for (i, band) in [Lod::N, Lod::M, Lod::F, Lod::MF].into_iter().enumerate() {
            let w = f64s(&lu[i]);
            for j in 0..2 {
                mc.num(&format!("anim-{k} lodU {}[{j}]", band.tag()), h.lod_u[band as usize][j], w[j], Tol::DEFAULT);
            }
        }
        k += 1;
    }
    assert!(k >= 8, "animation cases");
    let (np, matc) = check_materials(&h, &pairing);
    assert_eq!(
        np + 1,
        golden().case("materials")["output"]["materials"].as_array().unwrap().len(),
        "every JS material but the crew's"
    );
    println!("materials after the animation: {np} paired, {}", matc.share());
    println!("animation: {k} states; objects {}; materials and LOD bands {}", c.share(), mc.share());
}

/// Every material a mesh drew with (paired with the JS by the meshes) against the JS material table; texture sizes.
fn check_materials(h: &HueyHiFi, pairing: &Pairing) -> (usize, Count) {
    let g = golden();
    // materials, textures (sizes), LOD bands
    let mats_w = &g.case("materials")["output"];
    let mut tex = TexMap::default();
    let tex_w: HashMap<String, &Value> =
        mats_w["textures"].as_array().unwrap().iter().map(|t| (t["id"].as_str().unwrap().to_string(), t)).collect();
    let mut mc = Count::default();
    let mut lod_pair: HashMap<String, String> = HashMap::new();
    let mut lod_back: HashMap<String, String> = HashMap::new();
    let mut paired: Vec<(u64, String)> = pairing.mat.iter().map(|(a, b)| (*a, b.clone())).collect();
    paired.sort();
    for (ji, key) in &paired {
        let w = &mats_w["materials"][*ji as usize];
        let m = h.model.material(key).unwrap();
        let mut lp = |g: &str, j: &str| -> bool {
            let (gk, gv) = g.split_once(':').unwrap_or((g, ""));
            let (jk, jv) = j.split_once(':').unwrap_or((j, ""));
            if gk != jk {
                return false;
            }
            if gk == "hylod" {
                let a = lod_pair.entry(gv.to_string()).or_insert_with(|| jv.to_string()).clone();
                let b = lod_back.entry(jv.to_string()).or_insert_with(|| gv.to_string()).clone();
                return a == jv && b == gv;
            }
            gv == jv
        };
        let lp_cell = std::cell::RefCell::new(&mut lp);
        mc.add(check_material(&format!("material {key} (JS #{ji})"), m, w, &mut tex, &|g, j| {
            (lp_cell.borrow_mut())(g, j)
        }));
        for (field, t) in
            [(&m.map, "map"), (&m.bump_map, "bumpMap"), (&m.roughness_map, "roughnessMap"), (&m.alpha_map, "alphaMap")]
        {
            if let Some(name) = field {
                let spec = TEXTURES
                    .iter()
                    .find(|s| s.name == name)
                    .unwrap_or_else(|| panic!("texture {name} not in TEXTURES"));
                let jt = tex_w[w[t].as_str().unwrap()];
                assert_eq!(
                    (spec.width as u64, spec.height as u64, spec.srgb),
                    (jt["w"].as_u64().unwrap(), jt["h"].as_u64().unwrap(), jt["srgb"].as_bool().unwrap()),
                    "{key}.{t}: texture size"
                );
                // the model carries the baked texture itself (tests/hueytex.rs proves its bytes)
                let mt = h.model.texture(name).unwrap_or_else(|| panic!("{key}.{t}: texture {name} not in the model"));
                assert_eq!((mt.width, mt.height, mt.srgb), (spec.width, spec.height, spec.srgb), "{key}.{t}: {name}");
            }
        }
    }
    (paired.len(), mc)
}

/// What the program needs to know about the model (printed for the findings): totals, materials by role, textures.
#[test]
fn huey_hifi_totals() {
    let h = build_huey_hifi(&HUEY);
    let objs = h.model.graph.subtree(h.model.root);
    let meshes = h.model.meshes();
    let verts: usize = meshes.iter().map(|(_, p)| p.geometry.vertex_count()).sum();
    let tris: f64 = meshes.iter().map(|(_, p)| ngc_models_air::hueygeo::tri_count(&p.geometry)).sum();
    let mut by_role: std::collections::BTreeMap<String, usize> = Default::default();
    for m in &h.model.materials {
        let k = m.role.clone().unwrap_or_else(|| format!("({:?})", m.kind));
        *by_role.entry(k).or_default() += 1;
    }
    let mut maps: Vec<&str> = h
        .model
        .materials
        .iter()
        .flat_map(|m| [&m.map, &m.bump_map, &m.roughness_map, &m.alpha_map])
        .filter_map(|t| t.as_deref())
        .collect();
    maps.sort();
    maps.dedup();
    let mut patches: Vec<&str> =
        h.model.materials.iter().flat_map(|m| m.patches.iter().map(|p| p.split(':').next().unwrap())).collect();
    patches.sort();
    patches.dedup();
    println!(
        "totals: {} objects ({} crew places), {} meshes, {verts} vertices, {tris} triangles, {} materials",
        objs.len(),
        h.parts.crew.len(),
        meshes.len(),
        h.model.materials.len()
    );
    println!("materials by role: {by_role:?}");
    println!("textures named: {maps:?}; shader patches: {patches:?}");
    println!("stats per LOD band (no crew): {:?}", h.stats);
    assert_eq!(objs.len(), 173);
    // the model carries exactly the baked textures its materials name
    let mut carried: Vec<&str> = h.model.textures.iter().map(|t| t.name.as_str()).collect();
    carried.sort();
    assert_eq!(carried, maps, "baked textures = textures named");
    let bytes: usize = h.model.textures.iter().map(|t| t.data.len()).sum();
    println!("textures carried: {} ({:.1} MB RGBA8)", carried.len(), bytes as f64 / 1048576.0);
}

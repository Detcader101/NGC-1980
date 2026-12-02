//! buildTomcatModel (game/js/units/air/tomcatmodel.js) against tools/golden/models/tomcatmodel.mjs: the whole tree,
//! every mesh's geometry and material, the handles, the LOD registry, tomcatgeo.js's helpers, and the animation.

mod common;

use common::{Count, GeoTally, TexMap, check_geometry_full, check_material, same_patch};
use ngc_core::three::ObjId;
use ngc_golden::{Golden, Tol, Value, f64s, sha256_hex};
use ngc_models_air::tomcatgeo::{self as tg, Glove, TomcatGeo};
use ngc_models_air::tomcatmodel::{Tcat, Tomcat, TomcatLook, build_tomcat_model};
use std::collections::HashMap;

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/tomcatmodel.json"))
}

/// JS material index <-> Rust material key, consistent both ways.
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

fn js_mats(v: &Value) -> Vec<u64> {
    match v {
        Value::Array(a) => a.iter().map(|x| x.as_u64().unwrap()).collect(),
        x => vec![x.as_u64().unwrap()],
    }
}

fn check_objects(label: &str, t: &mut Tomcat, want: &[Value], full: bool, pairing: &mut Pairing, c: &mut Count) {
    let root = t.model.root;
    t.model.graph.update_matrix_world(root, true);
    let objs = t.model.graph.subtree(root);
    assert_eq!(objs.len(), want.len(), "{label}: object count");
    let index: HashMap<ObjId, usize> = objs.iter().enumerate().map(|(i, o)| (*o, i)).collect();
    for (i, (&o, w)) in objs.iter().zip(want).enumerate() {
        let ob = &t.model.graph[o];
        let name = w["name"].as_str().unwrap();
        let l = format!("{label}#{i} {name}");
        assert_eq!(ob.name, name, "{l}: name");
        assert_eq!(ob.visible, w["visible"].as_bool().unwrap(), "{l}: visible");
        for (k, (x, y)) in ob.matrix_world.to_array().iter().zip(f64s(&w["m"])).enumerate() {
            c.num(&format!("{l}.matrixWorld[{k}]"), *x, y, Tol::DEFAULT);
        }
        let is_mesh = t.model.scene.meshes.contains_key(&o);
        let crew = w.get("crew").is_some() || t.crew.iter().any(|p| p.object == o);
        if full {
            let ty = w["type"].as_str().unwrap();
            if crew {
                assert_eq!(ty, "Mesh", "{l}: a crew figure");
                assert!(!is_mesh, "{l}: the crew place is an empty object");
                assert!(w.get("crew").is_some(), "{l}: crew");
            } else {
                assert_eq!(if is_mesh { "Mesh" } else { "Group" }, ty, "{l}: type");
            }
            let parent = ob.parent().map_or(-1, |p| index[&p] as i64);
            assert_eq!(parent, w["parent"].as_i64().unwrap(), "{l}: parent");
            assert_eq!(t.model.scene.no_merge.contains(&o), w["noMerge"].as_bool().unwrap(), "{l}: noMerge");
        }
        if is_mesh {
            let jm = js_mats(&w["mat"]);
            let rm: Vec<String> = t.model.mesh_materials(o).into_iter().map(str::to_string).collect();
            assert_eq!(jm.len(), rm.len(), "{l}: material count");
            for (a, b) in jm.iter().zip(&rm) {
                pairing.pair(&l, *a, b);
            }
        }
    }
}

fn check_materials(t: &Tomcat, pairing: &Pairing, tex: &mut TexMap) -> (usize, Count) {
    let w = &golden().case("materials")["output"]["materials"];
    let mut c = Count::default();
    let mut n = 0;
    let mut keys: Vec<(&u64, &String)> = pairing.mat.iter().collect();
    keys.sort();
    for (js, rs) in keys {
        let m = t.model.material(rs).unwrap_or_else(|| panic!("no material {rs}"));
        c.add(check_material(&format!("material {rs}"), m, &w[*js as usize], tex, &same_patch));
        n += 1;
    }
    (n, c)
}

#[test]
fn tomcat_build_against_the_js() {
    let g = golden();
    let b = &g.case("build")["output"];
    let t0 = std::time::Instant::now();
    let mut t = build_tomcat_model(201);
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    let mut pairing = Pairing::default();
    let mut c = Count::default();
    let objs_w = b["objects"].as_array().unwrap();
    check_objects("build", &mut t, objs_w, true, &mut pairing, &mut c);
    println!("build: {} objects, {:.0} ms; world matrices {}", objs_w.len(), ms, c.share());
    let geos_w = b["geometries"].as_array().unwrap();
    let objs = t.model.graph.subtree(t.model.root);
    let mut tally = GeoTally::default();
    let mut diffs = Vec::new();
    for (i, (&o, w)) in objs.iter().zip(objs_w).enumerate() {
        let Some(part) = t.model.scene.meshes.get(&o) else { continue };
        let gi = w["geo"].as_u64().unwrap() as usize;
        let label = format!("#{i} {}", w["name"].as_str().unwrap());
        if geos_w[gi]["attributes"][0].get("b64").is_some() {
            check_geometry_full(&label, &part.geometry, &geos_w[gi], &mut tally);
        } else {
            tally.geometries += 1;
            let (n, eq) = common::check_geometry(&label, &part.geometry, &geos_w[gi], &mut diffs);
            tally.buffers += n;
            tally.hash_equal += eq;
        }
    }
    for d in &diffs {
        println!("  DIFF {d}");
    }
    println!("{}", tally.summary("geometry"));
    assert!(diffs.is_empty(), "{} buffers differ without a full digest", diffs.len());
    let mut tex = TexMap::default();
    let (np, mc) = check_materials(&t, &pairing, &mut tex);
    println!("materials: {np} paired, {}", mc.share());
    // the canvas textures: sizes, sRGB, anisotropy 4 (paired by the materials' maps)
    for ti in g.case("materials")["output"]["textures"].as_array().unwrap() {
        let id = ti["id"].as_str().unwrap();
        let rs = t.canvases.iter().find(|cv| tex.js_of(&cv.key).as_deref() == Some(id)).expect("texture paired");
        assert_eq!(
            (rs.width as f64, rs.height as f64),
            (ti["w"].as_f64().unwrap(), ti["h"].as_f64().unwrap()),
            "{}",
            rs.key
        );
        assert!(ti["srgb"].as_bool().unwrap());
        assert_eq!(ti["anisotropy"].as_f64().unwrap(), 4.0);
    }
    // handles
    let h = &b["handles"];
    let n = |o: ObjId| t.model.graph[o].name.clone();
    let strs = |v: &Value| v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect::<Vec<_>>();
    for (wp, w) in t.wings.iter().zip(h["wings"].as_array().unwrap()) {
        assert_eq!(n(wp.pv), w["pv"].as_str().unwrap());
        assert_eq!(n(wp.slat), w["slat"].as_str().unwrap());
        assert_eq!(n(wp.flap), w["flap"].as_str().unwrap());
        assert_eq!(wp.spoilers.iter().map(|o| n(*o)).collect::<Vec<_>>(), strs(&w["spoilers"]));
        assert_eq!(wp.s, w["s"].as_f64().unwrap());
    }
    let s = &h["surf"];
    assert_eq!(n(t.surf.rud_l), s["rudL"].as_str().unwrap());
    assert_eq!(n(t.surf.rud_r), s["rudR"].as_str().unwrap());
    assert_eq!(n(t.surf.stab_l), s["stabL"].as_str().unwrap());
    assert_eq!(n(t.surf.stab_r), s["stabR"].as_str().unwrap());
    let mut hc = Count::default();
    for (got, k) in [(t.surf.fin_tip_l, "finTipL"), (t.surf.fin_tip_r, "finTipR")] {
        for (x, y) in got.to_array().iter().zip(f64s(&s[k])) {
            hc.num(k, *x, y, Tol::DEFAULT);
        }
    }
    assert_eq!(n(t.nose), h["nose"].as_str().unwrap());
    for (mg, w) in t.mains.iter().zip(h["mains"].as_array().unwrap()) {
        assert_eq!(n(mg.mg), w["mg"].as_str().unwrap());
        assert_eq!(n(mg.sl), w["sl"].as_str().unwrap());
        assert_eq!(n(mg.door), w["door"].as_str().unwrap());
        for (x, y) in mg.u.to_array().iter().zip(f64s(&w["u"])) {
            hc.num("u", *x, y, Tol::EXACT);
        }
        hc.num("k", mg.k, w["k"].as_f64().unwrap(), Tol::EXACT);
        for (x, y) in mg.q_up.to_array().iter().zip(f64s(&w["qUp"])) {
            hc.num("qUp", *x, y, Tol::DEFAULT);
        }
    }
    assert_eq!(n(t.hook), h["hook"].as_str().unwrap());
    for (e, w) in t.eng.iter().zip(h["eng"].as_array().unwrap()) {
        assert_eq!(n(e.petals), w["petals"].as_str().unwrap());
        assert_eq!(n(e.fl), w["fl"].as_str().unwrap());
        assert_eq!(n(e.outer), w["outer"].as_str().unwrap());
        assert_eq!(n(e.core), w["core"].as_str().unwrap());
        assert_eq!(e.diamonds.iter().map(|o| n(*o)).collect::<Vec<_>>(), strs(&w["diamonds"]));
        assert_eq!(e.base.len() as f64, w["base"].as_f64().unwrap());
        assert_eq!(e.ph, w["ph"].as_f64().unwrap());
    }
    assert_eq!(t.stores.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(), strs(&h["stores"]));
    assert_eq!(n(t.canopy), h["canopy"].as_str().unwrap());
    for ((o, s), w) in t.vanes.iter().zip(h["vanes"].as_array().unwrap()) {
        assert_eq!(n(*o), w[0].as_str().unwrap());
        assert_eq!(*s, w[1].as_f64().unwrap());
    }
    assert_eq!(n(t.lights), h["lights"].as_str().unwrap());
    assert_eq!(t.shell.iter().map(|o| n(*o)).collect::<Vec<_>>(), strs(&h["shell"]));
    assert_eq!(t.lod_levels.iter().map(|o| n(*o)).collect::<Vec<_>>(), strs(&h["lodLevels"]));
    for (got, w) in t.nozzles.iter().zip(h["nozzles"].as_array().unwrap()) {
        for (x, y) in got.to_array().iter().zip(f64s(w)) {
            hc.num("nozzle", *x, y, Tol::EXACT);
        }
    }
    // TCAT
    let tc = &b["tcat"];
    assert_eq!(Tcat::L, tc["L"].as_f64().unwrap());
    assert_eq!(Tcat::EYE.to_vec(), f64s(&tc["EYE"]));
    assert_eq!(Tcat::EYE_RIO.to_vec(), f64s(&tc["EYE_RIO"]));
    assert_eq!(Tcat::PIVOT.to_vec(), f64s(&tc["PIVOT"]));
    assert_eq!(Tcat::HOOK_PIVOT.to_vec(), f64s(&tc["HOOK_PIVOT"]));
    assert_eq!(Tcat::HOOK_LEN, tc["HOOK_LEN"].as_f64().unwrap());
    assert_eq!(Tcat::HOOK_UP, tc["HOOK_UP"].as_f64().unwrap());
    hc.num("HOOK_DOWN", Tcat::hook_down(), tc["HOOK_DOWN"].as_f64().unwrap(), Tol::DEFAULT);
    assert_eq!(Tcat::CANOPY_HINGE.to_vec(), f64s(&tc["CANOPY_HINGE"]));
    assert_eq!(Tcat::CANOPY_OPEN, tc["CANOPY_OPEN"].as_f64().unwrap());
    assert_eq!(Tcat::COCKPIT_OFFSET.to_vec(), f64s(&tc["COCKPIT_OFFSET"]));
    println!("handles, TCAT: {}", hc.share());
    // LOD registry: the levels first, then every detail mesh in traverse order
    // (the JS also registers the two crew figures, crewfig.js meshes the port leaves out)
    let lw: Vec<&Value> = b["lods"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| objs_w[e["root"].as_u64().unwrap() as usize].get("crew").is_none())
        .collect();
    assert_eq!(b["lods"].as_array().unwrap().len() - lw.len(), t.crew.len(), "crew LOD entries");
    assert_eq!(t.lods.len(), lw.len(), "LOD entries");
    let index: HashMap<ObjId, usize> = objs.iter().enumerate().map(|(i, o)| (*o, i)).collect();
    let mut lc = Count::default();
    for (e, w) in t.lods.iter().zip(&lw) {
        assert_eq!(index[&e.root] as u64, w["root"].as_u64().unwrap());
        assert_eq!(if e.detail { "detail" } else { "levels" }, w["kind"].as_str().unwrap());
        lc.num("r", e.r, w["r"].as_f64().unwrap(), Tol::DEFAULT);
        if let Some(cc) = e.c {
            for (x, y) in cc.iter().zip(f64s(&w["c"])) {
                lc.num("c", *x, y, Tol::DEFAULT);
            }
        }
        for (l, wl) in e.levels.iter().zip(w["levels"].as_array().unwrap()) {
            assert_eq!(index[&l.object] as u64, wl["object"].as_u64().unwrap());
            assert_eq!(l.near, wl["near"].as_f64().unwrap());
            assert_eq!(if l.far.is_finite() { l.far } else { -1.0 }, wl["far"].as_f64().unwrap());
        }
    }
    println!("LOD registry: {} entries, {}", lw.len(), lc.share());
    // totals for the findings
    let (mut verts, mut tris) = (0usize, 0usize);
    let mut band = [0usize; 4];
    for (o, p) in t.model.meshes() {
        let nt = p.geometry.index.as_ref().map_or(p.geometry.vertex_count(), |ix| ix.count()) / 3;
        verts += p.geometry.vertex_count();
        tris += nt;
        let lvl = t.lod_levels.iter().position(|l| t.model.graph.subtree(*l).contains(&o)).unwrap_or(3);
        band[lvl] += nt;
    }
    let mut roles: HashMap<String, usize> = HashMap::new();
    for m in &t.model.materials {
        if m.extra.iter().any(|(k, _)| k == "rkRangeOf") {
            continue;
        }
        *roles.entry(m.role.clone().unwrap_or_else(|| format!("{:?}", m.kind))).or_default() += 1;
    }
    let mut roles: Vec<_> = roles.into_iter().collect();
    roles.sort();
    println!(
        "totals: {} objects, {} meshes, {verts} vertices, {tris} triangles (skins near {}, mid {}, far {}, parts {}), \
         {} materials ({} base) by role {roles:?}",
        objs.len(),
        t.model.scene.meshes.len(),
        band[0],
        band[1],
        band[2],
        band[3],
        t.model.materials.len(),
        t.model.materials.iter().filter(|m| !m.extra.iter().any(|(k, _)| k == "rkRangeOf")).count()
    );
}

#[test]
fn tomcatgeo_helpers_against_the_js() {
    let c = golden().case("geo");
    let (i, o) = (&c["input"], &c["output"]);
    let tgeo = TomcatGeo::new();
    let mut k = Count::default();
    for (z, w) in f64s(&i["zs"]).iter().zip(o["fuse"].as_array().unwrap()) {
        let got = [tgeo.fuse_t(*z), tgeo.fuse_b(*z), tgeo.fuse_w(*z), tg::sill(*z), tg::canopy_w(*z)];
        for (x, y) in got.iter().zip(f64s(w)) {
            k.num(&format!("fuse({z})"), *x, y, Tol::EXACT);
        }
    }
    for (z, w) in f64s(&i["zs"]).iter().zip(o["nac"].as_array().unwrap()) {
        let n = tg::nacelle_at(*z);
        for (x, y) in [n.cx, n.a, n.top, n.bot].iter().zip(f64s(w)) {
            k.num("nacelleAt", *x, y, Tol::EXACT);
        }
    }
    for (y, w) in f64s(&i["ys"]).iter().zip(f64s(&o["zLip"])) {
        k.num("zLip", tg::z_lip(*y), w, Tol::EXACT);
    }
    for (x, w) in f64s(&i["xs"]).iter().zip(o["wing"].as_array().unwrap()) {
        let got = [tg::wing_le(*x), tg::wing_te_out(*x), Glove::le(*x), Glove::te(*x), Glove::t(*x)];
        for (a, b) in got.iter().zip(f64s(w)) {
            k.num("wing", *a, b, Tol::DEFAULT);
        }
    }
    let (s, zs) = tgeo.canopy_surface();
    assert_eq!(zs, f64s(&o["canopy"]["zs"]));
    let ph = f64s(&i["ph"]);
    let mut q = 0;
    let at = f64s(&o["canopy"]["at"].as_array().unwrap().iter().flat_map(|v| v.as_array().unwrap().clone()).collect());
    let nor =
        f64s(&o["canopy"]["normal"].as_array().unwrap().iter().flat_map(|v| v.as_array().unwrap().clone()).collect());
    for z in f64s(&i["cz"]) {
        for p in &ph {
            let a = s.at(z, *p);
            let nn = s.normal(z, *p);
            for j in 0..3 {
                k.num("canopy.at", a[j], at[q * 3 + j], Tol::DEFAULT);
                k.num("canopy.normal", nn[j], nor[q * 3 + j], Tol::DEFAULT);
            }
            q += 1;
        }
    }
    for (p, w) in tgeo.canopy_hoop(-6.0, 0.02, 16).iter().zip(o["hoop"].as_array().unwrap()) {
        for (x, y) in p.to_array().iter().zip(f64s(w)) {
            k.num("hoop", *x, y, Tol::DEFAULT);
        }
    }
    println!("tomcatgeo helpers: {}", k.share());
}

fn look(a: &Value) -> TomcatLook {
    let f = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_f64());
    let surf = a.get("surf").unwrap_or(a);
    let pair = |k: &str, d: [f64; 2]| a.get(k).map(|v| f64s(v).try_into().unwrap()).unwrap_or(d);
    let mut l = TomcatLook {
        stab: f(surf, "stab").unwrap_or(0.0),
        ail: f(surf, "ail").unwrap_or(0.0),
        rud: f(surf, "rud").unwrap_or(0.0),
        flap: f(surf, "flap").unwrap_or(0.0),
        lef: f(surf, "lef").unwrap_or(0.0),
        brake: f(surf, "brake").unwrap_or(0.0),
        sweep: f(a, "sweep").unwrap_or(20.0),
        on_ground: a.get("onGround").and_then(|v| v.as_bool()).unwrap_or(false),
        wow: a.get("wow").map(|v| f64s(v).try_into().unwrap()),
        eas: f(a, "eas").unwrap_or(0.0),
        vane: f(a, "vane").unwrap_or(0.0),
        canopy: f(a, "canopy").unwrap_or(0.0),
        gear: f(a, "gear").unwrap_or(1.0),
        steer: f(a, "steer").unwrap_or(0.0),
        launch_bar: a.get("launchBar").and_then(|v| v.as_bool()).unwrap_or(false),
        hook: f(a, "hook").unwrap_or(0.0),
        n: pair("n", [0.0, 0.0]),
        nozzle: pair("nozzle", [0.6, 0.6]),
        ab: pair("ab", [0.0, 0.0]),
        lights: a.get("lights").and_then(|v| v.as_bool()).unwrap_or(true),
        stores: a.get("stores").map(|v| {
            v.as_array()
                .unwrap()
                .iter()
                .map(|s| {
                    let st = match &s["st"] {
                        Value::String(x) => x.clone(),
                        x => format!("{}", x.as_f64().unwrap()),
                    };
                    (s["w"].as_str().unwrap().to_string(), st, s["on"].as_bool().unwrap())
                })
                .collect()
        }),
    };
    if let Some(e) = a.get("eng") {
        for i in 0..2 {
            l.n[i] = e[i]["n"].as_f64().unwrap();
            l.nozzle[i] = e[i]["nozzle"].as_f64().unwrap();
            l.ab[i] = e[i]["ab"].as_f64().unwrap();
        }
    }
    l
}

#[test]
fn tomcat_animation_against_the_js() {
    let g = golden();
    let mut t = build_tomcat_model(201);
    let mut pairing = Pairing::default();
    let mut c = Count::default();
    let mut mc = Count::default();
    // the JS material table's order: by first appearance in the build walk (pairing from the build case)
    check_objects(
        "build",
        &mut t,
        g.case("build")["output"]["objects"].as_array().unwrap(),
        true,
        &mut pairing,
        &mut c,
    );
    let mut c = Count::default();
    let mut k = 0;
    while let Some(case) = g.cases().find(|cs| cs["name"].as_str() == Some(&format!("anim-{k}"))) {
        let inp = &case["input"];
        let a = look(&inp["A"]);
        t.animate(&a, inp["dt"].as_f64().unwrap(), inp["time"].as_f64().unwrap(), inp["inside"].as_bool().unwrap());
        let out = &case["output"];
        check_objects(&format!("anim-{k}"), &mut t, out["objects"].as_array().unwrap(), false, &mut pairing, &mut c);
        for (e, w) in t.eng.iter().zip(out["petals"].as_array().unwrap()) {
            let p = t.model.scene.meshes[&e.petals].geometry.position();
            assert_eq!(sha256_hex(&p.array.le_bytes()), w["sha"].as_str().unwrap(), "anim-{k}: petal ring");
        }
        let mw = out["materials"].as_array().unwrap();
        for (js, rs) in &pairing.mat {
            let m = t.model.material(rs).unwrap();
            let w = &mw[*js as usize];
            let col = f64s(&w["color"]);
            for (x, y) in m.color.to_array().iter().zip(col) {
                mc.num(&format!("anim-{k} {rs}.color"), *x, y, Tol::DEFAULT);
            }
            mc.num(&format!("anim-{k} {rs}.opacity"), m.opacity, w["opacity"].as_f64().unwrap(), Tol::DEFAULT);
        }
        for (x, y) in t.hook_tip().to_array().iter().zip(f64s(&out["hookTip"])) {
            c.num("hookTip", *x, y, Tol::DEFAULT);
        }
        for (side, w) in [-1.0, 1.0].iter().zip(out["wingTip"].as_array().unwrap()) {
            for (x, y) in t.wing_tip_local(*side).to_array().iter().zip(f64s(w)) {
                c.num("wingTip", *x, y, Tol::DEFAULT);
            }
        }
        k += 1;
    }
    assert!(k >= 6, "animation cases");
    println!("animation: {k} states; objects {}; materials {}", c.share(), mc.share());
}

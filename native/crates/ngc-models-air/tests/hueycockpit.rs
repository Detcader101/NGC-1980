//! buildHueyCockpit (game/js/hueycockpit.js, the hi-fi cockpit) against tools/golden/models/hueycockpit.mjs: the whole
//! tree, every mesh's geometry and material, the instanced breakers, the canvas faces, the hit boxes and labels; then
//! a sequence of update / press calls: every object's world matrix and visibility, the lamps' faces, what the
//! instrument canvases were told (needle angles, flags, the caution panel's lit captions), which canvases redrew.

mod common;

use common::{Count, TexMap, check_geometry, check_material, same_patch};
use ngc_core::three::{Euler, ObjId, Vector3};
use ngc_geo::MaterialKind;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_air::hueycockpit::{
    CAPTIONS, Controls, Dial, GaugeKind, HueyCockpit, PanelState, RwrLamps, Switches, build_huey_cockpit, clock_hands,
};
use std::collections::HashMap;
use std::f64::consts::PI;

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/hueycockpit.json"))
}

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

fn mat_x(c: &mut Count, l: &str, got: &[f64; 16], want: &Value) {
    for (k, (g, w)) in got.iter().zip(f64s(want)).enumerate() {
        c.num(&format!("{l}.m[{k}]"), *g, w, Tol::DEFAULT);
    }
}

fn type_of(ck: &HueyCockpit, o: ObjId) -> &'static str {
    let m = &ck.model;
    match m.scene.meshes.get(&o) {
        None => "Group",
        Some(p) => {
            if m.instances.iter().any(|(i, _)| *i == o) {
                "InstancedMesh"
            } else if m.material(&p.material).unwrap().kind == MaterialKind::Line {
                "LineSegments"
            } else {
                "Mesh"
            }
        }
    }
}

struct Build {
    pairing: Pairing,
    tex: TexMap,
}

/// The objects at the build (`full`) or after an update.
fn check_objects(label: &str, ck: &mut HueyCockpit, want: &[Value], full: bool, p: &mut Build, c: &mut Count) {
    let root = ck.model.root;
    ck.model.graph.update_matrix_world(root, true);
    let objs = ck.model.graph.subtree(root);
    assert_eq!(objs.len(), want.len(), "{label}: object count");
    let index: HashMap<ObjId, usize> = objs.iter().enumerate().map(|(i, o)| (*o, i)).collect();
    let figs: HashMap<ObjId, &'static str> = ck.figure_parts.iter().map(|f| (f.obj, f.kind)).collect();
    for (i, (&o, w)) in objs.iter().zip(want).enumerate() {
        let ob = &ck.model.graph[o];
        let l = format!("{label}#{i}");
        assert_eq!(ob.name, w["name"].as_str().unwrap(), "{l}: name");
        assert_eq!(ob.visible, w["visible"].as_bool().unwrap(), "{l}: visible");
        mat_x(c, &l, &ob.matrix_world.elements, &w["m"]);
        let fig = w.get("fig").and_then(Value::as_str);
        assert_eq!(figs.get(&o).copied(), fig, "{l}: figure part");
        if full {
            let par = ob.parent().map_or(-1, |q| index[&q] as i64);
            assert_eq!(par, w["parent"].as_i64().unwrap(), "{l}: parent");
            assert_eq!(ob.matrix_auto_update, w["matrixAutoUpdate"].as_bool().unwrap(), "{l}: matrixAutoUpdate");
            if fig.is_none() {
                assert_eq!(type_of(ck, o), w["type"].as_str().unwrap(), "{l}: type");
                let ro = ck.model.scene.meshes.get(&o).map_or(0.0, |mp| mp.render_order);
                assert_eq!(ro, w["renderOrder"].as_f64().unwrap(), "{l}: renderOrder");
            }
        }
        if let Some(wm) = w.get("mat") {
            if let Some(f) = ck.figure_parts.iter().find(|f| f.obj == o) {
                p.pairing.pair(&l, wm.as_u64().unwrap(), f.material.as_deref().expect("a sleeve's material"));
                continue;
            }
            let keys = ck.model.mesh_materials(o);
            assert_eq!(keys.len(), 1, "{l}: one material");
            p.pairing.pair(&l, wm.as_u64().unwrap(), keys[0]);
        }
        if let Some(wm) = w.get("map") {
            let key = ck.model.mesh_materials(o)[0].to_string();
            let mm = ck.model.material(&key).unwrap().map.clone();
            p.tex.check(&format!("{l}.map"), mm.as_deref(), wm);
        }
    }
}

#[test]
fn huey_cockpit_build_against_the_js() {
    let b = golden().case("build");
    let out = &b["output"];
    let mut ck = build_huey_cockpit();
    let want = out["objects"].as_array().unwrap();
    let mut p = Build { pairing: Pairing::default(), tex: TexMap::default() };
    let mut c = Count::default();
    check_objects("build", &mut ck, want, true, &mut p, &mut c);
    // geometry
    let root = ck.model.root;
    let objs = ck.model.graph.subtree(root);
    let geos = out["geometries"].as_array().unwrap();
    let (mut n, mut eq) = (0, 0);
    let mut diffs = Vec::new();
    let mut meshes = 0;
    for (i, (&o, w)) in objs.iter().zip(want).enumerate() {
        let Some(gi) = w.get("geo") else {
            assert!(!ck.model.scene.meshes.contains_key(&o) || w.get("fig").is_some(), "#{i}: a mesh the JS has not");
            continue;
        };
        meshes += 1;
        let mp = ck.model.scene.meshes.get(&o).unwrap_or_else(|| panic!("#{i}: no mesh"));
        let (a, e) = check_geometry(&format!("#{i}"), &mp.geometry, &geos[gi.as_u64().unwrap() as usize], &mut diffs);
        n += a;
        eq += e;
        if let Some(wi) = w.get("instances") {
            let (_, ms) = ck.model.instances.iter().find(|(q, _)| *q == o).expect("instances");
            assert_eq!(ms.len() as u64, w["count"].as_u64().unwrap(), "#{i}: instance count");
            let flat: Vec<f64> = ms.iter().flat_map(|m| m.elements).collect();
            // instanceMatrix is a Float32Array: the JS values are the matrices rounded to f32
            for (k, (g, wv)) in flat.iter().zip(f64s(wi)).enumerate() {
                c.num(&format!("#{i}.instance[{k}]"), ngc_core::jsmath::fround(*g), wv, Tol::EXACT);
            }
        }
    }
    for d in diffs.iter().take(20) {
        println!("  {d}");
    }
    println!("geometry: {meshes} meshes, {eq} / {n} buffers hash-equal");
    // materials
    let mats = out["materials"].as_array().unwrap();
    let mut mc = Count::default();
    let mut paired: Vec<(u64, String)> = p.pairing.mat.iter().map(|(a, b)| (*a, b.clone())).collect();
    paired.sort();
    for (ji, key) in &paired {
        let w = &mats[*ji as usize];
        let m = ck.model.material(key).unwrap();
        let l = format!("material {key} (JS #{ji})");
        mc.add(check_material(&l, m, w, &mut p.tex, &same_patch));
        p.tex.check(&format!("{l}.emissiveMap"), m.emissive_map.as_deref(), &w["emissiveMap"]);
    }
    assert_eq!(paired.len(), mats.len(), "every JS material paired");
    // the canvases: sizes of every face the materials name
    let tex_w: HashMap<&str, &Value> =
        out["textures"].as_array().unwrap().iter().map(|t| (t["id"].as_str().unwrap(), t)).collect();
    let mut named = 0;
    for m in &ck.model.materials {
        for t in [&m.map, &m.emissive_map].into_iter().flatten() {
            let cv = ck.canvases.iter().find(|cv| &cv.name == t).unwrap_or_else(|| panic!("{t}: not a canvas"));
            // which JS texture: through the pairing (a lamp's lit face is not on a material yet)
            let js = &mats[p.pairing.key[&m.key] as usize];
            let jid = if m.map.as_deref() == Some(t) { js["map"].as_str() } else { js["emissiveMap"].as_str() };
            let jt = tex_w[jid.unwrap()];
            assert_eq!(
                (cv.width as u64, cv.height as u64),
                (jt["w"].as_u64().unwrap(), jt["h"].as_u64().unwrap()),
                "{t}: canvas size"
            );
            assert_eq!(cv.srgb, jt["srgb"].as_bool().unwrap(), "{t}: colour space");
            assert!(jt["canvas"].as_bool().unwrap(), "{t}: a canvas texture");
            named += 1;
        }
    }
    // the hit boxes and labels
    let hits = out["hits"].as_array().unwrap();
    assert_eq!(ck.hits.len(), hits.len(), "hit boxes");
    for (h, w) in ck.hits.iter().zip(hits) {
        assert_eq!(h.id, w["id"].as_str().unwrap());
        assert_eq!(h.label, w["label"].as_str().unwrap());
        assert_eq!(h.size.to_vec(), f64s(&w["size"]), "{}: size", h.id);
    }
    for l in out["labels"].as_array().unwrap() {
        assert_eq!(ck.label_of(l[0].as_str().unwrap()), l[1].as_str().unwrap());
    }
    let caps: Vec<&str> = out["captions"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(caps, CAPTIONS.to_vec(), "heli.js CAPTIONS");
    println!("objects: {}", c.share());
    println!("materials: {} paired, {}", paired.len(), mc.share());
    println!("canvas faces on materials: {named}; canvases: {}", ck.canvases.len());
    c.add(mc);
    assert_eq!(eq, n, "every geometry buffer hash-equal");
}

fn panel_state(v: &Value) -> PanelState {
    let f = |k: &str| v[k].as_f64().unwrap();
    let b = |o: &Value, k: &str| o[k].as_bool().unwrap();
    let sw = &v["sw"];
    let ctl = &v["ctl"];
    PanelState {
        ias: f("ias"),
        alt: f("alt"),
        vsi: f("vsi"),
        pitch: f("pitch"),
        roll: f("roll"),
        hdg: f("hdg"),
        slip: f("slip"),
        turn: f("turn"),
        agl: f("agl"),
        nr: f("nr"),
        n2: f("n2"),
        n1: f("n1"),
        torque: f("torque"),
        egt: f("egt"),
        eng_oil_p: f("engOilP"),
        eng_oil_t: f("engOilT"),
        xmsn_oil_p: f("xmsnOilP"),
        xmsn_oil_t: f("xmsnOilT"),
        fuel_lb: f("fuelLb"),
        volts: f("volts"),
        amps: f("amps"),
        ac: b(v, "ac"),
        throttle: f("throttle"),
        cautions: v["cautions"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect(),
        master_caution: b(v, "masterCaution"),
        rpm_warn: b(v, "rpmWarn"),
        fire: b(v, "fire"),
        hover: v["hover"].as_str().map(str::to_string),
        avionics: f("avionics"),
        rwr: if v["rwr"].is_null() {
            None
        } else {
            Some(RwrLamps {
                locked: b(&v["rwr"], "locked"),
                launch: b(&v["rwr"], "launch"),
                laser: b(&v["rwr"], "laser"),
            })
        },
        cm: None,
        sw: Switches {
            bat: b(sw, "bat"),
            main_gen: b(sw, "gen"),
            inv: b(sw, "inv"),
            engine: b(sw, "engine"),
            gov: sw["gov"].as_str().unwrap().to_string(),
            hyd: b(sw, "hyd"),
            trim: b(sw, "trim"),
            light: b(sw, "light"),
            sas: b(sw, "sas"),
            lowrpm: b(sw, "lowrpm"),
            starter: b(sw, "starter"),
        },
        ctl: Controls {
            cx: ctl["cx"].as_f64().unwrap(),
            cy: ctl["cy"].as_f64().unwrap(),
            pedal: ctl["pedal"].as_f64().unwrap(),
            coll: ctl["coll"].as_f64().unwrap(),
        },
    }
}

/// The canvas rotate() calls a gauge's draw makes, from what the port says it shows.
fn rotations(kind: GaugeKind, d: &Dial) -> Vec<f64> {
    let d2r = PI / 180.0;
    let mut r = Vec::new();
    if d.failed {
        return d.flags.iter().map(|f| f.rot).collect();
    }
    match kind {
        GaugeKind::Adi => r.push(d.card.unwrap()),
        GaugeKind::Rmi => {
            r.push(d.card.unwrap());
            for a in (0..360).step_by(30) {
                r.push(a as f64 * d2r); // the card's numbers, each turned to its bearing
            }
        }
        _ => {}
    }
    r.extend(d.needles.iter().map(|a| a * d2r));
    r.extend(d.flags.iter().map(|f| f.rot));
    r
}

#[test]
fn huey_cockpit_update_against_the_js() {
    let mut ck = build_huey_cockpit();
    let mut p = Build { pairing: Pairing::default(), tex: TexMap::default() };
    let mut c = Count::default();
    // the build's pairing of materials and canvases first
    check_objects(
        "build",
        &mut ck,
        golden().case("build")["output"]["objects"].as_array().unwrap(),
        true,
        &mut p,
        &mut c,
    );
    {
        let mats = golden().case("build")["output"]["materials"].as_array().unwrap();
        for (ji, key) in p.pairing.mat.iter() {
            let m = ck.model.material(key).unwrap();
            p.tex.check("map", m.map.as_deref(), &mats[*ji as usize]["map"]);
        }
    }
    let (mut gauges_checked, mut rot_values, mut caution_draws, mut redraws, mut pitch_checks) = (0, 0, 0, 0, 0);
    let mut k = 0;
    while let Some(case) = golden().cases().find(|cs| cs["name"] == format!("step-{k}")) {
        let inp = &case["input"];
        let out = &case["output"];
        let l = format!("step-{k}");
        let s = panel_state(&inp["S"]);
        if let Some(id) = inp["press"].as_str() {
            let id: &'static str = Box::leak(id.to_string().into_boxed_str());
            ck.press(id);
        }
        let root = ck.model.root;
        let f = if inp["frame"].is_null() { vec![0.0; 6] } else { f64s(&inp["frame"]) };
        ck.model.graph[root].position = Vector3::new(f[0], f[1], f[2]);
        ck.model.graph[root].set_rotation(Euler::xyz(f[3], f[4], f[5]));
        let now = inp["now"].as_f64().unwrap();
        ck.update(inp["dt"].as_f64().unwrap(), &s, now);
        check_objects(&l, &mut ck, out["objects"].as_array().unwrap(), false, &mut p, &mut c);
        // the canvases drawn this update
        let draws: Vec<(&str, Vec<&Value>)> = out["draws"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| (d[0].as_str().unwrap(), d[1].as_array().unwrap().iter().collect()))
            .collect();
        let mut drawn: Vec<String> = Vec::new();
        for (jid, log) in &draws {
            // the canvas by name: through the texture pairing
            let name = ck
                .canvases
                .iter()
                .map(|cv| cv.name.clone())
                .find(|n| p.tex.js_of(n).as_deref() == Some(*jid))
                .unwrap_or_else(|| panic!("{l}: JS canvas {jid} not paired"));
            drawn.push(name.clone());
            let nums: Vec<f64> = log.iter().filter_map(|v| v.as_f64()).collect();
            if let Some(gi) = ck.gauges.iter().position(|g| g.canvas == name) {
                let kind = ck.gauges[gi].kind;
                let mut dial = ck.dial(gi, &s, now);
                if kind == GaugeKind::Clk {
                    dial.needles = clock_hands(10.0, 8.0, 30.0).to_vec(); // the exporter's wall clock: 10:08:30
                }
                let want = rotations(kind, &dial);
                assert_eq!(want.len(), nums.len(), "{l} {name}: rotate calls {want:?} vs JS {nums:?}");
                for (j, (g, w)) in want.iter().zip(&nums).enumerate() {
                    c.num(&format!("{l} {name} rotate[{j}]"), *g, *w, Tol::DEFAULT);
                }
                gauges_checked += 1;
                rot_values += nums.len();
                // the attitude ball's pitch offset (the sky's fillRect: y = -2 W + off) and the slip ball (the first arc)
                let d = ck.dial(gi, &s, now);
                let calls: Vec<(&str, Vec<f64>)> =
                    log.iter().filter(|v| v.is_object()).map(|v| (v["f"].as_str().unwrap(), f64s(&v["a"]))).collect();
                let w = ck.gauges[gi].size as f64;
                let r = w / 2.0;
                if kind == GaugeKind::Adi {
                    let ppd = r * 0.024;
                    let off = d.pitch_deg * ppd;
                    let fr = calls.iter().find(|c| c.0 == "fillRect").expect("the sky");
                    c.num(&format!("{l} {name} sky"), -2.0 * w + off, fr.1[1], Tol::EXACT);
                    pitch_checks += 1;
                }
                if kind == GaugeKind::Ts && !d.failed {
                    let ba = d.ball.unwrap();
                    let arc = calls.iter().find(|c| c.0 == "arc").expect("the slip ball");
                    let (bx, by) = (
                        r + ngc_core::jsmath::sin(ba * (PI / 180.0)) * (r * 0.62),
                        r - ngc_core::jsmath::cos(ba * (PI / 180.0)) * (r * 0.62),
                    );
                    c.num(&format!("{l} {name} ball.x"), bx, arc.1[0], Tol::DEFAULT);
                    c.num(&format!("{l} {name} ball.y"), by, arc.1[1], Tol::DEFAULT);
                    pitch_checks += 1;
                }
            } else if name == "hueycockpit.caution" {
                let fills: Vec<&str> = log.iter().filter_map(|v| v.as_str()).collect();
                let mut key: i64 = 0;
                let mut i = 0;
                for fs in fills {
                    match fs {
                        "#f0a418" => {
                            key |= 1 << i;
                            i += 1;
                        }
                        "#1c1a16" => i += 1,
                        _ => {}
                    }
                }
                assert_eq!(i, CAPTIONS.len(), "{l}: 20 caption boxes drawn");
                assert_eq!(ck.caution_key, key, "{l}: lit captions");
                caution_draws += 1;
            }
        }
        let mut got = ck.redraws.clone();
        got.sort();
        drawn.sort();
        assert_eq!(got, drawn, "{l}: the canvases redrawn");
        redraws += drawn.len();
        // the sight, updated with the cockpit's world frame
        let u = &ck.sight.uniforms;
        for (j, (g, w)) in u.to_local.elements.iter().zip(f64s(&out["sight"]["toLocal"])).enumerate() {
            c.num(&format!("{l} sight.toLocal[{j}]"), *g, w, Tol::DEFAULT);
        }
        c.num(&format!("{l} sight.lamp"), u.lamp, out["sight"]["lamp"].as_f64().unwrap(), Tol::EXACT);
        for lb in out["labels"].as_array().unwrap() {
            assert_eq!(ck.label_of(lb[0].as_str().unwrap()), lb[1].as_str().unwrap(), "{l}: label");
        }
        k += 1;
    }
    assert!(k >= 10, "steps");
    println!(
        "{k} steps: objects {}; {gauges_checked} gauge draws ({rot_values} rotate values, {pitch_checks} attitude / \
         slip balls), {caution_draws} caution panel draws, {redraws} canvas redraws",
        c.share()
    );
}

#[test]
fn huey_cockpit_totals() {
    let ck = build_huey_cockpit();
    let objs = ck.model.graph.subtree(ck.model.root);
    let meshes = ck.model.meshes();
    let verts: usize = meshes.iter().map(|(_, p)| p.geometry.vertex_count()).sum();
    let tris: f64 = meshes.iter().map(|(_, p)| ngc_models_air::hueygeo::tri_count(&p.geometry)).sum();
    let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
    for m in &ck.model.materials {
        *kinds.entry(format!("{:?}", m.kind)).or_default() += 1;
    }
    let inst: usize = ck.model.instances.iter().map(|(_, v)| v.len()).sum();
    println!(
        "totals: {} objects, {} meshes ({} instanced x {inst}), {verts} vertices, {tris} triangles, {} materials \
         {kinds:?}, {} canvases, {} gauges, {} hit boxes, {} lamps, {} figure parts",
        objs.len(),
        meshes.len(),
        ck.model.instances.len(),
        ck.model.materials.len(),
        ck.canvases.len(),
        ck.gauges.len(),
        ck.hits.len(),
        ck.lamps.len(),
        ck.figure_parts.len()
    );
    assert_eq!(objs.len(), 489);
    assert_eq!(ck.gauges.len(), 28);
}

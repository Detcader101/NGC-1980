//! main.js's host code for RENDERKIT nature (`ngc_world::naturehost`) against the JS, on main.js's own ground:
//! native/golden/world/naturehost-*.json (tools/golden/world/naturehost-*.mjs, which lift main.js's lines and check
//! every terrainH they ask against sim/zone.js). The code under test is ngc-world's; the test lives here because the
//! ground (terrainH with the landing hards) is `SimZone`'s, and ngc-world must not depend on the war.
//! `cargo test -p ngc-war --test naturehost -- --nocapture`.

use std::cell::RefCell;
use std::rc::Rc;

use ngc_golden::{Golden, Tol, compare, f32_le_bytes, f64s, pairs, sha256_hex, triples};
use ngc_war::SimZone;
use ngc_war::landinghard::on_hard;
use ngc_world::damage::Damage;
use ngc_world::naturehost::{
    ClutterSample, KeepBase, KeepPad, NatureGround, NatureHost, OutcropSample, StructDisc, Structs, ZoneKeep,
    zone_tree_source, zone_trees,
};
use ngc_world::net::Net;
use ngc_world::solid::{SPart, Solid};
use serde_json::Value;

/// The program's host: main.js's ground (SimZone on the exact ground) and the world solid.
struct Host {
    z: SimZone,
    solid: Option<Solid>,
    dmg: Damage,
}

impl NatureGround for Host {
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        self.z.terrain_h(x, z)
    }
    fn cleared_at(&mut self, x: f64, z: f64) -> bool {
        self.z.net.cleared_at(x, z)
    }
    fn clearing_at(&mut self, x: f64, z: f64) -> bool {
        self.z.net.clearing_at(x, z).is_some()
    }
    fn on_hard(&mut self, x: f64, z: f64, m: f64) -> bool {
        on_hard(&self.z.hards, x, z, m).is_some()
    }
    fn solid_near(&mut self, x: f64, z: f64, r: f64) -> Vec<SPart> {
        let s = self.solid.as_mut().expect("the world solid");
        s.near(&mut self.z.net, &self.dmg, &mut |n, x, z| n.island_h(x, z), x, z, r)
    }
}

fn keep_of(z: &SimZone) -> ZoneKeep {
    ZoneKeep {
        pads: z
            .pads
            .iter()
            .map(|p| KeepPad { x: p.x, z: p.z, r: p.r, cave: ngc_world::ISLANDS[p.isl].cave() })
            .collect(),
        bases: z.bases.iter().map(|b| KeepBase { x: b.x, z: b.z }).collect(),
    }
}

fn host() -> Host {
    Host { z: SimZone::new(), solid: None, dmg: Damage::new() }
}

/// Goal 1: the zone's trees, their species and the forest source, equal to the JS's.
#[test]
fn zone_trees_match() {
    let g = Golden::load("world/naturehost-trees.json");
    let mut h = host();
    let keep = keep_of(&h.z);
    // the ground main.js built (the same as SimZone's)
    let ground = &g.case("ground")["output"];
    let bases = ground["bases"].as_array().unwrap();
    assert_eq!(bases.len(), keep.bases.len());
    for (b, w) in keep.bases.iter().zip(bases) {
        assert_eq!([b.x, b.z], [w[0].as_f64().unwrap(), w[1].as_f64().unwrap()]);
    }
    let pads = ground["pads"].as_array().unwrap();
    assert_eq!(pads.len(), keep.pads.len());
    for (p, w) in keep.pads.iter().zip(pads) {
        assert_eq!([p.x, p.z, p.r], [w[0].as_f64().unwrap(), w[1].as_f64().unwrap(), w[5].as_f64().unwrap()]);
        assert_eq!(p.cave, w[6].as_i64().unwrap() == 1);
    }
    assert_eq!(h.z.hards.len(), ground["hards"].as_array().unwrap().len());

    let t0 = std::time::Instant::now();
    let trees = zone_trees(&mut h, &keep);
    let dt = t0.elapsed().as_secs_f64();
    let c = &g.case("trees")["output"];
    println!("zone_trees: {} trees in {:.3} s", trees.len(), dt);
    assert_eq!(trees.len() as u64, c["n"].as_u64().unwrap(), "tree count");
    let col = |f: fn(&ngc_world::naturehost::ZoneTree) -> f64| trees.iter().map(f).collect::<Vec<_>>();
    compare("trees.x", &col(|t| t.x), &f64s(&c["x"]), Tol::EXACT).assert_ok();
    compare("trees.z", &col(|t| t.z), &f64s(&c["z"]), Tol::EXACT).assert_ok();
    compare("trees.k", &col(|t| t.k), &f64s(&c["k"]), Tol::EXACT).assert_ok();
    compare("trees.r", &col(|t| t.r), &f64s(&c["r"]), Tol::EXACT).assert_ok();
    compare("trees.y", &col(|t| t.y), &f64s(&c["y"]), Tol::DEFAULT).assert_ok();

    let t0 = std::time::Instant::now();
    let (d, kinds) = zone_tree_source(&trees);
    println!("zone_tree_source: {:.4} s", t0.elapsed().as_secs_f64());
    let s = &g.case("source")["output"];
    let want: Vec<u8> = s["kinds"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u8).collect();
    assert_eq!(kinds, want, "species");
    assert_eq!(sha256_hex(&kinds), s["kinds_sha256"].as_str().unwrap());
    assert_eq!(
        sha256_hex(&f32_le_bytes(&d)),
        s["d_sha256"].as_str().unwrap(),
        "forest.add('zone') d (Float32Array bytes)"
    );
    let count: Vec<u64> = (0..4).map(|k| kinds.iter().filter(|&&v| v == k).count() as u64).collect();
    println!("species fir / pine / broad / scrub: {count:?}");
}

/// main.js's host built in the game's order (as tools/golden/world/gen/mainhost.mjs `hostSetup`): the ground, the
/// zone trees, life.js's zone (`zoneItems(terrainH)`), the world solid (`createWorldSolid({ hf: islandH, zoneHf:
/// terrainH, zone })`).
fn game_host() -> (Host, NatureHost, Vec<ngc_world::naturehost::ZoneTree>) {
    let t0 = std::time::Instant::now();
    let mut h = host();
    let keep = keep_of(&h.z);
    let trees = zone_trees(&mut h, &keep);
    // main.js terrainH on a Net handed in (the solid and zoneItems call it with the lived-in world they generate on):
    // a second SimZone whose own network is swapped for the one handed in for each call
    let shell = Rc::new(RefCell::new(SimZone::new()));
    let terrain = |shell: &Rc<RefCell<SimZone>>, net: &mut Net, x: f64, z: f64| {
        let mut s = shell.borrow_mut();
        std::mem::swap(&mut s.net, net);
        let v = s.exact(x, z);
        std::mem::swap(&mut s.net, net);
        v
    };
    let pieces = {
        let sh = shell.clone();
        h.z.net.zone_items(&move |n: &mut Net, x, z| terrain(&sh, n, x, z))
    };
    let sh = shell.clone();
    h.solid = Some(Solid::new(Some(pieces), Some(Box::new(move |n: &mut Net, x, z| terrain(&sh, n, x, z)))));
    println!("game host (SimZone, trees, zoneItems, the solid): {:.2} s", t0.elapsed().as_secs_f64());
    (h, NatureHost::new(keep), trees)
}

fn structs_of(v: &Value) -> Vec<Vec<StructDisc>> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|a| {
            a.as_array()
                .unwrap()
                .iter()
                .map(|s| StructDisc { x: s[0].as_f64().unwrap(), z: s[1].as_f64().unwrap(), r: s[2].as_f64() })
                .collect()
        })
        .collect()
}

fn bits(v: &Value) -> Vec<u8> {
    v.as_array().unwrap().iter().map(|b| b.as_u64().unwrap() as u8).collect()
}

/// Goals 2 and 3: open(x, z, 0), open(x, z, 2), openGround(x, z) on a lattice and either side of every keep-out,
/// then buildShrubs, in the exporter's order on one host.
#[test]
fn open_ground_and_shrubs_match() {
    let g = Golden::load("world/naturehost-open.json");
    let (mut h, mut nh, trees) = game_host();
    assert_eq!(trees.len() as u64, g.doc["trees"].as_u64().unwrap());
    let structs = structs_of(&g.doc["structs"]);
    let st: Structs = Some(&structs);
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        if !name.starts_with("open/") {
            continue;
        }
        let xz = pairs(&c["input"]["xz"]);
        let (mut o0, mut o2, mut og) = (Vec::new(), Vec::new(), Vec::new());
        let t0 = std::time::Instant::now();
        for &[x, z] in &xz {
            o0.push(nh.open(&mut h, x, z, 0.0, st) as u8);
            o2.push(nh.open(&mut h, x, z, 2.0, st) as u8);
            og.push(nh.open_ground(&mut h, x, z, st) as u8);
        }
        let dt = t0.elapsed().as_secs_f64();
        let o = &c["output"];
        for (what, got, want) in
            [("open0", &o0, bits(&o["open0"])), ("open2", &o2, bits(&o["open2"])), ("ground", &og, bits(&o["ground"]))]
        {
            let bad: Vec<usize> = (0..got.len()).filter(|&i| got[i] != want[i]).collect();
            assert!(
                bad.is_empty(),
                "{name} {what}: {} of {} differ, first at {:?}",
                bad.len(),
                got.len(),
                bad.iter().take(5).map(|&i| (xz[i], got[i], want[i])).collect::<Vec<_>>()
            );
        }
        let sum = |a: &[u8]| a.iter().map(|&v| v as usize).sum::<usize>();
        println!(
            "{name}: {} points equal (open0 {} / open2 {} / ground {} open), {:.1} us a point",
            xz.len(),
            sum(&o0),
            sum(&o2),
            sum(&og),
            dt * 1e6 / xz.len() as f64
        );
    }
    let t0 = std::time::Instant::now();
    let (d, kinds) = nh.build_shrubs(&mut h, st);
    println!("build_shrubs: {} bushes in {:.3} s", kinds.len(), t0.elapsed().as_secs_f64());
    let s = &g.case("shrubs")["output"];
    assert_eq!(kinds.len() as u64, s["n"].as_u64().unwrap());
    assert!(kinds.iter().all(|&k| k == ngc_world::forest::SCRUB));
    let got: Vec<f64> = d.iter().map(|&v| v as f64).collect();
    compare("shrubs.d (f32)", &got, &f64s(&s["d"]), Tol::EXACT).assert_ok();
    assert_eq!(sha256_hex(&f32_le_bytes(&d)), s["d_sha256"].as_str().unwrap());
}

/// Goal 4: the clutter's and the outcrops' sample over point sets (the zone, the near grid's triangles, the sites, the
/// shafts, the air base, the zone's edge, the wild lands far enough to clear the 4 m cache), in the exporter's order;
/// lat4's size after every set.
#[test]
fn clutter_and_outcrop_samples_match() {
    let g = Golden::load("world/naturehost-sample.json");
    let (mut h, mut nh, _) = game_host();
    let structs = structs_of(&g.doc["structs"]);
    let st: Structs = Some(&structs);
    // the host's tables
    let data = &g.doc["data"];
    let rc: Vec<[f64; 3]> = triples(&data["rockC"]);
    assert_eq!(nh.clutter_rock, rc, "clutter rockC");
    compare("outcrops rockC", &nh.oc_rock.concat(), &triples(&data["ocRockC"]).concat(), Tol::EXACT).assert_ok();
    assert_eq!(nh.oc_strata.iter().map(|&b| b as u8).collect::<Vec<_>>(), bits(&data["strata"]));
    compare("padKit", &nh.pad_kit.concat(), &triples(&data["padKit"]).concat(), Tol::DEFAULT).assert_ok();

    let cases: Vec<&Value> = g.cases().collect();
    let (mut ny, mut nyx, mut no, mut nox) = (0usize, 0usize, 0usize, 0usize);
    for pair in cases.chunks(2) {
        let (cc, oc) = (pair[0], pair[1]);
        let name = cc["name"].as_str().unwrap();
        let xz = pairs(&cc["input"]["xz"]);
        // the clutter
        let t0 = std::time::Instant::now();
        let got: Vec<Option<ClutterSample>> = xz.iter().map(|&[x, z]| nh.clutter_sample(&mut h, x, z, st)).collect();
        let dt = t0.elapsed().as_secs_f64();
        let o = &cc["output"];
        let hit = bits(&o["hit"]);
        let gh: Vec<u8> = got.iter().map(|q| q.is_some() as u8).collect();
        let bad: Vec<usize> = (0..hit.len()).filter(|&i| hit[i] != gh[i]).collect();
        assert!(
            bad.is_empty(),
            "{name}: {} of {} hits differ, first {:?}",
            bad.len(),
            hit.len(),
            bad.iter().take(5).map(|&i| xz[i]).collect::<Vec<_>>()
        );
        let qs: Vec<ClutterSample> = got.into_iter().flatten().collect();
        let st_y =
            compare(&format!("{name} y"), &qs.iter().map(|q| q.y).collect::<Vec<_>>(), &f64s(&o["y"]), Tol::DEFAULT);
        st_y.assert_ok();
        ny += st_y.n;
        nyx += st_y.exact;
        let s: Vec<i64> = o["s"].as_array().unwrap().iter().map(|v| v.as_i64().unwrap()).collect();
        assert_eq!(qs.iter().map(|q| q.s as i64).collect::<Vec<_>>(), s, "{name} s");
        let rock: Vec<[f64; 3]> = triples(&o["rock"]);
        assert_eq!(qs.iter().map(|q| q.rock.unwrap_or([-1.0; 3])).collect::<Vec<_>>(), rock, "{name} rock");
        assert_eq!(nh.lat4_len() as u64, o["lat4"].as_u64().unwrap(), "{name}: lat4.size");
        println!(
            "{name}: {} points, {} hits, lat4 {}, {:.1} us a point",
            xz.len(),
            qs.len(),
            nh.lat4_len(),
            dt * 1e6 / xz.len() as f64
        );
        // the outcrops
        let t0 = std::time::Instant::now();
        let got: Vec<Option<OutcropSample>> = xz.iter().map(|&[x, z]| nh.outcrop_sample(&mut h, x, z, st)).collect();
        let dt = t0.elapsed().as_secs_f64();
        let o = &oc["output"];
        let hit = bits(&o["hit"]);
        let gh: Vec<u8> = got.iter().map(|q| q.is_some() as u8).collect();
        let bad: Vec<usize> = (0..hit.len()).filter(|&i| hit[i] != gh[i]).collect();
        let oname = oc["name"].as_str().unwrap();
        assert!(
            bad.is_empty(),
            "{oname}: {} of {} hits differ, first {:?}",
            bad.len(),
            hit.len(),
            bad.iter().take(5).map(|&i| xz[i]).collect::<Vec<_>>()
        );
        let v: Vec<f64> = got
            .into_iter()
            .flatten()
            .flat_map(|q| [q.y, q.sl, q.nx, q.nz, q.rock, q.layer, q.tint[0], q.tint[1], q.tint[2]])
            .collect();
        let want: Vec<f64> = o["v"].as_array().unwrap().iter().flat_map(f64s).collect();
        let s = compare(&format!("{oname} values"), &v, &want, Tol::DEFAULT);
        s.assert_ok();
        no += s.n;
        nox += s.exact;
        println!("{oname}: {} hits, {:.1} us a point", v.len() / 9, dt * 1e6 / xz.len() as f64);
    }
    println!("clutter y: {nyx} of {ny} bit-identical; outcrops: {nox} of {no} values bit-identical");
}

/// What the program pays, in its order: at start (the ground, the zone trees, the forest source, life.js's zone and
/// the world solid, the host), on the first frame with a war (buildShrubs), then the clutter's and the outcrops' sample
/// for a whole refill round the home base (the high tier: the clutter's 105 m ring of 8 m cells, 34 candidates a cell;
/// the outcrops' 460 m ring of 16 m cells, 3 a cell), cold (first visit: the network and the solid's chunks generate)
/// and warm (again: what a refill costs once the ground is known).
#[test]
fn host_timings() {
    use std::time::Instant;
    let g = Golden::load("world/naturehost-open.json");
    let structs = structs_of(&g.doc["structs"]);
    let st: Structs = Some(&structs);
    let t = Instant::now();
    let mut h = host();
    println!("SimZone::new (BASES, PADS, HARDS): {:.3} s", t.elapsed().as_secs_f64());
    let keep = keep_of(&h.z);
    let t = Instant::now();
    let trees = zone_trees(&mut h, &keep);
    println!("zone_trees: {} in {:.3} s", trees.len(), t.elapsed().as_secs_f64());
    let t = Instant::now();
    let (_d, _k) = zone_tree_source(&trees);
    println!("zone_tree_source: {:.4} s", t.elapsed().as_secs_f64());
    let t = Instant::now();
    let shell = Rc::new(RefCell::new(SimZone::new()));
    let terrain = |shell: &Rc<RefCell<SimZone>>, net: &mut Net, x: f64, z: f64| {
        let mut s = shell.borrow_mut();
        std::mem::swap(&mut s.net, net);
        let v = s.exact(x, z);
        std::mem::swap(&mut s.net, net);
        v
    };
    let sh = shell.clone();
    let pieces = h.z.net.zone_items(&move |n: &mut Net, x, z| terrain(&sh, n, x, z));
    let sh = shell.clone();
    h.solid = Some(Solid::new(Some(pieces), Some(Box::new(move |n: &mut Net, x, z| terrain(&sh, n, x, z)))));
    println!(
        "zoneItems + Solid::new (+ a second SimZone for the solid's terrainH): {:.3} s",
        t.elapsed().as_secs_f64()
    );
    let t = Instant::now();
    let mut nh = NatureHost::new(keep);
    println!("NatureHost::new: {:.5} s", t.elapsed().as_secs_f64());
    let t = Instant::now();
    let (d, _) = nh.build_shrubs(&mut h, st);
    println!(
        "build_shrubs (first frame, 360,000 tries at most): {} bushes in {:.3} s",
        d.len() / 4,
        t.elapsed().as_secs_f64()
    );

    let home = ngc_world::ISLANDS.iter().find(|i| i.owner == 1 && i.cave()).unwrap();
    let (ex, ez) = (home.x + 60.0, home.z - 40.0);
    let clutter_ring = |nh: &mut NatureHost, h: &mut Host| {
        let (mut n, mut hits) = (0, 0);
        let c = 8.0;
        let r = ((105.0 + c) / c) as i64 + 1;
        let (ci, cj) = ((ex / c).floor() as i64, (ez / c).floor() as i64);
        for j in cj - r..=cj + r {
            for i in ci - r..=ci + r {
                let (x0, z0) = (i as f64 * c, j as f64 * c);
                if ((x0 - ex).powi(2) + (z0 - ez).powi(2)).sqrt() > 113.0 {
                    continue;
                }
                for k in 0..34 {
                    let f = k as f64;
                    let (x, z) = (x0 + (f * 0.618).fract() * c, z0 + (f * 0.382 + 0.1).fract() * c);
                    n += 1;
                    hits += nh.clutter_sample(h, x, z, st).is_some() as usize;
                }
            }
        }
        (n, hits)
    };
    for pass in ["cold", "warm"] {
        let t = Instant::now();
        let (n, hits) = clutter_ring(&mut nh, &mut h);
        let dt = t.elapsed().as_secs_f64();
        println!(
            "clutter refill ({pass}): {n} samples ({hits} hits) in {:.1} ms, {:.2} us a sample",
            dt * 1e3,
            dt * 1e6 / n as f64
        );
    }
    let outcrop_ring = |nh: &mut NatureHost, h: &mut Host| {
        let (mut n, mut hits) = (0, 0);
        let c = 16.0;
        let r = ((460.0 + c) / c) as i64 + 1;
        let (ci, cj) = ((ex / c).floor() as i64, (ez / c).floor() as i64);
        for j in cj - r..=cj + r {
            for i in ci - r..=ci + r {
                let (x0, z0) = (i as f64 * c, j as f64 * c);
                if ((x0 - ex).powi(2) + (z0 - ez).powi(2)).sqrt() > 476.0 {
                    continue;
                }
                for k in 0..3 {
                    let f = k as f64;
                    n += 1;
                    hits += nh.outcrop_sample(h, x0 + (0.3 + f * 0.25) * c, z0 + (0.7 - f * 0.2) * c, st).is_some()
                        as usize;
                }
            }
        }
        (n, hits)
    };
    for pass in ["cold", "warm"] {
        let t = Instant::now();
        let (n, hits) = outcrop_ring(&mut nh, &mut h);
        let dt = t.elapsed().as_secs_f64();
        println!(
            "outcrop refill ({pass}): {n} samples ({hits} hits) in {:.1} ms, {:.2} us a sample",
            dt * 1e3,
            dt * 1e6 / n as f64
        );
    }
}

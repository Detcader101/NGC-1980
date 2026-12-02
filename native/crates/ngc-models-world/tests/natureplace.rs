//! renderkit/nature.js placement against the JS (native/golden/models/nature-place.json, exporter
//! tools/golden/models/nature-place.mjs): the forest's script (sources added, felled, removed, re-added; the eye moved,
//! turned, zoomed; the tier changed) and the clutter's (the eye walked across cells, climbed, turned; the host's
//! sample() answered from the tape), every set's instances hash-equal after every update.

mod common;

use ngc_core::rng::Mulberry32;
use ngc_golden::{Golden, Tol, Value, f32_le_bytes, sha256_hex};
use ngc_models_world::nature::{NatureShared, cl};
use ngc_models_world::natureplace::{Clutter, Eye, Forest, InstSet, LEVELS, Sample, TYPES};

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn v3(v: &Value) -> [f64; 3] {
    [f(&v[0]), f(&v[1]), f(&v[2])]
}
fn eye(v: &Value) -> Eye {
    Eye {
        position: v3(&v["p"]),
        dir: if v["d"].is_null() { None } else { Some(v3(&v["d"])) },
        tan_d: f(&v["tanD"]),
        far: f(&v["far"]),
    }
}
fn hash(a: &[f32]) -> String {
    sha256_hex(&f32_le_bytes(a))
}
/// Float32 values against the JS's at Tol::F32: (values, bit-identical), failures noted.
fn f32_cmp(label: &str, got: &[f32], want: &[f32], tally: &mut (usize, usize), fails: &mut Vec<String>) {
    if got.len() != want.len() {
        fails.push(format!("{label}: {} values, want {}", got.len(), want.len()));
        return;
    }
    for (k, (g, w)) in got.iter().zip(want).enumerate() {
        tally.0 += 1;
        if g.to_bits() == w.to_bits() {
            tally.1 += 1;
        } else if !Tol::F32.ok(*g as f64, *w as f64) {
            fails.push(format!("{label}[{k}]: {g} vs {w}"));
        }
    }
}

fn set_diff(label: &str, s: &InstSet, w: &Value, fails: &mut Vec<String>) {
    if s.n as u64 != w["n"].as_u64().unwrap() {
        fails.push(format!("{label}: {} instances, want {}", s.n, w["n"]));
        return;
    }
    if s.visible != w["visible"].as_bool().unwrap() {
        fails.push(format!("{label}: visible {}", s.visible));
    }
    for (k, a) in [("P", &s.p), ("R", &s.r), ("C", &s.c)] {
        if k == "R" && w.get("Rb64").is_some() {
            continue;
        }
        if hash(a) != w[k].as_str().unwrap() {
            fails.push(format!("{label}: a{k} differs"));
        }
    }
}

/// lib.mjs `sampler(seed)`: `range(lo, hi)` = lo + r() * (hi - lo).
struct Dice(Mulberry32);
impl Dice {
    fn r(&mut self) -> f64 {
        self.0.next_f64()
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.r() * (hi - lo)
    }
}

/// The exporter's `makeTrees(r, n, x, z, y, s, kinds)`: per tree x z y s (Float32) and a species.
fn make_trees(r: &mut Dice, spec: &Value) -> (Vec<f32>, Vec<u8>) {
    let n = spec["n"].as_u64().unwrap() as usize;
    let rg = |k: &str| (f(&spec[k][0]), f(&spec[k][1]));
    let (x, z, y, s) = (rg("x"), rg("z"), rg("y"), rg("s"));
    let kinds: Vec<u8> = spec["kinds"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u8).collect();
    make_trees_raw(r, n, x, z, y, s, &kinds)
}

fn make_trees_raw(
    r: &mut Dice,
    n: usize,
    x: (f64, f64),
    z: (f64, f64),
    y: (f64, f64),
    s: (f64, f64),
    kinds: &[u8],
) -> (Vec<f32>, Vec<u8>) {
    let mut d = vec![0f32; n * 4];
    let mut k = vec![0u8; n];
    for i in 0..n {
        d[i * 4] = r.range(x.0, x.1) as f32;
        d[i * 4 + 2] = r.range(z.0, z.1) as f32;
        d[i * 4 + 1] = r.range(y.0, y.1) as f32;
        d[i * 4 + 3] = r.range(s.0, s.1) as f32;
        k[i] = kinds[(r.r() * kinds.len() as f64).floor() as usize];
    }
    (d, k)
}

#[test]
fn the_forest_script_matches_the_js() {
    let gold = Golden::load("models/nature-place.json");
    let case = gold.case("forest");
    let mut shared = NatureShared::new(case["input"]["tier"].as_str().unwrap());
    let mut forest = Forest::new(Forest::game_tris());
    let mut dice = Dice(Mulberry32::new(gold.doc["seed"].as_u64().unwrap() as u32));
    let mut fails = Vec::new();
    let (mut updates, mut sets_cmp) = (0, 0);
    // a source's records against the JS's (yaw, tilt, seed and colour come from sin / cos: Tol::F32, the share
    // printed), then the JS's records fed in, so that the sets are compared exactly
    let mut rec_tally = (0usize, 0usize);
    let mut src_check = |forest: &mut Forest, w: &Value, fails: &mut Vec<String>| {
        let id = w["id"].as_str().unwrap();
        let (jd, jc) = (common::b64_f32(w["Db64"].as_str().unwrap()), common::b64_f32(w["Cb64"].as_str().unwrap()));
        {
            let s = forest.source(id).expect("source");
            if s.n as u64 != w["n"].as_u64().unwrap() || s.far != w["far"].as_bool().unwrap() {
                fails.push(format!("source {id}: n / far"));
            }
            assert_eq!(hash(&jd), w["D"].as_str().unwrap());
            assert_eq!(hash(&jc), w["C"].as_str().unwrap());
            // x, y - 0.05, z, scale: no sine upstream, exact
            for i in 0..s.n {
                for k in 0..4 {
                    if s.d[i * 8 + k].to_bits() != jd[i * 8 + k].to_bits() {
                        fails.push(format!("source {id}: tree {i} value {k}: {} vs {}", s.d[i * 8 + k], jd[i * 8 + k]));
                    }
                }
            }
            f32_cmp(&format!("source {id} records"), &s.d, &jd, &mut rec_tally, fails);
            f32_cmp(&format!("source {id} colours"), &s.c, &jc, &mut rec_tally, fails);
            for (k, v) in [s.x0, s.z0, s.x1, s.z1].iter().enumerate() {
                if !Tol::EXACT.ok(*v, f(&w["box"][k])) {
                    fails.push(format!("source {id}: box {k}"));
                }
            }
        }
        let mut s = forest.source_mut(id).unwrap();
        s.d = jd;
        s.c = jc;
    };
    for step in case["steps"].as_array().unwrap() {
        match step["op"].as_str().unwrap() {
            "add" => {
                let (d, k) = make_trees(&mut dice, &step["spec"]);
                let id = step["id"].as_str().unwrap();
                forest.add(id, &d, &k, step["far"].as_bool().unwrap());
                src_check(&mut forest, &step["out"], &mut fails);
            }
            "fell" => {
                for c in step["calls"].as_array().unwrap() {
                    forest.fell(c[0].as_str().unwrap(), c[1].as_u64().unwrap() as usize, f(&c[2]), f(&c[3]));
                }
                src_check(&mut forest, &step["out"], &mut fails);
            }
            "remove" => {
                for id in step["ids"].as_array().unwrap() {
                    forest.remove(id.as_str().unwrap());
                }
            }
            "tier" => {
                assert!(shared.set_tier(step["name"].as_str().unwrap()));
                forest.mark_dirty();
            }
            "update" => {
                let e = eye(&step["eye"]);
                forest.update(&shared, &e);
                updates += 1;
                let o = &step["out"];
                let st = &forest.stats;
                let ws = &o["stats"];
                let got = [st.trees, st.detail, st.mid, st.far, st.tris, st.frames, st.rebuilds];
                let want = ["trees", "detail", "mid", "far", "tris", "frames"]
                    .map(|k| ws[k].as_u64().unwrap() as usize)
                    .into_iter()
                    .chain([o["rebuilds"].as_u64().unwrap() as usize])
                    .collect::<Vec<_>>();
                if got.to_vec() != want || st.far_on != ws["farOn"].as_bool().unwrap() {
                    fails.push(format!(
                        "update {updates}: stats {got:?} / {}, want {want:?} / {}",
                        st.far_on, ws["farOn"]
                    ));
                }
                for (li, lvl) in LEVELS.iter().enumerate() {
                    for k in 0..4 {
                        set_diff(
                            &format!("update {updates} {lvl}/{k}"),
                            &forest.sets[li][k],
                            &o["sets"][*lvl][k],
                            &mut fails,
                        );
                        sets_cmp += 1;
                    }
                }
                println!("  update {updates}: {st:?}");
            }
            o => panic!("op {o}"),
        }
    }
    println!(
        "nature-place forest: {updates} updates, {sets_cmp} sets compared (count, visibility, aP / aR / aC hashes, on the JS's records); the records: {} values, {} bit-identical ({:.3} %), the rest within Tol::F32",
        rec_tally.0,
        rec_tally.1,
        100.0 * rec_tally.1 as f64 / rec_tally.0 as f64
    );
    for x in fails.iter().take(40) {
        println!("  FAIL {x}");
    }
    assert!(fails.is_empty(), "{} failures", fails.len());
}

#[test]
fn the_clutter_script_matches_the_js() {
    let gold = Golden::load("models/nature-place.json");
    let case = gold.case("clutter");
    let rocks: Vec<[f64; 3]> = case["input"]["rocks"].as_array().unwrap().iter().map(v3).collect();
    let tape = case["output"]["tape"].as_array().unwrap();
    let mut shared = NatureShared::new(case["input"]["tier"].as_str().unwrap());
    let mut clutter = Clutter::new(Clutter::game_tris());
    let mut at = 0usize;
    let (mut exact, mut asked) = (0usize, 0usize);
    let mut fails = Vec::new();
    let mut updates = 0;
    let mut r_tally = (0usize, 0usize);
    for step in case["steps"].as_array().unwrap() {
        match step["op"].as_str().unwrap() {
            "tier" => {
                assert!(shared.set_tier(step["name"].as_str().unwrap()));
                if step["reset"].as_bool().unwrap() {
                    clutter.reset();
                } else {
                    clutter.mark_dirty();
                }
            }
            "update" => {
                updates += 1;
                let o = &step["out"];
                let t0 = at;
                let mut wrong = None;
                {
                    let mut sample = |x: f64, z: f64| -> Option<Sample> {
                        let e = &tape[at];
                        at += 1;
                        asked += 1;
                        let (wx, wz) = (f(&e[0]), f(&e[1]));
                        if x == wx && z == wz {
                            exact += 1;
                        } else if !(Tol::DEFAULT.ok(x, wx) && Tol::DEFAULT.ok(z, wz)) && wrong.is_none() {
                            wrong = Some(format!("sample {}: asked ({x}, {z}), the JS asked ({wx}, {wz})", at - 1));
                        }
                        let a = e.as_array().unwrap();
                        if a.len() == 2 {
                            return None;
                        }
                        let ri = a[4].as_i64().unwrap();
                        Some(Sample {
                            y: f(&a[2]),
                            s: a[3].as_i64().unwrap() as i32,
                            rock: if ri < 0 { None } else { Some(rocks[ri as usize]) },
                        })
                    };
                    clutter.update(&shared, &eye(&step["eye"]), &mut sample);
                }
                if let Some(w) = wrong {
                    fails.push(format!("update {updates}: {w}"));
                }
                let range = [o["tape"][0].as_u64().unwrap() as usize, o["tape"][1].as_u64().unwrap() as usize];
                if [t0, at] != range {
                    fails.push(format!("update {updates}: asked {:?}, the JS {:?}", [t0, at], range));
                    at = range[1];
                }
                if clutter.stats.cells as u64 != o["cells"].as_u64().unwrap()
                    || clutter.stats.tris as u64 != o["tris"].as_u64().unwrap()
                {
                    fails.push(format!(
                        "update {updates}: {} cells / {} tris, want {} / {}",
                        clutter.stats.cells, clutter.stats.tris, o["cells"], o["tris"]
                    ));
                }
                for (ti, t) in TYPES.iter().enumerate() {
                    set_diff(&format!("update {updates} {t}"), &clutter.sets[ti], &o["sets"][*t], &mut fails);
                    let jr = common::b64_f32(o["sets"][*t]["Rb64"].as_str().unwrap());
                    assert_eq!(hash(&jr), o["sets"][*t]["R"].as_str().unwrap());
                    f32_cmp(&format!("update {updates} {t} aR"), &clutter.sets[ti].r, &jr, &mut r_tally, &mut fails);
                }
                println!("  update {updates}: {:?}", clutter.stats);
            }
            o => panic!("op {o}"),
        }
    }
    assert_eq!(at, tape.len(), "the whole tape was asked");
    println!(
        "nature-place clutter: {updates} updates, {asked} sample calls ({exact} at bit-identical (x, z)), every set compared (aP, aC hashes; aR {} values, {} bit-identical ({:.3} %), the rest within Tol::F32)",
        r_tally.0,
        r_tally.1,
        100.0 * r_tally.1 as f64 / r_tally.0 as f64
    );
    for x in fails.iter().take(40) {
        println!("  FAIL {x}");
    }
    assert!(fails.is_empty(), "{} failures", fails.len());
}

/// The JS slices a forest refill over frames by the clock and stops generating clutter cells after 4 ms: the finished
/// result must not depend on the slicing. A refill scanned 256 trees a frame commits the same sets as one scanned
/// whole; clutter generated 7 cells a frame ends with the same sets once the ring is complete.
#[test]
fn slicing_does_not_change_what_is_drawn() {
    let shared = NatureShared::new("high");
    let mut dice = Dice(Mulberry32::new(77));
    let (d, k) =
        make_trees_raw(&mut dice, 3000, (-800.0, 800.0), (-800.0, 800.0), (3.0, 100.0), (0.7, 1.8), &[0, 1, 2, 3]);
    let e = Eye { position: [10.0, 30.0, -20.0], dir: Some([0.6, -0.1, -0.8]), tan_d: 1.1, far: 2000.0 };
    let mut whole = Forest::new(Forest::game_tris());
    whole.add("zone", &d, &k, true);
    whole.update(&shared, &e);
    let mut sliced = Forest::new(Forest::game_tris());
    sliced.add("zone", &d, &k, true);
    let mut frames = 0;
    loop {
        sliced.update_sliced(&shared, &e, Some(256));
        frames += 1;
        if !sliced.busy() {
            break;
        }
        assert!(frames < 100);
    }
    assert!(frames > 5, "the refill took {frames} frames");
    assert_eq!(sliced.stats.frames, frames);
    assert_eq!(whole.sets, sliced.sets);

    let host = |x: f64, z: f64| -> Option<Sample> {
        let y = 10.0 + (x * 0.01).sin() * 5.0 + (z * 0.013).cos() * 4.0;
        if (x / 50.0).floor() as i64 % 5 == 0 {
            None
        } else {
            Some(Sample { y, s: if z > 0.0 { cl::GRASS } else { cl::ROCK }, rock: None })
        }
    };
    let e = Eye { position: [3.0, 25.0, 4.0], dir: Some([0.0, -0.3, 1.0]), tan_d: 1.0, far: 2000.0 };
    let mut a = Clutter::new(Clutter::game_tris());
    a.update(&shared, &e, &mut |x, z| host(x, z));
    let mut b = Clutter::new(Clutter::game_tris());
    let mut frames = 0;
    while b.update_limited(&shared, &e, &mut |x, z| host(x, z), Some(7)) {
        frames += 1;
        assert!(frames < 200);
    }
    assert!(frames > 10);
    assert_eq!(a.sets, b.sets);
    assert_eq!(a.stats, b.stats);
}

/// main.js `place(cam)`: a camera looking down -z with a 60 degree vertical field of view at 16:9.
#[test]
fn the_eye_of_a_camera() {
    use ngc_models_world::natureplace::{eye_from_camera, in_cone, view_cone};
    let mut mw = [0.0; 16];
    mw[0] = 1.0;
    mw[5] = 1.0;
    mw[10] = 1.0;
    mw[15] = 1.0;
    mw[12] = 5.0;
    mw[13] = 2.0;
    mw[14] = -3.0;
    let t = (30f64).to_radians().tan();
    let mut p = [0.0; 16];
    p[0] = 1.0 / (t * 16.0 / 9.0);
    p[5] = 1.0 / t;
    let e = eye_from_camera(&mw, &p, 1500.0);
    assert_eq!(e.position, [5.0, 2.0, -3.0]);
    assert_eq!(e.dir, Some([0.0, 0.0, -1.0]));
    assert!((e.tan_d - (t * t * (16.0f64 / 9.0).powi(2) + t * t).sqrt()).abs() < 1e-12);
    let c = view_cone(&e).unwrap();
    assert!(in_cone(Some(&c), 5.0, 2.0, -100.0, 1.0));
    assert!(!in_cone(Some(&c), 5.0, 2.0, 100.0, 1.0));
    assert!(in_cone(Some(&c), 5.0, 2.0, 1.5, 6.0), "a sphere round the eye");
    assert!(in_cone(None, 0.0, 0.0, 1e6, 0.0));
}

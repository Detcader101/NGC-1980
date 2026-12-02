//! ngc-world's lived-in world against the JS: native/golden/world/net.json (exporter: tools/golden/world/net.mjs).
//!
//! The golden is a SCRIPT: one fresh generator, steps 1-8 in order (the network is generated lazily and the order of
//! the queries can change results). This test replays the same steps, in the same order, on one fresh `Net`.
//! Run with `cargo test -p ngc-world --test net -- --nocapture` to see the bit-identical shares.

use ngc_golden::{Golden, Tol, Value, f32_le_bytes, f64s, pairs, same, sha256_hex};
use ngc_world::layout::{Item, P, mast_of, poles_of};
use ngc_world::net::{Net, road_point};

/// A running comparison: how many values, how many bit-identical, how many outside the tolerance, the worst.
struct Acc {
    label: String,
    tol: Tol,
    n: usize,
    exact: usize,
    bad: usize,
    worst: f64,
    worst_at: String,
    mismatch: Vec<String>,
}

impl Acc {
    fn new(label: &str, tol: Tol) -> Acc {
        Acc {
            label: label.into(),
            tol,
            n: 0,
            exact: 0,
            bad: 0,
            worst: 0.0,
            worst_at: String::new(),
            mismatch: Vec::new(),
        }
    }
    fn num(&mut self, got: f64, want: f64, at: impl Fn() -> String) {
        self.n += 1;
        if same(got, want) {
            self.exact += 1;
            return;
        }
        if !self.tol.ok(got, want) {
            self.bad += 1;
            if self.mismatch.len() < 12 {
                self.mismatch.push(format!("{}: got {got:?} want {want:?}", at()));
            }
        }
        let rel = (got - want).abs() / got.abs().max(want.abs()).max(1e-300);
        if rel > self.worst || rel.is_nan() {
            self.worst = rel;
            self.worst_at = at();
        }
    }
    fn val(&mut self, got: f64, want: &Value, at: impl Fn() -> String) {
        let w = if want.is_null() {
            f64::NAN
        } else {
            want.as_f64().unwrap_or_else(|| panic!("{} not a number: {want}", at()))
        };
        self.num(got, w, at);
    }
    fn eq<T: PartialEq + std::fmt::Debug>(&mut self, got: T, want: T, at: impl Fn() -> String) {
        self.n += 1;
        if got == want {
            self.exact += 1;
        } else {
            self.bad += 1;
            if self.mismatch.len() < 12 {
                self.mismatch.push(format!("{}: got {got:?} want {want:?}", at()));
            }
        }
    }
    fn report(&self) -> bool {
        println!(
            "{}: {} values, {} bit-identical ({:.3} %), {} outside rel {:e}; worst rel err {:.3e} at {}",
            self.label,
            self.n,
            self.exact,
            if self.n == 0 { 100.0 } else { 100.0 * self.exact as f64 / self.n as f64 },
            self.bad,
            self.tol.rel,
            self.worst,
            self.worst_at
        );
        for m in &self.mismatch {
            println!("    {m}");
        }
        self.bad == 0
    }
}

fn counts(net: &Net) -> [usize; 7] {
    [
        net.roads.len(),
        net.segs.len(),
        net.pads.len(),
        net.clears.len(),
        net.settlements.iter().filter(|s| !s.zone).count(),
        net.farms.len(),
        net.nodes.len(),
    ]
}
fn want_counts(o: &Value) -> [usize; 7] {
    let c = &o["counts"];
    ["roads", "segs", "pads", "clears", "setts", "farms", "nodes"].map(|k| c[k].as_u64().unwrap() as usize)
}

fn js_num(x: f64) -> String {
    if x == 0.0 { "0".into() } else { format!("{x}") }
}

fn item_cmp(acc: &mut Acc, accs: &mut Acc, it: &Item, want: &Value, at: &str) {
    let o = want.as_object().unwrap();
    accs.eq(it.t, o["t"].as_str().unwrap(), || format!("{at}.t"));
    acc.val(it.x, &o["x"], || format!("{at}.x ({})", it.t));
    acc.val(it.z, &o["z"], || format!("{at}.z ({})", it.t));
    let mut keys: Vec<&str> = it.props.iter().map(|p| p.0).collect();
    keys.sort();
    let mut wk: Vec<&str> = o.keys().map(|k| k.as_str()).filter(|k| !["t", "x", "z"].contains(k)).collect();
    wk.sort();
    accs.eq(keys.join(","), wk.join(","), || format!("{at} keys ({})", it.t));
    for (k, v) in &it.props {
        let Some(w) = o.get(*k) else { continue };
        match v {
            P::N(x) => acc.val(*x, w, || format!("{at}.{k} ({})", it.t)),
            P::S(s) => accs.eq(*s, w.as_str().unwrap_or("?"), || format!("{at}.{k}")),
            P::B(b) => accs.eq(*b, w.as_bool().unwrap_or(!b), || format!("{at}.{k}")),
        }
    }
}

#[test]
fn net_script_matches() {
    let g = Golden::load("world/net.json");
    let mut net = Net::new();
    let mut ok = true;
    let mut hashes: Vec<String> = Vec::new();
    let check_counts = |net: &Net, o: &Value, step: &str| {
        let (got, want) = (counts(net), want_counts(o));
        println!("{step}: counts {got:?} (JS {want:?})");
        got == want
    };

    // ---- 1-3 the lattices and the samples along the roads
    let lattice = |net: &mut Net, name: &str, hashes: &mut Vec<String>| -> bool {
        let c = g.case(name);
        let i = &c["input"];
        let f = |k: &str| i[k].as_f64().unwrap();
        let (x0, z0, step) = (f("x0"), f("z0"), f("step"));
        let (nx, nz, every) = (f("nx") as usize, f("nz") as usize, f("every") as usize);
        let mut f32s = Vec::with_capacity(nx * nz);
        let mut f64s_ = Vec::with_capacity(nx * nz);
        let mut sub = Vec::new();
        for j in 0..nz {
            for i in 0..nx {
                let v = net.island_h(x0 + i as f64 * step, z0 + j as f64 * step);
                f32s.push(v as f32);
                f64s_.push(v);
                if i % every == 0 && j % every == 0 {
                    sub.push(v);
                }
            }
        }
        let o = &c["output"];
        let want = f64s(&o["sub"]);
        let mut acc = Acc::new(&format!("{name} (every {every}th)"), Tol::DEFAULT);
        for (k, (&a, &b)) in sub.iter().zip(&want).enumerate() {
            acc.num(a, b, || format!("[{k}]"));
        }
        let good = acc.report() && sub.len() == want.len();
        let h32 = sha256_hex(&f32_le_bytes(&f32s));
        let h64 = sha256_hex(&f64s_.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>());
        let (w32, w64) = (o["f32_sha256"].as_str().unwrap(), o["f64_sha256"].as_str().unwrap());
        println!(
            "{name}: {} points, f32 sha256 {} ({}), f64 sha256 {}",
            nx * nz,
            h32,
            if h32 == w32 { "= JS" } else { "JS differs" },
            if h64 == w64 { "= JS" } else { "JS differs" }
        );
        if h32 != w32 {
            hashes.push(format!("{name} f32"));
        }
        // the f64 bytes: informational. A sine or cosine upstream (the platforms' yaw, the wild land's hills) can move
        // the last bit of a height; the f32 the terrain bake and the renderer store absorbs it (asserted above).
        if h64 != w64 {
            let n = f64s_.len();
            println!(
                "{name}: f64 bytes differ from the JS somewhere in {n} values (one-ulp transcendental differences; the f32 bytes are the contract)"
            );
        }
        good && check_counts(net, o, name)
    };
    let along = |net: &mut Net, name: &str| -> bool {
        let c = g.case(name);
        let pts = pairs(&c["input"]["xz"]);
        let want = f64s(&c["output"]["v"]);
        let mut acc = Acc::new(name, Tol::DEFAULT);
        for (k, p) in pts.iter().enumerate() {
            acc.num(net.island_h(p[0], p[1]), want[k], || format!("[{k}] ({}, {})", p[0], p[1]));
        }
        acc.report() && check_counts(net, &c["output"], name)
    };
    ok &= lattice(&mut net, "zone/lattice", &mut hashes);
    ok &= along(&mut net, "zone/roads");
    ok &= lattice(&mut net, "wild/lattice", &mut hashes);
    ok &= along(&mut net, "wild/roads");
    ok &= lattice(&mut net, "airbase/lattice", &mut hashes);

    // ---- 4 point queries
    {
        let c = g.case("queries");
        let o = &c["output"];
        let pts = pairs(&c["input"]["xz"]);
        let mut acc = Acc::new("queries (numbers)", Tol::DEFAULT);
        let mut accs = Acc::new("queries (kinds, ids, flags)", Tol::EXACT);
        for (k, p) in pts.iter().enumerate() {
            let (x, z) = (p[0], p[1]);
            let at = |f: &str| format!("[{k}] ({x}, {z}) {f}");
            let ra = net.road_at(x, z);
            let w = &o["roadAt"][k];
            accs.eq(ra.is_some(), !w.is_null(), || at("roadAt?"));
            if let (Some(ra), false) = (&ra, w.is_null()) {
                accs.eq(ra.surface, w[0].as_str().unwrap(), || at("roadAt.surface"));
                accs.eq(ra.typ, w[1].as_str().unwrap(), || at("roadAt.type"));
                accs.eq(ra.kind.unwrap_or(""), w[2].as_str().unwrap(), || at("roadAt.kind"));
                accs.eq(ra.bridge as u8 as f64, w[3].as_f64().unwrap(), || at("roadAt.bridge"));
                acc.val(ra.y, &w[4], || at("roadAt.y"));
                accs.eq(ra.road as f64, w[5].as_f64().unwrap(), || at("roadAt.road"));
                acc.val(ra.s, &w[6], || at("roadAt.s"));
                acc.val(ra.heading, &w[7], || at("roadAt.heading"));
                acc.val(ra.dist, &w[8], || at("roadAt.dist"));
                acc.val(ra.hw, &w[9], || at("roadAt.hw"));
            }
            let nr = net.nearest_road(x, z, 60.0);
            let w = &o["nearest"][k];
            accs.eq(nr.is_some(), !w.is_null(), || at("nearestRoad?"));
            if let (Some(nr), false) = (&nr, w.is_null()) {
                acc.val(nr.x, &w[0], || at("nearestRoad.x"));
                acc.val(nr.z, &w[1], || at("nearestRoad.z"));
                acc.val(nr.y, &w[2], || at("nearestRoad.y"));
                accs.eq(nr.road as f64, w[3].as_f64().unwrap(), || at("nearestRoad.road"));
                acc.val(nr.s, &w[4], || at("nearestRoad.s"));
            }
            accs.eq(net.cleared_at(x, z) as u8 as f64, o["cleared"][k].as_f64().unwrap(), || at("clearedAt"));
            accs.eq(net.clearing_at(x, z).unwrap_or(""), o["clearing"][k].as_str().unwrap(), || at("clearingAt"));
            let e = net.edge_dist(x, z);
            let w = &o["edge"][k];
            if w.is_null() {
                accs.eq(e, f64::INFINITY, || at("edgeDist"));
            } else {
                acc.val(e, w, || at("edgeDist"));
            }
        }
        ok &= acc.report();
        ok &= accs.report();
        ok &= check_counts(&net, o, "queries");
    }

    // ---- 5 graph and the rest of the public queries
    {
        let o = &g.case("graph")["output"];
        let mut acc = Acc::new("graph (numbers)", Tol::DEFAULT);
        let mut accs = Acc::new("graph (ids)", Tol::EXACT);
        for (gi, gw) in o["graphs"].as_array().unwrap().iter().enumerate() {
            let (x, z, rad) = (gw["x"].as_f64().unwrap(), gw["z"].as_f64().unwrap(), gw["rad"].as_f64().unwrap());
            let (roads, nodes) = net.road_graph(x, z, rad);
            let wr: Vec<usize> = f64s(&gw["roads"]).iter().map(|&v| v as usize).collect();
            accs.eq(roads, wr, || format!("roadGraph[{gi}].roads"));
            let wn: Vec<String> =
                gw["nodes"].as_array().unwrap().iter().map(|n| n[0].as_str().unwrap().to_string()).collect();
            accs.eq(nodes.clone(), wn, || format!("roadGraph[{gi}].nodes"));
            for (ni, n) in gw["nodes"].as_array().unwrap().iter().enumerate() {
                if let Some(nd) = net.nodes.get(n[0].as_str().unwrap()) {
                    acc.val(nd.x, &n[1], || format!("graph[{gi}].node[{ni}].x"));
                    acc.val(nd.z, &n[2], || format!("graph[{gi}].node[{ni}].z"));
                    acc.val(nd.y, &n[3], || format!("graph[{gi}].node[{ni}].y"));
                    let wr: Vec<(usize, u8)> = n[4]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|e| (e[0].as_u64().unwrap() as usize, e[1].as_u64().unwrap() as u8))
                        .collect();
                    accs.eq(nd.roads.clone(), wr, || format!("graph[{gi}].node[{ni}].roads"));
                }
            }
        }
        for (k, row) in o["roadPoint"].as_array().unwrap().iter().enumerate() {
            let r = f64s(row);
            let Some(road) = net.roads.get(r[0] as usize) else {
                accs.eq(false, true, || format!("roadPoint[{k}] road {}", r[0]));
                continue;
            };
            let p = road_point(road, r[1], r[2]);
            for (j, v) in [p.x, p.z, p.y, p.dx, p.dz, p.grade, p.bridge as u8 as f64].iter().enumerate() {
                acc.num(*v, r[3 + j], || format!("roadPoint[{k}].{j}"));
            }
        }
        for (k, sn) in o["settlementsNear"].as_array().unwrap().iter().enumerate() {
            let f = |key: &str| sn[key].as_f64().unwrap();
            let ids: Vec<String> =
                net.settlements_near(f("x"), f("z"), f("rad")).iter().map(|&s| net.settlements[s].id.clone()).collect();
            let want: Vec<String> =
                sn["ids"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect();
            accs.eq(ids, want, || format!("settlementsNear[{k}]"));
        }
        for (k, fb) in o["farmsIn"].as_array().unwrap().iter().enumerate() {
            let b = f64s(&fb["box"]);
            let ids: Vec<String> =
                net.farms_in(b[0], b[1], b[2], b[3]).iter().map(|&f| net.farms[f].id.clone()).collect();
            let want: Vec<String> =
                fb["ids"].as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect();
            accs.eq(ids, want, || format!("farmsIn[{k}]"));
        }
        let mut got_poles = Vec::new();
        for r in net.roads.iter().take(400) {
            let p = poles_of(r);
            if !p.is_empty() {
                got_poles.push((r.id, p));
            }
        }
        let wp = o["poles"].as_array().unwrap();
        accs.eq(got_poles.len(), wp.len(), || "poles: roads with poles".into());
        for ((id, p), w) in got_poles.iter().zip(wp) {
            accs.eq(*id as f64, w[0].as_f64().unwrap(), || "poles road id".into());
            let w = w[1].as_array().unwrap();
            accs.eq(p.len(), w.len(), || format!("poles of road {id}"));
            for (k, (q, wq)) in p.iter().zip(w).enumerate() {
                acc.val(q.x, &wq[0], || format!("pole {id}/{k}.x"));
                acc.val(q.z, &wq[1], || format!("pole {id}/{k}.z"));
                acc.val(q.yaw, &wq[2], || format!("pole {id}/{k}.yaw"));
            }
        }
        for (k, m) in o["masts"].as_array().unwrap().iter().enumerate() {
            let m = f64s(m);
            let got = mast_of(m[0] as i64, m[1] as i64);
            accs.eq(got.is_some(), m.len() > 2, || format!("mast[{k}]"));
            if let Some(it) = got
                && m.len() > 2
            {
                for (j, v) in [it.x, it.z, it.num("yaw"), it.num("h"), it.num("seed")].iter().enumerate() {
                    acc.num(*v, m[2 + j], || format!("mast[{k}].{j}"));
                }
            }
        }
        let bb = net.bed_buckets();
        accs.eq(bb.len() as f64, o["bedBuckets"].as_f64().unwrap(), || "bedBuckets length".into());
        let js = format!(
            "[{}]",
            bb.iter()
                .map(|b| format!("[{},{},{}]", js_num(b[0]), js_num(b[1]), js_num(b[2])))
                .collect::<Vec<_>>()
                .join(",")
        );
        accs.eq(sha256_hex(js.as_bytes()), o["bedBuckets_sha256"].as_str().unwrap().to_string(), || {
            "bedBuckets sha256".into()
        });
        ok &= acc.report();
        ok &= accs.report();
        ok &= check_counts(&net, o, "graph");
    }

    // ---- 6 zone items (islandH as the height function)
    {
        let o = &g.case("zoneItems")["output"];
        let pieces = net.zone_items(&|n: &mut Net, x, z| n.island_h(x, z));
        let mut acc = Acc::new("zoneItems (numbers)", Tol::DEFAULT);
        let mut accs = Acc::new("zoneItems (types, keys, ids)", Tol::EXACT);
        let wp = o["pieces"].as_array().unwrap();
        accs.eq(pieces.len(), wp.len(), || "pieces".into());
        for (k, (p, w)) in pieces.iter().zip(wp).enumerate() {
            accs.eq(p.id as f64, w["id"].as_f64().unwrap(), || format!("piece[{k}].id"));
            accs.eq(p.name, w["name"].as_str().unwrap(), || format!("piece[{k}].name"));
            acc.val(p.x, &w["x"], || format!("piece[{k}].x"));
            acc.val(p.z, &w["z"], || format!("piece[{k}].z"));
            acc.val(p.r, &w["r"], || format!("piece[{k}].r"));
            let wr: Vec<usize> = f64s(&w["roads"]).iter().map(|&v| v as usize).collect();
            accs.eq(p.roads.clone(), wr, || format!("piece[{k}].roads"));
            let wi = w["items"].as_array().unwrap();
            accs.eq(p.items.len(), wi.len(), || format!("piece[{k}] ({}) item count", p.name));
            for (j, (it, wit)) in p.items.iter().zip(wi).enumerate() {
                item_cmp(&mut acc, &mut accs, it, wit, &format!("piece[{k}].items[{j}]"));
            }
        }
        ok &= acc.report();
        ok &= accs.report();
        ok &= check_counts(&net, o, "zoneItems");
    }

    // ---- 7 items of the bench area's settlements and farms, in id order
    {
        let c = g.case("items");
        let o = &c["output"];
        let mut acc = Acc::new("items (numbers)", Tol::DEFAULT);
        let mut accs = Acc::new("items (types, keys)", Tol::EXACT);
        for (k, t) in o["towns"].as_array().unwrap().iter().enumerate() {
            let id = t["id"].as_str().unwrap();
            let Some(si) = net.settlements.iter().position(|s| s.id == id) else {
                accs.eq(false, true, || format!("settlement {id} exists"));
                continue;
            };
            let items = net.town_items(si).to_vec();
            let wi = t["items"].as_array().unwrap();
            accs.eq(items.len(), wi.len(), || format!("town {id} item count"));
            for (j, (it, w)) in items.iter().zip(wi).enumerate() {
                item_cmp(&mut acc, &mut accs, it, w, &format!("town[{k}] {id} [{j}]"));
            }
        }
        for (k, t) in o["farms"].as_array().unwrap().iter().enumerate() {
            let id = t["id"].as_str().unwrap();
            let Some(fi) = net.farms.iter().position(|f| f.id == id) else {
                accs.eq(false, true, || format!("farm {id} exists"));
                continue;
            };
            let items = net.farm_items(fi).to_vec();
            let wi = t["items"].as_array().unwrap();
            accs.eq(items.len(), wi.len(), || format!("farm {id} item count"));
            for (j, (it, w)) in items.iter().zip(wi).enumerate() {
                item_cmp(&mut acc, &mut accs, it, w, &format!("farm[{k}] {id} [{j}]"));
            }
        }
        ok &= acc.report();
        ok &= accs.report();
        ok &= check_counts(&net, o, "items");
    }

    // ---- 8 the state
    {
        let o = &g.case("state")["output"];
        let mut acc = Acc::new("state (numbers)", Tol::DEFAULT);
        let mut accs = Acc::new("state (kinds, ids, hashes)", Tol::EXACT);
        let wr = o["roads"].as_array().unwrap();
        accs.eq(net.roads.len(), wr.len(), || "roads".into());
        for (r, w) in net.roads.iter().zip(wr) {
            let at = |f: &str| format!("road {} {f}", r.id);
            accs.eq(r.kind.name(), w["kind"].as_str().unwrap(), || at("kind"));
            accs.eq(r.typ.name(), w["type"].as_str().unwrap(), || at("type"));
            accs.eq(r.surface, w["surface"].as_str().unwrap(), || at("surface"));
            acc.val(r.hw, &w["hw"], || at("hw"));
            for (k, v) in [("a", &r.a), ("b", &r.b), ("key", &r.key), ("town", &r.town), ("farm", &r.farm)] {
                accs.eq(v.clone().unwrap_or_default(), w[k].as_str().unwrap().to_string(), || at(k));
            }
            accs.eq(r.xs.len() as f64, w["n"].as_f64().unwrap(), || at("n"));
            let sha = [&r.xs, &r.zs, &r.ys, &r.s].map(|a| sha256_hex(&f32_le_bytes(a)));
            for (k, h) in sha.iter().enumerate() {
                accs.eq(h.as_str(), w["sha"][k].as_str().unwrap(), || at(["xs", "zs", "ys", "s"][k]));
            }
            accs.eq(sha256_hex(&r.br), w["sha"][4].as_str().unwrap().to_string(), || at("br"));
            acc.val(r.len, &w["len"], || at("len"));
            let n = r.xs.len();
            let pick = |a: &dyn Fn(usize) -> f64| -> Vec<f64> {
                (0..n).filter(|i| i % 8 == 0 || *i == n - 1).map(a).collect()
            };
            let cols: [Vec<f64>; 5] = [
                pick(&|i| r.xs[i] as f64),
                pick(&|i| r.zs[i] as f64),
                pick(&|i| r.ys[i] as f64),
                pick(&|i| r.s[i] as f64),
                pick(&|i| r.br[i] as f64),
            ];
            for (c, col) in cols.iter().enumerate() {
                let wc = f64s(&w["every8"][c]);
                if wc.len() != col.len() {
                    accs.eq(col.len(), wc.len(), || at("every8 length"));
                    continue;
                }
                for (i, (&a, &b)) in col.iter().zip(&wc).enumerate() {
                    acc.num(a, b, || at(&format!("every8[{c}][{i}]")));
                }
            }
            let wj = w["junctions"].as_array().unwrap();
            accs.eq(r.junctions.len(), wj.len(), || at("junctions"));
            for (j, wjj) in r.junctions.iter().zip(wj) {
                acc.val(j.s, &wjj[0], || at("junction.s"));
                accs.eq((j.road as f64, j.end as f64), (wjj[1].as_f64().unwrap(), wjj[2].as_f64().unwrap()), || {
                    at("junction")
                });
            }
        }
        let mut setts: Vec<usize> = (0..net.settlements.len()).collect();
        setts.sort_by(|&a, &b| net.settlements[a].id.cmp(&net.settlements[b].id));
        let ws = o["setts"].as_array().unwrap();
        accs.eq(setts.len(), ws.len(), || "settlements".into());
        for (&si, w) in setts.iter().zip(ws) {
            let s = &net.settlements[si];
            let at = |f: &str| format!("settlement {} {f}", s.id);
            accs.eq(s.id.as_str(), w["id"].as_str().unwrap(), || at("id"));
            acc.val(s.x, &w["x"], || at("x"));
            acc.val(s.z, &w["z"], || at("z"));
            acc.val(s.y, &w["y"], || at("y"));
            accs.eq(s.size.name(), w["size"].as_str().unwrap(), || at("size"));
            acc.val(s.r, &w["R"], || at("R"));
            accs.eq(s.coast.is_some(), !w["coast"].is_null(), || at("coast"));
            if let (Some(c), false) = (s.coast, w["coast"].is_null()) {
                acc.val(c.0, &w["coast"][0], || at("coast.a"));
                acc.val(c.1, &w["coast"][1], || at("coast.d"));
            }
            accs.eq(s.seed as f64, w["seed"].as_f64().unwrap(), || at("seed"));
            accs.eq(s.zone, w["zone"].as_bool().unwrap(), || at("zone"));
            let st: Vec<f64> = s.layout.as_ref().map_or(vec![], |l| l.streets.iter().map(|&v| v as f64).collect());
            accs.eq(st, f64s(&w["streets"]), || at("streets"));
            let q = s.layout.as_ref().and_then(|l| l.quay);
            accs.eq(q.is_some(), !w["quay"].is_null(), || at("quay"));
            if let (Some(q), false) = (q, w["quay"].is_null()) {
                for (j, v) in [q.x, q.z, q.y, q.a, q.road as f64].iter().enumerate() {
                    acc.val(*v, &w["quay"][j], || at("quay"));
                }
            }
        }
        let mut farms: Vec<usize> = (0..net.farms.len()).collect();
        farms.sort_by(|&a, &b| net.farms[a].id.cmp(&net.farms[b].id));
        let wf = o["farms"].as_array().unwrap();
        accs.eq(farms.len(), wf.len(), || "farms".into());
        for (&fi, w) in farms.iter().zip(wf) {
            let f = &net.farms[fi];
            let at = |k: &str| format!("farm {} {k}", f.id);
            accs.eq(f.id.as_str(), w["id"].as_str().unwrap(), || at("id"));
            for (k, v) in [("x", f.x), ("z", f.z), ("y", f.y), ("yaw", f.yaw), ("seed", f.seed as f64)] {
                acc.val(v, &w[k], || at(k));
            }
            accs.eq(f.style, w["style"].as_str().unwrap(), || at("style"));
            accs.eq(f.track.map(|t| t as f64), w["track"].as_f64(), || at("track"));
            let wfl = w["fields"].as_array().unwrap();
            accs.eq(f.fields.len(), wfl.len(), || at("fields"));
            for (fl, wf) in f.fields.iter().zip(wfl) {
                for (j, v) in [fl.x, fl.z, fl.w, fl.d, fl.yaw].iter().enumerate() {
                    acc.val(*v, &wf[j], || at("field"));
                }
                accs.eq(fl.crop, wf[5].as_str().unwrap(), || at("crop"));
                acc.val(fl.seed as f64, &wf[6], || at("field.seed"));
            }
        }
        let mut nodes: Vec<&ngc_world::net::Node> = net.nodes.values().collect();
        nodes.sort_by(|a, b| a.id.cmp(&b.id));
        let wn = o["nodes"].as_array().unwrap();
        accs.eq(nodes.len(), wn.len(), || "nodes".into());
        for (n, w) in nodes.iter().zip(wn) {
            accs.eq(n.id.as_str(), w[0].as_str().unwrap(), || "node id".into());
            acc.val(n.x, &w[1], || format!("node {} x", n.id));
            acc.val(n.z, &w[2], || format!("node {} z", n.id));
            acc.val(n.y, &w[3], || format!("node {} y", n.id));
            let wr: Vec<(usize, u8)> = w[4]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| (e[0].as_u64().unwrap() as usize, e[1].as_u64().unwrap() as u8))
                .collect();
            accs.eq(n.roads.clone(), wr, || format!("node {} roads", n.id));
        }
        // pads and discs in bucket order (the JS lists them that way: Map insertion order, first sighting)
        let mut seen = std::collections::HashSet::new();
        let mut pads = Vec::new();
        for k in &net.pad_b.order {
            for &p in &net.pad_b.map[k] {
                if seen.insert(p) {
                    pads.push(p);
                }
            }
        }
        let wp = o["pads"].as_array().unwrap();
        accs.eq(pads.len(), wp.len(), || "pads".into());
        for (k, (&p, w)) in pads.iter().zip(wp).enumerate() {
            let p = &net.pads[p];
            for (j, v) in [p.x, p.z, p.y, p.c, p.s, p.hu, p.hv, p.sh].iter().enumerate() {
                acc.val(*v, &w[j], || format!("pad[{k}].{j}"));
            }
        }
        let mut seen = std::collections::HashSet::new();
        let mut discs = Vec::new();
        for k in &net.buckets.order {
            for &s in &net.buckets.map[k] {
                if seen.insert(s) && net.segs[s].disc.is_some() {
                    discs.push(s);
                }
            }
        }
        let wd = o["discs"].as_array().unwrap();
        accs.eq(discs.len(), wd.len(), || "discs".into());
        for (k, (&d, w)) in discs.iter().zip(wd).enumerate() {
            let s = &net.segs[d];
            for (j, v) in [s.ax, s.az, s.ay, s.hw].iter().enumerate() {
                acc.val(*v, &w[j], || format!("disc[{k}].{j}"));
            }
            accs.eq(s.disc.unwrap(), w[4].as_str().unwrap(), || format!("disc[{k}].kind"));
        }
        let wz = o["zoneSites"].as_array().unwrap();
        accs.eq(net.zone_sites.len(), wz.len(), || "zone sites".into());
        for (z, w) in net.zone_sites.iter().zip(wz) {
            accs.eq(z.i as f64, w["i"].as_f64().unwrap(), || "zone site i".into());
            let vid = z.village.map_or(String::new(), |v| net.settlements[v].id.clone());
            accs.eq(vid, w["village"].as_str().unwrap().to_string(), || format!("zone site {} village", z.i));
            accs.eq(z.roads.iter().map(|&r| r as f64).collect::<Vec<_>>(), f64s(&w["roads"]), || {
                format!("zone site {} roads", z.i)
            });
            accs.eq(z.quay.is_some(), !w["quay"].is_null(), || format!("zone site {} quay", z.i));
        }
        accs.eq(net.zone_links.iter().map(|&r| r as f64).collect::<Vec<_>>(), f64s(&o["zoneLinks"]), || {
            "zone links".into()
        });
        ok &= acc.report();
        ok &= accs.report();
        ok &= check_counts(&net, o, "state");
    }

    if !hashes.is_empty() {
        println!("lattices whose bytes differ from the JS: {hashes:?}");
    }
    assert!(ok, "the replay differs from the JS beyond the tolerance (see above)");
    assert!(hashes.is_empty(), "islandH lattice bytes differ from the JS: {hashes:?}");
}

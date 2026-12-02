//! ngc-world's colliders, rooms and doors against the JS: native/golden/world/solid.json (exporter:
//! tools/golden/world/solid.mjs), replayed in the golden's order on one fresh Net / Solid / Damage; then
//! tools/worldsolidbench.mjs's assertions.

mod common;

use common::Acc;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_world::chunkgen::{bld_dims, bld_key};
use ngc_world::damage::{Bld, Cond, Damage};
use ngc_world::doors::{Doors, Host};
use ngc_world::layout::{Item, P};
use ngc_world::net::{CELL, FARM_CELL, Net, Size};
use ngc_world::rooms::{Plan, yaw_of};
use ngc_world::sites::BOUND;
use ngc_world::solid::{SPart, Solid};

fn part_cmp(acc: &mut Acc, accs: &mut Acc, p: &SPart, w: &Value, at: &str) {
    let w = w.as_array().unwrap();
    let nums = [p.x, p.z, p.yaw, p.hw, p.hl, p.r.unwrap_or(-1.0), p.y0, p.y1];
    for (k, v) in nums.iter().enumerate() {
        acc.val(*v, &w[k], || format!("{at}[{k}] ({})", p.t));
    }
    accs.eq(p.t, w[8].as_str().unwrap(), || format!("{at}.t"));
    let flags = [p.soft, p.room, p.furn, p.door.is_some()];
    for (k, f) in flags.iter().enumerate() {
        accs.eq(*f as u8 as f64, w[9 + k].as_f64().unwrap(), || format!("{at} flag {k} ({})", p.t));
    }
}

fn parts_cmp(acc: &mut Acc, accs: &mut Acc, got: &[SPart], want: &Value, at: &str) {
    let w = want.as_array().unwrap();
    accs.eq(got.len(), w.len(), || format!("{at}: part count"));
    for (k, (p, wp)) in got.iter().zip(w).enumerate() {
        part_cmp(acc, accs, p, wp, &format!("{at}#{k}"));
    }
}

fn plan_cmp(acc: &mut Acc, accs: &mut Acc, p: &Plan, w: &Value, at: &str) {
    accs.eq(p.key.as_str(), w["key"].as_str().unwrap(), || format!("{at}.key"));
    accs.eq(p.t, w["t"].as_str().unwrap(), || format!("{at}.t"));
    acc.val(p.h, &w["H"], || format!("{at}.H"));
    let rows = |name: &str| w[name].as_array().unwrap().clone();
    let ww = rows("walls");
    accs.eq(p.walls.len(), ww.len(), || format!("{at} walls"));
    for (k, (a, b)) in p.walls.iter().zip(&ww).enumerate() {
        for (j, v) in [
            a.u0,
            a.u1,
            a.v0,
            a.v1,
            a.y0,
            a.y1,
            a.c,
            a.skip as f64,
            a.inside as f64,
            a.rail as u8 as f64,
            a.hide as u8 as f64,
        ]
        .iter()
        .enumerate()
        {
            acc.val(*v, &b[j], || format!("{at}.walls[{k}][{j}]"));
        }
        accs.eq(a.win.is_some(), !b[11].is_null(), || format!("{at}.walls[{k}].win"));
    }
    let wf = rows("floors");
    accs.eq(p.floors.len(), wf.len(), || format!("{at} floors"));
    for (k, (a, b)) in p.floors.iter().zip(&wf).enumerate() {
        for (j, v) in [a.u0, a.u1, a.v0, a.v1, a.y, a.c].iter().enumerate() {
            acc.val(*v, &b[j], || format!("{at}.floors[{k}][{j}]"));
        }
        accs.eq(a.kind, b[6].as_str().unwrap(), || format!("{at}.floors[{k}].kind"));
        accs.eq(a.ry.is_some(), !b[7].is_null(), || format!("{at}.floors[{k}].ry"));
        if let (Some(ry), false) = (a.ry, b[7].is_null()) {
            acc.val(ry[0], &b[7][0], || format!("{at}.floors[{k}].ry0"));
            acc.val(ry[1], &b[7][1], || format!("{at}.floors[{k}].ry1"));
        }
    }
    let wc = rows("ceils");
    accs.eq(p.ceils.len(), wc.len(), || format!("{at} ceils"));
    for (k, (a, b)) in p.ceils.iter().zip(&wc).enumerate() {
        for (j, v) in [a.u0, a.u1, a.v0, a.v1, a.y, a.c].iter().enumerate() {
            acc.val(*v, &b[j], || format!("{at}.ceils[{k}][{j}]"));
        }
    }
    let wd = rows("doors");
    accs.eq(p.doors.len(), wd.len(), || format!("{at} doors"));
    for (k, (a, b)) in p.doors.iter().zip(&wd).enumerate() {
        for (j, v) in [a.id as f64, a.u, a.v, a.y, a.w, a.h].iter().enumerate() {
            acc.val(*v, &b[j], || format!("{at}.doors[{k}][{j}]"));
        }
        accs.eq(a.ax.to_string(), b[6].as_str().unwrap().to_string(), || format!("{at}.doors[{k}].ax"));
        acc.val(a.hinge, &b[7], || format!("{at}.doors[{k}].hinge"));
        acc.val(a.swing, &b[8], || format!("{at}.doors[{k}].swing"));
        accs.eq(a.kind, b[9].as_str().unwrap(), || format!("{at}.doors[{k}].kind"));
        acc.val(a.c, &b[10], || format!("{at}.doors[{k}].c"));
        acc.val(a.out.unwrap_or(0.0), &b[11], || format!("{at}.doors[{k}].out"));
    }
    let wfu = rows("furn");
    accs.eq(p.furn.len(), wfu.len(), || format!("{at} furniture"));
    for (k, (a, b)) in p.furn.iter().zip(&wfu).enumerate() {
        accs.eq(a.k, b["k"].as_str().unwrap(), || format!("{at}.furn[{k}].k"));
        for (j, (v, key)) in [(a.u, "u"), (a.v, "v"), (a.y, "y"), (a.yaw, "yaw")].iter().enumerate() {
            acc.val(*v, &b[*key], || format!("{at}.furn[{k}].{j}"));
        }
        let o = b["o"].as_object().unwrap();
        accs.eq(a.o.len(), o.len(), || format!("{at}.furn[{k}] ({}) options", a.k));
        for (key, v) in &a.o {
            match v {
                P::N(x) => acc.val(*x, &o[*key], || format!("{at}.furn[{k}].o.{key}")),
                P::S(s) => accs.eq(*s, o[*key].as_str().unwrap_or("?"), || format!("{at}.furn[{k}].o.{key}")),
                P::B(t) => accs.eq(*t, o[*key].as_bool().unwrap_or(!t), || format!("{at}.furn[{k}].o.{key}")),
            }
        }
    }
    let ws = rows("solid");
    accs.eq(p.solid.len(), ws.len(), || format!("{at} solid"));
    for (k, (a, b)) in p.solid.iter().zip(&ws).enumerate() {
        for (j, v) in [a.u0, a.u1, a.v0, a.v1, a.y0, a.y1].iter().enumerate() {
            acc.val(*v, &b[j], || format!("{at}.solid[{k}][{j}]"));
        }
    }
    let wl = rows("lights");
    accs.eq(p.lights.len(), wl.len(), || format!("{at} lights"));
    for (k, (a, b)) in p.lights.iter().zip(&wl).enumerate() {
        for j in 0..3 {
            acc.val(a[j], &b[j], || format!("{at}.lights[{k}][{j}]"));
        }
    }
}

/// worldsolidbench's push: a walker circle pushed out of every part near it (ground.js pushBox / pushCircle maths).
fn push(o: &mut [f64; 5], parts: &[SPart]) {
    let [ox, oz, r, y0, y1] = *o;
    let (mut x, mut z) = (ox, oz);
    for b in parts {
        if y1 < b.y0 || y0 > b.y1 {
            continue;
        }
        if let Some(br) = b.r {
            let (dx, dz) = (x - b.x, z - b.z);
            let d = dx.hypot(dz);
            let m = r + br;
            if d < m {
                let dd = if d == 0.0 { 1.0 } else { d };
                x = b.x + dx / dd * m;
                z = b.z + dz / dd * m;
            }
            continue;
        }
        let (c, s) = (b.yaw.cos(), b.yaw.sin());
        let (dx, dz) = (x - b.x, z - b.z);
        let lx = dx * c - dz * s;
        let lz = dx * s + dz * c;
        let qx = (-b.hw).max(b.hw.min(lx));
        let qz = (-b.hl).max(b.hl.min(lz));
        let (ex, ez) = (lx - qx, lz - qz);
        let d = ex.hypot(ez);
        if d >= r {
            continue;
        }
        let (nlx, nlz, pen) = if d > 1e-6 {
            (ex / d, ez / d, r - d)
        } else {
            let fx = b.hw - lx.abs();
            let fz = b.hl - lz.abs();
            let sg = |v: f64| {
                if v > 0.0 {
                    1.0
                } else if v < 0.0 {
                    -1.0
                } else {
                    1.0
                }
            };
            if fx < fz { (sg(lx), 0.0, fx + r) } else { (0.0, sg(lz), fz + r) }
        };
        x += (nlx * c + nlz * s) * pen;
        z += (-nlx * s + nlz * c) * pen;
    }
    o[0] = x;
    o[1] = z;
}

#[test]
fn solid_script_matches() {
    let g = Golden::load("world/solid.json");
    let mut net = Net::new();
    let dmg_holder = std::cell::RefCell::new(Damage::new());
    let mut solid = Solid::new(None, None);
    let mut hf = |n: &mut Net, x: f64, z: f64| n.island_h(x, z);
    let mut acc = Acc::new("solid (numbers)", Tol::DEFAULT);
    let mut accs = Acc::new("solid (kinds, counts, flags)", Tol::EXACT);
    let (cx, cz) = (3600.0, 1800.0);

    // ---- 1 the town and its plans
    net.ensure(cx, cz);
    let mut towns: Vec<usize> = Vec::new();
    for j in -3..=3 {
        for i in -3..=3 {
            if let Some(s) = net.settlement_of((cx / CELL).floor() as i64 + i, (cz / CELL).floor() as i64 + j)
                && !towns.contains(&s)
            {
                towns.push(s);
            }
        }
    }
    let c = g.case("town");
    let rank = |s: Size| match s {
        Size::Town => 0,
        Size::Village => 1,
        Size::Hamlet => 2,
    };
    towns.sort_by_key(|&s| rank(net.settlements[s].size)); // stable, as V8's (the JS sorts in place before the export)
    let ids: Vec<String> = towns.iter().map(|&s| net.settlements[s].id.clone()).collect();
    let wids: Vec<String> =
        c["input"]["towns"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
    accs.eq(ids, wids, || "towns near the probe, sorted by size".into());
    let town = towns[0];
    accs.eq(net.settlements[town].id.as_str(), c["output"]["town"].as_str().unwrap(), || "the town".into());
    let items: Vec<Item> = net.town_items(town).to_vec();
    accs.eq(items.len() as f64, c["output"]["items"].as_f64().unwrap(), || "town items".into());
    let mut k = 0;
    let wplans = c["output"]["plans"].as_array().unwrap();
    for it in &items {
        let mut h = |x: f64, z: f64| net.island_h(x, z);
        let Some(p) = solid.plans.plan_of(it, Some(&mut h)) else { continue };
        let p = p.clone();
        let Some(w) = wplans.get(k) else {
            accs.eq(k, wplans.len(), || "more plans than the JS".into());
            break;
        };
        accs.eq(bld_key(it), w["bldKey"].as_str().unwrap().to_string(), || format!("plan {k} bldKey"));
        let d = bld_dims(it);
        for (j, (v, key)) in [(d.w, "w"), (d.d, "d"), (d.h, "H"), (d.rh, "rh")].iter().enumerate() {
            acc.val(*v, &w["dims"][*key], || format!("plan {k} dims {j}"));
        }
        plan_cmp(&mut acc, &mut accs, &p, &w["plan"], &format!("plan {k} ({})", it.t));
        k += 1;
    }
    accs.eq(k, wplans.len(), || "plans".into());

    // ---- 2 its colliders
    for (n, w) in g.case("near/town")["output"]["nears"].as_array().unwrap().iter().enumerate() {
        let f = |key: &str| w[key].as_f64().unwrap();
        let got = solid.near(&mut net, &dmg_holder.borrow(), &mut hf, f("x"), f("z"), f("r"));
        parts_cmp(&mut acc, &mut accs, &got, &w["parts"], &format!("near[{n}]"));
    }

    // ---- 3 a field
    {
        let mut farm = None;
        'outer: for j in -12..=12 {
            for i in -12..=12 {
                if let Some(f) = net.farm_of((cx / FARM_CELL).floor() as i64 + i, (cz / FARM_CELL).floor() as i64 + j)
                    && !net.farms[f].fields.is_empty()
                {
                    farm = Some(f);
                    break 'outer;
                }
            }
        }
        let c = g.case("field");
        let farm = farm.unwrap();
        accs.eq(net.farms[farm].id.as_str(), c["input"]["farm"].as_str().unwrap(), || "the farm".into());
        let fl = net.farms[farm].fields[0];
        let got = solid.near(&mut net, &dmg_holder.borrow(), &mut hf, fl.x, fl.z, fl.w.max(fl.d));
        parts_cmp(&mut acc, &mut accs, &got, &c["output"]["near"], "field near");
        let gates = solid.gates_near(&mut net, &dmg_holder.borrow(), &mut hf, fl.x, fl.z, 200.0);
        let wg = c["output"]["gates"].as_array().unwrap();
        accs.eq(gates.len(), wg.len(), || "gates".into());
        for (k, (&d, w)) in gates.iter().zip(wg).enumerate() {
            let dd = &solid.doors.all[d];
            accs.eq(dd.key.as_str(), w[0].as_str().unwrap(), || format!("gate {k} key"));
            for (j, v) in [
                dd.cx,
                dd.cz,
                dd.cy,
                dd.part.x,
                dd.part.z,
                dd.part.yaw,
                dd.part.hw,
                dd.part.hl,
                dd.d.w,
                dd.part.y0,
                dd.part.y1,
            ]
            .iter()
            .enumerate()
            {
                acc.val(*v, &w[1 + j], || format!("gate {k} [{j}]"));
            }
        }
    }

    // ---- 4 a bridge
    {
        let c = g.case("bridge");
        let wild = |x: f64, z: f64| x.abs().max(z.abs()) > BOUND + 300.0 + 400.0;
        let mut br = None;
        'roads: for ri in 0..net.roads.len() {
            for i in 0..net.roads[ri].xs.len().saturating_sub(1) {
                let (xs, zs, ys, b) = (&net.roads[ri].xs, &net.roads[ri].zs, &net.roads[ri].ys, &net.roads[ri].br);
                if b[i] == 0 || b[i + 1] == 0 {
                    continue;
                }
                let (mx, mz) = ((xs[i] as f64 + xs[i + 1] as f64) / 2.0, (zs[i] as f64 + zs[i + 1] as f64) / 2.0);
                let deck = (ys[i] as f64 + ys[i + 1] as f64) / 2.0;
                if !wild(mx, mz) {
                    continue;
                }
                if deck - net.island_h(mx, mz).max(0.0) > 3.0 {
                    br = Some((ri, i));
                    break 'roads;
                }
            }
        }
        let (ri, i) = br.unwrap();
        accs.eq(
            (ri as f64, i as f64),
            (c["input"]["road"].as_f64().unwrap(), c["input"]["i"].as_f64().unwrap()),
            || "the bridge".into(),
        );
        let r = net.roads[ri].clone();
        let (x, z) = ((r.xs[i] as f64 + r.xs[i + 1] as f64) / 2.0, (r.zs[i] as f64 + r.zs[i + 1] as f64) / 2.0);
        let deck = (r.ys[i] as f64 + r.ys[i + 1] as f64) / 2.0;
        let gr = net.island_h(x, z);
        let o = &c["output"];
        acc.val(gr, &o["g"], || "bridge ground".into());
        let fl = solid.floor(&mut net, &dmg_holder.borrow(), &mut hf, x, z, deck + 0.5, 0.45);
        acc.val(fl.unwrap_or(f64::NAN), &o["floor"], || "bridge deck floor".into());
        let under = solid.floor(&mut net, &dmg_holder.borrow(), &mut hf, x, z, gr.max(0.0) + 0.1, 0.45);
        accs.eq(under.is_none(), o["under"].is_null(), || "under the bridge".into());
        let near = solid.near(&mut net, &dmg_holder.borrow(), &mut hf, x, z, 8.0);
        parts_cmp(&mut acc, &mut accs, &near, &o["near"], "bridge near");
        accs.eq(Solid::surface(&mut net, x, z).unwrap_or(""), o["surface"].as_str().unwrap_or(""), || {
            "bridge surface".into()
        });
        // worldsolidbench 3
        assert!(
            fl.is_some_and(|f| (f - deck).abs() < 0.4) && deck - gr.max(0.0) > 1.0,
            "a bridge deck is a floor above the ground / sea under it"
        );
        assert!(under.is_none_or(|u| u < deck - 1.0), "under the bridge you are under it (no floor from below)");
        assert!(near.iter().filter(|p| p.t == "parapet").count() >= 2, "the bridge has parapets");
        assert!(Solid::surface(&mut net, x, z).is_some(), "the deck is a road surface");
    }

    // ---- 5 point queries
    {
        let c = g.case("points");
        let o = &c["output"];
        for (k, p) in c["input"]["xzy"].as_array().unwrap().iter().enumerate() {
            let p = f64s(p);
            let fl = solid.floor(&mut net, &dmg_holder.borrow(), &mut hf, p[0], p[1], p[2], 0.45);
            let w = &o["floor"][k];
            accs.eq(fl.is_some(), !w.is_null(), || format!("floor[{k}]?"));
            if let (Some(f), false) = (fl, w.is_null()) {
                acc.val(f, w, || format!("floor[{k}]"));
            }
            let st = solid.stair_at(&mut net, &dmg_holder.borrow(), &mut hf, p[0], p[1], p[2]);
            accs.eq(st as u8 as f64, o["stair"][k].as_f64().unwrap(), || format!("stairAt[{k}]"));
            accs.eq(Solid::surface(&mut net, p[0], p[1]).unwrap_or(""), o["surface"][k].as_str().unwrap(), || {
                format!("surface[{k}]")
            });
        }
        let ts = &net.settlements[town];
        let (tx, tz) = (ts.x, ts.z);
        let rooms = solid.rooms_near(&mut net, &dmg_holder.borrow(), &mut hf, tx, tz, 120.0);
        let wr = o["rooms"].as_array().unwrap();
        accs.eq(rooms.len(), wr.len(), || "roomsNear".into());
        for (k, (rm, w)) in rooms.iter().zip(wr).enumerate() {
            accs.eq(rm.0.t, w[0].as_str().unwrap(), || format!("room {k} type"));
            acc.val(rm.0.x, &w[1], || format!("room {k} x"));
            accs.eq(rm.1.as_str(), w[3].as_str().unwrap(), || format!("room {k} key"));
        }
    }

    // ---- 6 a door sequence on a fresh door world
    {
        let c = g.case("doors");
        let it = items.iter().find(|i| i.t == "house").unwrap().clone();
        let mut h = |x: f64, z: f64| net.island_h(x, z);
        let p = solid.plans.plan_of(&it, Some(&mut h)).unwrap().clone();
        accs.eq(p.key.as_str(), c["input"]["key"].as_str().unwrap(), || "door plan".into());
        let mut dw = Doors::new();
        let host = Host::new(it.x, it.z, yaw_of(&it), it.num("y"));
        let ds: Vec<usize> = p.doors.iter().map(|d| dw.register(&format!("{}#{}", p.key, d.id), *d, host)).collect();
        let frames = c["output"]["frames"].as_array().unwrap();
        let mut fi = 0;
        let mut snap = |dw: &mut Doors, acc: &mut Acc, accs: &mut Acc| {
            let w = &frames[fi];
            for (k, &d) in ds.iter().enumerate() {
                let dd = &dw.all[d];
                let row = &w["doors"][k];
                for (j, v) in [
                    dd.a,
                    dd.want,
                    dd.dogs,
                    dd.cx,
                    dd.cz,
                    dd.cy,
                    dd.part.x,
                    dd.part.z,
                    dd.part.yaw,
                    dd.part.hw,
                    dd.part.hl,
                    dd.d.w,
                    dd.part.y0,
                    dd.part.y1,
                ]
                .iter()
                .enumerate()
                {
                    acc.val(*v, &row[j], || format!("doors frame {} door {k} [{j}]", w["tag"]));
                }
            }
            let ev: Vec<[f64; 4]> = dw
                .events
                .drain(..)
                .map(|e| {
                    [
                        ds.iter().position(|&x| x == e.door).unwrap() as f64,
                        e.open as u8 as f64,
                        e.locked as u8 as f64,
                        e.shut as u8 as f64,
                    ]
                })
                .collect();
            let we: Vec<[f64; 4]> = w["events"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| {
                    let e = f64s(e);
                    [e[0], e[1], e[2], e[3]]
                })
                .collect();
            accs.eq(ev, we, || format!("doors frame {} events", w["tag"]));
            fi += 1;
        };
        snap(&mut dw, &mut acc, &mut accs);
        dw.open(ds[0]);
        if ds.len() > 1 {
            dw.toggle(ds[1]);
        }
        snap(&mut dw, &mut acc, &mut accs);
        for _ in 0..14 {
            dw.step(0.1);
            snap(&mut dw, &mut acc, &mut accs);
        }
        dw.close(ds[0]);
        dw.set(ds[ds.len() - 1], true);
        snap(&mut dw, &mut acc, &mut accs);
        for _ in 0..12 {
            dw.step(0.13);
            snap(&mut dw, &mut acc, &mut accs);
        }
        for (k, w) in c["output"]["nearest"].as_array().unwrap().iter().enumerate() {
            let w = f64s(w);
            let d = dw.nearest(w[0], w[1], w[2], w[3].cos(), w[3].sin(), 1.9);
            accs.eq(d.map_or(-1.0, |d| ds.iter().position(|&x| x == d).unwrap() as f64), w[4], || {
                format!("nearest[{k}]")
            });
        }
    }

    // ---- 7 a house destroyed: its chunk rebuilt from the rubble
    {
        let c = g.case("destroyed");
        let it = items.iter().find(|i| i.t == "house").unwrap().clone();
        let d = bld_dims(&it);
        let b = Bld {
            k: bld_key(&it),
            t: it.t.into(),
            x: it.x,
            y: it.num("y"),
            z: it.z,
            yaw: yaw_of(&it),
            w: d.w,
            d: d.d,
            h: d.h + d.rh,
            dz: d.dz,
        };
        let before = solid.near(&mut net, &dmg_holder.borrow(), &mut hf, it.x, it.z, 2.0);
        parts_cmp(&mut acc, &mut accs, &before, &c["output"]["before"], "before");
        dmg_holder.borrow_mut().set(&b, Cond::Destroyed);
        solid.on_destroyed(b.x, b.z);
        let after = solid.near(&mut net, &dmg_holder.borrow(), &mut hf, it.x, it.z, 2.0);
        parts_cmp(&mut acc, &mut accs, &after, &c["output"]["after"], "after");
        accs.eq(solid.chunks_built as f64, c["output"]["chunks"].as_f64().unwrap(), || "chunks built".into());
        // worldpolishbench: the colliders become a heap of rubble (rooms gone), low and soft
        let rub: Vec<&SPart> = after.iter().filter(|p| p.t == "rubble").collect();
        assert!(
            !before.is_empty() && rub.len() == 1 && !after.iter().any(|p| p.room && p.t == "house"),
            "the colliders become a heap of rubble"
        );
        assert!(rub[0].soft && rub[0].y1 - b.y < 1.0, "the rubble is low and soft (tanks push through)");
    }

    let ok = acc.report() & accs.report();
    assert!(ok, "the replay differs from the JS (see above)");
}

/// tools/worldsolidbench.mjs 1-2: a town's houses stop a walker at the wall; the churchyard; a field's walls.
#[test]
fn worldsolidbench() {
    let mut net = Net::new();
    let dmg = Damage::new();
    let mut solid = Solid::new(None, None);
    let mut hf = |n: &mut Net, x: f64, z: f64| n.island_h(x, z);
    let (cx, cz) = (3600.0, 1800.0);
    net.ensure(cx, cz);
    let mut towns: Vec<usize> = Vec::new();
    for j in -3..=3 {
        for i in -3..=3 {
            if let Some(s) = net.settlement_of((cx / CELL).floor() as i64 + i, (cz / CELL).floor() as i64 + j)
                && !towns.contains(&s)
            {
                towns.push(s);
            }
        }
    }
    towns.sort_by_key(|&s| match net.settlements[s].size {
        Size::Town => 0,
        Size::Village => 1,
        Size::Hamlet => 2,
    });
    let town = towns[0];
    let items: Vec<Item> = net.town_items(town).to_vec();
    let houses: Vec<&Item> = items.iter().filter(|i| matches!(i.t, "house" | "terrace" | "cottage")).collect();
    let (tx, tz) = (net.settlements[town].x, net.settlements[town].z);
    let t0 = std::time::Instant::now();
    solid.near(&mut net, &dmg, &mut hf, tx, tz, 3.0);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert!(houses.len() > 3, "the town has houses");
    assert!(ms < 600.0, "building the colliders of the town chunk ({ms:.0} ms)");
    let (mut stopped, mut tried) = (0, 0);
    for h in houses.iter().take(20) {
        let yaw = h.num("yaw");
        let (fx, fz) = (yaw.sin(), yaw.cos());
        let d = h.num("d");
        let y = h.num("y");
        let mut o = [h.x + fx * (d / 2.0 + 3.0), h.z + fz * (d / 2.0 + 3.0), 0.4, y + 0.25, y + 1.8];
        for _ in 0..80 {
            o[0] -= fx * 0.1;
            o[1] -= fz * 0.1;
            let parts = solid.near(&mut net, &dmg, &mut hf, o[0], o[1], 2.0);
            push(&mut o, &parts);
        }
        let dist = (o[0] - h.x) * fx + (o[1] - h.z) * fz;
        tried += 1;
        if dist > d / 2.0 + 0.3 {
            stopped += 1;
        }
    }
    println!("walking at a house front: {stopped} / {tried} stopped at the wall");
    assert_eq!(stopped, tried, "walking at a house front stops at the wall (never inside)");
    if let Some(ch) = items.iter().find(|i| i.t == "church") {
        let y = ch.num("y");
        let mut o = [ch.x, ch.z + 30.0, 0.4, y + 0.25, y + 1.8];
        for _ in 0..300 {
            o[1] -= 0.1;
            let parts = solid.near(&mut net, &dmg, &mut hf, o[0], o[1], 2.0);
            push(&mut o, &parts);
        }
        assert!(o[1] > ch.z + 4.0, "the churchyard wall / church stops a walker");
    }
    let mut farm = None;
    'outer: for j in -12..=12 {
        for i in -12..=12 {
            if let Some(f) = net.farm_of((cx / FARM_CELL).floor() as i64 + i, (cz / FARM_CELL).floor() as i64 + j)
                && !net.farms[f].fields.is_empty()
            {
                farm = Some(f);
                break 'outer;
            }
        }
    }
    let fl = net.farms[farm.expect("a farm")].fields[0];
    let walls = solid
        .near(&mut net, &dmg, &mut hf, fl.x, fl.z, fl.w.max(fl.d))
        .into_iter()
        .filter(|p| p.t == "wall" || p.t == "hedge")
        .count();
    assert!(walls >= 4, "a field has walls / hedges round it ({walls})");
    let _ = P::B(true);
}

/// The other building types' plans (golden step 8): church, barn, boat shed from the towns and farms near the probe,
/// a quonset barracks, a filling station and garages (synthetic items).
#[test]
fn plans_of_every_type_match() {
    let g = Golden::load("world/solid.json");
    let mut net = Net::new();
    let mut solid = Solid::new(None, None);
    let (cx, cz) = (3600.0, 1800.0);
    // the same generation as the script's steps 1-7 would leave is not needed: plans read only their item (and the
    // ground in front of the door, which is the same whatever was generated first: the cells round the probe are ready)
    net.ensure(cx, cz);
    let mut acc = Acc::new("plans by type (numbers)", Tol::DEFAULT);
    let mut accs = Acc::new("plans by type (kinds, counts)", Tol::EXACT);
    let c = g.case("plans/types");
    let mut pool: Vec<Item> = Vec::new();
    let mut towns: Vec<usize> = Vec::new();
    for j in -3..=3 {
        for i in -3..=3 {
            if let Some(s) = net.settlement_of((cx / CELL).floor() as i64 + i, (cz / CELL).floor() as i64 + j)
                && !towns.contains(&s)
            {
                towns.push(s);
            }
        }
    }
    towns.sort_by(|&a, &b| net.settlements[a].id.cmp(&net.settlements[b].id));
    for s in towns {
        pool.extend(net.town_items(s).iter().cloned());
    }
    for f in net.farms_in(cx - 3000.0, cz - 3000.0, cx + 3000.0, cz + 3000.0) {
        pool.extend(net.farm_items(f).iter().cloned());
    }
    let mut seen = std::collections::HashMap::new();
    let mut items: Vec<Item> = Vec::new();
    for it in pool {
        if !["church", "petrol", "barn", "boatshed", "garage"].contains(&it.t) {
            continue;
        }
        let n = seen.entry(it.t).or_insert(0);
        *n += 1;
        if *n > 4 {
            continue;
        }
        items.push(it);
    }
    items.push(Item::new("barracks", -1480.5, 1530.25).n("y", 9.4).n("yaw", 0.7).n("seed", 12345.0));
    for (t, seed) in [("petrol", 777.0), ("garage", 1.0), ("garage", 2.0), ("garage", 3.0), ("garage", 4.0)] {
        items.push(
            Item::new(t, 5000.5 + seed * 40.0, 3000.25)
                .n("y", 30.1)
                .n("yaw", -0.4 * seed)
                .n("seed", seed)
                .n("w", 3.2)
                .n("d", 5.5),
        );
    }
    let wp = c["output"]["plans"].as_array().unwrap();
    accs.eq(items.len(), wp.len(), || "plans".into());
    for (k, (it, w)) in items.iter().zip(wp).enumerate() {
        accs.eq(it.t, w["item"][0].as_str().unwrap(), || format!("plan {k} type"));
        let mut h = |x: f64, z: f64| net.island_h(x, z);
        let p = solid.plans.plan_of(it, Some(&mut h)).unwrap().clone();
        plan_cmp(&mut acc, &mut accs, &p, &w["plan"], &format!("plan {k} ({})", it.t));
    }
    let ok = acc.report() & accs.report();
    assert!(ok, "plans differ from the JS");
}

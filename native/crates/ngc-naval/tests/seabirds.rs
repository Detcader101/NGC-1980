//! seabirds.js against the JS: native/golden/naval/seabirds.json (exporter tools/golden/naval/seabirds.mjs). Every
//! recorded update ONE step from the JS's state (the birds, the clocks, the generator's state, the stats) over the live
//! sea (the ported surface at the recorded phases); the birds, the events, the stats and B.hash after it.
//! `cargo test -p ngc-naval --test seabirds -- --nocapture`

mod common;
use common::*;
use ngc_golden::{Acc, Golden, Tol, Value, f64s};
use ngc_naval::seabirds::*;
use ngc_naval::seamotion::{Lcg, sea_elevation_slope};

fn bird_of(b: &Value) -> Bird {
    Bird {
        sp: b["sp"].as_u64().unwrap() as usize,
        x: num(&b["x"]),
        y: num(&b["y"]),
        z: num(&b["z"]),
        vx: num(&b["vx"]),
        vy: num(&b["vy"]),
        vz: num(&b["vz"]),
        st: BirdState::from_index(b["st"].as_u64().unwrap() as usize),
        t: num(&b["t"]),
        f: num(&b["f"]),
        fx: num(&b["fx"]),
        fz: num(&b["fz"]),
        ph: num(&b["ph"]),
        amp: num(&b["amp"]),
        fold: num(&b["fold"]),
        roll: num(&b["roll"]),
        fade: num(&b["fade"]),
        orbit: num(&b["orbit"]),
        dir: num(&b["dir"]),
        alt: num(&b["alt"]),
        u: num(&b["u"]),
        next: num(&b["next"]),
        sit_y: num(&b["sitY"]),
        flush_t: num(&b["flushT"]),
        yaw: num(&b["yaw"]),
        pitch: num(&b["pitch"]),
        ex: num(&b["ex"]),
        ez: num(&b["ez"]),
        tx: num(&b["tx"]),
        tz: num(&b["tz"]),
        hy: num(&b["hy"]),
        dep: num(&b["dep"]),
        sit_t: num(&b["sitT"]),
    }
}

#[test]
fn seabirds_one_update() {
    let g = Golden::load("naval/seabirds.json");
    let mut acc = Acc::new("seabirds: one update from each recorded state (Tol::DEFAULT)", Tol::DEFAULT);
    let mut ex = Acc::new("seabirds: states, counts, events, the generator (EXACT)", Tol::EXACT);
    let t = &g.case("tables")["output"];
    for (i, s) in BIRD_SPECIES.iter().enumerate() {
        let w = &t["BIRD_SPECIES"][i];
        ex.eq(s.key, w["key"].as_str().unwrap(), || format!("species {i}"));
        for (n, v) in [("span", s.span), ("len", s.len), ("cruise", s.cruise), ("flapHz", s.flap_hz)] {
            ex.val(v, &w[n], || format!("{}.{n}", s.key));
        }
        ex.eq(s.orbit.to_vec(), f64s(&w["orbit"]), || format!("{}.orbit", s.key));
        ex.eq((s.feed, s.sits), (w["feed"].as_str().unwrap(), w["sits"].as_bool().unwrap()), || {
            format!("{}.feed", s.key)
        });
    }
    ex.eq(MAX as u64, t["BIRDS"]["MAX"].as_u64().unwrap(), || "BIRDS.MAX".into());
    let mut n = 0;
    for c in g.cases().filter(|c| c["name"] != "tables") {
        let name = c["name"].as_str().unwrap();
        let mut sea = sea_of(&c["input"]["sea"]);
        let with_surf = c["input"]["surf"].as_bool().unwrap();
        for (k, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}#{k}");
            let b = &s["before"];
            for (j, ph) in f64s(&b["seaPh"]).iter().enumerate() {
                sea.all[j].ph = *ph;
            }
            let mut sb = SeaBirds::new(1.0);
            sb.birds = b["birds"].as_array().unwrap().iter().map(bird_of).collect();
            sb.t = num(&b["t"]);
            sb.spawn_t = opt(&b["spawnT"]);
            sb.r = Lcg { s: b["r"].as_u64().unwrap() as u32 };
            sb.light = num(&b["light"]);
            sb.sea = num(&b["sea"]);
            sb.max = 18;
            let st = &b["stats"];
            sb.stats = BirdStats {
                spawned: st["spawned"].as_u64().unwrap() as u32,
                plunges: st["plunges"].as_u64().unwrap() as u32,
                dips: st["dips"].as_u64().unwrap() as u32,
                flushed: st["flushed"].as_u64().unwrap() as u32,
                left: st["left"].as_u64().unwrap() as u32,
            };
            let foci: Vec<Focus> = s["foci"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| Focus {
                    id: num(&f["id"]),
                    kind: f["kind"].as_str().unwrap().into(),
                    x: num(&f["x"]),
                    z: num(&f["z"]),
                    k: num(&f["k"]),
                    r: opt(&f["r"]),
                    vx: opt(&f["vx"]),
                    vz: opt(&f["vz"]),
                })
                .collect();
            let threats: Vec<BirdThreat> = s["threats"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| BirdThreat { x: num(&t["x"]), y: num(&t["y"]), z: num(&t["z"]), r: num(&t["r"]) })
                .collect();
            let surf = |x: f64, z: f64| {
                let o = sea_elevation_slope(&sea, x, z);
                (o.e, o.sx, o.sz)
            };
            sb.update(
                num(&s["dt"]),
                (num(&s["cam"]["x"]), num(&s["cam"]["z"])),
                &foci,
                &threats,
                if with_surf { Some(&surf) } else { None },
            );
            let a = &s["after"];
            let wb = a["birds"].as_array().unwrap();
            ex.eq(sb.birds.len(), wb.len(), || format!("{at}.birds.len"));
            for (i, (bb, w)) in sb.birds.iter().zip(wb).enumerate() {
                let wbird = bird_of(w);
                ex.eq((bb.sp, bb.st), (wbird.sp, wbird.st), || format!("{at}.b{i}.sp/st"));
                for (nm, g, x) in [
                    ("x", bb.x, wbird.x),
                    ("y", bb.y, wbird.y),
                    ("z", bb.z, wbird.z),
                    ("vx", bb.vx, wbird.vx),
                    ("vy", bb.vy, wbird.vy),
                    ("vz", bb.vz, wbird.vz),
                    ("t", bb.t, wbird.t),
                    ("ph", bb.ph, wbird.ph),
                    ("amp", bb.amp, wbird.amp),
                    ("fold", bb.fold, wbird.fold),
                    ("roll", bb.roll, wbird.roll),
                    ("fade", bb.fade, wbird.fade),
                    ("orbit", bb.orbit, wbird.orbit),
                    ("alt", bb.alt, wbird.alt),
                    ("next", bb.next, wbird.next),
                    ("flushT", bb.flush_t, wbird.flush_t),
                    ("yaw", bb.yaw, wbird.yaw),
                    ("pitch", bb.pitch, wbird.pitch),
                    ("ex", bb.ex, wbird.ex),
                    ("tx", bb.tx, wbird.tx),
                    ("tz", bb.tz, wbird.tz),
                    ("hy", bb.hy, wbird.hy),
                    ("dep", bb.dep, wbird.dep),
                    ("sitT", bb.sit_t, wbird.sit_t),
                    ("fx", bb.fx, wbird.fx),
                ] {
                    acc.num(g, x, || format!("{at}.b{i}.{nm}"));
                }
            }
            ex.num(sb.t, num(&a["t"]), || format!("{at}.t"));
            ex.eq(sb.spawn_t, opt(&a["spawnT"]), || format!("{at}.spawnT"));
            ex.eq(sb.r.s as u64, a["r"].as_u64().unwrap(), || format!("{at}.r"));
            let st = &a["stats"];
            ex.eq(
                (sb.stats.spawned, sb.stats.plunges, sb.stats.dips, sb.stats.flushed, sb.stats.left),
                (
                    st["spawned"].as_u64().unwrap() as u32,
                    st["plunges"].as_u64().unwrap() as u32,
                    st["dips"].as_u64().unwrap() as u32,
                    st["flushed"].as_u64().unwrap() as u32,
                    st["left"].as_u64().unwrap() as u32,
                ),
                || format!("{at}.stats"),
            );
            let we = a["events"].as_array().unwrap();
            ex.eq(sb.events.len(), we.len(), || format!("{at}.events.len"));
            for (e, w) in sb.events.iter().zip(we) {
                ex.eq((e.kind, e.sp as u64), (w["kind"].as_str().unwrap(), w["sp"].as_u64().unwrap()), || {
                    format!("{at}.event")
                });
                acc.num(e.x, num(&w["x"]), || format!("{at}.event.x"));
                acc.num(e.y, num(&w["y"]), || format!("{at}.event.y"));
            }
            ex.eq(sb.hash() as i64, a["hash"].as_i64().unwrap(), || format!("{at}.hash"));
            n += 1;
        }
    }
    println!("seabirds: {n} updates");
    assert!(ex.report() & acc.report());
}

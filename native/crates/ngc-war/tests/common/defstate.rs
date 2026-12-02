//! An air defence state as the exporters record it (tools/golden/war/defence.mjs, update.mjs) -> `Defence`, and the
//! comparison of a stepped defence with the JS's state after.
use super::Acc;
use ngc_core::three::{Euler, Order, Quaternion, Vector3};
use ngc_golden::{Value, f64s};
use ngc_war::defence::brain::{BeamSt, BeamState, DefUnit, Defence, Flash, Foe, FoeKey, Missile, Mode, Track};
use ngc_war::defence::cm::{Chaff, Cm, Flare, Smoke, Threat};
use ngc_war::defence::sa2::{LState, LdState};
use ngc_war::defence::samfx::{Drop, SamVis};
use ngc_war::defence::tune;

pub fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
pub fn q4(v: &Value) -> Quaternion {
    let a = f64s(v);
    Quaternion::new(a[0], a[1], a[2], a[3])
}
pub fn on(v: &Value) -> Option<f64> {
    v.as_f64()
}
pub fn key_of(v: &Value) -> Option<FoeKey> {
    match v {
        Value::Null => None,
        Value::String(s) if s == "P" => Some(FoeKey::Player),
        Value::String(s) if s == "S" => Some(FoeKey::Sky),
        v => Some(FoeKey::Unit(v.as_u64().unwrap())),
    }
}

pub fn foe_of(f: &Value) -> Foe {
    let key = match &f["key"] {
        Value::String(s) if s == "P" => FoeKey::Player,
        Value::String(_) => FoeKey::Sky,
        v => FoeKey::Unit(v.as_u64().unwrap()),
    };
    Foe {
        key,
        p: v3(&f["p"]),
        v: v3(&f["v"]),
        hp: on(&f["hp"]),
        r: on(&f["r"]),
        vis: on(&f["vis"]),
        dead: f["dead"].as_bool().unwrap(),
        dying: f["dying"].as_bool().unwrap(),
        gone: f["gone"].as_bool().unwrap(),
    }
}

pub fn mode(s: &str) -> Mode {
    match s {
        "search" => Mode::Search,
        "track" => Mode::Track,
        _ => Mode::Cool,
    }
}
pub fn beam_st(s: &str) -> BeamSt {
    match s {
        "idle" => BeamSt::Idle,
        "charge" => BeamSt::Charge,
        "on" => BeamSt::On,
        _ => BeamSt::Cool,
    }
}
pub fn blocked(s: &str) -> &'static str {
    match s {
        "ground" => "ground",
        "smoke" => "smoke",
        "target" => "target",
        _ => "",
    }
}
pub fn lstate(s: &str) -> LState {
    match s {
        "ready" => LState::Ready,
        "aim" => LState::Aim,
        "fired" => LState::Fired,
        "empty" => LState::Empty,
        "load" => LState::Load,
        _ => LState::Off,
    }
}
pub fn ldstate(s: &str) -> LdState {
    match s {
        "park" => LdState::Park,
        "out" => LdState::Out,
        "back" => LdState::Back,
        "slide" => LdState::Slide,
        _ => LdState::Home,
    }
}
pub fn ty_of(s: &str) -> &'static str {
    tune::def(s).key
}
pub fn vis_of(v: &Value) -> Option<SamVis> {
    if v.is_null() {
        return None;
    }
    let mut s = SamVis::new(v["kind"].as_str().unwrap(), true, None);
    s.age = v["age"].as_f64().unwrap();
    s.last_set = v["lastSet"].as_bool().unwrap();
    s.done = v["done"].as_bool().unwrap();
    s.dead = v["dead"].as_bool().unwrap();
    s.staged = v["staged"].as_bool().unwrap();
    s.smoke_acc = v["smokeAcc"].as_f64().unwrap();
    s.last_p = v3(&v["lastP"]);
    s.drop = if v["drop"].is_null() {
        None
    } else {
        Some(Drop { p: v3(&v["drop"]["p"]), v: v3(&v["drop"]["v"]), t: v["drop"]["t"].as_f64().unwrap() })
    };
    Some(s)
}

/// The defence from a recorded state.
pub fn defence_of(st: &Value) -> Defence {
    let mut def = Defence::new();
    def.launch_feed_t = st["launchFeedT"].as_f64().unwrap();
    def.decoy_feed_t = st["decoyFeedT"].as_f64().unwrap();
    for u in st["units"].as_array().unwrap() {
        def.units.push(def_unit_of(u));
    }
    defence_rest(&mut def, st);
    def
}

/// One recorded defence unit.
pub fn def_unit_of(u: &Value) -> DefUnit {
    {
        let ty = ty_of(u["type"].as_str().unwrap());
        let mut x = DefUnit::new(u["id"].as_u64().unwrap(), ty, u["side"].as_u64().unwrap() as u8);
        x.dead = u["dead"].as_bool().unwrap();
        x.on_ship = u["ship"].as_bool().unwrap();
        x.ship_sinking = u["sinking"].as_bool().unwrap();
        x.set_parent(v3(&u["parent"]["p"]), q4(&u["parent"]["q"]));
        x.set_root(v3(&u["root"]["p"]), q4(&u["root"]["q"]));
        let (yn, pn) = (x.yaw_node, x.pitch_node);
        let yr = f64s(&u["yawRot"]);
        x.g[yn].set_rotation(Euler::new(yr[0], yr[1], yr[2], Order::XYZ));
        let pr = f64s(&u["pitchRot"]);
        x.g[pn].set_rotation(Euler::new(pr[0], pr[1], pr[2], Order::XYZ));
        let d = &u["D"];
        let f = |k: &str| d[k].as_f64().unwrap();
        x.mode = mode(d["mode"].as_str().unwrap());
        x.has_tgt = d["tgt"].as_bool().unwrap();
        x.key = key_of(&d["key"]);
        (x.lock_t, x.scan_t, x.los_t, x.los, x.lost_t, x.d) =
            (f("lockT"), f("scanT"), f("losT"), d["los"].as_bool().unwrap(), f("lostT"), f("d"));
        (x.yaw, x.pitch, x.burst_t, x.pause_t, x.round_t, x.flak_t) =
            (f("yaw"), f("pitch"), f("burstT"), f("pauseT"), f("roundT"), f("flakT"));
        (x.msl_cd, x.salvo, x.salvo_t, x.cell, x.spin, x.spin_was) =
            (f("mslCd"), f("salvo"), f("salvoT"), d["cell"].as_u64().unwrap(), f("spin"), f("spinWas"));
        (x.radar_a, x.blink, x.flash_t, x.heat) = (f("radarA"), f("blink"), f("flashT"), f("heat"));
        x.last_upd = on(&d["lastUpd"]);
        x.los_was = d["losWas"].as_bool();
        x.jam_t = on(&d["jamT"]);
        x.dwell = on(&d["dwell"]);
        x.aim = if d["aim"].is_null() { None } else { Some(v3(&d["aim"])) };
        (x.wy, x.wp, x.err, x.cells_spent) = (on(&d["wy"]), on(&d["wp"]), on(&d["err"]), on(&d["cellsSpent"]));
        (x.salvo_wait, x.sr_t, x.sr_see) = (on(&d["salvoWait"]), on(&d["srT"]), d["srSee"].as_bool());
        if let Some(b) = u["beam"].as_object() {
            x.beam = Some(BeamState {
                st: beam_st(b["st"].as_str().unwrap()),
                t: b["t"].as_f64().unwrap(),
                dwell: b["dwell"].as_f64().unwrap(),
                dmg_acc: b["dmgAcc"].as_f64().unwrap(),
                end: v3(&b["end"]),
                len: b["len"].as_f64().unwrap(),
                blocked: blocked(b["blocked"].as_str().unwrap()),
                smoke: b["smoke"].as_f64(),
                line_visible: b["line"].as_bool().unwrap(),
                g_visible: b["g"].as_bool().unwrap(),
                spot_visible: b["spot"].as_bool().unwrap(),
            });
        }
        let tl = &u["tells"];
        x.radar_ry = tl["radarRy"].as_f64().unwrap_or(0.0);
        x.dish_rx = tl["dishRx"].as_f64().unwrap_or(0.0);
        x.dish_rz = tl["dishRz"].as_f64().unwrap_or(0.0);
        x.spin_rz = f64s(&tl["spinRz"]);
        x.flashes = tl["flashes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| Flash {
                visible: f[0].as_bool().unwrap(),
                rz: f[1].as_f64().unwrap(),
                scale: f[2].as_f64().unwrap(),
            })
            .collect();
        x.lamp_visible = tl["lamp"].as_bool().unwrap_or(false);
        x.covers = tl["covers"].as_array().unwrap().iter().map(|c| c.as_bool().unwrap()).collect();
        if let Some(gl) = tl["glow"].as_array() {
            x.glow = [gl[0].as_f64().unwrap(), gl[1].as_f64().unwrap(), gl[2].as_f64().unwrap()];
            let fi = f64s(&tl["fin"]);
            x.fin = [fi[0], fi[1], fi[2]];
        }
        if let Some(s) = u["site"].as_object() {
            let site = x.site.as_mut().unwrap();
            site.seated = true;
            site.dead = s["dead"].as_bool().unwrap();
            let fr = site.fan_root;
            x.g[fr].position.y = s["fanY"].as_f64().unwrap();
            let n = s["launchers"].as_array().unwrap().len();
            for k in 0..n {
                let l = &s["launchers"][k];
                let site = x.site.as_mut().unwrap();
                let lr = &mut site.launchers[k];
                lr.state = lstate(l["state"].as_str().unwrap());
                lr.az_a = l["azA"].as_f64().unwrap();
                lr.el_a = l["elA"].as_f64().unwrap();
                lr.want = l["want"].as_array().map(|w| (w[0].as_f64().unwrap(), w[1].as_f64().unwrap()));
                lr.t = l["t"].as_f64().unwrap();
                lr.slide = l["slide"].as_f64().unwrap();
                lr.ok = l["ok"].as_bool().unwrap();
                lr.err = l["err"].as_f64().unwrap_or(f64::NAN);
                lr.lamp_visible = l["lamp"].as_bool().unwrap();
                let (root, az, el, slot, msl) = (lr.root, lr.az, lr.el, lr.slot, lr.msl);
                x.g[root].position.y = l["rootY"].as_f64().unwrap();
                let a = f64s(&l["azRot"]);
                x.g[az].set_rotation(Euler::new(a[0], a[1], a[2], Order::XYZ));
                let a = f64s(&l["elRot"]);
                x.g[el].set_rotation(Euler::new(a[0], a[1], a[2], Order::XYZ));
                match (l["msl"].as_array(), msl) {
                    (Some(_), Some(m)) => x.g[m].position = v3(&l["msl"]),
                    (Some(_), None) => {
                        let m = x.g.create();
                        x.g.add(slot, m);
                        x.g[m].position = v3(&l["msl"]);
                        x.site.as_mut().unwrap().launchers[k].msl = Some(m);
                    }
                    (None, Some(m)) => {
                        x.g.remove_from_parent(m);
                        x.site.as_mut().unwrap().launchers[k].msl = None;
                    }
                    (None, None) => {}
                }
            }
            let ld = &s["loader"];
            let site = x.site.as_mut().unwrap();
            let lo = &mut site.loader;
            lo.state = ldstate(ld["state"].as_str().unwrap());
            lo.t = ld["t"].as_f64().unwrap();
            lo.tgt = ld["tgt"].as_u64().map(|k| k as usize);
            lo.pos = v3(&ld["pos"]);
            lo.yaw_a = ld["yawA"].as_f64().unwrap();
            lo.loaded = ld["loaded"].as_bool().unwrap();
            lo.path = ld["path"].as_array().map(|a| a.iter().map(v3).collect());
            let root = lo.root;
            x.g[root].position = v3(&ld["rootP"]);
            x.g[root].set_rotation(Euler::new(0.0, ld["rootRy"].as_f64().unwrap(), 0.0, Order::XYZ));
        }
        if let Some(a) = u["attached"].as_bool() {
            x.attached = a;
        }
        x
    }
}

fn defence_rest(def: &mut Defence, st: &Value) {
    for m in st["missiles"].as_array().unwrap() {
        let tr = &m["track"];
        let track = match tr["k"].as_str().unwrap() {
            "P" => Track::Foe(FoeKey::Player),
            "S" => Track::Foe(FoeKey::Sky),
            "U" => Track::Foe(FoeKey::Unit(tr["id"].as_u64().unwrap())),
            "flare" => Track::Flare(tr["id"].as_u64().unwrap()),
            _ => Track::Chaff(tr["id"].as_u64().unwrap()),
        };
        def.missiles.push(Missile {
            p: v3(&m["p"]),
            dir: v3(&m["dir"]),
            spd: m["spd"].as_f64().unwrap(),
            age: m["age"].as_f64().unwrap(),
            ty: ty_of(m["type"].as_str().unwrap()),
            side: m["side"].as_u64().unwrap() as u8,
            launcher: m["launcher"].as_u64().unwrap(),
            key: key_of(&m["key"]),
            tgt: m["tgt"].as_u64().map(FoeKey::Unit),
            player: m["player"].as_bool().unwrap(),
            track,
            tp: v3(&m["tp"]),
            tv: v3(&m["tv"]),
            guided: m["guided"].as_bool().unwrap(),
            los_t: m["losT"].as_f64().unwrap(),
            smoke_t: m["smokeT"].as_f64().unwrap(),
            decoy: m["decoy"].as_bool().unwrap(),
            tried: m["tried"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect(),
            vis: vis_of(&m["vis"]),
            flame_visible: m["flame"].as_bool().unwrap_or(true),
        });
    }
    def.fading = st["fading"].as_array().unwrap().iter().filter_map(vis_of).collect();
    def.cm = cm_of(&st["cm"]);
}

pub fn cm_of(c: &Value) -> Cm {
    let mut cm = Cm::new();
    let f = |v: &Value, k: &str| v[k].as_f64().unwrap();
    cm.flares = c["flares"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| Flare {
            id: v["id"].as_u64().unwrap(),
            x: f(v, "x"),
            y: f(v, "y"),
            z: f(v, "z"),
            vx: f(v, "vx"),
            vy: f(v, "vy"),
            vz: f(v, "vz"),
            age: f(v, "age"),
        })
        .collect();
    cm.chaff = c["chaff"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| Chaff {
            id: v["id"].as_u64().unwrap(),
            x: f(v, "x"),
            y: f(v, "y"),
            z: f(v, "z"),
            vx: f(v, "vx"),
            vy: f(v, "vy"),
            vz: f(v, "vz"),
            age: f(v, "age"),
            r: f(v, "r"),
            bloomed: v["bloomed"].as_bool().unwrap(),
        })
        .collect();
    cm.smoke = c["smoke"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            let o = |k: &str| v[k].as_f64().unwrap_or(0.0);
            let col = f64s(&v["col"]);
            Smoke {
                id: v["id"].as_u64().unwrap(),
                src: v["src"].as_bool().unwrap(),
                x: o("x"),
                y: o("y"),
                z: o("z"),
                col: [col[0], col[1], col[2]],
                burn: o("burn"),
                t: o("t"),
                next: o("next"),
                puff_acc: o("puffAcc"),
                r: o("r"),
                age: o("age"),
                dens: o("dens"),
            }
        })
        .collect();
    let s = &c["stats"];
    cm.stats.flares = s["flares"].as_u64().unwrap();
    cm.stats.chaff = s["chaff"].as_u64().unwrap();
    cm.stats.decoyed = s["decoyed"].as_u64().unwrap();
    cm.stats.jammed = s["jammed"].as_u64().unwrap();
    cm.seq = c["seq"].as_u64().unwrap();
    let pool: Vec<Threat> = c["pool"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| Threat {
            kind: o["kind"].as_str().unwrap().into(),
            brg: o["brg"].as_f64().unwrap(),
            d: o["d"].as_f64().unwrap(),
            lock: o["lock"].as_f64().unwrap(),
            locked: o["locked"].as_bool().unwrap(),
            firing: o["firing"].as_bool().unwrap(),
        })
        .collect();
    cm.set_pool(pool, c["np"].as_u64().unwrap() as usize);
    let r = &c["rwr"];
    cm.rwr.n = r["n"].as_u64().unwrap() as usize;
    cm.rwr.mode = r["mode"].as_f64().unwrap();
    cm.rwr.p = r["p"].as_f64().unwrap();
    cm.rwr.launch = r["launch"].as_bool().unwrap();
    cm.rwr.locked = r["locked"].as_bool().unwrap();
    cm.rwr.laser = r["laser"].as_bool().unwrap();
    cm.rwr.t = r["t"].as_f64().unwrap();
    cm
}

/// Everything of the state after, against the JS's.
pub fn compare(acc: &mut Acc, def: &Defence, w: &Value, at: &dyn Fn(&str) -> String) {
    let want = defence_of(w);
    acc.num(def.launch_feed_t, want.launch_feed_t, || at("launchFeedT"));
    acc.num(def.decoy_feed_t, want.decoy_feed_t, || at("decoyFeedT"));
    acc.eq(def.units.len(), want.units.len(), || at("units"));
    for (u, x) in def.units.iter().zip(&want.units) {
        let au = |k: &str| at(&format!("unit {} {k}", u.id));
        acc.eq(u.mode, x.mode, || au("mode"));
        acc.eq((u.has_tgt, u.key, u.los, u.los_was), (x.has_tgt, x.key, x.los, x.los_was), || au("tgt, key, los"));
        for (g, wv, k) in [
            (u.lock_t, x.lock_t, "lockT"),
            (u.scan_t, x.scan_t, "scanT"),
            (u.los_t, x.los_t, "losT"),
            (u.lost_t, x.lost_t, "lostT"),
            (u.d, x.d, "d"),
            (u.yaw, x.yaw, "yaw"),
            (u.pitch, x.pitch, "pitch"),
            (u.burst_t, x.burst_t, "burstT"),
            (u.pause_t, x.pause_t, "pauseT"),
            (u.round_t, x.round_t, "roundT"),
            (u.flak_t, x.flak_t, "flakT"),
            (u.msl_cd, x.msl_cd, "mslCd"),
            (u.salvo, x.salvo, "salvo"),
            (u.salvo_t, x.salvo_t, "salvoT"),
            (u.spin, x.spin, "spin"),
            (u.spin_was, x.spin_was, "spinWas"),
            (u.radar_a, x.radar_a, "radarA"),
            (u.blink, x.blink, "blink"),
            (u.flash_t, x.flash_t, "flashT"),
            (u.heat, x.heat, "heat"),
            (u.radar_ry, x.radar_ry, "radar.ry"),
            (u.dish_rx, x.dish_rx, "dish.rx"),
            (u.dish_rz, x.dish_rz, "dish.rz"),
        ] {
            acc.num(g, wv, || au(k));
        }
        acc.eq(u.cell, x.cell, || au("cell"));
        for (g, wv, k) in [
            (u.last_upd, x.last_upd, "lastUpd"),
            (u.jam_t, x.jam_t, "jamT"),
            (u.dwell, x.dwell, "dwell"),
            (u.wy, x.wy, "wy"),
            (u.wp, x.wp, "wp"),
            (u.err, x.err, "err"),
            (u.cells_spent, x.cells_spent, "cellsSpent"),
            (u.salvo_wait, x.salvo_wait, "salvoWait"),
            (u.sr_t, x.sr_t, "srT"),
        ] {
            acc.eq(g.is_some(), wv.is_some(), || au(k));
            if let (Some(g), Some(wv)) = (g, wv) {
                acc.num(g, wv, || au(k));
            }
        }
        acc.eq(u.sr_see, x.sr_see, || au("srSee"));
        acc.eq(u.aim.is_some(), x.aim.is_some(), || au("aim"));
        if let (Some(a), Some(b)) = (u.aim, x.aim) {
            vec_eq(acc, a, b, &au("aim"));
        }
        for (k, (a, b)) in u.spin_rz.iter().zip(&x.spin_rz).enumerate() {
            acc.num(*a, *b, || au(&format!("spin {k}")));
        }
        for (k, (a, b)) in u.flashes.iter().zip(&x.flashes).enumerate() {
            acc.eq(a.visible, b.visible, || au(&format!("flash {k}")));
            acc.num(a.rz, b.rz, || au(&format!("flash {k} rz")));
            acc.num(a.scale, b.scale, || au(&format!("flash {k} scale")));
        }
        acc.eq(u.lamp_visible, x.lamp_visible, || au("lamp"));
        acc.eq(&u.covers, &x.covers, || au("covers"));
        if x.beam.is_some() {
            for k in 0..3 {
                acc.num(u.glow[k], x.glow[k], || au("glow"));
                acc.num(u.fin[k], x.fin[k], || au("fin"));
            }
        }
        if let (Some(a), Some(b)) = (&u.beam, &x.beam) {
            acc.eq(
                (a.st, a.blocked, a.line_visible, a.g_visible, a.spot_visible),
                (b.st, b.blocked, b.line_visible, b.g_visible, b.spot_visible),
                || au("beam state"),
            );
            acc.num(a.t, b.t, || au("beam t"));
            acc.num(a.dwell, b.dwell, || au("beam dwell"));
            acc.num(a.dmg_acc, b.dmg_acc, || au("beam dmgAcc"));
            acc.num(a.len, b.len, || au("beam len"));
            vec_eq(acc, a.end, b.end, &au("beam end"));
        }
        // the yaw / pitch nodes
        let (mut g1, mut g2) = (u.g.clone(), x.g.clone());
        vec_eq(acc, g1.get_world_position(u.pitch_node), g2.get_world_position(x.pitch_node), &au("eye"));
        if let (Some(a), Some(b)) = (&u.site, &x.site) {
            for (k, (l, m)) in a.launchers.iter().zip(&b.launchers).enumerate() {
                let al = |w: &str| au(&format!("launcher {k} {w}"));
                acc.eq(
                    (l.state, l.ok, l.lamp_visible, l.msl.is_some()),
                    (m.state, m.ok, m.lamp_visible, m.msl.is_some()),
                    || al("state"),
                );
                acc.num(l.az_a, m.az_a, || al("azA"));
                acc.num(l.el_a, m.el_a, || al("elA"));
                acc.num(l.t, m.t, || al("t"));
                acc.num(l.slide, m.slide, || al("slide"));
                acc.num(l.err, m.err, || al("err"));
                acc.eq(l.want.is_some(), m.want.is_some(), || al("want"));
                if let (Some(p), Some(q)) = (l.want, m.want) {
                    acc.num(p.0, q.0, || al("want az"));
                    acc.num(p.1, q.1, || al("want el"));
                }
            }
            let (l, m) = (&a.loader, &b.loader);
            acc.eq((l.state, l.tgt, l.loaded), (m.state, m.tgt, m.loaded), || au("loader state"));
            acc.num(l.t, m.t, || au("loader t"));
            acc.num(l.yaw_a, m.yaw_a, || au("loader yawA"));
            vec_eq(acc, l.pos, m.pos, &au("loader pos"));
            acc.eq(l.path.as_ref().map(|p| p.len()), m.path.as_ref().map(|p| p.len()), || au("loader path"));
        }
    }
    acc.eq(def.missiles.len(), want.missiles.len(), || at("missiles"));
    for (k, (m, x)) in def.missiles.iter().zip(&want.missiles).enumerate() {
        let am = |w: &str| at(&format!("missile {k} {w}"));
        acc.eq(
            (m.ty, m.side, m.launcher, m.key, m.tgt, m.player),
            (x.ty, x.side, x.launcher, x.key, x.tgt, x.player),
            || am("who"),
        );
        acc.eq((m.track, m.guided, m.decoy, &m.tried), (x.track, x.guided, x.decoy, &x.tried), || am("track"));
        vec_eq(acc, m.p, x.p, &am("p"));
        vec_eq(acc, m.dir, x.dir, &am("dir"));
        vec_eq(acc, m.tp, x.tp, &am("tp"));
        vec_eq(acc, m.tv, x.tv, &am("tv"));
        acc.num(m.spd, x.spd, || am("spd"));
        acc.num(m.age, x.age, || am("age"));
        acc.num(m.los_t, x.los_t, || am("losT"));
        if m.vis.is_none() {
            acc.eq(m.flame_visible, x.flame_visible, || am("flame"));
        }
        acc.eq(m.vis.is_some(), x.vis.is_some(), || am("vis"));
        if let (Some(a), Some(b)) = (&m.vis, &x.vis) {
            vis_eq(acc, a, b, &am("vis"));
        }
    }
    acc.eq(def.fading.len(), want.fading.len(), || at("fading"));
    for (a, b) in def.fading.iter().zip(&want.fading) {
        vis_eq(acc, a, b, &at("fading"));
    }
    let (c, x) = (&def.cm, &want.cm);
    acc.eq(
        (c.flares.len(), c.chaff.len(), c.smoke.len(), c.seq),
        (x.flares.len(), x.chaff.len(), x.smoke.len(), x.seq),
        || at("cm sizes"),
    );
    for (a, b) in c.flares.iter().zip(&x.flares) {
        for (g, w) in [(a.x, b.x), (a.y, b.y), (a.z, b.z), (a.vx, b.vx), (a.vy, b.vy), (a.vz, b.vz), (a.age, b.age)] {
            acc.num(g, w, || at("flare"));
        }
    }
    for (a, b) in c.chaff.iter().zip(&x.chaff) {
        acc.eq(a.bloomed, b.bloomed, || at("chaff bloomed"));
        for (g, w) in [(a.x, b.x), (a.y, b.y), (a.z, b.z), (a.r, b.r), (a.age, b.age)] {
            acc.num(g, w, || at("chaff"));
        }
    }
    for (a, b) in c.smoke.iter().zip(&x.smoke) {
        for (g, w) in
            [(a.x, b.x), (a.y, b.y), (a.z, b.z), (a.r, b.r), (a.dens, b.dens), (a.t, b.t), (a.puff_acc, b.puff_acc)]
        {
            acc.num(g, w, || at("smoke"));
        }
    }
    acc.eq(c.stats, x.stats, || at("cm stats"));
    acc.eq(
        (c.rwr.n, c.rwr.launch, c.rwr.locked, c.rwr.laser),
        (x.rwr.n, x.rwr.launch, x.rwr.locked, x.rwr.laser),
        || at("rwr"),
    );
    acc.num(c.rwr.mode, x.rwr.mode, || at("rwr mode"));
    acc.num(c.rwr.p, x.rwr.p, || at("rwr p"));
    for (a, b) in c.threats().iter().zip(x.threats()) {
        acc.eq((a.kind.as_str(), a.locked, a.firing), (b.kind.as_str(), b.locked, b.firing), || at("threat"));
        acc.num(a.brg, b.brg, || at("threat brg"));
        acc.num(a.d, b.d, || at("threat d"));
        acc.num(a.lock, b.lock, || at("threat lock"));
    }
}
pub fn vec_eq(acc: &mut Acc, a: Vector3, b: Vector3, at: &str) {
    acc.num(a.x, b.x, || format!("{at}.x"));
    acc.num(a.y, b.y, || format!("{at}.y"));
    acc.num(a.z, b.z, || format!("{at}.z"));
}
pub fn vis_eq(acc: &mut Acc, a: &SamVis, b: &SamVis, at: &str) {
    acc.eq(
        (a.k.key, a.last_set, a.staged, a.done, a.dead, a.drop.is_some()),
        (b.k.key, b.last_set, b.staged, b.done, b.dead, b.drop.is_some()),
        || format!("{at} flags"),
    );
    acc.num(a.age, b.age, || format!("{at} age"));
    acc.num(a.smoke_acc, b.smoke_acc, || format!("{at} smokeAcc"));
    vec_eq(acc, a.last_p, b.last_p, &format!("{at} lastP"));
    if let (Some(p), Some(q)) = (&a.drop, &b.drop) {
        vec_eq(acc, p.p, q.p, &format!("{at} drop p"));
        vec_eq(acc, p.v, q.v, &format!("{at} drop v"));
        acc.num(p.t, q.t, || format!("{at} drop t"));
    }
}

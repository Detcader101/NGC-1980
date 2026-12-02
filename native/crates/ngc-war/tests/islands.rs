//! The war's islands against the JS: native/golden/war/islands.json (tools/golden/war/islands.mjs). W.reset (with
//! buildIslands), W.setOwner, buildAA and addSam, one call each from states recorded in real headless wars, on the
//! call's tape: the dice (every die the port draws itself at the JS's cursor), the models' sizes (buildStructure),
//! the ships (makeShip), the other domains' resets, the hooks. The ground is SIM MODE's (the zone's baked table).
mod common;

use common::Acc;
use common::warstate::{unit_of, war_of};
use ngc_core::three::{Euler, Order, Quaternion, Vector3};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_war::SimZone;
use ngc_war::defence::brain::DefUnit;
use ngc_war::defence::sa2::LState;
use ngc_war::dice::Dice;
use ngc_war::islands::IslandHooks;
use ngc_war::techtree::{Start, Tech};
use ngc_war::war::War;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct TapeDice {
    draws: Vec<f64>,
    pos: Rc<Cell<usize>>,
}
impl Dice for TapeDice {
    fn random(&mut self) -> f64 {
        let p = self.pos.get();
        let v = *self.draws.get(p).unwrap_or_else(|| panic!("more dice than the JS ({})", self.draws.len()));
        self.pos.set(p + 1);
        v
    }
}

struct Tape<'a> {
    zone: &'a RefCell<SimZone>,
    pos: Rc<Cell<usize>>,
    calls: &'a [Value],
    k: usize,
    hooks: &'a [Value],
    hk: usize,
    log: Vec<String>,
}
impl Tape<'_> {
    fn next(&mut self, name: &str, args: Value) -> Value {
        let c = self.calls.get(self.k).cloned().unwrap_or_else(|| panic!("an extra call {name} {args}"));
        self.k += 1;
        if c["fn"] != name || norm(c["args"].clone()) != norm(args.clone()) {
            self.log.push(format!("call {name} {args}: JS {} {}", c["fn"], c["args"]));
        }
        if self.pos.get() as u64 != c["d0"].as_u64().unwrap() {
            self.log.push(format!("{name}: dice cursor {} where the JS was at {}", self.pos.get(), c["d0"]));
        }
        self.pos.set(c["d1"].as_u64().unwrap() as usize);
        c
    }
    fn hook(&mut self, k: &str, a: Value) {
        let h = self.hooks.get(self.hk).cloned();
        self.hk += 1;
        match h {
            Some(h) if h["k"] == k && norm(h["a"].clone()) == norm(a.clone()) => {}
            h => self.log.push(format!("hook {k} {a}: JS {h:?}")),
        }
    }
}
fn norm(v: Value) -> Value {
    match v {
        Value::Number(n) => serde_json::json!(n.as_f64().unwrap()),
        Value::Array(a) => Value::Array(a.into_iter().map(norm).collect()),
        v => v,
    }
}
impl IslandHooks for Tape<'_> {
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        self.zone.borrow_mut().terrain_h(x, z)
    }
    fn build_structure(&mut self, _w: &War, _d: &mut dyn Dice, kind: &str, side: u8) -> (f64, f64, bool) {
        let c = self.next("buildStructure", serde_json::json!([kind, side]));
        (c["res"]["r"].as_f64().unwrap(), c["res"]["h"].as_f64().unwrap(), c["res"]["setState"].as_bool().unwrap())
    }
    fn struct_angle(&self, isl: usize) -> f64 {
        ngc_world::net::struct_angle(&ngc_world::sites::ISLANDS[isl])
    }
    fn on_owner(&mut self, _w: &War, isl: usize, was: u8) {
        self.hook("onOwner", serde_json::json!([isl, was]));
    }
    fn feed(&mut self, text: &str, kind: &str) {
        self.hook("feed", serde_json::json!([text, kind]));
    }
    fn reset_domain(&mut self, _w: &mut War, _d: &mut dyn Dice, which: &str) {
        self.next(which, serde_json::json!([]));
    }
    fn make_ship(&mut self, w: &mut War, d: &mut dyn Dice, ty: &str, side: u8, x: f64, z: f64, yaw: f64) -> u64 {
        self.ship(w, d, ty, side, x, z, yaw)
    }
}
impl Tape<'_> {
    fn ship(&mut self, w: &mut War, _d: &mut dyn Dice, ty: &str, side: u8, x: f64, z: f64, yaw: f64) -> u64 {
        let c = self.next("makeShip", serde_json::json!([ty, side, x, z, yaw]));
        let u = unit_of(&c["res"]);
        let id = u.id;
        w.units.push(u);
        id
    }
}

/// The recorded war, with each gun's (battery's) defence unit as attach left it.
fn war_with_defence(st: &Value, tech: &str) -> War {
    let mut w = war_of(st);
    let start = match tech {
        "all" => Start::All,
        _ => Start::Default,
    };
    for s in 1..=2usize {
        if let Some(t) = w.tech[s].take() {
            let mut n = Tech::new(s as u8, start.clone());
            n.restore(&t.snapshot());
            w.tech[s] = Some(n);
        }
    }
    for (ii, i) in st["islands"].as_array().unwrap().iter().enumerate() {
        for (k, s) in i["structs"].as_array().unwrap().iter().enumerate() {
            let x = &mut w.islands[ii].structs[k];
            // (the faction structures show their own ruin, the shipyard and the guns leave rubble, a battery its wreck)
            let d = &s["def"];
            x.set_state =
                if s["kind"] == "aa" { !d.is_null() && !d["site"].is_null() } else { s["kind"] != "shipyard" };
            if d.is_null() {
                continue;
            }
            w.next_def += 1;
            let id = w.next_def;
            let ty = ngc_war::defence::tune::def(d["type"].as_str().unwrap()).key;
            let mut u = DefUnit::new(id, ty, x.side);
            let a = f64s(&d["root"]["q"]);
            u.set_root(v3(&d["root"]["p"]), Quaternion::new(a[0], a[1], a[2], a[3]));
            u.dead = x.dead;
            u.scan_t = d["scanT"].as_f64().unwrap();
            u.flak_t = d["flakT"].as_f64().unwrap();
            u.msl_cd = d["mslCd"].as_f64().unwrap();
            u.radar_a = d["radarA"].as_f64().unwrap();
            if let Some(site) = d["site"].as_object() {
                let (yn, pn) = (u.yaw_node, u.pitch_node);
                let e = u.g[yn].rotation();
                u.g[yn].set_rotation(Euler::new(e.x, e.y, site["yawRotZ"].as_f64().unwrap(), Order::XYZ));
                let e = u.g[pn].rotation();
                u.g[pn].set_rotation(Euler::new(site["pitchRotX"].as_f64().unwrap(), e.y, e.z, Order::XYZ));
                let fr = u.site.as_ref().unwrap().fan_root;
                u.g[fr].position.y = site["fanY"].as_f64().unwrap();
                for (j, l) in site["launchers"].as_array().unwrap().iter().enumerate() {
                    let s2 = u.site.as_mut().unwrap();
                    s2.seated = true;
                    s2.dead = site["dead"].as_bool().unwrap();
                    let lr = &mut s2.launchers[j];
                    lr.ok = l["ok"].as_bool().unwrap();
                    lr.lamp_visible = l["lamp"].as_bool().unwrap();
                    let (root, az, el) = (lr.root, lr.az, lr.el);
                    u.g[root].position.y = l["rootY"].as_f64().unwrap();
                    let a = f64s(&l["azRot"]);
                    u.g[az].set_rotation(Euler::new(a[0], a[1], a[2], Order::XYZ));
                    let a = f64s(&l["elRot"]);
                    u.g[el].set_rotation(Euler::new(a[0], a[1], a[2], Order::XYZ));
                }
            }
            x.def = Some(id);
            w.defence.units.push(u);
        }
    }
    w
}
fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}

#[test]
fn islands_replay_on_their_tapes() {
    let g = Golden::load("war/islands.json");
    let zone = RefCell::new(SimZone::new());
    {
        let mut z = zone.borrow_mut();
        let t = z.bake();
        z.use_grid(t);
    }
    let mut exact = Acc::new("islands (state after, + - * / only)", Tol::EXACT);
    let mut trig = Acc::new("islands (downstream of sin / cos / atan2)", Tol::DEFAULT);
    let mut log = Vec::new();
    let mut per: Vec<(String, usize)> = Vec::new();
    let (mut dice_n, mut calls_n) = (0, 0);
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let inp = &c["input"];
        let o = &c["output"];
        let f = inp["fn"].as_str().unwrap();
        match per.iter_mut().find(|p| p.0 == f) {
            Some(p) => p.1 += 1,
            None => per.push((f.into(), 1)),
        }
        let mut w = war_with_defence(&o["before"], inp["tech"].as_str().unwrap());
        let cs = f64s(&inp["carrierStart"]);
        w.carrier_start = [cs[0], cs[1], cs[2]];
        let es = f64s(&inp["enemyStart"]);
        w.enemy_start = [es[0], es[1], es[2]];
        let pos = Rc::new(Cell::new(0));
        let mut d = TapeDice { draws: f64s(&o["draws"]), pos: pos.clone() };
        let mut tape = Tape {
            zone: &zone,
            pos: pos.clone(),
            calls: o["calls"].as_array().unwrap(),
            k: 0,
            hooks: o["hooks"].as_array().unwrap(),
            hk: 0,
            log: Vec::new(),
        };
        let isl = || inp["isl"].as_u64().unwrap() as usize;
        match f {
            "reset" => w.reset(&mut tape, &mut d),
            "setOwner" => {
                w.set_owner(isl(), inp["side"].as_u64().unwrap() as u8, inp["how"].as_str().unwrap(), &mut tape, &mut d)
            }
            "buildAA" => {
                w.build_aa_on(isl(), inp["side"].as_u64().unwrap() as u8, false, &mut tape, &mut d);
            }
            "addSam" => {
                w.add_sam(isl(), &mut tape, &mut d);
            }
            _ => panic!("{f}"),
        }
        dice_n += d.draws.len();
        calls_n += tape.k;
        exact.eq(pos.get(), d.draws.len(), || format!("{name}: dice drawn"));
        exact.eq(tape.k, tape.calls.len(), || format!("{name}: builder calls"));
        exact.eq(tape.hk, tape.hooks.len(), || format!("{name}: hooks"));
        log.extend(tape.log.iter().map(|l| format!("{name} {l}")));
        // the state after
        let a = &o["after"];
        exact.val(w.e.mat, &a["E"]["mat"], || format!("{name} E.mat"));
        exact.val(w.e.bship, &a["E"]["bship"], || format!("{name} E.bship"));
        exact.val(w.raid_t, &a["raidT"], || format!("{name} raidT"));
        exact.eq(w.over.is_some(), !a["over"].is_null(), || format!("{name} over"));
        exact.eq(w.carrier, a["carrier"].as_u64(), || format!("{name} carrier"));
        exact.eq(w.enemy_carrier, a["enemyCarrier"].as_u64(), || format!("{name} enemy carrier"));
        exact.eq(w.units.len(), a["units"].as_array().unwrap().len(), || format!("{name} units"));
        for (ii, (i, wi)) in w.islands.iter().zip(a["islands"].as_array().unwrap()).enumerate() {
            let at = |k: &str| format!("{name} isl {ii} {k}");
            exact.eq(i.owner as u64, wi["owner"].as_u64().unwrap(), || at("owner"));
            exact.eq(i.cap.is_some(), !wi["cap"].is_null(), || at("cap"));
            exact.val(i.seen, &wi["seen"], || at("seen"));
            exact.eq(i.yard, wi["yard"].as_u64().map(|y| y as usize), || at("yard"));
            let ws = wi["structs"].as_array().unwrap();
            exact.eq(i.structs.len(), ws.len(), || at("structs"));
            for (k, (s, x)) in i.structs.iter().zip(ws).enumerate() {
                let at = |q: &str| at(&format!("struct {k} {} {q}", s.kind));
                exact.eq(
                    (s.kind.as_str(), s.side as u64, s.dead, s.sam.as_deref()),
                    (
                        x["kind"].as_str().unwrap(),
                        x["side"].as_u64().unwrap(),
                        x["dead"].as_bool().unwrap(),
                        x["sam"].as_str(),
                    ),
                    || at("kind, side, dead"),
                );
                exact.eq(s.rubble, x["rubble"].as_bool().unwrap(), || at("rubble"));
                for (v, q) in [
                    (s.hp, "hp"),
                    (s.max, "max"),
                    (s.r, "r"),
                    (s.h, "h"),
                    (s.rebuild, "rebuild"),
                    (s.building, "building"),
                    (s.cd, "cd"),
                ] {
                    exact.val(v, &x[q], || at(q));
                }
                trig.val(s.x, &x["x"], || at("x"));
                trig.val(s.y, &x["y"], || at("y"));
                trig.val(s.z, &x["z"], || at("z"));
                if !x["yaw"].is_null() {
                    trig.val(s.yaw, &x["yaw"], || at("yaw"));
                }
                // the defence unit as attach left it
                let wd = &x["def"];
                exact.eq(s.def.is_some(), !wd.is_null(), || at("defence unit"));
                let Some(id) = s.def else { continue };
                let u = w.defence.unit(id).expect("the unit");
                exact.eq(u.ty, wd["type"].as_str().unwrap(), || at("unit type"));
                exact.eq(u.dead, s.dead, || at("unit dead"));
                for (v, q) in [(u.scan_t, "scanT"), (u.flak_t, "flakT"), (u.msl_cd, "mslCd"), (u.radar_a, "radarA")] {
                    exact.val(v, &wd[q], || at(q));
                }
                let r = &u.g[u.root];
                let (p, q) = (r.position, r.quaternion());
                for (v, k2) in [(p.x, 0), (p.y, 1), (p.z, 2)] {
                    trig.val(v, &wd["root"]["p"][k2], || at("root p"));
                }
                for (v, k2) in [(q.x, 0), (q.y, 1), (q.z, 2), (q.w, 3)] {
                    trig.val(v, &wd["root"]["q"][k2], || at("root q"));
                }
                if let (Some(site), Some(ws2)) = (&u.site, wd["site"].as_object()) {
                    for (j, (l, x2)) in site.launchers.iter().zip(ws2["launchers"].as_array().unwrap()).enumerate() {
                        exact.eq(
                            (l.ok, l.state == LState::Off),
                            (x2["ok"].as_bool().unwrap(), x2["state"] == "off"),
                            || at(&format!("launcher {j}")),
                        );
                        trig.val(u.g[l.root].position.y, &x2["rootY"], || at(&format!("launcher {j} y")));
                    }
                    trig.val(u.g[site.fan_root].position.y, &ws2["fanY"], || at("fan y"));
                    exact.eq(site.dead, ws2["dead"].as_bool().unwrap(), || at("site dead"));
                }
            }
        }
    }
    for l in log.iter().take(12) {
        println!("    {l}");
    }
    println!("islands: {per:?}; {calls_n} builder calls and {dice_n} dice on the tapes");
    assert!(log.is_empty(), "{} tape mismatches", log.len());
    let a = exact.report();
    let b = trig.report();
    assert!(a && b);
}

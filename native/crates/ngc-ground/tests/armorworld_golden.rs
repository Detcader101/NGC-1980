//! armorworld.js against the JS: native/golden/ground/armorworld.json (exporter: tools/golden/ground/armorworld.mjs).
//! The stub world written out as the exporter writes it; the script replayed in order (the lattice and road caches,
//! the trees, the per-vehicle env state, the hull's platform state carry over).

use ngc_core::jsmath;
use ngc_core::three::Vector3;
use ngc_golden::{Acc, Golden, Tol, f64_of, f64s};
use ngc_ground::armor::armorworld::*;
use ngc_ground::armor::m60a3::M60A3;
use ngc_ground::armor::trackfm::{Obstacle, TrackSim};
use ngc_ground::root::ground::GBox;
use ngc_ground::root::platform::{Rider, ShipFrame};
use ngc_ground::wheeled::vehiclefm::seeded_rnd;
use ngc_world::layout::{Item, P};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

fn island_h(x: f64, z: f64) -> f64 {
    let r = jsmath::hypot2(x, z);
    26.0 * jsmath::max(-0.6, 1.0 - (r / 300.0) * (r / 300.0)) + 2.0 * jsmath::sin(x * 0.02) * jsmath::cos(z * 0.017)
}

#[derive(Clone, Copy)]
struct Lcm {
    p: Vector3,
    yaw: f64,
    gone: bool,
}
struct LcmPlat(Rc<RefCell<Lcm>>);
impl ArmPlatform for LcmPlat {
    fn frame(&self) -> ShipFrame {
        let l = self.0.borrow();
        ShipFrame { p: l.p, yaw: l.yaw, att: None }
    }
    fn deck(&self, lx: f64, lz: f64) -> f64 {
        if lx.abs() < 2.0 && lz.abs() < 8.0 { 0.4 } else { -1e9 }
    }
    fn dry(&self, lx: f64, lz: f64) -> bool {
        lx.abs() < 2.2 && lz.abs() < 9.0
    }
    fn gone(&self) -> bool {
        self.0.borrow().gone
    }
}

struct Host {
    ship: ShipFrame,
    felled: Vec<Value>,
}
impl Host {
    fn deck(&self, x: f64, z: f64) -> f64 {
        let s = &self.ship;
        let dx = x - s.p.x;
        let dz = z - s.p.z;
        let c = jsmath::cos(s.yaw);
        let sn = jsmath::sin(s.yaw);
        let lx = dx * c - dz * sn;
        let lz = dx * sn + dz * c;
        if lx.abs() < 15.0 && lz.abs() < 60.0 { s.p.y + 12.0 } else { -1e9 }
    }
}
impl ArmorHost for Host {
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        island_h(x, z)
    }
    fn ships(&mut self) -> Vec<ArmShip> {
        vec![
            ArmShip { id: 1, l: Some(120.0), frame: self.ship },
            ArmShip { id: 2, l: None, frame: ShipFrame { p: Vector3::new(5000.0, 0.0, 0.0), yaw: 0.0, att: None } },
        ]
    }
    fn has_deck_y(&self) -> bool {
        true
    }
    fn deck_y(&mut self, x: f64, z: f64) -> f64 {
        self.deck(x, z)
    }
    fn has_ship_at(&self) -> bool {
        true
    }
    fn ship_at(&mut self, x: f64, z: f64) -> Option<u64> {
        if self.deck(x, z) > -1e8 { Some(1) } else { None }
    }
    fn ship_alive(&mut self, id: u64) -> bool {
        id == 1
    }
    fn ship_frame(&self, _id: u64) -> ShipFrame {
        self.ship
    }
    fn has_road_at(&self) -> bool {
        true
    }
    fn road_at(&mut self, x: f64, z: f64) -> Option<ArmRoad> {
        if (z - 100.0).abs() < 3.0 && x > 0.0 && x < 200.0 {
            return Some(ArmRoad { surface: "tarmac", bridge: false, y: island_h(x, z) });
        }
        if (x + 100.0).abs() < 3.0 && z > -250.0 && z < 0.0 {
            return Some(ArmRoad { surface: "dirt", bridge: false, y: island_h(x, z) });
        }
        if (z + 60.0).abs() < 3.5 && x > 200.0 && x < 330.0 {
            return Some(ArmRoad { surface: "tarmac", bridge: true, y: 18.0 });
        }
        None
    }
    fn paved(&mut self, x: f64, z: f64) -> bool {
        (x - 50.0).abs() < 5.0 && (z + 150.0).abs() < 5.0
    }
    fn structs(&mut self) -> Option<Vec<ArmStruct>> {
        let s = |key: u64, kind: &str, x: f64, z: f64, r: f64, h: f64, dead: bool| ArmStruct {
            key,
            kind: kind.into(),
            x,
            y: island_h(x, z),
            z,
            r,
            h,
            dead,
        };
        Some(vec![
            s(0, "hq", 70.0, 30.0, 5.0, 4.0, false),
            s(1, "aa", -70.0, 20.0, 3.0, 2.0, false),
            s(2, "bunker", 80.0, -20.0, f64::NAN, f64::NAN, true),
            s(3, "pit", 75.0, 45.0, f64::NAN, f64::NAN, false),
        ])
    }
    fn items(&mut self) -> Vec<Item> {
        vec![
            Item::new("house", -40.0, 120.0).n("yaw", 0.3).n("w", 8.0).n("d", 6.0).n("h", 6.0),
            Item::new("cottage", -25.0, 130.0).n("yaw", -0.2).n("w", 6.0).n("d", 5.0),
            Item::new("barn", -60.0, 140.0).n("w", 12.0).n("d", 9.0).n("h", 8.0).n("y", 20.0),
            Item::new("field", -50.0, 160.0).n("w", 40.0).n("d", 30.0),
            Item::new("lamp", -30.0, 118.0),
            Item::new("shed", -35.0, 110.0).n("w", 1.5).n("d", 3.0),
            Item::new("quay", 0.0, 290.0).n("w", 20.0).n("d", 6.0),
            {
                let mut it = Item::new("house", 10.0, 150.0).n("yaw", 1.1).n("w", 7.0).n("d", 7.0);
                it.set("ground", P::B(true));
                it
            },
            Item::new("terrace", 30.0, 160.0).n("yaw", 0.0).n("w", 14.0).n("d", 6.0),
        ]
    }
    fn bounds(&mut self, skip: Option<u64>) -> Option<Vec<GBox>> {
        let t = island_h;
        let c = [
            GBox {
                x: 15.0,
                z: 40.0,
                yaw: 0.5,
                hl: 2.2,
                hw: 1.0,
                y0: t(15.0, 40.0),
                y1: t(15.0, 40.0) + 2.0,
                id: Some(11),
            },
            GBox {
                x: -20.0,
                z: -30.0,
                yaw: 0.0,
                hl: 6.0,
                hw: 1.5,
                y0: t(-20.0, -30.0),
                y1: t(-20.0, -30.0) + 4.0,
                id: None,
            },
        ];
        Some(c.into_iter().filter(|b| b.id.is_none() || b.id != skip).collect())
    }
    fn has_hit_test(&self) -> bool {
        true
    }
    fn hit_test(&mut self, x: f64, y: f64, z: f64) -> bool {
        let hy = island_h(100.0, -100.0);
        (x - 100.0) * (x - 100.0) + (y - hy - 2.0) * (y - hy - 2.0) + (z + 100.0) * (z + 100.0) < 9.0
    }
    fn on_fell(&mut self, src: Option<u64>, idx: usize, dir_x: f64, dir_z: f64) {
        self.felled.push(match src {
            None => json!(["tree", idx, dir_x, dir_z]),
            Some(s) => json!(["stream", s, idx, dir_x, dir_z]),
        });
    }
}

fn obs_out(a: &[Obstacle]) -> Value {
    Value::Array(
        a.iter()
            .map(|o| {
                if o.cyl {
                    json!(["cyl", o.x, o.z, o.r, null, null, null, o.top, o.id, o.break_n])
                } else {
                    json!(["box", o.x, o.z, null, o.hx, o.hz, o.yaw, o.top, o.id, o.break_n])
                }
            })
            .collect(),
    )
}
fn fm_out(fm: &TrackSim) -> Value {
    json!({ "pos": fm.pos, "vel": fm.vel, "q": [fm.q.x, fm.q.y, fm.q.z, fm.q.w], "R": fm.r })
}
fn plat_name(p: Option<u64>) -> Value {
    match p {
        None => Value::Null,
        Some(1) => json!(1),
        Some(id) if id & PLAT_BIT != 0 => json!("lcm"),
        _ => json!("other"),
    }
}
fn st_out(st: &Rider) -> Value {
    json!({ "x": st.x, "y": st.y, "z": st.z, "yaw": st.yaw, "plat": plat_name(st.plat),
            "loc": st.loc.map(|l| json!([l.x, l.y, l.z, l.wx, l.wy, l.wz, l.syaw])),
            "carried": st.carried.map(|c| json!([c.dx, c.dy, c.dz, c.dyaw])) })
}

#[test]
fn armorworld_golden() {
    let g = Golden::load("ground/armorworld.json");
    let case = g.case("island");
    let trees: Vec<ArmTree> = case["input"]["trees"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            let t = f64s(t);
            ArmTree { x: t[0], y: t[1], z: t[2], r: t[3] }
        })
        .collect();
    let mut h = Host {
        ship: ShipFrame { p: Vector3::new(0.0, 0.0, 900.0), yaw: 0.0, att: Some([0.2, 0.01, -0.02]) },
        felled: Vec::new(),
    };
    let lcm = Rc::new(RefCell::new(Lcm { p: Vector3::new(0.0, 0.5, 400.0), yaw: 0.3, gone: false }));
    let mut aw = ArmorWorld::new(&[[0.0, 0.0, 20.0]], &[[-150.0, 0.0, 9.0]], &trees, None, None);
    aw.add_platform(Box::new(LcmPlat(lcm.clone())));
    let mut envs = [ArmorEnvState::new(None), ArmorEnvState::new(Some(11))];
    let mut v = M60A3::new(None, None, seeded_rnd(1));
    let mut st = Rider { yaw: f64::NAN, ..Default::default() };
    let mut acc = Acc::new("armorworld.js: terrain, env, obstacles, raycast, trees, carry / settle", Tol::DEFAULT);
    for (k, op) in case["ops"].as_array().unwrap().iter().enumerate() {
        let a = &op["args"];
        let at = format!("#{k} {}", op["op"]);
        let ei = || a["e"].as_u64().unwrap() as usize;
        let xz = || (f64_of(&a["x"]), f64_of(&a["z"]));
        let got = match op["op"].as_str().unwrap() {
            "terrain" => json!(aw.terrain(&mut h, f64_of(&a[0]), f64_of(&a[1]))),
            "roadCell" => match aw.road_cell(&mut h, f64_of(&a[0]), f64_of(&a[1])) {
                Some(r) => json!([r.surface, r.bridge, r.y]),
                None => Value::Null,
            },
            "stats" => json!([aw.stat_nodes, aw.stat_road_q]),
            "prep" => {
                let e = &mut envs[ei()];
                let (x, z) = xz();
                ArmorEnvView { aw: &mut aw, h: &mut h, e }.prep(x, z);
                json!([e.near_ship, e.near_plat, e.near_bridge])
            }
            "height" | "surface" | "water" => {
                let (x, z) = xz();
                let mut env = ArmorEnvView { aw: &mut aw, h: &mut h, e: &mut envs[ei()] };
                match op["op"].as_str().unwrap() {
                    "height" => json!(env.height_at(x, z)),
                    "surface" => json!(env.surface_name(x, z)),
                    _ => {
                        let w = env.water_at(x, z);
                        if w == f64::NEG_INFINITY { json!("-Infinity") } else { json!(w) }
                    }
                }
            }
            "obstacles" => {
                let (x, z) = xz();
                let mut env = ArmorEnvView { aw: &mut aw, h: &mut h, e: &mut envs[ei()] };
                obs_out(&env.obstacles_at(x, z, f64_of(&a["r"])))
            }
            "raycast" => {
                let mut env = ArmorEnvView { aw: &mut aw, h: &mut h, e: &mut envs[ei()] };
                let pr = f64s(&a["prep"]);
                env.prep(pr[0], pr[1]);
                let p = f64s(&a["p"]);
                let d = f64s(&a["d"]);
                json!(env.raycast_full(
                    &[p[0], p[1], p[2]],
                    &[d[0], d[1], d[2]],
                    f64_of(&a["max"]),
                    a["only"].as_bool().unwrap()
                ))
            }
            "fell" => match aw.fell(&mut h, a["id"].as_str().unwrap(), f64_of(&a["dx"]), f64_of(&a["dz"])) {
                Some(n) => json!(aw.trees[n].id),
                None => Value::Null,
            },
            "felled" => Value::Array(h.felled.clone()),
            "addTrees" => {
                aw.add_trees(a["src"].as_u64().unwrap(), &f64s(&a["d"]));
                Value::Null
            }
            "removeTrees" => {
                aw.remove_trees(a["src"].as_u64().unwrap());
                Value::Null
            }
            "flush" => {
                aw.flush();
                Value::Null
            }
            "place" => {
                lcm.borrow_mut().gone = false;
                Value::Null
            }
            "setFm" => {
                let want = &op["out"];
                let fm = &mut v.fm;
                let p = f64s(&want["pos"]);
                let vl = f64s(&want["vel"]);
                let q = f64s(&want["q"]);
                fm.pos = [p[0], p[1], p[2]];
                fm.vel = [vl[0], vl[1], vl[2]];
                fm.q.x = q[0];
                fm.q.y = q[1];
                fm.q.z = q[2];
                fm.q.w = q[3];
                refresh_r(fm);
                fm_out(fm)
            }
            "carry" => {
                let c = aw.carry(&mut h, &mut v.fm, &mut st);
                json!({ "c": c.map(|c| json!([c.dx, c.dy, c.dz, c.dyaw])), "fm": fm_out(&v.fm), "st": st_out(&st) })
            }
            "stepFake" => {
                let load = f64_of(&a["load"]);
                v.fm.load = [load * 0.5, load * 0.5];
                let n = f64s(&a["nudge"]);
                v.fm.pos[0] += n[0];
                v.fm.pos[2] += n[1];
                Value::Null
            }
            "settle" => {
                let pl = aw.settle(&mut h, &v.fm, &mut st);
                json!({ "plat": plat_name(pl), "st": st_out(&st) })
            }
            "move" => {
                let s = f64s(&a["ship"]);
                h.ship.p.x = s[0];
                h.ship.p.z = s[1];
                h.ship.yaw = s[2];
                h.ship.att = Some([s[3], s[4], s[5]]);
                let l = f64s(&a["lcm"]);
                let mut m = lcm.borrow_mut();
                m.p = Vector3::new(l[0], l[1], l[2]);
                m.yaw = l[3];
                Value::Null
            }
            "gone" => {
                lcm.borrow_mut().gone = true;
                Value::Null
            }
            o => panic!("op {o}"),
        };
        acc.json(&got, &op["out"], &at);
    }
    assert!(acc.report());
}

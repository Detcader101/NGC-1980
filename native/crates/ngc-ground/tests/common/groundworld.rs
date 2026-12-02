//! The stub world of the ground host goldens (tools/golden/ground/_support/groundworld.mjs builds the same in the JS):
//! `createGround` over two worlds, "interior" and "parts". Shared by ground_golden.rs and wheeledenv_golden.rs.
#![allow(dead_code)]

use ngc_core::jsmath;
use ngc_core::three::Vector3;
use ngc_golden::{f64_of, f64s};
use ngc_ground::root::ground::*;
use ngc_ground::root::platform::ShipFrame;
use serde_json::{Value, json};

pub fn terrain(x: f64, z: f64) -> f64 {
    jsmath::max(
        -40.0,
        jsmath::max(
            30.0 * (1.0 - (x * x + z * z) / 250000.0),
            12.0 * (1.0 - ((x - 1400.0) * (x - 1400.0) + z * z) / 22500.0),
        ) + 2.0 * jsmath::sin(x * 0.013) * jsmath::cos(z * 0.017)
            + (if z < -200.0 && z > -300.0 {
                8.0 * jsmath::max(0.0, jsmath::min(1.0, (x - 300.0) * 0.5))
            } else {
                0.0
            })
            - 1.5,
    )
}
pub const HOLES: [[f64; 3]; 2] = [[120.0, -80.0, 3.0], [-60.0, 140.0, 2.5]];

fn ty_of(s: &str) -> &'static str {
    match s {
        "carrier" => "carrier",
        "battleship" => "battleship",
        "freighter" => "freighter",
        "heli" => "heli",
        _ => panic!("type {s}"),
    }
}

pub struct Stub {
    pub interior: bool,
    pub units: Vec<GrShip>,
    pub islands: Vec<GrIsland>,
    pub pads: Vec<GrPad>,
    pub crafts: Vec<GBox>,
    pub lift: f64,
}

pub fn to_l(u: &GrShip, x: f64, z: f64) -> [f64; 2] {
    let dx = x - u.frame.p.x;
    let dz = z - u.frame.p.z;
    let c = jsmath::cos(u.frame.yaw);
    let s = jsmath::sin(u.frame.yaw);
    [dx * c - dz * s, dx * s + dz * c]
}
fn hull_of(u: &GrShip) -> f64 {
    if u.ty == "carrier" { 14.0 } else { 6.0 }
}
fn in_hangar(x: f64, z: f64) -> bool {
    x.abs() < 10.0 && z > -30.0 && z < 30.0
}
fn in_island(x: f64, z: f64) -> bool {
    x > 8.0 && x < 13.0 && z > -3.0 && z < 15.0
}

impl Stub {
    fn ship_under(&self, x: f64, z: f64) -> Option<(GrShip, f64, f64)> {
        for u in &self.units {
            let Some(_) = u.dims else { continue };
            if u.sinking.is_some_and(|s| s > 4.0) {
                continue;
            }
            let [lx, lz] = to_l(u, x, z);
            if lx.abs() < hull_of(u) && lz.abs() < u.dims.unwrap().l / 2.0 {
                return Some((*u, lx, lz));
            }
        }
        None
    }
}

impl GroundWorld for Stub {
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        terrain(x, z)
    }
    fn hole_of(&mut self, x: f64, z: f64) -> bool {
        HOLES.iter().any(|h| (x - h[0]) * (x - h[0]) + (z - h[1]) * (z - h[1]) < h[2] * h[2])
    }
    fn in_zone(&mut self, x: f64, _z: f64) -> bool {
        x > -200.0
    }
    fn has_zone_ground(&self) -> bool {
        self.interior
    }
    fn zone_ground(&mut self, _x: f64, z: f64) -> &'static str {
        if z > 100.0 { "mud" } else { "dirt" }
    }
    fn pads(&self) -> &[GrPad] {
        &self.pads
    }
    fn islands(&self) -> &[GrIsland] {
        &self.islands
    }
    fn units(&self) -> &[GrShip] {
        &self.units
    }
    fn carrier(&self) -> Option<GrShip> {
        Some(self.units[0])
    }
    fn deck_y(&mut self, x: f64, z: f64) -> f64 {
        let Some((u, lx, lz)) = self.ship_under(x, z) else { return -1e9 };
        let d = u.dims.unwrap();
        let mut h = d.deck;
        if u.ty == "carrier" && (lx - d.tower_x).abs() < 3.0 && (lz - d.tower_z).abs() < 9.0 {
            h = d.deck + 17.0;
        }
        match u.frame.att {
            Some(a) => ship_point_y(u.frame.p.y, a[0], a[1], a[2], lx, h, lz),
            None => u.frame.p.y + h,
        }
    }
    fn ship_at(&mut self, x: f64, z: f64) -> Option<u64> {
        self.ship_under(x, z).map(|s| s.0.id)
    }
    fn surf_vel(&mut self, x: f64, z: f64) -> Option<SurfVel> {
        self.ship_under(x, z).map(|(u, _, _)| SurfVel {
            vx: 3.0 * u.id as f64,
            vy: 0.1,
            vz: -1.0,
            w: 0.01 * u.id as f64,
            cx: u.frame.p.x,
            cz: u.frame.p.z,
        })
    }
    fn has_crafts(&self) -> bool {
        self.interior
    }
    fn craft_bounds(&mut self, skip: Option<u64>) -> Vec<GBox> {
        self.crafts.iter().filter(|b| b.id != skip || skip.is_none()).copied().collect()
    }
    fn surface_provider(&mut self, x: f64, z: f64, t: f64) -> Option<&'static str> {
        if !self.interior {
            return None;
        }
        if (z - 50.0).abs() < 4.0 && t > 0.0 {
            return Some("road");
        }
        if x > 100.0 && x < 110.0 {
            return Some("dirt");
        }
        None
    }
    fn floor_providers(&mut self, x: f64, z: f64, y: f64, step: f64, f: f64) -> f64 {
        if !self.interior {
            return f;
        }
        let mut f = f;
        if x > 480.0 && x < 520.0 && z.abs() < 3.0 && 2.0 <= y + step && 2.0 > f {
            f = 2.0;
        }
        if x > 500.0 && x < 505.0 && z.abs() < 2.0 && 3.5 <= y + step && 3.5 > f {
            f = 3.5;
        }
        f
    }
    fn collider_source_count(&self) -> usize {
        if self.interior { 2 } else { 0 }
    }
    fn collider_source(&mut self, k: usize, x: f64, z: f64, r: f64) -> Vec<Collider> {
        if k == 1 {
            return if x > 80.0 {
                vec![Collider {
                    x: 90.0,
                    z: 60.0,
                    yaw: 0.0,
                    hl: Some(2.0),
                    hw: 2.0,
                    y0: Some(-100.0),
                    y1: Some(100.0),
                    ..Default::default()
                }]
            } else {
                vec![]
            };
        }
        let src = vec![
            Collider {
                x: 50.0,
                z: 80.0,
                yaw: 0.2,
                hl: Some(5.0),
                hw: 0.3,
                y0: Some(terrain(50.0, 80.0)),
                y1: Some(terrain(50.0, 80.0) + 2.0),
                soft: true,
                ..Default::default()
            },
            Collider {
                x: 70.0,
                z: 80.0,
                yaw: -0.4,
                hl: Some(4.0),
                hw: 3.0,
                y0: Some(terrain(70.0, 80.0)),
                y1: Some(terrain(70.0, 80.0) + 6.0),
                ..Default::default()
            },
            Collider {
                x: 60.0,
                z: 95.0,
                r: 0.4,
                y0: Some(terrain(60.0, 95.0)),
                y1: Some(terrain(60.0, 95.0) + 5.0),
                ..Default::default()
            },
            Collider { x: 62.0, z: 70.0, r: 1.2, ..Default::default() },
        ];
        src.into_iter().filter(|c| (c.x - x).abs() < r + 10.0 && (c.z - z).abs() < r + 10.0).collect()
    }
    fn stair_sources(&mut self, x: f64, z: f64, y: f64) -> bool {
        self.interior && x > 30.0 && x < 32.0 && z > 0.0 && z < 4.0 && y < 5.0
    }
    fn road_at(&mut self, _x: f64, z: f64) -> Option<bool> {
        if self.interior { Some((z - 50.0).abs() < 4.0) } else { None }
    }
    fn interior_zone_of(&mut self, _id: u64, x: f64, y: f64, z: f64) -> bool {
        (in_hangar(x, z) && y > 1.0 && y < 7.9) || (in_island(x, z) && y > 8.0 && y < 30.0)
    }
    fn interior_floor_at(&mut self, _id: u64, x: f64, y: f64, z: f64) -> Option<f64> {
        if x.abs() < 1.0 && z > 20.0 && z < 22.0 && y < 7.9 {
            return Some(f64::NEG_INFINITY);
        }
        if in_hangar(x, z) && y < 7.5 {
            return Some(1.5);
        }
        if in_island(x, z) && y >= 8.0 {
            return Some(8.0 + 3.0 * jsmath::min(4.0, ((y - 8.0) / 3.0).floor()));
        }
        None
    }
    fn interior_stair_at(&mut self, _id: u64, x: f64, y: f64, z: f64) -> bool {
        in_island(x, z) && z > 12.0 && y > 8.0
    }
    fn interior_boxes(&mut self, _id: u64) -> Vec<[f64; 6]> {
        vec![
            [8.0, 13.0, -3.0, -2.8, 8.0, 30.0],
            [8.0, 8.2, -3.0, 15.0, 8.0, 30.0],
            [12.8, 13.0, -3.0, 15.0, 8.0, 30.0],
            [-10.0, 10.0, 29.8, 30.0, 1.5, 7.9],
            [-10.2, -10.0, -30.0, 30.0, 1.5, 7.9],
        ]
    }
    fn interior_ladders(&mut self, _id: u64) -> Vec<Ladder> {
        vec![Ladder {
            ship: "carrier",
            side: None,
            name: "BRIDGE LADDER".into(),
            lx: 10.0,
            lz: 5.0,
            yaw: 0.0,
            y0: 11.0,
            y1: 14.0,
            w: 0.8,
            top: [0.0, -0.8],
        }]
    }
    fn parts_island_floor(&mut self, id: u64, tx: f64, tz: f64) -> Option<Option<f64>> {
        if self.interior || id != 1 {
            return None;
        }
        Some(if tx.abs() < 3.0 && tz.abs() < 9.0 { Some(17.0 - (if tz > 0.0 { 4.0 } else { 0.0 })) } else { None })
    }
    fn parts_island_boxes(&mut self, id: u64) -> Option<Vec<[f64; 6]>> {
        if self.interior || id != 1 {
            return None;
        }
        Some(vec![[-3.0, 3.0, -9.0, 9.0, 0.0, 17.0], [-1.0, 1.0, -2.0, 2.0, 17.0, 25.0]])
    }
    fn parts_lift_y(&mut self, id: u64, lx: f64, lz: f64) -> Option<f64> {
        if self.interior || id != 1 {
            return None;
        }
        if lx > 12.0 && lz > -10.0 && lz < 0.0 { Some(self.lift) } else { None }
    }
    fn parts_local_deck(&mut self, id: u64, lx: f64, lz: f64) -> Option<f64> {
        if self.interior || id != 1 {
            return None;
        }
        Some(if lx > 8.0 && lx < 11.0 && lz > -22.0 && lz < -16.0 { 10.0 } else { 8.0 })
    }
    fn parts_ladders(&mut self, id: u64) -> Option<Vec<Ladder>> {
        if self.interior || id != 1 {
            return None;
        }
        Some(vec![Ladder {
            ship: "carrier",
            side: None,
            name: "MODEL LADDER".into(),
            lx: -12.0,
            lz: 30.0,
            yaw: std::f64::consts::PI,
            y0: -1.0,
            y1: 8.0,
            w: 1.0,
            top: [0.0, 0.9],
        }])
    }
    fn parts_boxes(&mut self, id: u64) -> Option<Vec<RailBox>> {
        if self.interior || id != 1 {
            return None;
        }
        Some(vec![
            RailBox { lx: 13.5, lz: -5.0, hw: 0.1, hl: 5.0, y0: self.lift, y1: self.lift + 1.1 },
            RailBox { lx: 12.5, lz: -10.0, hw: 1.0, hl: 0.1, y0: self.lift, y1: self.lift + 1.1 },
        ])
    }
}

pub fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
pub fn fin(v: f64) -> Value {
    if v == f64::INFINITY {
        json!("Infinity")
    } else if v == f64::NEG_INFINITY {
        json!("-Infinity")
    } else {
        json!(v)
    }
}

/// The world, the host and the extra colliders (their handles) of a case input.
pub fn build(inp: &Value) -> (Stub, GroundHost, Vec<u64>) {
    let interior = inp["kind"] == "interior";
    let cd = &inp["carrier"];
    let carrier = GrDims {
        l: f64_of(&cd["L"]),
        deck: f64_of(&cd["DECK"]),
        tower_x: f64_of(&cd["TOWER_X"]),
        tower_z: f64_of(&cd["TOWER_Z"]),
    };
    let trees: Vec<GrTree> = inp["trees"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            let t = f64s(t);
            GrTree { x: t[0], y: t[1], z: t[2], r: t[3], src: None }
        })
        .collect();
    let crafts: Vec<GBox> = inp["crafts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let c = f64s(c);
            GBox { x: c[0], z: c[1], yaw: c[2], hl: c[3], hw: c[4], y0: c[5], y1: c[6], id: Some(c[7] as u64) }
        })
        .collect();
    let units: Vec<GrShip> = inp["units"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            let p = f64s(&u["p"]);
            GrShip {
                id: u["id"].as_u64().unwrap(),
                ty: ty_of(u["type"].as_str().unwrap()),
                side: u["side"].as_i64().unwrap() as i32,
                frame: ShipFrame {
                    p: Vector3::new(p[0], p[1], p[2]),
                    yaw: f64_of(&u["yaw"]),
                    att: if u["att"].is_null() {
                        None
                    } else {
                        let a = f64s(&u["att"]);
                        Some([a[0], a[1], a[2]])
                    },
                },
                dims: if u["dims"].is_null() {
                    None
                } else {
                    let d = f64s(&u["dims"]);
                    Some(GrDims { l: d[0], deck: d[1], tower_x: d[2], tower_z: d[3] })
                },
                sinking: opt(&u["sinking"]),
                interior: u["interior"].as_bool().unwrap(),
            }
        })
        .collect();
    let islands: Vec<GrIsland> = inp["islands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| GrIsland {
            name: i["name"].as_str().unwrap().into(),
            x: f64_of(&i["x"]),
            z: f64_of(&i["z"]),
            r: f64_of(&i["r"]),
            owner: i["owner"].as_i64().unwrap() as i32,
            pad: Some(GrIslandPad { x: f64_of(&i["pad"]["x"]), z: f64_of(&i["pad"]["z"]), r: f64_of(&i["pad"]["r"]) }),
            structs: i.get("structs").map(|s| {
                s.as_array()
                    .unwrap()
                    .iter()
                    .map(|s| GrStruct {
                        x: f64_of(&s["x"]),
                        y: f64_of(&s["y"]),
                        z: f64_of(&s["z"]),
                        r: f64_of(&s["r"]),
                        h: f64_of(&s["h"]),
                        kind: s["kind"].as_str().unwrap().into(),
                        dead: s["dead"].as_bool().unwrap(),
                    })
                    .collect()
            }),
        })
        .collect();
    let pads = vec![GrPad { x: 0.0, z: 0.0, cave: false }, GrPad { x: 200.0, z: 150.0, cave: true }];
    let w = Stub { interior, units, islands, pads, crafts, lift: 8.0 };
    let mut gr = GroundHost::new(carrier, &trees);
    let mut extra = Vec::new();
    if interior {
        extra.push(gr.add_collider(Collider { x: 15.0, z: 15.0, r: 1.0, ..Default::default() }));
        extra.push(gr.add_collider(Collider {
            x: -20.0,
            z: 30.0,
            yaw: 0.3,
            hl: Some(3.0),
            hw: 1.5,
            y0: Some(0.0),
            y1: Some(20.0),
            ..Default::default()
        }));
        extra.push(gr.add_collider(Collider {
            x: 5.0,
            z: -40.0,
            r: 0.8,
            y0: Some(2.0),
            y1: Some(3.0),
            ..Default::default()
        }));
    }
    (w, gr, extra)
}

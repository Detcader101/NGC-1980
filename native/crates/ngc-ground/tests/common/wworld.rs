//! The stub WORLD of the wheeled goldens (tools/golden/ground/_support/wworld.mjs): the road along z = 50 with its
//! bridge, the town square, the buildings and posts, two other vehicles, shipNear; on the ground host's stub world.
//! Include after `common/groundworld.rs` (`#[path = "common/wworld.rs"] mod wworld;`).

use super::groundworld::*;
use ngc_ground::root::ground::GBox;
use ngc_ground::wheeled::wheeledenv::*;
use ngc_world::net::RoadHere;

pub const BRIDGE_Y: f64 = 30.0;

pub fn boxes() -> Vec<WBox> {
    let t = terrain;
    vec![
        WBox {
            b: GBox {
                x: 80.0,
                z: 20.0,
                yaw: 0.5,
                hl: 5.0,
                hw: 4.0,
                y0: t(80.0, 20.0) - 0.6,
                y1: t(80.0, 20.0) + 8.0,
                id: None,
            },
            id: Some("house".into()),
        },
        WBox {
            b: GBox {
                x: -40.0,
                z: -60.0,
                yaw: 0.0,
                hl: 3.0,
                hw: 3.0,
                y0: t(-40.0, -60.0) - 0.6,
                y1: t(-40.0, -60.0) + 4.0,
                id: None,
            },
            id: None,
        },
    ]
}
pub fn circles() -> Vec<WCircle> {
    let t = terrain;
    vec![
        WCircle {
            x: 20.0,
            z: -20.0,
            r: 0.3,
            y0: t(20.0, -20.0) - 0.6,
            y1: t(20.0, -20.0) + 12.0,
            id: Some("lamp".into()),
        },
        WCircle { x: 22.0, z: -24.0, r: 2.25, y0: t(22.0, -24.0) - 0.6, y1: t(22.0, -24.0) + 12.0, id: None },
    ]
}
pub fn others() -> Vec<GBox> {
    let t = terrain;
    vec![
        GBox { x: 10.0, z: 30.0, yaw: 0.3, hl: 2.0, hw: 0.9, y0: t(10.0, 30.0), y1: t(10.0, 30.0) + 2.0, id: Some(21) },
        GBox { x: 14.0, z: 33.0, yaw: 1.3, hl: 3.0, hw: 1.2, y0: t(14.0, 33.0), y1: t(14.0, 33.0) + 3.0, id: Some(22) },
    ]
}

impl WheeledWorld for Stub {
    fn has_world_road_at(&self) -> bool {
        true
    }
    fn world_road_at(&mut self, x: f64, z: f64) -> Option<RoadHere> {
        if x * x + (z + 100.0) * (z + 100.0) < 36.0 {
            return Some(RoadHere {
                surface: "tarmac",
                typ: "square",
                kind: None,
                bridge: false,
                y: terrain(x, z),
                road: -1,
                s: 0.0,
                heading: 0.0,
                dist: 0.0,
                hw: 6.0,
            });
        }
        if (z - 50.0).abs() < 4.0 && x > -500.0 && x < 500.0 {
            let br = x > 200.0 && x < 260.0;
            return Some(RoadHere {
                surface: if x > 300.0 {
                    "dirt"
                } else if x < -300.0 {
                    ""
                } else {
                    "tarmac"
                },
                typ: if x > 300.0 {
                    "dirt"
                } else if x < -100.0 {
                    "lane"
                } else {
                    "tarmac"
                },
                kind: None,
                bridge: br,
                y: if br { BRIDGE_Y } else { terrain(x, z) },
                road: if x < -300.0 { 5 } else { 3 },
                s: x + 600.0,
                heading: 0.0,
                dist: (z - 50.0).abs(),
                hw: 4.0,
            });
        }
        None
    }
    fn has_road_point(&self) -> bool {
        true
    }
    fn road_point(&mut self, _road: i64, s: f64) -> RoadPt {
        RoadPt { x: s - 600.0, z: 50.0 + 0.0, dx: 1.0, dz: 0.0 }
    }
    fn buildings_near(&mut self, x: f64, z: f64, r: f64) -> (Vec<WBox>, Vec<WCircle>) {
        (
            boxes().into_iter().filter(|b| (b.b.x - x).abs() < r + 16.0 && (b.b.z - z).abs() < r + 16.0).collect(),
            circles().into_iter().filter(|b| (b.x - x).abs() < r + 16.0 && (b.z - z).abs() < r + 16.0).collect(),
        )
    }
    fn vehicles_near(&mut self, me: Option<u64>, x: f64, z: f64, r: f64) -> Option<Vec<GBox>> {
        Some(
            others()
                .into_iter()
                .filter(|b| b.id != me && (b.x - x).abs() < r + 8.0 && (b.z - z).abs() < r + 8.0)
                .collect(),
        )
    }
    fn ship_near(&mut self, x: f64, z: f64, r: f64) -> Option<bool> {
        Some(self.units.iter().any(|u| u.dims.is_some() && (u.frame.p.x - x).abs() < r && (u.frame.p.z - z).abs() < r))
    }
}

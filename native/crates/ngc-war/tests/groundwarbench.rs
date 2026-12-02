//! tools/groundwarbench.mjs's assertions on the port: section 2 (the seized MBTs on trackfm through mbttrack.js's
//! drive: road speed, acceleration, braking, the neutral pivot, sitting level, the autopilot, the level of detail) and
//! section 3 (road routes). Sections 1 (the Marine's body: the infantry domain's marine.js) and 4 (whole fights:
//! groundsim.js) wait for those ports (findings/native-war.md).
use ngc_core::jsmath::{hypot2, min};
use ngc_ground::armor::trackfm::{TrackEnv, soil_of_name};
use ngc_war::groundwar::mbttrack::{Node, Road, RouteOpts, TrackDrive, road_route, track_params};
use ngc_war::runaway::mbt::{self, Mbt, mbt_params};

struct Check(u32, Vec<String>);
impl Check {
    fn check(&mut self, ok: bool, name: &str, info: String) {
        println!("{}  {name}  -  {info}", if ok { "PASS" } else { "FAIL" });
        if ok {
            self.0 += 1;
        } else {
            self.1.push(name.into());
        }
    }
}

/// `{ height: () => 0, surface: () => 'paved', water: () => -Infinity }`
struct Road0;
impl TrackEnv for Road0 {
    fn height(&mut self, _x: f64, _z: f64) -> f64 {
        0.0
    }
    fn surface(&mut self, _x: f64, _z: f64) -> usize {
        soil_of_name("paved")
    }
    fn has_water(&self) -> bool {
        true
    }
    fn water(&mut self, _x: f64, _z: f64) -> Option<f64> {
        Some(f64::NEG_INFINITY)
    }
}

type Tank = Mbt<TrackDrive>;
fn tank(id: &str) -> Tank {
    let p = mbt_params(id);
    let d = TrackDrive::new(&p, None).unwrap();
    let mut t = Mbt::new(p, d, 0);
    t.place::<dyn TrackEnv>(0.0, 0.0, 0.0, &mut Road0);
    t
}
fn step(t: &mut Tank, cmd: mbt::Cmd) {
    let mut c = cmd;
    t.step::<dyn TrackEnv>(1.0 / 60.0, &mut c, &mut Road0);
}
fn tc(throttle: f64, steer: f64, brake: f64) -> mbt::Cmd {
    mbt::Cmd { throttle, steer, brake, ..Default::default() }
}

#[test]
fn section2_mbts_on_trackfm() {
    let mut ck = Check(0, Vec::new());
    for (id, vmax) in [("m1a2", 67.0), ("t90m", 60.0)] {
        let name = mbt_params(id).name;
        let mut t = tank(id);
        let mut t32: Option<f64> = None;
        let t0 = std::time::Instant::now();
        for i in 0..3600 {
            step(&mut t, tc(1.0, 0.0, 0.0));
            if t32.is_none() && t.drive.speed > 32.0 / 3.6 {
                t32 = Some(i as f64 / 60.0);
            }
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0 / 3600.0;
        let top = t.drive.speed * 3.6;
        ck.check(
            (top - vmax).abs() / vmax < 0.08,
            &format!("{name}: top speed on the road {top:.1} km/h (published {vmax}, C)"),
            String::new(),
        );
        let t32 = t32.unwrap_or(f64::NAN);
        ck.check(
            t32 > 4.0 && t32 < 10.0,
            &format!("{name}: 0-32 km/h in {t32:.1} s (INFERRED band 4-10)"),
            String::new(),
        );
        for _ in 0..600 {
            step(&mut t, tc(0.0, 0.0, 1.0));
        }
        ck.check(t.drive.speed.abs() < 0.2, &format!("{name}: brakes to a stop"), format!("{:.2}", t.drive.speed));
        let y0 = t.drive.yaw;
        for _ in 0..300 {
            step(&mut t, tc(0.0, 1.0, 0.0));
        }
        let piv = (t.drive.yaw - y0) / 5.0 * 57.3;
        ck.check(
            piv < -10.0 && piv > -40.0,
            &format!("{name}: pivots in neutral (to the right for steer +)"),
            format!("{piv:.1} deg/s"),
        );
        ck.check(ms < 0.5, &format!("{name}: {ms:.3} ms per 60 Hz frame (120 Hz substeps)"), String::new());
        // at rest on flat ground the hull sits level and every roadwheel bears
        let mut t0 = tank(id);
        for _ in 0..600 {
            step(&mut t0, tc(0.0, 0.0, 1.0));
        }
        let pitch0 = t0.drive.pitch * 57.2958;
        let all = t0.drive.sim.wheels.iter().flatten().all(|w| w.n > 0.0);
        ck.check(
            pitch0.abs() < 0.3 && all,
            &format!("{name}: sits level at rest on flat ground, every roadwheel bearing"),
            format!("pitch {pitch0:.2} deg"),
        );
        // the autopilot reaches a point 180 m away
        let mut t2 = tank(id);
        let mut tt = 0.0;
        while tt < 90.0 {
            let (dx, dz) = (150.0 - t2.drive.p[0], -100.0 - t2.drive.p[2]);
            let d = hypot2(dx, dz);
            if d < 6.0 {
                break;
            }
            let sp = min(10.0, d * 0.5);
            step(&mut t2, mbt::Cmd { v: Some([dx / d * sp, dz / d * sp]), ..Default::default() });
            tt += 1.0 / 60.0;
        }
        ck.check(
            tt < 40.0 && t2.drive.p[1].abs() < 0.1 && t2.drive.wheel_spin[0] > 100.0,
            &format!("{name}: mbt.js's autopilot drives the trackfm hull 180 m to a point"),
            format!("{tt:.1} s"),
        );
        // level of detail: to the placeholder and back without a jump
        let mut t3 = tank(id);
        for _ in 0..300 {
            step(&mut t3, tc(0.6, 0.1, 0.0));
        }
        let (p0, v0) = (t3.drive.p, t3.drive.speed);
        t3.drive.set_detail(false, &mut Road0);
        let p1 = t3.drive.p;
        for _ in 0..120 {
            step(&mut t3, tc(0.6, 0.1, 0.0));
        }
        let (p2, v2) = (t3.drive.p, t3.drive.speed);
        t3.drive.set_detail(true, &mut Road0);
        let p3 = t3.drive.p;
        for _ in 0..60 {
            step(&mut t3, tc(0.6, 0.1, 0.0));
        }
        ck.check(
            hypot2(p1[0] - p0[0], p1[2] - p0[2]) < 0.05
                && hypot2(p3[0] - p2[0], p3[2] - p2[2]) < 0.3
                && (t3.drive.speed - v2).abs() < 3.0,
            &format!("{name}: level of detail hands over without a jump"),
            format!("speeds {v0:.1} / {v2:.1} / {:.1} m/s", t3.drive.speed),
        );
    }
    ck.check(
        track_params("m1a2").unwrap().track.wheels.len() == 7 && track_params("t90m").unwrap().track.wheels.len() == 6,
        "roadwheels: M1A2 seven, T-90M six a side (C)",
        String::new(),
    );
    println!("{} passed, {} failed", ck.0, ck.1.len());
    assert!(ck.1.is_empty(), "{:?}", ck.1);
}

#[test]
fn section3_road_routes() {
    let mut ck = Check(0, Vec::new());
    let mk = |id: f64, pts: Vec<[f64; 2]>| {
        let xs: Vec<f64> = pts.iter().map(|p| p[0]).collect();
        let zs: Vec<f64> = pts.iter().map(|p| p[1]).collect();
        let mut s = vec![0.0];
        for i in 1..pts.len() {
            s.push(s[i - 1] + hypot2(xs[i] - xs[i - 1], zs[i] - zs[i - 1]));
        }
        let len = *s.last().unwrap();
        Road { id, xs, zs, s, len, junctions: Vec::new() }
    };
    let mut r1 = mk(1.0, (0..21).map(|i| [-200.0 + i as f64 * 20.0, 0.0]).collect());
    let r2 = mk(2.0, (0..11).map(|i| [0.0, -(i as f64) * 20.0]).collect());
    r1.junctions.push((200.0, 2.0, false));
    let roads = vec![r1, r2];
    let nodes: Vec<Node> = Vec::new();
    let route = road_route(&roads, &nodes, -190.0, 15.0, 10.0, -195.0, RouteOpts::default());
    let via = route.as_ref().is_some_and(|r| r.iter().any(|p| p[0].abs() < 3.0 && p[1].abs() < 3.0));
    let end_ok = route.as_ref().is_some_and(|r| {
        let e = r[r.len() - 1];
        hypot2(e[0] - 10.0, e[1] + 195.0) < 1.0
    });
    ck.check(
        route.is_some() && via && end_ok,
        "road route: along the first road to the junction, up the second, to the goal",
        route.as_ref().map_or("none".into(), |r| format!("{} points", r.len())),
    );
    ck.check(
        road_route(&roads, &nodes, -190.0, 300.0, 10.0, -195.0, RouteOpts::default()).is_none(),
        "no road near the start: no route (the driver goes cross-country)",
        String::new(),
    );
    println!("{} passed, {} failed", ck.0, ck.1.len());
    assert!(ck.1.is_empty(), "{:?}", ck.1);
}

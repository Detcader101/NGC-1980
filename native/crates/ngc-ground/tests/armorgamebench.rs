#![recursion_limit = "512"]
//! tools/armorgamebench.mjs ported whole: the armour's game layer (the AI driver, the island-world environment of
//! armorworld.js, riding a moving, turning deck). Every check is the bench's own, with its thresholds.
//! The bench's first block samples points with `Math.random` (unseeded in Node); here a mulberry32: the checks are
//! bounds over 400 points, so the sample does not decide them.
//!
//! `cargo test -p ngc-ground --test armorgamebench -- --nocapture`

mod common;

use common::Bench;
use common::fx;
use common::tank::*;
use ngc_core::jsmath;
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_ground::armor::armordriver::{DriveInput, DriverOpts, TrackDriver};
use ngc_ground::armor::armorworld::*;
use ngc_ground::armor::trackfm::{Obstacle, ResetOpts};
use ngc_ground::root::ground::GBox;
use ngc_ground::root::platform::{Rider, ShipFrame};
use ngc_world::layout::Item;

fn island_h(x: f64, z: f64) -> f64 {
    let r = jsmath::hypot2(x, z);
    26.0 * jsmath::max(-0.6, 1.0 - jsmath::pow(r / 300.0, 2.0)) + 2.0 * jsmath::sin(x * 0.02) * jsmath::cos(z * 0.017)
}

/// The bench's stub island world (`createArmorWorld({...})`).
struct Isl {
    ship: ShipFrame,
    felled: usize,
}
impl Isl {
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
impl ArmorHost for Isl {
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        island_h(x, z)
    }
    fn ships(&mut self) -> Vec<ArmShip> {
        vec![ArmShip { id: 1, l: Some(120.0), frame: self.ship }]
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
    fn ship_frame(&self, _id: u64) -> ShipFrame {
        self.ship
    }
    fn has_road_at(&self) -> bool {
        true
    }
    fn road_at(&mut self, x: f64, z: f64) -> Option<ArmRoad> {
        if (z - 100.0).abs() < 3.0 && x > 0.0 && x < 200.0 {
            Some(ArmRoad { surface: "tarmac", bridge: false, y: island_h(x, z) })
        } else {
            None
        }
    }
    fn items(&mut self) -> Vec<Item> {
        vec![Item::new("house", -40.0, 120.0).n("yaw", 0.3).n("w", 8.0).n("d", 6.0).n("h", 6.0)]
    }
    fn structs(&mut self) -> Option<Vec<ArmStruct>> {
        Some(Vec::new())
    }
    fn bounds(&mut self, _skip: Option<u64>) -> Option<Vec<GBox>> {
        Some(Vec::new())
    }
    fn on_fell(&mut self, _src: Option<u64>, _idx: usize, _dir_x: f64, _dir_z: f64) {
        self.felled += 1;
    }
}
fn world() -> (ArmorWorld, Isl) {
    let trees = [
        ArmTree { x: 40.0, z: -60.0, y: island_h(40.0, -60.0), r: 0.9 * 0.8 },
        ArmTree { x: 60.0, z: -60.0, y: island_h(60.0, -60.0), r: 0.9 * 2.6 },
    ];
    let aw = ArmorWorld::new(&[[0.0, 0.0, 20.0]], &[[-150.0, 0.0, 9.0]], &trees, None, None);
    let h = Isl { ship: ShipFrame { p: Vector3::new(0.0, 0.0, 900.0), yaw: 0.0, att: None }, felled: 0 };
    (aw, h)
}
fn inp(d: &DriveInput) -> In {
    In {
        throttle: Some(d.throttle),
        brake: Some(d.brake),
        steer: Some(d.steer),
        range: Some(d.range),
        park: Some(d.park),
        ..In::default()
    }
}
fn ro(range: &'static str, park: Option<bool>) -> ResetOpts {
    ResetOpts { range: Some(range), park, ..ResetOpts::default() }
}

#[test]
fn armorgamebench() {
    let mut b = Bench::new();
    let (mut aw, mut h) = world();
    let mut rnd = Mulberry32::new(1);
    let mut random = move || rnd.next_f64();

    println!("--- the environment on a stub island ---");
    {
        let mut st = ArmorEnvState::new(None);
        let mut env = ArmorEnvView { aw: &mut aw, h: &mut h, e: &mut st };
        env.prep(10.0, 10.0);
        let mut max_err: f64 = 0.0;
        for _ in 0..400 {
            let x = (random() - 0.5) * 500.0;
            let z = (random() - 0.5) * 500.0;
            max_err = jsmath::max(max_err, (env.height_at(x, z) - island_h(x, z)).abs());
        }
        b.check(
            "bicubic 2 m terrain within 5 cm of terrainH",
            max_err < 0.05,
            &format!("max {} cm", fx(max_err * 100.0, 1)),
            "< 5 cm (smooth ground)",
        );
        let mut kink: f64 = 0.0;
        for _ in 0..400 {
            let x = (random() - 0.5) * 400.0;
            let z = (random() - 0.5) * 400.0;
            let e = 0.25;
            kink = jsmath::max(
                kink,
                (env.height_at(x + e, z) + env.height_at(x - e, z) - 2.0 * env.height_at(x, z)).abs(),
            );
        }
        b.check(
            "no false edges on smooth ground",
            kink < 0.01,
            &format!("2nd diff {} mm", fx(kink * 1000.0, 1)),
            "< 10 mm (trackfm edge = 50 mm)",
        );
        let s = [
            env.surface_name(5.0, 5.0),
            env.surface_name(100.0, 100.0),
            env.surface_name(0.0, 296.0),
            env.surface_name(150.0, -40.0),
        ];
        b.check(
            "surfaces: pad / road / beach / hill",
            s[0] == "paved" && s[1] == "paved" && s[2] == "sand" && ["grass", "dirt", "mud", "rock"].contains(&s[3]),
            &s.join(" "),
            "paved paved sand natural",
        );
        let (w0, w1) = (env.water_at(0.0, 330.0), env.water_at(0.0, 0.0));
        b.check(
            "water: sea level over the sea bed, dry land",
            w0 == 0.0 && w1 == f64::NEG_INFINITY,
            &format!("{w0} / {w1}"),
            "0 / -Infinity",
        );
    }
    {
        let mut st = ArmorEnvState::new(None);
        let mut de = ArmorEnvView { aw: &mut aw, h: &mut h, e: &mut st };
        de.prep(0.0, 900.0);
        let (hh, ww, ss) = (de.height_at(0.0, 900.0), de.water_at(0.0, 900.0), de.surface_name(0.0, 900.0));
        b.check(
            "a ship deck is the ground there (no water)",
            hh == 12.0 && ww == f64::NEG_INFINITY && ss == "paved",
            &format!("{hh} {ww} {ss}"),
            "12 -Infinity paved",
        );
        let ob = de.obstacles_at(50.0, -60.0, 10.0);
        b.check(
            "obstacles: trees in reach (cyl, breakable)",
            ob.iter().filter(|o| o.break_n.is_some()).count() == 2,
            &format!("{} obstacles", ob.len()),
            "2 trees",
        );
        let oh = de.obstacles_at(-40.0, 118.0, 6.0);
        b.check(
            "obstacles: a village house as a box",
            oh.iter().any(|o| !o.cyl && o.id.starts_with("house")),
            &oh.iter().map(|o| if o.cyl { "cyl" } else { "box" }).collect::<Vec<_>>().join(","),
            "box",
        );
    }
    {
        let mut st = ArmorEnvState::new(None);
        let mut env = ArmorEnvView { aw: &mut aw, h: &mut h, e: &mut st };
        env.prep(0.0, 0.0);
        let rc = env.raycast_full(&[0.0, island_h(0.0, 0.0) + 3.0, 0.0], &[0.995, -0.0998, 0.0], 2000.0, false);
        b.check(
            "laser: ranges the ground",
            rc.is_some_and(|r| r > 0.0 && r < 400.0),
            &format!("{} m", rc.map_or("null".into(), |r| fx(r, 0))),
            "the hill side within 400 m",
        );
    }

    println!("--- the AI driver ---");
    let drive = |veh: &str, pts: Vec<[f64; 2]>, secs: f64, speed: Option<f64>| {
        let mut v = make(veh);
        let mut env = flat("dirt");
        v.reset(0.0, 0.0, 0.0, Some(&mut env), &ro("N", Some(true)));
        let mut d = TrackDriver::new(v.fm(), DriverOpts::default());
        let last = *pts.last().unwrap();
        d.follow(pts, Some(speed.unwrap_or(7.0)), Some(3.0), false);
        let (mut t, mut max_v, mut thrown) = (0.0, 0.0_f64, false);
        while t < secs {
            let i = d.update(v.fm(), None, DT);
            for e in v.step(&mut env, &inp(&i)) {
                if e.ty == "thrown" {
                    thrown = true;
                }
            }
            max_v = jsmath::max(max_v, v.fm().out.fwd.abs());
            if d.state == "arrived" && v.fm().out.fwd.abs() < 0.1 {
                break;
            }
            t += DT;
        }
        let o = v.fm().origin();
        (t, d.state, jsmath::hypot2(o[0] - last[0], o[2] - last[1]), max_v, thrown)
    };
    for veh in ["m60", "m113"] {
        let n = if veh == "m60" { "M60A3" } else { "M113A2" };
        let (t, state, miss, max_v, _) = drive(veh, vec![[0.0, -200.0]], 90.0, None);
        b.check(
            &format!("{n}: drives 200 m ahead and stops"),
            state == "arrived" && miss < 4.0,
            &format!("{} m off, {} s, {} km/h", fx(miss, 1), fx(t, 0), fx(max_v * 3.6, 0)),
            "< 4 m, arrived",
        );
        let (t, state, miss, _, thrown) = drive(veh, vec![[120.0, 30.0]], 90.0, None);
        b.check(
            &format!("{n}: turns to a target behind-right"),
            state == "arrived" && miss < 4.0 && !thrown,
            &format!("{} m off, {} s", fx(miss, 1), fx(t, 0)),
            "< 4 m, no thrown track",
        );
        let (t, state, miss, _, thrown) =
            drive(veh, vec![[0.0, -60.0], [60.0, -60.0], [60.0, 0.0], [0.0, 0.0]], 160.0, Some(6.0));
        b.check(
            &format!("{n}: a 60 m square route"),
            state == "arrived" && miss < 4.0 && !thrown,
            &format!("{} m off, {} s", fx(miss, 1), fx(t, 0)),
            "< 4 m back at the start",
        );
    }
    {
        // stuck: a wall ahead -> backs off, retries, gives up
        let mut v = make("m60");
        let mut env = flat("dirt");
        env.obstacles = Some(Box::new(|| {
            vec![Obstacle {
                cyl: false,
                x: 0.0,
                z: -12.0,
                r: 0.0,
                hx: 20.0,
                hz: 1.0,
                yaw: 0.0,
                top: 4.0,
                id: "wall".into(),
                break_n: None,
            }]
        }));
        v.reset(0.0, 0.0, 0.0, Some(&mut env), &ro("N", None));
        let mut d = TrackDriver::new(v.fm(), DriverOpts::default());
        d.go_to(0.0, -60.0, Some(4.0), None, false);
        let mut t = 0.0;
        while t < 300.0 && d.state != "stuck" {
            let i = d.update(v.fm(), None, DT);
            v.step(&mut env, &inp(&i));
            t += DT;
        }
        b.check(
            "M60A3: blocked by a wall: backs off, retries, gives up",
            d.state == "stuck" && d.tries > 12.0,
            &format!("{}, {} tries", d.state, d.tries),
            "'stuck' after 12 retries (armor-mission)",
        );
    }

    println!("--- riding a moving, turning deck (platform carry) ---");
    for veh in ["m60", "m113"] {
        let n = if veh == "m60" { "M60A3" } else { "M113A2" };
        h.ship.p.x = 0.0;
        h.ship.p.z = 900.0;
        h.ship.yaw = 0.0;
        let mut v = make(veh);
        let mut es = ArmorEnvState::new(None);
        let mut st = Rider { yaw: f64::NAN, ..Default::default() };
        {
            let mut env = ArmorEnvView { aw: &mut aw, h: &mut h, e: &mut es };
            env.prep(5.0, 890.0);
            v.reset(5.0, 890.0, 0.4, Some(&mut env), &ro("N", Some(true)));
        }
        let frame = |v: &mut V, aw: &mut ArmorWorld, h: &mut Isl, es: &mut ArmorEnvState, st: &mut Rider, i: &In| {
            let o = v.fm().origin();
            ArmorEnvView { aw, h, e: es }.prep(o[0], o[2]);
            aw.carry(h, v.fm_mut(), st);
            v.step(&mut ArmorEnvView { aw, h, e: es }, i);
            aw.settle(h, v.fm(), st);
        };
        let mut t = 0.0;
        while t < 1.0 {
            // the bench preps at (5, 890) here
            ArmorEnvView { aw: &mut aw, h: &mut h, e: &mut es }.prep(5.0, 890.0);
            aw.carry(&mut h, v.fm_mut(), &mut st);
            v.step(&mut ArmorEnvView { aw: &mut aw, h: &mut h, e: &mut es }, &park());
            aw.settle(&mut h, v.fm(), &mut st);
            t += DT;
        }
        let loc0 = st.loc.map(|l| [l.x, l.z]);
        let yaw0 = v.fm().out.heading - h.ship.yaw;
        let mut t = 0.0;
        while t < 30.0 {
            h.ship.yaw += 0.026 * DT;
            h.ship.p.x += -jsmath::sin(h.ship.yaw) * 6.0 * DT;
            h.ship.p.z += -jsmath::cos(h.ship.yaw) * 6.0 * DT;
            frame(&mut v, &mut aw, &mut h, &mut es, &mut st, &park());
            t += DT;
        }
        let loc1 = st.loc.map(|l| [l.x, l.z]);
        let slip = match (loc0, loc1) {
            (Some(a), Some(c)) => jsmath::hypot2(c[0] - a[0], c[1] - a[1]),
            _ => 99.0,
        };
        let dyaw = (v.fm().out.heading - h.ship.yaw - yaw0).abs();
        b.check(
            &format!("{n}: parked on a deck that sails and turns 45 deg"),
            st.plat == Some(1) && slip < 0.1 && dyaw < 0.01,
            &format!("slip {} cm, heading {} deg", fx(slip * 100.0, 1), fx(dyaw * 57.3, 2)),
            "< 10 cm, < 0.6 deg, still aboard",
        );
        // drive 20 m forward along the deck while she turns
        let _d = TrackDriver::new(v.fm(), DriverOpts::default());
        let lz0 = st.loc.unwrap().z;
        let mut dz = 0.0;
        let mut t = 0.0;
        while t < 14.0 {
            h.ship.yaw += 0.026 * DT;
            h.ship.p.x += -jsmath::sin(h.ship.yaw) * 6.0 * DT;
            h.ship.p.z += -jsmath::cos(h.ship.yaw) * 6.0 * DT;
            let i = if t < 8.0 {
                In {
                    throttle: Some(0.5),
                    range: Some(if veh == "m60" { "L" } else { "1-2" }),
                    park: Some(false),
                    steer: Some(0.0),
                    ..In::default()
                }
            } else {
                In { throttle: Some(0.0), brake: Some(1.0), park: Some(false), range: Some("N"), ..In::default() }
            };
            frame(&mut v, &mut aw, &mut h, &mut es, &mut st, &i);
            dz = lz0 - st.loc.map_or(lz0, |l| l.z);
            t += DT;
        }
        b.check(
            &format!("{n}: drives along the deck under way (relative to it)"),
            st.plat == Some(1) && dz > 5.0 && dz < 40.0 && v.fm().out.fwd.abs() < 1.0,
            &format!("{} m forward on deck, {} km/h rel", fx(dz, 1), fx(v.fm().out.fwd * 3.6, 1)),
            "5-40 m, stopped, aboard",
        );
    }
    {
        // knockdown: the M60 pushes over the small tree, not the big one
        let mut v = make("m60");
        let mut es = ArmorEnvState::new(None);
        let mut ev: Vec<String> = Vec::new();
        let (sx, sz) = (40.0, -30.0);
        {
            let mut env = ArmorEnvView { aw: &mut aw, h: &mut h, e: &mut es };
            env.prep(sx, sz);
            v.reset(sx, sz, 0.0, Some(&mut env), &ro("N", None));
        }
        let mut d = TrackDriver::new(v.fm(), DriverOpts::default());
        d.go_to(40.0, -90.0, Some(3.0), None, false);
        let mut t = 0.0;
        while t < 40.0 && d.state == "driving" {
            let o = v.fm().origin();
            ArmorEnvView { aw: &mut aw, h: &mut h, e: &mut es }.prep(o[0], o[2]);
            let i = d.update(v.fm(), None, DT);
            let evs = v.step(&mut ArmorEnvView { aw: &mut aw, h: &mut h, e: &mut es }, &inp(&i));
            for e in evs {
                if e.ty == "knockdown" {
                    let id =
                        e.x.iter()
                            .find(|p| p.0 == "id")
                            .map(|p| match &p.1 {
                                ngc_ground::wheeled::vehiclefm::EvVal::Str(s) => s.clone(),
                                _ => String::new(),
                            })
                            .unwrap_or_default();
                    aw.fell(&mut h, &id, 0.0, -1.0);
                    ev.push(id);
                }
            }
            t += DT;
        }
        b.check(
            "M60A3 pushes over a small tree (event, host lays it down)",
            ev.iter().any(|e| e == "tree0") && h.felled == 1,
            &(if ev.is_empty() { "none".into() } else { ev.join(",") }),
            "tree0 knocked down",
        );
    }
    b.done();
}

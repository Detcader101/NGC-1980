//! The wheeled play struct (wheeledcraft.js's simulation) driven as the program drives it: an M151A2 from HOME's motor
//! pool on the ground host's stub world: get in, start it with I, drive with W, brake with S, the gunner's M60, get
//! out; an M35A2 parked on the moving ALBATROSS. Behaviour checks (no golden: see findings/native-ground.md).
//!
//! `cargo test -p ngc-ground --test wheeledplay -- --nocapture`

#[path = "common/groundworld.rs"]
mod groundworld;
use groundworld::*;

use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_golden::Golden;
use ngc_ground::play::wheeledplay::*;
use ngc_ground::wheeled::vehiclefm::seeded_rnd;
use ngc_ground::wheeled::vehicleguns::GunRounds;
use ngc_ground::wheeled::wheeledenv::{WheeledWorld, WorldEnv};
use std::cell::RefCell;

thread_local!(static SAID: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) });
impl WheeledWorld for Stub {}
impl WheeledHost for Stub {
    fn say(&mut self, text: &str, _secs: f64) {
        SAID.with(|s| s.borrow_mut().push(text.to_string()));
    }
    fn is_active(&self) -> bool {
        true
    }
}
fn said(t: &str) -> bool {
    SAID.with(|s| s.borrow().iter().any(|x| x.contains(t)))
}

#[test]
fn m151_from_the_motor_pool() {
    let g = Golden::load("ground/ground.json");
    let (mut w, mut gr, _) = build(&g.case("interior")["input"]);
    let home = w.islands[0].clone();
    let spot = gr.motor_pool(&mut w, &home, 2.4).expect("a motor pool spot");
    let mut we = WorldEnv::new(HOLES.to_vec());
    let mut guns = GunRounds::new();
    let mut v = WheeledPlay::new("m151", "m151-1", 101, seeded_rnd(7));
    let mut m = Mulberry32::new(3);
    let mut rnd = move || m.next_f64();
    {
        let mut c = PlayCtx { gr: &gr, we: &mut we, guns: &mut guns };
        v.spawn_at(&mut c, &mut w, spot.x, None, spot.z, spot.yaw, None, false, None, None);
    }
    println!(
        "spawned at {:.1} {:.2} {:.1} on the ground: {}",
        v.sim.pos[0], v.sim.pos[1], v.sim.pos[2], v.sim.on_ground
    );
    assert!(v.exists && v.sim.on_ground);
    assert!(v.enter(&mut w, 0) && v.is_driver());
    assert!(said("IGNITION ON, THEN START"));
    let dt = 1.0 / 60.0;
    let mut frame = |v: &mut WheeledPlay, w: &mut Stub, held: &[&str], n: usize| {
        let mut c = PlayCtx { gr: &gr, we: &mut we, guns: &mut guns };
        let i = WheeledInput { keys: WheeledKeys::from_codes(held), hw_on: true, ..Default::default() };
        for _ in 0..n {
            v.update(&mut c, w, dt, &i, &mut rnd);
        }
    };
    assert!(v.key(&mut w, "KeyI"));
    frame(&mut v, &mut w, &[], 180);
    println!("after I and 3 s: running {}, rpm {:.0}", v.sim.eng.running, v.sim.eng.rpm);
    assert!(v.sim.eng.running, "the engine starts");
    // the motor pool faces the pad: the parked craft on it (the stub world's 13 at the origin) stops a long run
    let mut top: f64 = 0.0;
    for _ in 0..240 {
        frame(&mut v, &mut w, &["KeyW"], 1);
        top = top.max(v.sim.kmh);
    }
    println!("4 s of W: top {:.1} km/h, now {:.1} km/h, gear {}", top, v.sim.kmh, v.sim.gear);
    assert!(top > 15.0, "it drives off");
    let h = v.hud(&w);
    println!("HUD: {}\n     {}", h.line, h.hint);
    assert!(h.line.starts_with("M151A2 MUTT  ·  DRIVER  ·  ") && h.line.contains(" km/h  ·  "));
    assert!(!v.can_exit().is_empty(), "no getting out at speed");
    // S brakes; held on when stopped it would reverse (the hint says so): let go once stopped
    let mut n = 0;
    while v.sim.speed > 0.3 && n < 300 {
        frame(&mut v, &mut w, &["KeyS"], 1);
        n += 1;
    }
    println!("S stopped it in {:.2} s", n as f64 / 60.0);
    assert!(n < 300);
    frame(&mut v, &mut w, &[], 120);
    assert!(v.sim.speed.abs() < 2.2 && v.can_exit().is_empty(), "stopped: {} m/s", v.sim.speed);
    // the gunner's M60 on the pedestal
    let gi = v.seats.iter().position(|s| s.id == "gunner").expect("a gunner seat");
    assert!(v.set_seat(gi) && v.is_gunner());
    let p = v.sim.pos;
    assert!(v.aim_at(p[0] + 40.0, p[1] + 1.0, p[2] - 30.0));
    {
        let mut c = PlayCtx { gr: &gr, we: &mut we, guns: &mut guns };
        let i = WheeledInput { fire: true, hw_on: true, ..Default::default() };
        for _ in 0..60 {
            v.update(&mut c, &mut w, dt, &i, &mut rnd);
        }
    }
    println!("M60: {} rounds fired, belt {}", guns.fired, v.gun.as_ref().unwrap().belt);
    assert!(guns.fired >= 8 && v.gun.as_ref().unwrap().belt <= 92.0);
    // out, by the driver's door first
    v.exit(&mut w);
    let spots = v.exit_spots();
    assert_eq!(spots.len(), v.seats.len() + 1);
    let d = Vector3::new(spots[0][0] - v.sim.pos[0], 0.0, spots[0][2] - v.sim.pos[2]).length();
    println!("exit spot {:.2} m from the centre; {} seats", d, v.seats.len());
    assert!(d > 1.0 && d < 4.0);
    let cam = v.camera(&gr, &mut w, dt, false, &mut || 0.5);
    assert!(cam.quat.is_some());
    gr.remove_trees(0);
}

#[test]
fn m35_parked_on_the_moving_deck() {
    let g = Golden::load("ground/ground.json");
    let (mut w, mut gr, _) = build(&g.case("interior")["input"]);
    let spot = gr.deck_spot(&mut w, 1, None, 3.2).expect("a deck park");
    let mut we = WorldEnv::new(HOLES.to_vec());
    let mut guns = GunRounds::new();
    let mut v = WheeledPlay::new("m35", "m35-1", 102, seeded_rnd(9));
    {
        let mut c = PlayCtx { gr: &gr, we: &mut we, guns: &mut guns };
        v.spawn_at(&mut c, &mut w, spot.x, Some(spot.y), spot.z, spot.yaw, spot.plat, false, None, None);
    }
    assert_eq!(v.p.plat, Some(1), "settled on the ALBATROSS");
    let l0 = v.p.loc.unwrap();
    for _ in 0..600 {
        let u = &mut w.units[0];
        u.frame.yaw += 0.01 / 60.0;
        u.frame.p.x += -u.frame.yaw.sin() * 8.0 / 60.0;
        u.frame.p.z += -u.frame.yaw.cos() * 8.0 / 60.0;
        let mut c = PlayCtx { gr: &gr, we: &mut we, guns: &mut guns };
        v.idle(&mut c, &mut w, 1.0 / 60.0);
    }
    let l1 = v.p.loc.unwrap();
    let slip = ((l1.x - l0.x).powi(2) + (l1.z - l0.z).powi(2)).sqrt();
    println!("10 s on a deck sailing at 8 m/s: still aboard {:?}, slip {:.3} m, asleep {}", v.p.plat, slip, v.asleep);
    assert!(v.p.plat == Some(1) && slip < 0.1);
}

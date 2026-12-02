//! The Marine on foot as the war's player (sim3 goal 4): foot.js's `F.pl` as `Player::on_foot`, and his rifle on the
//! ground war's units and on the war's things (marine.js 107-112, `warHit`).
use ngc_sim::{Foot, Player, Sim, SimOptions, bake_ground};
use ngc_war::tick::HitT;

fn foot(stance: &str) -> Foot {
    Foot {
        feet: [100.0, 5.0, 200.0],
        vel: [1.0, 0.0, 0.0],
        stance: stance.into(),
        tall: 1.8,
        sprinting: false,
        fired_ago: 10.0,
        on_ground: true,
        swim: false,
        alive: true,
    }
}

#[test]
fn what_the_war_reads_of_him() {
    let p = Player::on_foot(&foot("stand"));
    assert_eq!((p.kind.as_str(), p.craft.as_str()), ("foot", "foot"));
    assert!((p.pos[1] - (5.0 + 1.8 * 0.58)).abs() < 1e-12, "at the chest");
    assert_eq!((p.hit_r, p.sight, p.cap_time, p.detect), (Some(0.45), Some(110.0), Some(12.0), Some(0.45)));
    assert!(p.landed && p.alive);
    let p = Player::on_foot(&Foot { sprinting: true, fired_ago: 1.0, ..foot("stand") });
    assert!((p.detect.unwrap() - 0.82).abs() < 1e-12, "a sprint and a shot show him");
    let p = Player::on_foot(&foot("prone"));
    assert_eq!((p.pos[1], p.hit_r, p.detect), (5.25, Some(0.35), Some(0.18)));
    let p = Player::on_foot(&foot("crouch"));
    assert_eq!((p.hit_r, p.detect), (Some(0.4), Some(0.32)));
    assert!(!Player::on_foot(&Foot { swim: true, ..foot("stand") }).landed, "swimming is not on the ground");
}

#[test]
fn his_rifle_on_the_war() {
    let mut sim =
        Sim::new(&SimOptions { grid: Some(bake_ground()), headless: false, telemetry: false, ..SimOptions::default() });
    let pl = Player::none();
    // a war with Marines on the ground
    let mut n = 0;
    while sim.marines().filter(|m| m.alive && m.able).count() == 0 && n < 30 * 600 {
        sim.step(1.0 / 30.0, &pl);
        n += 1;
    }
    let m = sim.marines().find(|m| m.alive && m.able).expect("a Marine on the ground");
    let (id, b) = (m.id, [m.body.x, m.body.y, m.body.z]);
    // a round from 30 m east through his chest
    let a = [b[0] + 30.0, b[1] + 1.2, b[2]];
    let e = [b[0] - 5.0, b[1] + 1.2, b[2]];
    let hits = sim.ground_hits(a, e);
    let me = hits.iter().find(|h| h.0 == id).copied();
    println!("{} ground units on the segment; him at t {:?}", hits.len(), me.map(|h| h.1));
    let (_, t, flesh) = me.expect("the segment through him enters him");
    assert!(flesh && t > 0.8 && t < 0.9);
    let at = [a[0] + (e[0] - a[0]) * t, a[1], a[2]];
    let r = sim.hit_ground_unit(id, "M193", at, [-1.0, 0.0, 0.0]).expect("a ground war unit");
    println!("hit: part {:?}, kia {:?}; ground events now {}", r.part, r.kia, sim.events().ground.len());
    assert!(r.part.is_some(), "a part of him is hit");
    assert!(sim.events().ground.iter().any(|e| e.e == "hit" || e.e == "kia" || e.e == "wia"), "the hit is an event");
    assert!(sim.hit_ground_unit(1 << 50, "M193", at, [-1.0, 0.0, 0.0]).is_none());

    // the war's things: a RUNAWAY unit takes WAR_DMG, ours nothing
    let red = sim
        .units()
        .find(|u| u.side == 2 && u.hp > 1.0 && !matches!(u.class, ngc_sim::UnitClass::Ship))
        .map(|u| (u.id, u.hp));
    if let Some((rid, hp0)) = red {
        assert!(sim.foot_round_hit(HitT::Unit(rid), "M80"));
        let hp1 = sim.unit(rid).unwrap().hp;
        println!("a RUNAWAY unit: hp {hp0} -> {hp1}");
        assert!((hp0 - hp1 - 0.35).abs() < 1e-9 || hp1 < hp0);
    }
    let ours = sim.units().find(|u| u.side == 1 && !matches!(u.class, ngc_sim::UnitClass::Ship)).map(|u| u.id).unwrap();
    assert!(!sim.foot_round_hit(HitT::Unit(ours), "M80"), "no friendly fire on the war's units");
    assert!(!sim.foot_round_hit(HitT::Unit(ours), "NO ROUND"));
}

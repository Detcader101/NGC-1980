//! tools/navaldmgbench.mjs ported unchanged: hits by place into propulsion, steering, flooding compartments and fires;
//! speed, helm, list / trim / settle, sinking, damage control. The dice: damagecore's `seeded` (mulberry32), as there.
//! `cargo test -p ngc-naval --test navaldmgbench -- --nocapture`

use ngc_core::rng::Mulberry32;
use ngc_naval::navaldamage::*;

struct Bench {
    pass: u32,
    fail: u32,
}
impl Bench {
    fn check(&mut self, name: &str, ok: bool, got: String) {
        if ok {
            self.pass += 1
        } else {
            self.fail += 1
        }
        println!("{:<78} {}", format!("{}  {}", if ok { "PASS" } else { "FAIL" }, name), got);
    }
}
fn run(n: &mut ShipDamage, d: &mut Mulberry32, secs: f64) -> Vec<DmgEvent> {
    let mut ev = Vec::new();
    let mut t = 0.0;
    while t < secs {
        ev.extend(n.update(0.1, d));
        t += 0.1;
    }
    ev
}
fn seeded(s: u32) -> Mulberry32 {
    Mulberry32::new(s)
}

#[test]
fn navaldmgbench() {
    let mut b = Bench { pass: 0, fail: 0 };
    let l = LCM8;
    {
        let mut g = seeded(1);
        let mut n = ShipDamage::new(l);
        run(&mut n, &mut g, 5.0);
        b.check(
            "LCM-8 clean: full speed and helm, level",
            n.speed_k == 1.0 && n.steer_k == 1.0 && n.list == 0.0 && !n.sunk,
            String::new(),
        );
        let mut g = seeded(2);
        let mut a = ShipDamage::new(l);
        a.hit(0.6, Some([-1.2, 1.0, 8.5]), &mut g);
        a.hit(0.6, Some([-1.2, 1.0, 8.5]), &mut g);
        run(&mut a, &mut g, 1.0);
        b.check(
            "LCM-8: the port engine room hit out - one shaft, ~60 % speed",
            a.plants[0] <= 0.05 && a.speed_k > 0.5 && a.speed_k < 0.75,
            format!("speed x{:.2}", a.speed_k),
        );
        let mut g = seeded(3);
        let mut bb = ShipDamage::new(l);
        for _ in 0..3 {
            bb.hit(0.5, Some([0.0, 1.5, 10.8]), &mut g);
        }
        run(&mut bb, &mut g, 1.0);
        b.check(
            "LCM-8: steering gear wrecked - rudder jammed, steering on the engines",
            bb.steering == 0.0 && bb.jam != 0.0 && bb.steer_k == 0.25,
            format!("steer x{}, jam {}", bb.steer_k, bb.jam),
        );
        let mut g = seeded(4);
        let mut c = ShipDamage::new(l);
        c.hit(0.5, Some([2.5, -0.5, 0.0]), &mut g);
        run(&mut c, &mut g, 30.0);
        b.check(
            "LCM-8: holed amidships below the waterline to starboard - takes water, lists to starboard, settles",
            c.comp[1].water > 0.1 && c.list > 0.02 && c.settle > 0.05,
            format!("water {:.2}, list {:.1} deg, settle {:.2} m", c.comp[1].water, c.list * 57.3, c.settle),
        );
        let mut g = seeded(5);
        let mut d = ShipDamage::new(l);
        for z in [-8.0, 0.0, 8.0] {
            for _ in 0..2 {
                d.hit(0.6, Some([1.0, -0.6, z]), &mut g);
            }
        }
        let evd = run(&mut d, &mut g, 120.0);
        b.check(
            "LCM-8: holed fore, amidships and aft - floods past her reserve and sinks",
            d.sunk && evd.contains(&DmgEvent::Sinking),
            format!("sunk {}", d.sunk),
        );
        let mut g = seeded(6);
        let mut e = ShipDamage::new(l);
        e.hit(0.15, Some([0.5, -0.4, 0.0]), &mut g);
        run(&mut e, &mut g, 200.0);
        b.check(
            "LCM-8: a small hole - the pumps hold it",
            !e.sunk && e.comp[1].water < 0.3,
            format!("water {:.2}", e.comp[1].water),
        );
        let mut g = seeded(7);
        let mut f = ShipDamage::new(l);
        let mut fires = 0;
        let mut i = 0;
        while i < 30 && f.fires.is_empty() {
            f.hit(0.3, Some([0.0, 1.5, 0.0]), &mut g);
            fires += 1;
            i += 1;
        }
        b.check("LCM-8: hits start a fire", !f.fires.is_empty(), format!("after {fires} hits"));
        let evf = run(&mut f, &mut g, 120.0);
        b.check(
            "fire: damage control gets it out (within 2 min)",
            f.fires.is_empty() && evf.contains(&DmgEvent::FireOut),
            String::new(),
        );
        f.repair();
        b.check("repair: everything back", !f.damaged(), String::new());
    }
    {
        let mut g = seeded(9);
        let mut n = ShipDamage::new(CARRIER);
        n.hit(0.6, Some([-6.0, 2.0, 30.0]), &mut g);
        run(&mut n, &mut g, 1.0);
        b.check(
            "carrier: one of four engine rooms out - still most of her speed",
            n.speed_k > 0.6 && n.speed_k < 1.0,
            format!("speed x{:.2}", n.speed_k),
        );
        for _ in 0..6 {
            n.hit(0.6, Some([-10.0, -1.0, -100.0]), &mut g);
        }
        run(&mut n, &mut g, 60.0);
        b.check(
            "carrier: holed forward to port - trims by the bow, lists to port",
            n.trim < 0.0 && n.list < 0.0,
            format!("trim {:.1} deg, list {:.1} deg", n.trim * 57.3, n.list * 57.3),
        );
    }
    println!("\n{} pass, {} fail", b.pass, b.fail);
    assert_eq!(b.fail, 0);
}

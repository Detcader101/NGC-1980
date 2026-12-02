//! tools/navalunitsbench.mjs, the checks that are the simulation's (ported as the JS states them): every ship's
//! sea-state motion (still in a calm sea, moving in a rough one), the defence refit's unit types, the ALBATROSS's port
//! lift carrying its deck down and back up, the JBD, the KRAKEN's broad bow and aft island, the LEVIATHAN's rail
//! cradles recoiling and recovering independently, the container feeder's roof edge, its water and no funnel.
//! Left for the model milestone (they raycast or measure the meshes): finite geometry and length, the lift group's
//! drawn height, the container roof against its visible triangles, the SKY CARRIER's fan outriggers; the LCM-8 and the
//! LCAC are the armour / ground-war domains' boats.
//! `cargo test -p ngc-naval --test navalunitsbench -- --nocapture`

use ngc_naval::navy::refit_guns;
use ngc_naval::seamotion::{ShipMotion, make_sea, ship_params};
use ngc_naval::ships::{Hull, ShipParts};
use std::collections::BTreeSet;
use std::f64::consts::PI;

fn close(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() < eps
}

#[test]
fn navalunitsbench() {
    let mut n = 0;
    let mut pass = |name: &str, ok: bool| {
        assert!(ok, "FAIL {name}");
        n += 1;
        println!("PASS {name}");
    };
    let names = ["albatross", "kraken", "leviathan", "container"];
    for name in names {
        let mut p = match name {
            "albatross" => ShipParts::carrier(1),
            "kraken" => ShipParts::carrier(2),
            "leviathan" => ShipParts::battleship(),
            _ => ShipParts::freighter(),
        };
        // sea-state motion
        let sp = ship_params(name).unwrap();
        let calm_sea = make_sea(0.0, 0.0, 3.0, 14, true);
        let rough_sea = make_sea(4.0, PI, 3.0, 14, true);
        let mut calm = ShipMotion::new(sp, &calm_sea, 3.0);
        let mut rough = ShipMotion::new(sp, &rough_sea, 3.0);
        let mut motion = 0.0f64;
        for _ in 0..600 {
            calm.step(&calm_sea, 1.0 / 30.0, 0.0, 0.0, 0.0, None);
            rough.step(&rough_sea, 1.0 / 30.0, 4.0, 0.0, 0.0, None);
            motion = motion.max(rough.heave.abs()).max(rough.pitch.abs());
        }
        pass(
            &format!("{name}: sea-state motion"),
            close(calm.heave, 0.0, 1e-4) && close(calm.pitch, 0.0, 1e-4) && motion > 0.01,
        );
        // the defence refit's unit types
        let (ty, side) = if name == "albatross" {
            ("carrier", 1)
        } else if name == "kraken" {
            ("carrier", 2)
        } else if name == "leviathan" {
            ("battleship", 2)
        } else {
            ("freighter", 2)
        };
        let guns = refit_guns(&mut p, ty, side);
        let types: BTreeSet<&str> = guns.iter().map(|g| g.0).collect();
        let want: BTreeSet<&str> = match name {
            "albatross" => ["ciws", "sparrow"].into(),
            "container" => ["talonm"].into(),
            _ => ["talonm", "lancem"].into(),
        };
        pass(
            &format!("{name}: active defence refit replaces placeholder mounts"),
            !guns.is_empty() && p.guns == guns.len() && types == want,
        );
    }
    {
        let mut p = ShipParts::carrier(1);
        let a = p.albatross_ref().unwrap();
        let (cx, cz) = (a.lifts[2].cx, a.lifts[2].cz);
        let up = p.local_deck(cx, cz);
        p.albatross_mut().unwrap().lift(2, "down");
        for _ in 0..360 {
            p.tick(1.0 / 30.0, 1000.0, None);
        }
        let down = p.local_deck(cx, cz);
        let y_down = p.albatross_ref().unwrap().lifts[2].y;
        p.albatross_mut().unwrap().lift(2, "up");
        for _ in 0..360 {
            p.tick(1.0 / 30.0, 1000.0, None);
        }
        let back = p.local_deck(cx, cz);
        let a = p.albatross_mut().unwrap();
        a.set_jbd(1.0, Some(0.1));
        let jbd_up = a.jbd_rot_x() < 0.0 && a.jbd_k < 0.1;
        a.set_jbd(0.0, None);
        pass(
            "ALBATROSS: empty port lift carries its collision surface in both directions",
            down < up - 3.0
                && close(y_down, down, 1e-4)
                && close(back, up, 1e-4)
                && jbd_up
                && close(a.jbd_rot_x(), 0.0, 1e-4),
        );
    }
    {
        let k = ShipParts::carrier(2);
        let a = ShipParts::carrier(1);
        pass(
            "KRAKEN: broad carrier bow differs from ALBATROSS and has aft island",
            k.local_deck(7.0, -64.0) > 0.0
                && a.local_deck(7.0, -64.0) < -1e8
                && k.dims.tower.unwrap()[1] > a.dims.tower.unwrap()[1] + 10.0,
        );
    }
    {
        let mut p = ShipParts::battleship();
        let Hull::Leviathan(t) = &mut p.hull else { unreachable!() };
        assert_eq!(t.len(), 3);
        let rest = t[0].cradle_z;
        t[0].fire();
        let kicked = t[0].cradle_z > rest + 1.0 && t[1].heat == 0.0;
        for _ in 0..300 {
            p.tick(1.0 / 30.0, 1e9, None);
        }
        let Hull::Leviathan(t) = &p.hull else { unreachable!() };
        pass(
            "LEVIATHAN: three independent rail cradles show recoil and recover",
            kicked && close(t[0].cradle_z, rest, 1e-5) && t[0].heat == 0.0,
        );
    }
    {
        let p = ShipParts::freighter();
        pass(
            "container feeder: no invisible roof ledge, no deck on the water, no funnel",
            p.local_deck(6.3, -30.3) < p.local_deck(6.0, -30.3)
                && p.local_deck(20.0, -30.0) < -1e8
                && p.local_deck(0.0, 45.0) < -1e8
                && p.fx.1 == 0.0,
        );
    }
    println!(
        "{n} naval simulation checks passed (of navalunitsbench's; the model geometry ones are the model milestone's)"
    );
}

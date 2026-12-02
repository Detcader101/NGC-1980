//! main.js's calls on the war for the player, driven through `Sim` as a program drives them: the research page
//! (`war.research`), the sea menu (`war.setSea`, `war.setSeaDrift`), the fog of war (`war.setVisibility`).
use ngc_sim::{Fog, Player, Sim, SimOptions, TechStart, bake_ground};

fn program(tech: TechStart) -> Sim {
    let grid = bake_ground();
    Sim::new(&SimOptions { grid: Some(grid), tech, headless: false, telemetry: false, ..SimOptions::default() })
}

#[test]
fn research_pays_and_starts() {
    let mut sim = program(TechStart::Default);
    sim.war().tech[1].as_ref().unwrap().current.is_none().then_some(()).expect("nothing under way at the start");
    let id = {
        let t = sim.war().tech[1].as_ref().unwrap();
        t.nodes.iter().map(|n| n.id).find(|id| t.can_research(id, None).is_ok()).expect("a node open at the start")
    };
    let cost = sim.war().tech[1].as_ref().unwrap().nodes.iter().find(|n| n.id == id).unwrap().cost_mat;
    let mat0 = sim.store(1).mat;
    assert_eq!(sim.research(1, id), Ok(()));
    assert_eq!(sim.store(1).mat, mat0 - cost, "paid from the TASK FORCE's store");
    assert_eq!(sim.war().tech[1].as_ref().unwrap().current.as_ref().map(|c| c.id), Some(id));
    assert!(sim.research(1, "NO SUCH NODE").is_err());
    let pl = Player::none();
    for _ in 0..30 {
        sim.step(1.0 / 30.0, &pl);
    }
    assert!(sim.war().tech[1].as_ref().unwrap().current.as_ref().is_some_and(|c| c.t > 0.0), "the clock runs");
}

#[test]
fn the_sea_menu() {
    let mut sim = program(TechStart::All);
    let calm = sim.set_sea(1.0, None);
    let y1: f64 = (0..50).map(|i| sim.sea_y(i as f64 * 37.0, -900.0).abs()).sum();
    let rough = sim.set_sea(6.0, None);
    let y6: f64 = (0..50).map(|i| sim.sea_y(i as f64 * 37.0, -900.0).abs()).sum();
    assert_ne!(calm, rough);
    assert!(y6 > y1 * 2.0, "a rougher sea: {y1} -> {y6}");
    assert_eq!(sim.navy().weather.base, 6.0);
    sim.set_sea_drift(true);
    assert_eq!(sim.navy().weather.base, 6.0, "drift keeps the set state as its base");
}

/// A fog that sees only the west half of the map and has explored everything north of z = 0.
struct Half;
impl Fog for Half {
    fn visible_at(&self, x: f64, _z: f64) -> bool {
        x < 0.0
    }
    fn explored_at(&self, _x: f64, z: f64) -> bool {
        z > 0.0
    }
}

#[test]
fn the_fog_of_war() {
    let mut sim = program(TechStart::All);
    let pl = Player::none();
    for _ in 0..30 * 60 {
        sim.step(1.0 / 30.0, &pl);
    }
    sim.set_visibility(&Half);
    let v = sim.visibility().clone();
    for u in sim.war().units.iter().filter(|u| u.side == 2) {
        assert_eq!(v.hidden.contains(&u.id), u.p.x >= 0.0, "unit {} {} at x {}", u.id, u.ty, u.p.x);
    }
    for u in sim.ground_war().sim.units.iter().filter(|u| u.side == 2) {
        assert_eq!(v.hidden.contains(&u.id), u.x >= 0.0);
    }
    assert!(sim.war().units.iter().any(|u| u.side == 1 && !v.hidden.contains(&u.id)));
    for (k, i) in sim.war().islands.iter().enumerate() {
        assert_eq!(v.explored[k], i.z > 0.0 || i.pad.z > 0.0, "{}", i.name);
        if i.pad.x < 0.0 {
            assert_eq!(i.seen, i.owner as f64, "{}: seen as its owner's", i.name);
        }
    }
    let said = |s: &Sim| s.feed().iter().filter(|l| l.text.starts_with("RADAR: ENEMY CONTAINER SHIP")).count();
    let seen: Vec<u64> = v.spotted.iter().copied().collect();
    assert_eq!(said(&sim), seen.len(), "one line a container ship sighted");
    sim.set_visibility(&Half);
    assert_eq!(said(&sim), seen.len(), "not said twice");
    println!("hidden {}, spotted {:?}", v.hidden.len(), seen);
}

/// war.js `W.addExternal(u)` (drop.js's dropship): the unit is in the war (seen, hit by its blasts), moves where the
/// program puts it, and goes when the program is done with it.
#[test]
fn an_external_unit() {
    let mut sim = program(TechStart::All);
    let pl = Player::none();
    let e = ngc_sim::External {
        ty: "dropship".into(),
        side: 1,
        pos: [500.0, 300.0, 500.0],
        vel: [80.0, 0.0, 0.0],
        r: 11.0,
        hp: 14.0,
    };
    let id = sim.add_external(&e);
    sim.step(1.0 / 30.0, &pl);
    let u = sim.unit(id).expect("in the war");
    assert_eq!((u.ty, u.side, u.class, u.pos), ("dropship", 1, ngc_sim::UnitClass::War, [500.0, 300.0, 500.0]));
    sim.move_external(id, [510.0, 300.0, 500.0], [80.0, 0.0, 0.0]);
    sim.step(1.0 / 30.0, &pl);
    assert_eq!(sim.unit(id).unwrap().pos, [510.0, 300.0, 500.0], "the war does not fly it: the program does");
    sim.blast([510.0, 302.0, 500.0], 20.0, 5.0, 2);
    let hp = sim.unit(id).unwrap().hp;
    println!("the dropship after a blast: hp {hp} of 14");
    assert!(hp < 14.0, "the war's blasts hit it");
    sim.remove_external(id);
    sim.step(1.0 / 30.0, &pl);
    assert!(sim.unit(id).is_none(), "gone when the program is done with it");
}

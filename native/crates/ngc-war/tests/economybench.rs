//! tools/economybench.mjs: the research-budget checks (3, 4 and 5 of 5), ported unchanged. Checks 1-2 (a 36-materiel
//! raid buys three WASPs, through the real spawn; the late-war SHAHED salvo) need war.js think() with the rotary and
//! air-war spawns (the rotary and air domains).
use ngc_war::dice::Dice;
use ngc_war::islands::IslandHooks;
use ngc_war::policy::ResearchPolicy;
use ngc_war::techtree::{Start, Tech};
use ngc_war::war::{Player, Unit, War, WarHooks};

/// W.reset's other domains, as plainly as the check needs them: the zone's ground, stand-in models and carriers.
struct Plain<'a>(&'a std::cell::RefCell<ngc_war::SimZone>);
impl IslandHooks for Plain<'_> {
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        self.0.borrow_mut().terrain_h(x, z)
    }
    fn build_structure(&mut self, _: &War, _: &mut dyn Dice, _: &str, _: u8) -> (f64, f64, bool) {
        (8.0, 6.0, true)
    }
    fn struct_angle(&self, isl: usize) -> f64 {
        ngc_world::net::struct_angle(&ngc_world::sites::ISLANDS[isl])
    }
    fn on_owner(&mut self, _: &War, _: usize, _: u8) {}
    fn reset_domain(&mut self, _: &mut War, _: &mut dyn Dice, _: &str) {}
    fn make_ship(&mut self, w: &mut War, _: &mut dyn Dice, ty: &str, side: u8, x: f64, z: f64, _yaw: f64) -> u64 {
        let id = 9000 + w.units.len() as u64;
        w.units.push(Unit {
            id,
            ty: ty.into(),
            side,
            p: ngc_core::three::Vector3::new(x, 0.0, z),
            dims: true,
            ..Default::default()
        });
        id
    }
}

struct NoGround;
impl WarHooks for NoGround {
    fn presence(&self, _isl: usize, _side: u8) -> f64 {
        0.0
    }
    fn set_owner(&mut self, _w: &mut War, _i: usize, _s: u8, _h: &str) {}
}

#[test]
fn economybench_research_budget() {
    let z = ngc_war::SimZone::new();
    let mut w = War::on_islands(&z.pads, [None, Some(Tech::new(1, Start::All)), Some(Tech::new(2, Start::All))]);
    let pl = Player { alive: false, kind: "none".into(), ..Default::default() };
    // prepare(): time 1000, research policies off; then the RUNAWAY on the default tree and policy
    w.time = 1000.0;
    w.tech[2] = Some(Tech::new(2, Start::Default));
    w.research_policy = [ResearchPolicy::None, ResearchPolicy::None, ResearchPolicy::Default];
    w.e.mat = 50.0;
    w.research_tick(2, Some(&pl), &NoGround);
    assert!(w.research_hold[2] > 50.0 && w.spendable(2) == 0.0, "next programme protected from unit spending");
    w.e.mat = w.research_hold[2];
    w.research_tick(2, Some(&pl), &NoGround);
    assert!(
        w.tech[2].as_ref().unwrap().current.is_some() && w.research_hold[2] == 0.0,
        "funded research starts and releases the military reserve"
    );
    // W.reset(): a new war clears the reserved budgets
    let zone = std::cell::RefCell::new(z);
    let mut d = ngc_core::rng::Mulberry32::new(9);
    w.reset(&mut Plain(&zone), &mut d);
    assert_eq!(w.research_hold[2], 0.0, "new war clears reserved budgets");
    println!("3/3 research-budget checks pass (economybench 3-5)");
}

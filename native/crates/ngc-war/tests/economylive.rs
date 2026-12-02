//! tools/economybench.mjs checks 1-2 ("DEFAULT and its copy use the actual game's purchase/spawn functions"): a new war
//! (W.reset), the clock at 1000 s, the RUNAWAY with 36 materiel and only the gunship allowed, ONE whole `W.update(0)`
//! through the port: war.js think() (builtin DEFAULT) and sim/redai.js's copy (`builtin` false) each buy three WASPs
//! for the raid and spend the store to 0. The other domains are a quiet host (no rotary module: makeAir is war.js's own
//! fallback, `War::make_air_own`; no ships' motion, ground war or air war). Check 3 of that block (the late-war SHAHED
//! salvo) is `W.air.think`: units/air/airwar.js, not ported (the air domain's).
use std::cell::RefCell;

use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_war::SimZone;
use ngc_war::dice::Dice;
use ngc_war::doctrine::doctrine;
use ngc_war::islands::IslandHooks;
use ngc_war::policy::ResearchPolicy;
use ngc_war::techtree::{Start, Tech};
use ngc_war::tick::TickHooks;
use ngc_war::update::{DeckObstacle, RedPlans, UpdateHooks};
use ngc_war::war::{Player, Target, Unit, War};

/// The other domains, quiet: the zone's ground, stand-in models and carriers, nothing else moving.
struct Quiet<'a> {
    zone: &'a RefCell<SimZone>,
    next: u64,
}
impl IslandHooks for Quiet<'_> {
    fn terrain_h(&self, x: f64, z: f64) -> f64 {
        self.zone.borrow_mut().terrain_h(x, z)
    }
    fn build_structure(&mut self, _: &War, _: &mut dyn Dice, _: &str, _: u8) -> (f64, f64, bool) {
        (8.0, 6.0, true)
    }
    fn struct_angle(&self, isl: usize) -> f64 {
        ngc_world::net::struct_angle(&ngc_world::sites::ISLANDS[isl])
    }
    fn on_owner(&mut self, _: &War, _: usize, _: u8) {}
    fn feed(&mut self, _: &str, _: &str) {}
    fn reset_domain(&mut self, _: &mut War, _: &mut dyn Dice, _: &str) {}
    fn make_ship(&mut self, w: &mut War, _: &mut dyn Dice, ty: &str, side: u8, x: f64, z: f64, yaw: f64) -> u64 {
        self.next += 1;
        w.units.push(Unit {
            id: self.next,
            ty: ty.into(),
            side,
            p: Vector3::new(x, 0.0, z),
            yaw,
            dims: true,
            ..Default::default()
        });
        self.next
    }
}
impl TickHooks for Quiet<'_> {
    fn seg_hit(&mut self, _: &mut War, _: usize, _: Vector3, _: &mut dyn Dice) -> bool {
        false
    }
    fn gw_blast(&mut self, _: &War, _: f64, _: f64, _: f64, _: f64, _: f64, _: u8, _: &mut dyn Dice) {}
    fn deck_y(&mut self, _: &War, _: f64, _: f64, _: u8) -> f64 {
        -1e9
    }
    fn ship_at(&mut self, _: &War, _: f64, _: f64) -> Option<u64> {
        None
    }
    fn ship_hit(&mut self, _: &War, _: u64, _: f64, _: &mut dyn Dice) {}
    fn is_water(&self, x: f64, z: f64) -> bool {
        self.zone.borrow_mut().is_water(x, z)
    }
    fn hurt_player(&mut self, _: f64, _: &str, _: Option<Vector3>, _: Option<Vector3>, _: Option<&str>) {}
}
impl UpdateHooks for Quiet<'_> {
    fn ships(&mut self, _: &mut War, _: f64, _: &mut dyn Dice) {}
    fn rot_update(&mut self, _: &mut War, _: u64, _: f64, _: &Player, _: bool, _: &mut dyn Dice) {}
    fn rot_tick(&mut self, _: &mut War, _: f64, _: &mut dyn Dice) {}
    fn air_update(&mut self, _: &mut War, _: u64, _: f64, _: &Player, _: &mut dyn Dice) {}
    fn air_frame(&mut self, _: &mut War, _: f64, _: &Player, _: &mut dyn Dice) {}
    fn air_think(&mut self, _: &mut War, _: &Player, _: Option<f64>, _: &mut dyn Dice) {}
    fn gw_update(&mut self, _: &mut War, _: f64, _: &Player, _: bool, _: &mut dyn Dice) {}
    fn gw_think(&mut self, _: &mut War, _: &Player, _: Option<f64>, _: &mut dyn Dice) {}
    fn presence(&mut self, _: usize, _: u8) -> f64 {
        0.0
    }
    fn deck_want_t(&self) -> Option<f64> {
        None
    }
    fn deck_update(&mut self, _: &mut War, _: f64, _: bool, _: &[DeckObstacle], _: bool, _: &mut dyn Dice) {}
    fn make_air(
        &mut self,
        w: &mut War,
        d: &mut dyn Dice,
        ty: &str,
        side: u8,
        p: [f64; 3],
        target: Target,
        reinforce: bool,
    ) -> u64 {
        self.next += 1;
        w.make_air_own(self.next, ty, side, p, target, reinforce, d)
    }
    fn wet(&mut self, x: f64, z: f64) -> bool {
        self.zone.borrow_mut().terrain_h(x, z) < -3.0
    }
    fn nearest_water(&mut self, x: f64, z: f64) -> (f64, f64) {
        (x, z)
    }
    fn path(&mut self, x0: f64, z0: f64, x1: f64, z1: f64) -> Vec<(f64, f64)> {
        vec![(x0, z0), (x1, z1)]
    }
}

#[test]
fn economybench_live_raid() {
    let zone = RefCell::new(SimZone::new());
    let pads = zone.borrow().pads.clone();
    let pl = Player { alive: false, kind: "none".into(), pos: Vector3::new(0.0, -1000.0, 0.0), ..Default::default() };
    let red = doctrine(2, Some("DEFAULT")).unwrap();
    let mut copy = red.clone();
    copy.builtin = false;
    let mut checks = 0;
    for builtin in [true, false] {
        let mut w = War::on_islands(&pads, [None, Some(Tech::new(1, Start::All)), Some(Tech::new(2, Start::All))]);
        let mut h = Quiet { zone: &zone, next: 0 };
        let mut d = Mulberry32::new(9);
        // prepare()
        w.reset(&mut h, &mut d);
        w.time = 1000.0;
        w.trans_t = Some(1e6);
        w.raid_t = 0.0;
        w.think_t = 0.0;
        w.e.mat = 36.0;
        w.tun.allow_only = Some(vec!["gunship".into()]);
        w.research_policy = [ResearchPolicy::None, ResearchPolicy::None, ResearchPolicy::None];
        let plans = if builtin { RedPlans::Own } else { RedPlans::Doctrine(&copy) };
        w.update(0.0, &pl, false, plans, &mut h, &mut d);
        let raiders = w.units.iter().filter(|u| u.ty == "gunship" && u.raid != Target::None).count();
        assert_eq!(raiders, 3, "a 36-materiel raid buys three WASPs (builtin {builtin})");
        assert_eq!(w.e.mat, 0.0, "raid cannot overspend (builtin {builtin})");
        checks += 1;
    }
    println!("{checks}/{checks} live economy raid checks pass (economybench 1-2; the SHAHED salvo is the air war's)");
}

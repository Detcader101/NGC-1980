//! `P.wingman` of the player's jets (jetplay.rs, tomcatplay.rs): the AI pilot flying the airframe the layer owns
//! (`Pilot::new_on` + `Pilot::with_airframe`) must fly it exactly as a pilot that owns the same airframe, with the
//! jet's damage model as the airframe's mods and its leaks. The pilot itself is golden-tested (pilot_golden.rs,
//! `wingman_flights`); this checks the plumbing around it. There is no JS golden of `P.wingman` itself.

use ngc_air::airframe::{Airframe, Env};
use ngc_air::jetplay::JetPlay;
use ngc_air::pilot::{Contact, Pilot, PilotEnv, PilotOpts, Point, State, wingman_params};
use ngc_air::playkit::{PlayUnit, PlayWorld};
use ngc_air::tomcatplay::TomcatPlay;
use ngc_air::{SurfVel, cmdisp::DropCm};
use ngc_core::three::Vector3;

/// The open sea with an anchor to orbit and nothing to fight (wingman.js `wingmanEnv` without a carrier).
struct Sea;
impl PilotEnv for Sea {
    fn with_air(&self, f: &mut dyn FnMut(&Env)) {
        f(&Env { ground_y: &|_, _| 0.0, water: Some(&|_, _| true), surf_vel: None, carrier: None, mods: None });
    }
    fn has_terrain(&self) -> bool {
        true
    }
    fn foes(&self, _side: i32) -> Option<Vec<Contact>> {
        Some(vec![])
    }
    fn missiles(&self, _side: i32) -> Option<Vec<Contact>> {
        Some(vec![])
    }
    fn contact(&self, _id: usize) -> Contact {
        panic!("no contacts")
    }
    fn in_flight(&self, _tgt: usize) -> Option<f64> {
        Some(0.0)
    }
    fn can_fire(&self) -> bool {
        true
    }
    fn anchor(&self) -> Option<Point> {
        Some(Point { x: 0.0, y: Some(8.0), z: 0.0 })
    }
}
/// The same with the damage model's mods given to the airframe (what `WingEnv` does).
struct SeaMods(ngc_air::airframe::Mods);
impl PilotEnv for SeaMods {
    fn with_air(&self, f: &mut dyn FnMut(&Env)) {
        f(&Env {
            ground_y: &|_, _| 0.0,
            water: Some(&|_, _| true),
            surf_vel: None,
            carrier: None,
            mods: Some(self.0.clone()),
        });
    }
    fn has_terrain(&self) -> bool {
        true
    }
    fn foes(&self, _side: i32) -> Option<Vec<Contact>> {
        Some(vec![])
    }
    fn missiles(&self, _side: i32) -> Option<Vec<Contact>> {
        Some(vec![])
    }
    fn contact(&self, _id: usize) -> Contact {
        panic!("no contacts")
    }
    fn in_flight(&self, _tgt: usize) -> Option<f64> {
        Some(0.0)
    }
    fn can_fire(&self) -> bool {
        true
    }
    fn anchor(&self) -> Option<Point> {
        Some(Point { x: 0.0, y: Some(8.0), z: 0.0 })
    }
}

/// A host that is never called while the wingman flies (no crash in these flights).
struct NoHost;
impl PlayWorld for NoHost {
    fn ground_y(&self, _x: f64, _z: f64) -> f64 {
        0.0
    }
    fn water_at(&self, _x: f64, _z: f64) -> bool {
        true
    }
    fn surf_vel(&self, _x: f64, _z: f64) -> Option<SurfVel> {
        None
    }
    fn carrier(&self) -> Option<ngc_air::airframe::Carrier<'_>> {
        None
    }
    fn on_carrier(&self, _x: f64, _z: f64) -> bool {
        false
    }
    fn units(&self) -> &[PlayUnit] {
        &[]
    }
    fn rnd(&mut self) -> f64 {
        panic!("no dice")
    }
    fn cat_clear(&mut self) -> bool {
        true
    }
    fn take_fuel(&mut self, _u: f64) -> f64 {
        0.0
    }
    fn say(&mut self, t: &str, _s: f64) {
        panic!("said {t}")
    }
    fn feed(&mut self, _t: &str, _k: &str) {}
    fn fx(&mut self, _k: &str, _a: &[f64]) {}
    fn fire_missile(&mut self, _p: Vector3, _v: Vector3, _t: Option<u64>) {}
    fn fire_jet_gun(&mut self, _p: Vector3, _v: Vector3) {}
    fn drop_bomb(&mut self, _p: Vector3, _v: Vector3) -> u64 {
        0
    }
    fn drop_cm(&mut self, _d: DropCm) {}
    fn add_score(&mut self, _n: f64) {}
    fn on_lost(&mut self, w: &str, _e: bool) {
        panic!("lost {w}")
    }
    fn on_eject(&mut self) {}
    fn toggle_view(&mut self) {}
}

fn same(a: &Airframe, b: &Airframe) {
    assert_eq!(a.pos, b.pos);
    assert_eq!(a.vel, b.vel);
    assert_eq!(a.q, b.q);
    assert_eq!(a.fuel, b.fuel);
    assert_eq!(a.land_x, b.land_x);
    assert_eq!(a.cat_x, b.cat_x);
}

#[test]
fn hornet_wingman_flies_the_players_jet() {
    let dt = 1.0 / 60.0;
    let mut jp = JetPlay::new(9.0);
    jp.place(0.0, 0.0, 0.0, 0.0, true, true, 150.0, 400.0);
    jp.d.hp[ngc_air::jetdamage::jpart("fuel")] = 0.5; // a leak: the layer's damage model keeps running
    jp.d.hp[ngc_air::jetdamage::jpart("hyd")] = 0.2;
    let opts = || PilotOpts {
        side: Some(1),
        name: Some("HORNET 1".into()),
        params: Some(wingman_params("HORNET")),
        ..PilotOpts::default()
    };
    let mut reference = Pilot::new(jp.j.clone(), opts());
    let mut pl = Pilot::new_on(&mut jp.j, opts());
    same(&jp.j, &reference.a);
    pl.spawn_air(State::Cap);
    reference.spawn_air(State::Cap);
    let mut d = jp.d.clone();
    for _ in 0..1800 {
        jp.wingman(&mut NoHost, dt, &mut pl, &mut Sea, 0.0);
        let mods = d.mods().mods;
        reference.a.fuel = ngc_core::jsmath::max(0.0, reference.a.fuel - d.update(dt));
        reference.update(dt, &mut SeaMods(mods));
    }
    same(&jp.j, &reference.a);
    assert_eq!(pl.state, reference.state);
    assert_eq!(jp.d, d);
    assert!(jp.j.fuel < ngc_air::jet::FUEL_MAX - 60.0, "the leak (2.25 kg/s for 30 s) and the engines burn fuel");
}

#[test]
fn tomcat_wingman_flies_the_players_jet() {
    let dt = 1.0 / 60.0;
    let mut tp = TomcatPlay::new(9.0);
    tp.place(0.0, 0.0, 0.0, 0.0, true, true, 150.0, 400.0);
    let opts = || PilotOpts { side: Some(1), params: Some(wingman_params("TOMCAT")), ..PilotOpts::default() };
    let mut reference = Pilot::new(tp.a.clone(), opts());
    let mut pl = Pilot::new_on(&mut tp.a, opts());
    pl.spawn_air(State::Cap);
    reference.spawn_air(State::Cap);
    let mut sweep = tp.sweep.clone();
    for _ in 0..1800 {
        tp.wingman(&mut NoHost, dt, &mut pl, &mut Sea, 0.0);
        ngc_air::tomcatsys::sweep_step(&mut sweep, &mut reference.a, false, false, dt, true);
        let mods = tp.d.mods().mods;
        reference.a.stall_risk = Some(1.0);
        reference.update(dt, &mut SeaMods(mods));
    }
    same(&tp.a, &reference.a);
    assert_eq!(tp.sweep, sweep);
    assert_eq!(pl.state, reference.state);
}

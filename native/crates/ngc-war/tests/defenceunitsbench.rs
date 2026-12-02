//! tools/defenceunitsbench.mjs, its assertions unchanged: each air-defence unit searches, locks, fires with its own
//! tells (radar, barrels, cells, the LANCE's charge / beam / cooling), empties and replenishes its missile bank, and a
//! ridge between it and the target clears its track; the SA-2 battery's search radar turns, a target under its floor
//! is never tracked, one above it is, a laid rail fires (the round leaves that rail) and the PR-11 reloads it.
//! The bench's dice: its LCG (seed 1980), as the JS seeds it.
use ngc_core::three::Vector3;
use ngc_war::defence::brain::{BeamSt, DefUnit, Defence, DefenceEnv, Foe, FoeKey, Hit, PlayerView};
use ngc_war::defence::cm::FxEnv;
use ngc_war::defence::rig::rig;
use ngc_war::defence::sa2::{LState, seat_site};
use ngc_war::defence::tune::{DEF, def};
use ngc_war::dice::Dice;

/// The bench's `Math.random`: `seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; seed / 4294967296`.
struct Lcg(u32);
impl Dice for Lcg {
    fn random(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 as f64 / 4294967296.0
    }
}

struct Bench {
    t: f64,
    ridge: bool,
    shots: usize,
    foes: Vec<Foe>,
    flat: bool,
}
impl DefenceEnv for Bench {
    fn time(&self) -> f64 {
        self.t
    }
    fn terrain_h(&self, _x: f64, z: f64) -> f64 {
        if !self.flat && self.ridge && z < -20.0 && z > -30.0 { 100.0 } else { 0.0 }
    }
    fn player(&self) -> Option<PlayerView> {
        None
    }
    fn shoot(&mut self, _: &str, _: u8, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64, _: f64) {
        self.shots += 1;
    }
    fn damage(&mut self, _: Hit, _: f64, _: u8) {}
    fn hurt_player(&mut self, _: f64, _: &str) {}
    fn has_hit_test(&self) -> bool {
        false
    }
    fn hit_test(&mut self, _: f64, _: f64, _: f64, _: u8, _: f64) -> Option<Hit> {
        None
    }
    fn fx(&self) -> Option<FxEnv> {
        None
    }
    fn track(&self, key: FoeKey) -> Option<(Vector3, Vector3)> {
        self.foes.iter().find(|f| f.key == key).map(|f| (f.p, f.v))
    }
    fn down(&self, key: FoeKey) -> Option<bool> {
        self.foes.iter().find(|f| f.key == key).map(|f| f.dead)
    }
}

fn target(id: u64, p: [f64; 3], v: [f64; 3]) -> Foe {
    Foe {
        key: FoeKey::Unit(id),
        p: Vector3::new(p[0], p[1], p[2]),
        v: Vector3::new(v[0], v[1], v[2]),
        hp: Some(1e9),
        r: Some(5.0),
        vis: None,
        dead: false,
        dying: false,
        gone: false,
    }
}

#[derive(Default)]
struct Seen {
    high_spin: f64,
    states: Vec<String>,
    hidden: Vec<usize>,
    charge_line: bool,
    on_beam: bool,
    hot_radiator: bool,
}

fn step(def: &mut Defence, env: &mut Bench, d: &mut Lcg, foes: &[Foe], seconds: f64, seen: &mut Seen) {
    let n = (seconds * 30.0).round() as usize;
    for _ in 0..n {
        env.t += 1.0 / 30.0;
        env.foes = foes.to_vec();
        def.update(env, 0, 1.0 / 30.0, foes, d);
        def.tick(env, 1.0 / 30.0, d);
        let u = &def.units[0];
        seen.high_spin = seen.high_spin.max(u.spin);
        let st = match &u.beam {
            Some(b) => format!("{:?}", b.st).to_lowercase(),
            None => format!("{:?}", u.mode).to_lowercase(),
        };
        if !seen.states.contains(&st) {
            seen.states.push(st);
        }
        for (k, c) in u.covers.iter().enumerate() {
            if !c && !seen.hidden.contains(&k) {
                seen.hidden.push(k);
            }
        }
        if let Some(b) = &u.beam {
            seen.charge_line |= b.st == BeamSt::Charge && b.line_visible;
            seen.on_beam |= b.st == BeamSt::On && b.g_visible;
            seen.hot_radiator |= b.st == BeamSt::Cool && u.fin[0] > 0.5;
        }
    }
}

#[test]
fn defenceunitsbench() {
    let mut d = Lcg(1980);
    let mut n = 0;
    for t in DEF {
        if t.key == "sa2" {
            sa2_battery(&mut d);
            n += 1;
            continue;
        }
        let ty = t.key;
        let tg = target(1, [0.0, 20.0, if t.msl.is_some() { -100.0 } else { -35.0 }], [0.0; 3]);
        let mut env = Bench { t: 0.0, ridge: false, shots: 0, foes: Vec::new(), flat: false };
        let mut def = Defence::new();
        def.attach(&env, DefUnit::new(7, ty, t.side), false, false, (0.0, 0.0), None, &mut d);
        let mut seen = Seen::default();
        let r = rig(ty);
        let search_start = def.units[0].radar_ry;
        step(&mut def, &mut env, &mut d, &[], 2.0, &mut seen);
        assert_eq!(env.shots, 0);
        assert_eq!(def.missiles.len(), 0);
        assert_eq!(def.units[0].lock_t, 0.0);
        assert_eq!(def.units[0].spin, 0.0);
        if r.radar {
            assert!((def.units[0].radar_ry - search_start).abs() > 0.1, "{ty}: search radar animates");
        }
        step(&mut def, &mut env, &mut d, std::slice::from_ref(&tg), 20.0, &mut seen);
        let u = &def.units[0];
        assert!(u.lock_t > 0.0 && u.has_tgt, "{ty}: transitions out of search");
        assert!([u.yaw, u.pitch, u.err.unwrap()].iter().all(|v| v.is_finite()), "{ty}: finite articulation");
        if t.gun.is_some() {
            assert!(env.shots > 0, "{ty}: visible game projectile events");
        }
        if t.spins() {
            assert!(seen.high_spin > 0.7 && u.spin_rz[0] > 1.0, "{ty}: rotary cluster spins through its tell");
        }
        if ty == "vads" {
            assert!(!r.radar, "range-only VADS pod is not a spinning search dish");
        }
        if ty == "shilka" {
            assert_eq!(r.muzzles.len(), 4, "Shilka retains four separated barrels");
        }
        if ty == "ciws" {
            assert!(t.name.contains("PHALANX") && t.name.contains("Block 0"), "1980 carrier fit is identifiable");
        }
        if let Some(m) = t.msl {
            let capacity = if ty == "sparrow" { 8 } else { 12 };
            assert_eq!(r.cells.len(), capacity);
            // run the actual bank to empty: all covers must open, including cells beyond the first salvo
            let mut i = 0;
            while i < 1000 && seen.hidden.len() < capacity {
                step(&mut def, &mut env, &mut d, std::slice::from_ref(&tg), 0.5, &mut seen);
                i += 1;
            }
            assert_eq!(seen.hidden.len(), capacity, "{ty}: every visible cell is used before bank reset");
            assert_eq!(
                def.units[0].covers.iter().filter(|c| !**c).count(),
                capacity,
                "{ty}: empty bank remains visible during cooldown"
            );
            step(&mut def, &mut env, &mut d, &[], m.reload + 2.0, &mut seen);
            assert!(def.units[0].covers.iter().all(|c| *c), "{ty}: empty bank replenishes on ordinary cooldown");
            assert_eq!(def.units[0].cells_spent, Some(0.0));
            if ty != "sparrow" {
                assert_eq!(r.muzzles.len(), 4, "TALON retains twin gun pairs beside its twelve tubes");
            }
        }
        if t.beam.is_some() {
            for s in ["charge", "on", "cool"] {
                assert!(seen.states.iter().any(|x| x == s), "{ty}: charge / beam / cooldown cycle");
            }
            assert!(
                seen.charge_line && seen.on_beam && seen.hot_radiator,
                "{ty}: visible telegraph, beam and cooling feedback"
            );
            assert_eq!(r.vents.len(), 7, "LANCE has radiator bank rather than a missile rack");
        }
        env.ridge = true;
        step(&mut def, &mut env, &mut d, std::slice::from_ref(&tg), 6.0, &mut seen);
        assert_eq!(def.units[0].lock_t, 0.0, "{ty}: opaque terrain clears tracking");
        let settled = env.shots;
        step(&mut def, &mut env, &mut d, std::slice::from_ref(&tg), 2.0, &mut seen);
        assert_eq!(env.shots, settled, "{ty}: blocked target produces no new gun events");
        if t.beam.is_some() {
            assert_ne!(def.units[0].beam.as_ref().unwrap().st, BeamSt::On, "{ty}: no beam persists behind terrain");
        }
        def.reset();
        assert_eq!(def.units.len(), 0);
        println!("PASS {ty}: {}", def_name(ty));
        n += 1;
    }
    println!("{n} defence unit regressions passed");
    assert_eq!(n, DEF.len());
}

fn def_name(ty: &str) -> &'static str {
    def(ty).name
}

/// The SA-2 battery: search radar turns, a target below its floor is never tracked, one above it is locked, the
/// rails slew and fire from the rail that was laid (the round leaves that rail), the PR-11 reloads it.
fn sa2_battery(d: &mut Lcg) {
    let mut env = Bench { t: 0.0, ridge: false, shots: 0, foes: Vec::new(), flat: true };
    let mut def = Defence::new();
    def.attach(&env, DefUnit::new(9, "sa2", 2), false, false, (0.0, 0.0), None, d);
    seat_site(&mut def.units[0], &|_, _| 0.0);
    let mut low = target(1, [0.0, 30.0, -1200.0], [0.0; 3]);
    let mut high = target(2, [0.0, 450.0, -1500.0], [120.0, 0.0, 0.0]);
    let mut sa2_step =
        |def: &mut Defence, env: &mut Bench, foes: &mut Vec<&mut Foe>, sec: f64, f: &mut dyn FnMut(&Defence)| {
            for _ in 0..(sec * 30.0).round() as usize {
                env.t += 1.0 / 30.0;
                for o in foes.iter_mut() {
                    o.p = o.p.add_scaled_vector(o.v, 1.0 / 30.0);
                }
                let list: Vec<Foe> = foes.iter().map(|f| **f).collect();
                env.foes = list.clone();
                def.update(env, 0, 1.0 / 30.0, &list, d);
                def.tick(env, 1.0 / 30.0, d);
                f(def);
            }
        };
    let r0 = def.units[0].radar_ry;
    sa2_step(&mut def, &mut env, &mut vec![], 2.0, &mut |_| {});
    assert!((def.units[0].radar_ry - r0).abs() > 0.5, "sa2: SPOON REST turns");
    sa2_step(&mut def, &mut env, &mut vec![&mut low], 6.0, &mut |_| {});
    assert_eq!(def.units[0].lock_t, 0.0, "sa2: a target 30 m up is under the FAN SONG floor");
    assert_eq!(def.missiles.len(), 0);
    let mut laid = false;
    let mut fired: Option<usize> = None;
    sa2_step(&mut def, &mut env, &mut vec![&mut high], 25.0, &mut |def| {
        let s = def.units[0].site.as_ref().unwrap();
        laid |= s.launchers.iter().any(|l| l.state == LState::Aim && l.err < 0.12);
        if fired.is_none()
            && let Some(k) = s.launchers.iter().position(|l| l.state == LState::Fired)
        {
            fired = Some(k);
        }
    });
    assert!(laid, "sa2: a rail was laid on the intercept");
    let k = fired.expect("sa2: a rail fired");
    let s = def.units[0].site.as_ref().unwrap();
    assert!(s.launchers[k].msl.is_none(), "sa2: the round left the rail that fired");
    sa2_step(&mut def, &mut env, &mut vec![], 120.0, &mut |_| {});
    let s = def.units[0].site.as_ref().unwrap();
    assert!(s.launchers.iter().all(|l| l.state == LState::Ready || !l.ok), "sa2: the PR-11 reloaded every rail");
    def.reset();
    println!("PASS sa2: S-75 / SA-2 battery; search radar, low-altitude floor, lock, laid rail fires, PR-11 reload");
}

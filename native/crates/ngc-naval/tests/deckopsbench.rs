//! tools/deckopsbench.mjs ported unchanged: DECK OPS on the ALBATROSS with the real airframes (ngc-air's F-14A and
//! F/A-18A) on the live deck (buildAlbatross's localDeck, the seaway, the carrier steaming and turning), stepped the way
//! the war steps them. Every check as the JS states it.
//!
//! In the JS an entry's `e.A` is the aircraft itself (deck ops writes `A.tow`, `A.cat`, `A.sweepMode`; the airframe
//! reads and writes them). Here the entry carries copies: they are synced with the airframe around every deck-ops call
//! (`sync_in` before, `sync_out` after), which is the same as sharing the object.
//! `cargo test -p ngc-naval --test deckopsbench -- --nocapture`

use ngc_air::SurfVel;
use ngc_air::airframe::{self as af, Airframe, Carrier, Ctl, Env};
use ngc_air::jet::create_jet_sim;
use ngc_air::tomcat::{SweepMode, create_tomcat_sim};
use ngc_core::jsmath::{cos, hypot2, max, min, sin};
use ngc_naval::deckops::{DECK_OPS, DeckAircraft, DeckHooks, DeckOps, Entry, Obstacle, Request, State, Tow};
use ngc_naval::seamotion::{ALBATROSS, Sea, ShipMotion, make_sea, ship_point_vy, ship_point_y};
use ngc_naval::ships::ShipParts;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default)]
struct U {
    px: f64,
    pz: f64,
    vx: f64,
    vz: f64,
    yaw: f64,
    w: f64,
    sp: f64,
    t: f64,
    heave: f64,
    pitch: f64,
    roll: f64,
    v_heave: f64,
    v_pitch: f64,
    v_roll: f64,
}
struct Ship {
    u: Cell<U>,
    mo: RefCell<ShipMotion>,
    sea: Sea,
    parts: ShipParts,
}
impl Ship {
    /// the bench's `makeShip(ss, seed)`
    fn new(ss: f64, seed: f64) -> Ship {
        let sea = make_sea(ss, -1.2, 11.0 + seed, 14, true);
        let mo = ShipMotion::new(ALBATROSS, &sea, 31.0 + seed * 7.0);
        let s = Ship {
            u: Cell::new(U { yaw: 0.7, sp: 6.0, ..U::default() }),
            mo: RefCell::new(mo),
            sea,
            parts: ShipParts::albatross(false),
        };
        let mut t = 0.0;
        while t < 30.0 {
            let u = s.u.get();
            s.mo.borrow_mut().step(&s.sea, 0.05, u.sp, u.yaw, 0.0, None);
            t += 0.05;
        }
        s
    }
    fn sail(&self, dt: f64) {
        let mut u = self.u.get();
        u.t += dt;
        let w_t = sin(u.t / 40.0) * 0.05;
        u.w += max(-0.015 * dt, min(0.015 * dt, w_t - u.w));
        u.vx = -sin(u.yaw) * u.sp;
        u.vz = -cos(u.yaw) * u.sp;
        u.px += u.vx * dt;
        u.pz += u.vz * dt;
        u.yaw += u.w * dt;
        let mut mo = self.mo.borrow_mut();
        mo.step(&self.sea, dt, u.sp, u.yaw, u.w, None);
        (u.heave, u.pitch, u.roll, u.v_heave, u.v_pitch, u.v_roll) =
            (mo.heave, mo.pitch, mo.roll, mo.v_heave, mo.v_pitch, mo.v_roll);
        self.u.set(u);
    }
    fn to_local(&self, x: f64, z: f64) -> [f64; 2] {
        let u = self.u.get();
        let (dx, dz, c, s) = (x - u.px, z - u.pz, cos(u.yaw), sin(u.yaw));
        [dx * c - dz * s, dx * s + dz * c]
    }
    fn deck_y(&self, x: f64, z: f64) -> f64 {
        let [lx, lz] = self.to_local(x, z);
        let h = self.parts.local_deck(lx, lz);
        if h < -1e8 {
            return -1e9;
        }
        let u = self.u.get();
        ship_point_y(0.0, u.heave, u.pitch, u.roll, lx, h, lz)
    }
}
/// (`!(deckY > -1e8)`: a NaN deck counts as water, as the JS has it)
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn in_env<R>(s: &Ship, f: impl FnOnce(&Env) -> R) -> R {
    let gy = |x: f64, z: f64| max(0.0, s.deck_y(x, z));
    let water = |x: f64, z: f64| !(s.deck_y(x, z) > -1e8);
    let sv = |x: f64, z: f64| {
        let [lx, lz] = s.to_local(x, z);
        if lx.abs() > 14.0 || lz.abs() > 64.0 {
            return None;
        }
        let u = s.u.get();
        let h = max(0.0, s.parts.local_deck(lx, lz));
        Some(SurfVel {
            vx: u.vx,
            vz: u.vz,
            w: u.w,
            cx: u.px,
            cz: u.pz,
            vy: ship_point_vy(u.v_heave, u.pitch, u.roll, u.v_pitch, u.v_roll, lx, h, lz),
        })
    };
    let deck_at = |x: f64, z: f64| {
        let [lx, lz] = s.to_local(x, z);
        let u = s.u.get();
        ship_point_y(0.0, u.heave, u.pitch, u.roll, lx, 8.0, lz)
    };
    let carrier = || {
        let u = s.u.get();
        Some(Carrier {
            x: u.px,
            z: u.pz,
            yaw: u.yaw,
            deck: 8.0,
            deck_at: Some(&deck_at),
            att: Some((u.pitch, u.roll)),
            land_ang: None,
        })
    };
    f(&Env { ground_y: &gy, water: Some(&water), surf_vel: Some(&sv), carrier: Some(&carrier), mods: None })
}

struct Jet {
    name: &'static str,
    kind: &'static str,
    at: f64,
    player: bool,
    a: Airframe,
    e: Option<u64>,
    /// the entry's state once it has left the queue (the JS keeps the object)
    left: Option<State>,
    up: Option<f64>,
    gone: bool,
    crashed: bool,
    fin: Option<(f64, f64)>,
}
/// the airframe's deck state into the entry (they are one object in the JS)
fn sync_in(j: &Jet, e: &mut Entry) {
    e.a.tow = j.a.tow.map(|t| Tow { lx: t.lx, lz: t.lz, hdg: t.hdg.unwrap_or(0.0), v: t.v.unwrap_or(0.0) });
    e.a.cat = j.a.cat.map(|c| if c.stroke { "stroke".into() } else { "hold".into() });
    if let Some(tc) = &j.a.tc {
        e.a.sweep_mode = Some(tc.sweep_mode.as_str().into());
    }
}
fn sync_out(e: &Entry, j: &mut Jet) {
    j.a.tow = e.a.tow.map(|t| af::Tow { lx: t.lx, lz: t.lz, hdg: Some(t.hdg), v: Some(t.v) });
    if e.a.cat.is_none() {
        j.a.cat = None;
    }
    if let (Some(tc), Some(m)) = (j.a.tc.as_mut(), &e.a.sweep_mode) {
        tc.sweep_mode = SweepMode::parse(m);
    }
}

struct Hooks<'a, 'e> {
    jets: &'a mut Vec<Jet>,
    env: &'a Env<'e>,
    t: f64,
    launches: &'a mut Vec<(&'static str, f64)>,
}
impl DeckHooks for Hooks<'_, '_> {
    fn attach(&mut self, e: &mut Entry) -> bool {
        let j = &mut self.jets[e.id as usize];
        sync_out(e, j);
        let ok = j.a.attach_cat(self.env);
        sync_in(j, e);
        ok
    }
    fn on_airborne(&mut self, e: &Entry) {
        let j = &mut self.jets[e.id as usize];
        j.up = Some(self.t);
        j.left = Some(e.state);
        self.launches.push((j.name, self.t));
    }
    fn on_cancel(&mut self, e: &Entry, _why: &str) {
        self.jets[e.id as usize].left = Some(e.state);
    }
    fn now(&self) -> f64 {
        self.t
    }
}

#[derive(Default)]
struct Rec {
    launches: Vec<(&'static str, f64)>,
    conflicts: usize,
    min_sep: f64,
    crashed: Vec<String>,
    moved_in_foul: u32,
    moved_in_landing: u32,
    deck_clear_bad: u32,
    max_slot: BTreeMap<&'static str, usize>,
    fin: Vec<Option<(f64, f64)>>,
}

struct Spec {
    name: &'static str,
    kind: &'static str,
    at: f64,
    player: bool,
}
const fn sp(name: &'static str, kind: &'static str, at: f64) -> Spec {
    Spec { name, kind, at, player: false }
}
const FIVE: [Spec; 5] = [
    sp("VICTORY 201", "tomcat", 0.0),
    sp("VICTORY 202", "tomcat", 1.0),
    sp("RAIDER 301", "hornet", 2.0),
    sp("VICTORY 203", "tomcat", 3.0),
    sp("HORNET (YOU)", "hornet", 4.0),
];

#[allow(clippy::type_complexity)]
fn run(
    dt: f64,
    jets: &[&Spec],
    foul: Option<(f64, f64)>,
    landing: Option<(f64, f64)>,
    bump_at: Option<(f64, &str)>,
    obstacles: &[Obstacle],
) -> Rec {
    let s = Ship::new(4.0, 1.0);
    let mut t = 0.0;
    let mut d = DeckOps::new();
    let mut rec = Rec { min_sep: 99.0, ..Rec::default() };
    let mut jj: Vec<Jet> = jets
        .iter()
        .map(|j| {
            let mut a = if j.kind == "tomcat" { create_tomcat_sim(9.0, None, None) } else { create_jet_sim(9.0) };
            a.reset(0.0, 0.0, 0.0, s.u.get().yaw, true, false, 0.0, 0.0);
            if let Some(tc) = a.tc.as_mut() {
                tc.sweep = 20.0;
            }
            Jet {
                name: j.name,
                kind: j.kind,
                at: j.at,
                player: j.player,
                a,
                e: None,
                left: None,
                up: None,
                gone: false,
                crashed: false,
                fin: None,
            }
        })
        .collect();
    let mut bumped = false;
    in_env(&s, |env| {
        while t < 420.0 {
            s.sail(dt);
            for e in d.entries.iter_mut() {
                sync_in(&jj[e.id as usize], e);
            }
            {
                let mut launches = std::mem::take(&mut rec.launches);
                let mut h = Hooks { jets: &mut jj, env, t, launches: &mut launches };
                for i in 0..h.jets.len() {
                    let j = &h.jets[i];
                    if j.e.is_none() && j.up.is_none() && t >= j.at {
                        let r = Request {
                            id: i as u64,
                            name: j.name.into(),
                            player: j.player,
                            kind: j.kind.into(),
                            prio: None,
                            a: DeckAircraft {
                                tow: None,
                                cat: None,
                                sweep_mode: j.a.tc.as_ref().map(|tc| tc.sweep_mode.as_str().into()),
                            },
                        };
                        let id = d.request(r, &mut h);
                        h.jets[i].e = Some(id);
                    }
                }
                if let Some((bt, name)) = bump_at
                    && t >= bt
                    && !bumped
                {
                    bumped = true;
                    let i = h.jets.iter().position(|j| j.name == name).unwrap();
                    d.bump(i as u64, &mut h);
                }
                let fouled = foul.is_some_and(|(a, b)| t >= a && t < b);
                let land = landing.is_some_and(|(a, b)| t >= a && t < b);
                let before: Vec<(u64, State)> = d.entries.iter().map(|e| (e.id, e.state)).collect();
                let mut obs = obstacles.to_vec();
                if fouled {
                    obs.push(Obstacle { lx: 4.5, lz: 16.0, r: 7.5, why: Some("HELICOPTER ON THE LANE".into()) });
                }
                d.update(dt, Some(true), &obs, land, &mut h);
                for (id, st) in before {
                    if let Some(e) = d.entry(id)
                        && st == State::Spot
                        && e.state == State::Taxi
                    {
                        if fouled {
                            rec.moved_in_foul += 1;
                        }
                        if land {
                            rec.moved_in_landing += 1;
                        }
                    }
                }
                rec.launches = launches;
            }
            for e in &d.entries {
                sync_out(e, &mut jj[e.id as usize]);
            }
            if d.deck_clear().is_empty() && d.entries.iter().any(|e| e.state == State::Taxi || e.state == State::Hold) {
                rec.deck_clear_bad += 1;
            }
            // one per segment
            for st in [State::Taxi, State::Hold, State::Oncat, State::Tension, State::Shot] {
                let n = d.entries.iter().filter(|e| e.state == st).count();
                let m = rec.max_slot.entry(st.name()).or_insert(0);
                *m = (*m).max(n);
            }
            if d.entries.iter().filter(|e| matches!(e.state, State::Oncat | State::Tension | State::Shot)).count() > 1 {
                rec.conflicts += 1;
            }
            // the jets: on the deck (tow / cat) or flying hands off after the shot
            for (i, j) in jj.iter_mut().enumerate() {
                if j.gone {
                    continue;
                }
                let state = d.entry(i as u64).map(|e| e.state).or(j.left);
                let on_cat = j.a.cat.is_some();
                let fly = if j.kind == "tomcat" { 0.86 } else { 0.8 };
                let thr = if on_cat || j.up.is_some() { fly } else { 0.1 };
                if (j.e.is_some() && state != Some(State::Hangar)) || j.up.is_some() {
                    j.a.step(
                        dt,
                        &Ctl { pitch: 0.0, roll: 0.0, yaw: 0.0, throttle: vec![thr, thr], brake_l: 0.0, brake_r: 0.0 },
                        env,
                    );
                    if j.a.dead.is_some() && !j.crashed {
                        j.crashed = true;
                        rec.crashed.push(format!("{} {:?} ({:?})", j.name, j.a.dead, state));
                    }
                }
                if let Some(up) = j.up
                    && t - up > 8.0
                {
                    j.gone = true;
                    j.fin = Some((j.a.pos.y, j.a.vel.y));
                }
            }
            // the tow may have been taken by the airframe itself: back into the entries before the next frame
            // footprints: every pair of jets on the deck
            let on: Vec<[f64; 2]> = jj
                .iter()
                .enumerate()
                .filter(|(i, _)| d.entry(*i as u64).is_some_and(|e| e.state != State::Hangar))
                .map(|(_, j)| s.to_local(j.a.pos.x, j.a.pos.z))
                .collect();
            for a in 0..on.len() {
                for b in a + 1..on.len() {
                    let dd = hypot2(on[a][0] - on[b][0], on[a][1] - on[b][1]);
                    if dd < rec.min_sep {
                        rec.min_sep = dd;
                    }
                }
            }
            if jj.iter().all(|j| j.gone) {
                break;
            }
            t += dt;
        }
    });
    rec.fin = jj.iter().map(|j| j.fin).collect();
    rec
}

struct Bench {
    pass: u32,
    fail: u32,
}
impl Bench {
    fn check(&mut self, name: &str, ok: bool, got: String, want: &str) {
        if ok {
            self.pass += 1
        } else {
            self.fail += 1
        }
        println!("{}  {:<58} {}   (want {want})", if ok { "PASS" } else { "FAIL" }, name, got);
    }
}

#[test]
fn deckopsbench() {
    let o = &DECK_OPS;
    let mut b = Bench { pass: 0, fail: 0 };
    let five: Vec<&Spec> = FIVE.iter().collect();
    let names = |r: &Rec| r.launches.iter().map(|l| l.0).collect::<Vec<_>>().join(" > ");
    for dt in [1.0 / 30.0, 0.1] {
        let tag = if dt < 0.05 { "1/30" } else { "0.1 " };
        println!("--- five jets asked for within 4 s, frame {tag} ---");
        let r = run(dt, &five, None, None, None, &[]);
        let order = names(&r);
        b.check(
            &format!("dt {tag}: all five launched, in the order they asked"),
            r.launches.len() == 5 && order == FIVE.iter().map(|j| j.name).collect::<Vec<_>>().join(" > "),
            order,
            "first come, first launched",
        );
        let gaps: Vec<f64> = (1..r.launches.len()).map(|i| r.launches[i].1 - r.launches[i - 1].1).collect();
        let mn = gaps.iter().copied().fold(f64::INFINITY, f64::min);
        b.check(
            &format!("dt {tag}: one at a time off cat 1, the cat reset between"),
            r.conflicts == 0 && mn >= o.cat_gap && r.max_slot.values().all(|&n| n <= 1),
            format!(
                "gaps {} s, most per segment {:?}",
                gaps.iter().map(|g| format!("{g:.0}")).collect::<Vec<_>>().join(" / "),
                r.max_slot
            ),
            &format!(">= {} s, one per segment", o.cat_gap),
        );
        let l4 = r.launches.get(4).map(|l| l.1);
        b.check(
            &format!("dt {tag}: launch rate (game time)"),
            l4.is_some_and(|t| t < 200.0) && gaps.iter().all(|&g| g < 45.0),
            format!(
                "5 off in {} s, {:.1} a minute",
                l4.map_or("-".into(), |t| format!("{t:.0}")),
                r.launches.len() as f64 / (l4.unwrap_or(1.0) / 60.0)
            ),
            "under 200 s, < 45 s apart",
        );
        b.check(
            &format!("dt {tag}: no two jets inside each other's footprint"),
            r.min_sep > 2.0 * o.jet_r - 1.0,
            format!("closest {:.1} m", r.min_sep),
            &format!("> {} m", 2.0 * o.jet_r - 1.5),
        );
        let ok = r.crashed.is_empty() && r.fin.iter().all(|f| f.is_some_and(|f| f.0 > 25.0 && f.1 > 0.0));
        b.check(
            &format!("dt {tag}: every jet airborne, alive and climbing 8 s after its shot"),
            ok,
            if r.crashed.is_empty() {
                r.fin.iter().map(|f| f.map_or("-".into(), |f| format!("{:.0} m", f.0))).collect::<Vec<_>>().join(", ")
            } else {
                r.crashed.join("; ")
            },
            "no crash, > 25 m",
        );
    }
    {
        println!("--- a fouled deck: a helicopter on the lane from 10 s to 70 s ---");
        let r = run(0.1, &five[..3], Some((10.0, 70.0)), None, None, &[]);
        let second = r.launches.get(1).map(|l| l.1);
        b.check(
            "nothing taxis past the helicopter; the queue resumes when it lifts",
            r.moved_in_foul == 0 && second.is_some_and(|t| t > 70.0) && r.launches.len() == 3,
            format!(
                "{} moves while fouled, launches at {} s",
                r.moved_in_foul,
                r.launches.iter().map(|l| format!("{:.0}", l.1)).collect::<Vec<_>>().join(", ")
            ),
            "none moved, 2nd after 70 s",
        );
    }
    {
        println!("--- a recovery: an aircraft in the pattern from 15 s to 75 s ---");
        let r = run(0.1, &five[..3], None, Some((15.0, 75.0)), None, &[]);
        b.check(
            "no jet moves into the landing area while one wants to land",
            r.moved_in_landing == 0 && r.launches.len() == 3,
            format!(
                "{} moves, launches at {} s",
                r.moved_in_landing,
                r.launches.iter().map(|l| format!("{:.0}", l.1)).collect::<Vec<_>>().join(", ")
            ),
            "none, all three launched after",
        );
        b.check(
            "deckClear() is false while a jet is on the lane or at the hold-short line",
            r.deck_clear_bad == 0,
            format!("{} frames wrong", r.deck_clear_bad),
            "0",
        );
    }
    {
        println!("--- the commander bumps the last jet (5 again: priority) ---");
        let r = run(0.1, &five, None, None, Some((6.0, "HORNET (YOU)")), &[]);
        let order: Vec<&str> = r.launches.iter().map(|l| l.0).collect();
        let rest: Vec<&str> = order.iter().copied().filter(|n| *n != "HORNET (YOU)").collect();
        let want_rest: Vec<&str> = FIVE.iter().map(|j| j.name).filter(|n| *n != "HORNET (YOU)").collect();
        b.check(
            "the bumped jet goes next, the rest keep their order",
            order.get(1) == Some(&"HORNET (YOU)") && rest == want_rest && r.crashed.is_empty(),
            order.join(" > "),
            "VICTORY 201 (already on the cat) > HORNET (YOU) > the rest",
        );
    }
    {
        println!("--- three AI Tomcats, then the player asks (every spot taken: the last AI one goes back down) ---");
        let you = Spec { name: "HORNET (YOU)", kind: "hornet", at: 4.0, player: true };
        let r = run(0.1, &[&FIVE[0], &FIVE[1], &FIVE[3], &you], None, None, None, &[]);
        let order: Vec<&str> = r.launches.iter().map(|l| l.0).collect();
        b.check(
            "the player is spotted at once and goes after the jet ahead on the deck",
            order == ["VICTORY 201", "HORNET (YOU)", "VICTORY 202", "VICTORY 203"]
                && r.crashed.is_empty()
                && r.min_sep > 2.0 * o.jet_r - 1.5,
            format!("{}, closest {:.1} m", order.join(" > "), r.min_sep),
            "201 > YOU > 202 > 203, no crash",
        );
    }
    {
        let h = Obstacle {
            lx: o.helo_start[0],
            lz: o.helo_start[1],
            r: 7.5,
            why: Some("HUEY ON ITS STARTING SPOT".into()),
        };
        let r = run(0.1, &five[..3], None, None, None, &[h]);
        b.check(
            "the starting Huey leaves the AI launch route clear",
            r.launches.len() == 3 && r.crashed.is_empty(),
            format!("{} launched, {} crashed", r.launches.len(), r.crashed.len()),
            "all three launched and alive",
        );
    }
    println!("\n{} passed, {} failed", b.pass, b.fail);
    assert_eq!(b.fail, 0);
}

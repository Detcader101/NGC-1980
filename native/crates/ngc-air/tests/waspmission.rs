//! tools/waspmission.mjs ported unchanged: RW-3 WASP behaviours flown physically (the ducted-fan flight model + the
//! rotary pilot + ngc_air::rotary::waspai) in the dev world (tests/devworld) round a helicopter circling the island at
//! 40 m and 20 m/s: a swarm of four (spacing, firing windows, ring flying and strafing), an ambush from behind the hills.
//! The AI's dice are `Math.random` in the bench (unseeded: the JS bench varies run to run); here a seeded mulberry32.
//! `cargo test -p ngc-air --test waspmission -- --nocapture`

mod devworld;

use devworld::{DevWorld, PAD};
use ngc_air::rotary::pilot::{Pilot, State, state_of};
use ngc_air::rotary::wasp::{Ctl, Env, WASP_PILOT, Wasp, spec as WS};
use ngc_air::rotary::waspai::{Me, WaspAi, WaspCtx, WaspMode, WaspOpts, WaspTarget, wasp_tilt_limit};
use ngc_core::jsmath as m;
use ngc_core::rng::Mulberry32;
use std::collections::BTreeSet;

const DT: f64 = 1.0 / 60.0;

struct W {
    s: Wasp,
    p: Pilot,
    ai: WaspAi,
    st: State,
    me: Option<Me>,
    fire_t: f64,
}
fn mk_wasp(x: f64, y: f64, z: f64, o: WaspOpts) -> W {
    let mut s = Wasp::new(9.81);
    s.reset([x, y, z], 0.0, false, None);
    s.power = 0.6 * WS::P_MAX;
    let mut p = Pilot::new(WASP_PILOT);
    p.reset(0.6);
    W { s, p, ai: WaspAi::new(o), st: State::default(), me: None, fire_t: 0.0 }
}
/// `target(t)`: the helicopter circling the pad.
fn target(t: f64) -> WaspTarget {
    let a = t * 20.0 / 90.0;
    WaspTarget {
        x: PAD.0 + m::cos(a) * 90.0,
        y: 46.0,
        z: PAD.1 + m::sin(a) * 90.0,
        vx: Some(-m::sin(a) * 20.0),
        vy: Some(0.0),
        vz: Some(m::cos(a) * 20.0),
    }
}
/// `stepWasp(w, t, tgt, ctx)`: returns the line of sight.
fn step_wasp(world: &DevWorld, w: &mut W, t: f64, tgt: &WaspTarget, mut ctx: WaspCtx, rng: &mut Mulberry32) -> bool {
    w.st = state_of(&w.s.body);
    let s = w.st;
    w.me = Some(Me { x: s.x, y: s.y, z: s.z, vx: s.vx, vy: s.vy, vz: s.vz, yaw: s.yaw });
    if let (Some(others), Some(i)) = (&mut ctx.others, ctx.me_index) {
        others[i] = w.me;
    }
    let los = world.los(s.x, s.y, s.z, tgt.x, tgt.y, tgt.z);
    ctx.time = Some(t);
    ctx.los = Some(los);
    let cmd = w.ai.step(&w.me.unwrap(), Some(tgt), DT, world, &ctx, &mut || rng.next_f64());
    let tilt = wasp_tilt_limit(&w.s, s.vy, Some(cmd.vy), 9.81);
    let pc = ngc_air::rotary::pilot::Cmd {
        vx: Some(cmd.vx),
        vz: Some(cmd.vz),
        vy: Some(cmd.vy),
        hdg: Some(cmd.hdg),
        tilt: Some(tilt),
        ..Default::default()
    };
    let c = w.p.step(&s, DT, &pc);
    let ctl = Ctl { thr: Some(c.coll), pitch: Some(c.lon), roll: Some(c.lat), yaw: Some(c.ped) };
    world.with_ground(|g| {
        let gr = ngc_air::rotary::rb::Ground { ground_y: g.ground_y, water: g.water, surf_vel: g.surf_vel };
        w.s.step(DT, &ctl, &Env { ground: gr, mods: None, rho: None });
    });
    if w.ai.fire && los {
        w.fire_t += DT;
    }
    los
}

#[test]
fn waspmission() {
    let (mut pass, mut fail) = (0, vec![]);
    let mut check = |name: &str, ok: bool, got: String| {
        println!("{}  {name:<56} {got}", if ok { "PASS" } else { "FAIL" });
        if ok { pass += 1 } else { fail.push(name.to_string()) }
    };
    let world = DevWorld::new();
    let mut rng = Mulberry32::new(1);
    println!("--- swarm of four round a circling helicopter ---");
    {
        let mut ws: Vec<W> = (0..4)
            .map(|k| {
                let kf = k as f64;
                mk_wasp(
                    PAD.0 - 200.0 + kf * 12.0,
                    60.0,
                    PAD.1 + 150.0,
                    WaspOpts {
                        id: Some(kf / 4.0),
                        slot: Some(kf),
                        slots: Some(4.0),
                        home: Some([PAD.0 - 200.0, PAD.1 + 150.0]),
                    },
                )
            })
            .collect();
        let (mut min_sep, mut min_tgt) = (1e9f64, 1e9f64);
        let mut modes = BTreeSet::new();
        let mut t = 0.0;
        while t < 120.0 {
            let tgt = target(t);
            // `others` is the list of the WASPs' `me` objects, read live as each one steps in turn
            for i in 0..4 {
                if ws[i].s.dead.is_some() {
                    continue;
                }
                let others: Vec<Option<Me>> = ws.iter().map(|w| w.me).collect();
                let ctx = WaspCtx { reach: Some(110.0), others: Some(others), me_index: Some(i), ..WaspCtx::default() };
                step_wasp(&world, &mut ws[i], t, &tgt, ctx, &mut rng);
                modes.insert(ws[i].ai.mode.as_str());
                if t > 20.0 {
                    let s = ws[i].st;
                    min_tgt = m::min(min_tgt, m::hypot3(s.x - tgt.x, s.y - tgt.y, s.z - tgt.z));
                }
            }
            if t > 20.0 {
                for i in 0..4 {
                    for j in i + 1..4 {
                        let (a, b) = (ws[i].st, ws[j].st);
                        min_sep = m::min(min_sep, m::hypot3(a.x - b.x, a.y - b.y, a.z - b.z));
                    }
                }
            }
            t += DT;
        }
        let dead = ws.iter().filter(|w| w.s.dead.is_some()).count();
        check(
            "swarm: all four fly the whole 2 min (no crash)",
            dead == 0,
            format!("{dead} lost: {}", ws.iter().map(|w| w.s.dead.unwrap_or("ok")).collect::<Vec<_>>().join(", ")),
        );
        check("swarm: never closer than 8 m to the target", min_tgt > 8.0, format!("{min_tgt:.1} m"));
        check("swarm: drones keep apart", min_sep > 6.0, format!("{min_sep:.1} m minimum separation"));
        check(
            "swarm: everyone gets firing windows",
            ws.iter().all(|w| w.fire_t > 3.0),
            format!(
                "{} with the weapon on target",
                ws.iter().map(|w| format!("{:.0} s", w.fire_t)).collect::<Vec<_>>().join(" / ")
            ),
        );
        check(
            "swarm: strafes, snipes and ring flying all used",
            modes.contains("swarm") && modes.contains("strafe"),
            modes.iter().copied().collect::<Vec<_>>().join(", "),
        );
    }
    println!("--- ambush from behind the hills ---");
    {
        let mut w = mk_wasp(
            PAD.0 + 60.0,
            30.0,
            PAD.1 + 30.0,
            WaspOpts { id: Some(0.3), slot: Some(0.0), slots: Some(1.0), home: Some([PAD.0 + 60.0, PAD.1 + 30.0]) },
        );
        let (mut hidden_t, mut sprung) = (0.0, -1.0);
        let mut t = 0.0;
        while t < 70.0 && w.s.dead.is_none() {
            let tg = target(t);
            let tgt = WaspTarget { x: tg.x - 250.0 + t * 4.0, z: tg.z - 120.0, ..tg };
            let los = step_wasp(
                &world,
                &mut w,
                t,
                &tgt,
                WaspCtx { reach: Some(110.0), ambush: true, ..WaspCtx::default() },
                &mut rng,
            );
            if w.ai.mode == WaspMode::Ambush && !los {
                hidden_t += DT;
            }
            if sprung < 0.0 && w.ai.mode != WaspMode::Ambush && t > 1.0 {
                sprung = t;
            }
            t += DT;
        }
        check(
            "ambush: hides out of sight of the approaching target",
            hidden_t > 5.0,
            format!("{hidden_t:.1} s hidden"),
        );
        check(
            "ambush: springs when the target comes into reach",
            sprung > 0.0,
            if sprung > 0.0 { format!("at {sprung:.1} s") } else { "never".into() },
        );
        check("ambush: no crash", w.s.dead.is_none(), w.s.dead.unwrap_or("ok").into());
    }
    println!("\n{pass} passed, {} failed", fail.len());
    assert!(fail.is_empty(), "failed: {fail:?}");
}

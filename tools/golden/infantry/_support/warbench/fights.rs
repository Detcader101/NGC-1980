//! tools/groundwarbench.mjs section 4, unchanged sample counts, durations and assertions.
use super::host::Host;
use ngc_core::{jsmath as m, rng::Mulberry32};
use ngc_war::{
    groundwar::groundsim::*,
    runaway::{
        rwworld::{Baked, sandbox_height, sandbox_island},
        squadai::{KnowId, Order, OrderType},
        strider::Mode,
    },
};
use std::rc::Rc;
#[allow(dead_code)]
#[derive(Debug)]
struct Result0 {
    marines: usize,
    kia: f64,
    wia: f64,
    machines: usize,
    crippled: usize,
    on_pad: usize,
    cost: f64,
    heli_hits: usize,
    heli_shots: usize,
    ended: Option<f64>,
}
fn fight(seed: u32, secs: f64, heli: bool, far: bool) -> Result0 {
    let island = GsIsland {
        id: 0,
        x: 0.0,
        z: 0.0,
        r: 215.0,
        pad: [0.0, 30.0],
        cave: false,
    };
    let mut gs = GroundSim::new(
        Rc::new(sandbox_height),
        vec![island],
        seed as f64,
        Box::new(Host::default()),
        None,
        false,
        false,
    );
    let b = gs.battle(0);
    let h = gs.terrain();
    gs.maps.bake_all(&*h);
    gs.maps.set_obstacles(0, sandbox_island(1980.0).0);
    let roles = ngc_infantry::marine::constants()["ROLES"]
        .as_array()
        .unwrap();
    let mut mar = vec![];
    for k in 0..13 {
        mar.push(gs.add_marine(
            Some(b),
            roles[k].as_str().unwrap(),
            (k % 5) as f64 * 3.0 - 6.0,
            40.0 + (k / 5) as f64 * 3.0,
            0.0,
            Some(k as f64 + 13.0 * seed as f64),
            None,
        ));
    }
    gs.squad_marines(b, &mar, Order::at(OrderType::Defend, 0.0, 30.0, Some(25.0)));
    let mut rw = vec![];
    for k in 0..8 {
        rw.push(gs.add_strider(
            Some(b),
            -40.0 + (k % 4) as f64 * 4.0,
            -130.0 + (k / 4) as f64 * 4.0,
            std::f64::consts::PI,
            k % 4 == 0,
            None,
        ));
    }
    for ms in rw.chunks(4) {
        gs.squad_rw(b, ms, Order::at(OrderType::Take, 0.0, 30.0, Some(30.0)));
    }
    let baked = Baked::new(sandbox_height, 560.0, 1.0);
    let (mut heli_t, mut rocket_t) = (0.0, 5.0);
    let (mut heli_shots, mut heli_hits) = (0, 0);
    let mut ended = None;
    let mut dice = Mulberry32::new(19800023 + seed);
    let dt = 1.0 / 30.0;
    let start = std::time::Instant::now();
    for i in 0..(secs / dt) as usize {
        let cam = if far {
            [3000.0, 50.0, 3000.0]
        } else {
            [0.0, 60.0, 0.0]
        };
        gs.step(dt, Some(cam), false, 3, &mut NoHooks, &mut dice);
        if heli && gs.time > 50.0 {
            let a = gs.time * 0.08;
            let hx = m::cos(a) * 220.0;
            let hz = 30.0 + m::sin(a) * 220.0;
            let hy = 55.0 + baked.at(hx, hz) * 0.3;
            heli_t -= dt;
            if heli_t <= 0.0 {
                heli_t = if i % 40 < 26 { 0.16 } else { 0.5 };
                let (mut best, mut bd) = (None, 350.0);
                for u in gs.units.iter().filter(|u| rw.contains(&u.id) && u.alive) {
                    let d = m::hypot3(u.x - hx, u.y - hy, u.z - hz);
                    if d < bd
                        && gs
                            .maps
                            .map(0)
                            .unwrap()
                            .with_world(&*h, |w| w.los(hx, hy, hz, u.x, u.y + 1.4, u.z))
                    {
                        bd = d;
                        best = Some((u.id, u.x, u.y, u.z));
                    }
                }
                if let Some((_, tx, ty, tz)) = best {
                    heli_shots += 1;
                    let (mut px, mut py, mut pz) = (hx, hy, hz);
                    let sp = 0.03;
                    let dx = tx - hx + (dice.next_f64() - 0.5) * bd * sp;
                    let dy = ty + 1.2 - hy + (dice.next_f64() - 0.5) * bd * sp;
                    let dz = tz - hz + (dice.next_f64() - 0.5) * bd * sp;
                    let l = m::hypot3(dx, dy, dz);
                    let (vx, mut vy, vz) = (
                        dx / l * 75.0,
                        dy / l * 75.0 + 2.2 * l / 75.0 / 2.0,
                        dz / l * 75.0,
                    );
                    for _ in 0..200 {
                        let nx = px + vx * dt;
                        let ny = py + vy * dt;
                        let nz = pz + vz * dt;
                        vy -= 2.2 * dt;
                        if gs
                            .seg_hit(
                                1,
                                "m60",
                                [px, py, pz],
                                [nx, ny, nz],
                                Some(60.0),
                                0.0,
                                &mut dice,
                            )
                            .is_some()
                        {
                            heli_hits += 1;
                            break;
                        }
                        if ny < baked.at(nx, nz) {
                            break;
                        }
                        px = nx;
                        py = ny;
                        pz = nz;
                    }
                    gs.hear_war(hx, hy, hz, 1, 380.0, KnowId::Snd("player".into()));
                    rocket_t -= 0.16;
                    if rocket_t <= 0.0 {
                        rocket_t = 10.0;
                        for _ in 0..2 {
                            let (mut px, mut py, mut pz) = (hx, hy, hz);
                            let e = 0.012 * bd;
                            let dx = tx - hx + (dice.next_f64() - 0.5) * e;
                            let dy = ty + 1.0 - hy + (dice.next_f64() - 0.5) * e;
                            let dz = tz - hz + (dice.next_f64() - 0.5) * e;
                            let l = m::hypot3(dx, dy, dz);
                            let (vx, mut vy, vz) = (
                                dx / l * 105.0,
                                dy / l * 105.0 + 1.2 * l / 105.0 / 2.0,
                                dz / l * 105.0,
                            );
                            for _ in 0..200 {
                                let nx = px + vx * dt;
                                let ny = py + vy * dt;
                                let nz = pz + vz * dt;
                                vy -= 1.2 * dt;
                                let hit = gs.seg_hit(
                                    1,
                                    "ffar",
                                    [px, py, pz],
                                    [nx, ny, nz],
                                    Some(300.0),
                                    0.3,
                                    &mut dice,
                                );
                                if hit.is_some() || ny < baked.at(nx, nz) {
                                    let (x, y, z) = hit.map(|q| (q.x, q.y, q.z)).unwrap_or((
                                        nx,
                                        m::max(ny, baked.at(nx, nz)),
                                        nz,
                                    ));
                                    gs.blast(x, y, z, 6.0 * 0.9, 1.0, 1, None, &mut dice);
                                    if hit.is_some() {
                                        heli_hits += 1;
                                    }
                                    break;
                                }
                                px = nx;
                                py = ny;
                                pz = nz;
                            }
                        }
                    }
                }
            }
        }
        let ma = gs
            .units
            .iter()
            .filter(|u| mar.contains(&u.id) && u.alive && u.mar().able)
            .count();
        let ra = gs
            .units
            .iter()
            .filter(|u| rw.contains(&u.id) && u.alive)
            .count();
        if ma == 0 || ra == 0 {
            ended = Some(gs.time);
            break;
        }
    }
    let cost = start.elapsed().as_secs_f64() * 1000.0 / gs.time;
    let alive = gs
        .units
        .iter()
        .filter(|u| rw.contains(&u.id) && u.alive)
        .collect::<Vec<_>>();
    let on_pad = alive
        .iter()
        .filter(|u| m::hypot2(u.x, u.z - 30.0) < 25.0)
        .count();
    let crippled = alive
        .iter()
        .filter(|u| {
            if let GsSim::Strider(s) = &u.rw().sim {
                !s.armed || s.blind || s.mode == Mode::Disabled
            } else {
                false
            }
        })
        .count();
    Result0 {
        marines: gs
            .units
            .iter()
            .filter(|u| mar.contains(&u.id) && u.alive && u.mar().able)
            .count(),
        kia: gs.stats.kia,
        wia: gs.stats.wia,
        machines: alive.len(),
        crippled,
        on_pad,
        cost,
        heli_hits,
        heli_shots,
        ended,
    }
}
#[test]
fn groundwarbench_section4() {
    let seeds = [1, 2, 3, 4, 5, 6, 7, 8];
    let res = seeds.map(|s| fight(s, 360.0, false, false));
    println!("Marines alone: {res:?}");
    let killed = 8 * seeds.len() - res.iter().map(|r| r.machines).sum::<usize>();
    let crippled = res.iter().map(|r| r.crippled).sum::<usize>();
    let wins = |r: &Result0| r.machines == 0 || (r.marines > 0 && r.on_pad == 0 && r.machines <= 2);
    let mwins = res.iter().filter(|r| wins(r)).count();
    assert!(killed + crippled >= seeds.len() * 2);
    assert!(res.iter().any(|r| r.machines >= 4) && mwins <= seeds.len() / 2);
    assert!(res.iter().map(|r| r.wia).sum::<f64>() >= res.iter().map(|r| r.kia).sum::<f64>() * 0.5);
    let cost = res.iter().map(|r| r.cost).sum::<f64>() / seeds.len() as f64;
    assert!(cost < 60.0, "cost {cost}");
    let heli = seeds.map(|s| fight(s, 360.0, true, false));
    println!("With Huey: {heli:?}");
    let hwins = heli.iter().filter(|r| wins(r)).count();
    assert!(
        hwins >= mwins + 1 && hwins > seeds.len() / 2,
        "wins {mwins} / {hwins}"
    );
    assert!(
        heli.iter().map(|r| r.marines).sum::<usize>()
            > res.iter().map(|r| r.marines).sum::<usize>()
    );
    let far = fight(1, 120.0, false, true);
    println!("Far: {far:?}; near average cost {cost}");
    assert!(far.cost < cost * 0.6, "far {} / {cost}", far.cost);
}

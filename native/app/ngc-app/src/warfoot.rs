//! The man on foot's rounds against the war (`--war`, on foot): marine.js `raycast`'s war targets on the frame's
//! snapshot, and his hits handed back to the war (marine.js `warHit`). Engine-free, as footworld.rs is.
//!
//! - **What his rounds meet** ([`ray`], which footworld.rs's `raycast` asks for each round's path of the frame): the
//!   ground war's men and machines by their own hit volumes (`Snapshot::ground_hits`: groundsim's `unitT`, the
//!   Marines' `HitVolume`, exactly the war's at the snapshot's step; marine.js 107-112), the islands' buildings and AA
//!   guns (vertical cylinders, marine.js 95-103), the ships' gun mounts (spheres of 1.6 m) and the war's aircraft and
//!   helicopters (spheres of `min(r, 4.5) x 0.8` on the snapshot's `u.r`).
//! - **What a hit does** ([`impact`], from foot.rs's events; [`take`], war.rs `launch`): marine.js `warHit`: a ground
//!   war unit through `WarThread::hit_ground_unit` (`GS.hitUnit` with his round's ammunition and hp), the war's things
//!   through `WarThread::foot_round_hit` (`WAR_DMG`); both answered at the war's next step.
//!
//! The snapshot is the one war.rs read this frame ([`set`]); the man draws it a step late, so a man he hits may have
//! moved up to a step's walk (about 6 cm running) since (findings/native-sim.md, "A round against the snapshot").

use ngc_sim::snap::Snapshot;
use ngc_war::tick::HitT;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// The frame's snapshot for his rounds (None: no war, or a war that failed: nothing to hit).
static SNAP: Mutex<Option<Arc<Snapshot>>> = Mutex::new(None);
/// His hits on the war this frame, for war.rs to hand over.
static HITS: Mutex<Vec<Hit>> = Mutex::new(Vec::new());

/// What one of his rounds hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// a unit of the ground war (a Marine of either side, a machine), by id
    Ground(u64),
    /// one of the war's things (an aircraft, a ship's gun, an island's structure)
    War(HitT),
}

/// A hit of his on the war, as marine.js `warHit` takes it.
#[derive(Clone, Debug)]
pub struct Hit {
    pub target: Target,
    /// the round (M193, M80, M1911, ...)
    pub round: String,
    pub at: [f64; 3],
    /// the round's direction (marine.js: `[-e.nx, -e.ny, -e.nz]`)
    pub dir: [f64; 3],
}

/// war.rs, each frame: the snapshot his rounds are tested against.
pub fn set(s: Option<Arc<Snapshot>>) {
    if let Ok(mut g) = SNAP.lock() {
        *g = s;
    }
}

/// His hits since the last call.
pub fn take() -> Vec<Hit> {
    HITS.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default()
}

/// marine.js `segSphere`: where the segment from `a` along `d` (t in 0..1) enters the sphere.
fn seg_sphere(a: [f64; 3], d: [f64; 3], c: [f64; 3], r: f64) -> Option<f64> {
    let (ox, oy, oz) = (a[0] - c[0], a[1] - c[1], a[2] - c[2]);
    let qa = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let qb = 2.0 * (ox * d[0] + oy * d[1] + oz * d[2]);
    let qc = ox * ox + oy * oy + oz * oz - r * r;
    let disc = qb * qb - 4.0 * qa * qc;
    if disc < 0.0 {
        return None;
    }
    let t = (-qb - disc.sqrt()) / (2.0 * qa);
    if (0.0..=1.0).contains(&t) {
        Some(t)
    } else if qc < 0.0 {
        Some(0.0)
    } else {
        None
    }
}

/// marine.js `segCircle`: the same in the ground plane.
fn seg_circle(x0: f64, z0: f64, dx: f64, dz: f64, cx: f64, cz: f64, r: f64) -> Option<f64> {
    let (ox, oz) = (x0 - cx, z0 - cz);
    let qa = dx * dx + dz * dz;
    let qb = 2.0 * (ox * dx + oz * dz);
    let qc = ox * ox + oz * oz - r * r;
    let disc = qb * qb - 4.0 * qa * qc;
    if qa < 1e-9 || disc < 0.0 {
        return None;
    }
    let t = (-qb - disc.sqrt()) / (2.0 * qa);
    (0.0..=1.0).contains(&t).then_some(t)
}

/// marine.js `raycast`'s war targets along `a` -> `b`: the nearest (t in 0..1) as the hit footworld.rs returns
/// (`t, x, y, z, nx, ny, nz, material, thickness, target, fxKind`; `target` is `{"war": ...}`).
pub fn ray(a: [f64; 3], b: [f64; 3]) -> Option<(f64, Value)> {
    let snap = SNAP.lock().ok()?.clone()?;
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if l < 1e-6 {
        return None;
    }
    let mut best: Option<(f64, Value)> = None;
    let mut set = |t: f64, mat: &str, thick: f64, target: Value, fx: &str, flat: bool| {
        if !(0.0..=1.0).contains(&t) || best.as_ref().is_some_and(|(bt, _)| t >= *bt) {
            return;
        }
        let ny = if flat { 0.0 } else { -d[1] / l };
        best = Some((
            t,
            json!({
                "t": t, "x": a[0] + d[0] * t, "y": a[1] + d[1] * t, "z": a[2] + d[2] * t,
                "nx": -d[0] / l, "ny": ny, "nz": -d[2] / l, "material": mat, "thickness": thick,
                "target": target, "fxKind": fx,
            }),
        ));
    };
    // the islands' buildings and AA guns (vertical cylinders)
    for isl in &snap.islands {
        let rr = if isl.r != 0.0 { isl.r } else { 60.0 } + 80.0;
        if (a[0] - isl.x).abs() > rr || (a[2] - isl.z).abs() > rr {
            continue;
        }
        for (k, s) in isl.structures.iter().enumerate() {
            if s.dead {
                continue;
            }
            let aa = s.kind == "aa";
            let r = if aa { 2.2 } else { s.r * 0.8 };
            let Some(t) = seg_circle(a[0], a[2], d[0], d[2], s.pos[0], s.pos[2], r) else { continue };
            let y = a[1] + d[1] * t;
            if y < s.pos[1] - 0.5 || y > s.pos[1] + (s.h * 2.0).max(2.0) {
                continue;
            }
            let target = json!({"war": "struct", "i": isl.index, "k": k});
            if aa {
                set(t, "steel", 12.0, target, "metal", true);
            } else {
                set(t, "concrete", 400.0, target, "ground", true);
            }
        }
    }
    // the ground war's men and machines (friendly fire is real): the first strictly nearest in the war's order
    for (id, t, marine) in snap.ground_hits(a, b) {
        let target = json!({"war": "ground", "id": id});
        if marine {
            set(t, "flesh", 300.0, target, "ground", false);
        } else {
            set(t, "armour", 20.0, target, "metal", false);
        }
    }
    // the ships' gun mounts (the hulls take nothing from small arms) and the war's aircraft and helicopters
    for s in &snap.ships {
        if (a[0] - s.unit.pos[0]).abs() > 90.0 || (a[2] - s.unit.pos[2]).abs() > 90.0 {
            continue;
        }
        for (k, g) in s.guns.iter().enumerate() {
            if g.dead {
                continue;
            }
            if let Some(t) = seg_sphere(a, d, g.pos, 1.6) {
                set(t, "steel", 15.0, json!({"war": "gun", "ship": s.unit.id, "k": k}), "metal", false);
            }
        }
    }
    for u in &snap.units {
        use ngc_sim::{UnitClass, UnitState};
        if !matches!(u.class, UnitClass::Air | UnitClass::Rotary)
            || matches!(u.state, UnitState::Dead | UnitState::Dying | UnitState::Stowed)
        {
            continue;
        }
        if (a[0] - u.pos[0]).abs() > l + 10.0 || (a[2] - u.pos[2]).abs() > l + 10.0 {
            continue;
        }
        // appmodes1: the war's own radius (`snap::Unit::r`), marine.js's `min(u.r, 4.5) x 0.8` (was 3.6 m for all)
        if let Some(t) = seg_sphere(a, d, u.pos, u.r.min(4.5) * 0.8) {
            set(t, "steel", 8.0, json!({"war": "unit", "id": u.id}), "metal", false);
        }
    }
    best
}

/// foot.rs, for each of his rounds' impacts (marine.js `handle`'s 'impact' -> `warHit`): one on the war is queued
/// for war.rs (a ricochet does nothing).
pub fn impact(e: &Value) {
    let t = &e["target"];
    let Some(kind) = t["war"].as_str() else { return };
    if e["result"] == "ricochet" {
        return;
    }
    let u = |k: &str| t[k].as_u64().unwrap_or(0);
    let target = match kind {
        "ground" => Target::Ground(u("id")),
        "struct" => Target::War(HitT::Struct(u("i") as usize, u("k") as usize)),
        "gun" => Target::War(HitT::Gun(u("ship"), u("k") as usize)),
        "unit" => Target::War(HitT::Unit(u("id"))),
        _ => return,
    };
    let f = |k: &str| e[k].as_f64().unwrap_or(0.0);
    let hit = Hit {
        target,
        round: e["round"].as_str().unwrap_or("M193").to_string(),
        at: [f("x"), f("y"), f("z")],
        dir: [-f("nx"), -f("ny"), -f("nz")],
    };
    if let Ok(mut g) = HITS.lock()
        && g.len() < 512
    {
        g.push(hit);
    }
}

/// marine.js `INCOMING`: the war's fire on the man (war.js's projectile kind, the ground war's ammunition) as his
/// medical model's hit (GAME tables).
fn incoming(kind: &str) -> Option<Value> {
    Some(match kind {
        "b" => json!({"kind": "bullet", "dmg": 50, "pen": 34, "bleed": 1.2, "source": "RW-3 WASP CANNON"}),
        "ciws" => json!({"kind": "bullet", "dmg": 95, "pen": 55, "bleed": 1.5, "source": "CANNON"}),
        "jb" => json!({"kind": "bullet", "dmg": 95, "pen": 55, "bleed": 1.5, "source": "20 MM CANNON"}),
        "xm7" => json!({"kind": "bullet", "dmg": 64, "pen": 44, "bleed": 1.2, "source": "STRIDER RIFLE (6.8 MM)"}),
        "needle" => json!({"kind": "bullet", "round": "RWN", "source": "RW NEEDLE CARBINE"}),
        "mg" => json!({"kind": "bullet", "round": "M80", "source": "TANK MACHINE GUN"}),
        "pd" => json!({"kind": "bullet", "dmg": 30, "pen": 20, "bleed": 1.0, "source": "POINT-DEFENCE BURST"}),
        "coil120" => json!({"kind": "bullet", "dmg": 400, "pen": 400, "bleed": 3, "source": "COILGUN SLUG"}),
        "mbt120" => json!({"kind": "bullet", "dmg": 400, "pen": 400, "bleed": 3, "source": "120 MM TANK ROUND"}),
        "mbt125" => json!({"kind": "bullet", "dmg": 400, "pen": 400, "bleed": 3, "source": "125 MM TANK ROUND"}),
        _ => return None,
    })
}

/// The dice for the fragments and the laser's burn (marine.js `Math.random`).
static DICE: Mutex<Option<ngc_core::rng::Mulberry32>> = Mutex::new(None);
fn dice<R>(f: impl FnOnce(&mut ngc_core::rng::Mulberry32) -> R) -> R {
    let mut g = DICE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(|| ngc_core::rng::Mulberry32::new(0x1980_f007)))
}

/// A body region's name (medical.js `REGION[r].name`).
fn region_name(r: &Value) -> String {
    let c = ngc_infantry::medical::constants();
    r.as_str().and_then(|k| c["REGION"][k]["name"].as_str()).unwrap_or("HIT").to_string()
}

/// marine.js `hitMe(h)`: his medical model takes the hit (`MS.hit`); `sfx.hit` (None: no hit, he is dead).
fn hit_me(p: &mut crate::footplayer::Player, h: &mut Value) -> Option<Value> {
    use ngc_infantry::foot::FootServices;
    let r = p.ms.hit(h, &mut p.inv);
    if r.is_null() {
        return None;
    }
    p.svc.effect("sfx.hit", json!([]));
    Some(r)
}

/// marine.js `Mr.hurt(amount, why, at, dir, kind)`: a round of the war's that passed through him (`at`, `dir`) hits
/// the body part there (`hitZone`) with its `INCOMING` figures; the RW-5 lance burns; flak, blasts, shells, missiles
/// are fragments, more the closer (`amount`). Not here: the screen's hit flash (`Mr.hitFlash`) and the shake.
pub fn hurt_marine(
    p: &mut crate::footplayer::Player,
    amount: f64,
    why: &str,
    at: Option<ngc_core::three::Vector3>,
    dir: Option<ngc_core::three::Vector3>,
    kind: Option<&str>,
) {
    if p.ms.medical.state["dead"] == true {
        return;
    }
    let n = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.0);
    let (wx, wy, wz, tall) = {
        let w = &p.ms.walker.state;
        (n(w, "x"), n(w, "y"), n(w, "z"), n(w, "tall"))
    };
    let (yaw, stance) = {
        let s = &p.ms.rifleman.soldier.state;
        (n(s, "yaw"), s["stance"].as_str().unwrap_or("stand").to_string())
    };
    let spec = kind.and_then(incoming);
    if let (Some(at), Some(spec)) = (at, spec) {
        let part =
            ngc_infantry::foot::hit_zone(Some(at), ngc_core::three::Vector3::new(wx, wy, wz), yaw, &stance, tall);
        let d = dir.map_or([0.0, 0.0, -1.0], |d| [d.x, d.y, d.z]);
        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let l = if l > 0.0 { l } else { 1.0 };
        let mut h = spec.clone();
        h["part"] = json!(part);
        h["dir"] = json!([d[0] / l, d[1] / l, d[2] / l]);
        if h["source"].is_null() {
            h["source"] = json!(why);
        }
        if let Some(r) = hit_me(p, &mut h) {
            let bleed = r["bleed"].as_str().filter(|b| *b != "light");
            p.svc.said.push((
                format!(
                    "HIT  -  {}{}{}",
                    region_name(&r["region"]),
                    if r["penetrated"] == false { "  (STOPPED BY ARMOUR)" } else { "" },
                    bleed.map_or(String::new(), |b| format!("  -  {} BLEEDING", b.to_uppercase()))
                ),
                2.0,
            ));
        }
        return;
    }
    if why == "LASER" {
        // the RW-5 lance: a burn where it touches (no bleed: cauterised)
        let part = ["thorax", "stomach", "armL", "armR"][dice(|d| (d.next_f64() * 4.0).floor() as usize).min(3)];
        p.ms.medical.damage(part, amount * 300.0, &json!({}));
        if p.ms.medical.state["dead"] == true && p.ms.state["dead"] != true {
            p.ms.state["dead"] = json!(true);
            p.ms.state["cause"] = p.ms.medical.state["cause"].clone();
        }
        p.svc.said.push((format!("LASER BURN  -  {}", region_name(&json!(part))), 1.6));
        return;
    }
    // flak, blasts, shells, missiles, crew hits in a vehicle: fragments, more the closer (amount)
    let preset = if kind == Some("flak") {
        "RWB"
    } else if why == "MISSILE" {
        "M72"
    } else if amount > 0.3 {
        "ART"
    } else {
        "M406"
    };
    let dist = (14.0 * (1.0 - (amount - 0.1) / 0.35)).clamp(1.5, 14.0);
    let hs = dice(|d| ngc_infantry::medical::fragment_hits(preset, dist, d, stance == "prone", None));
    let count = hs.len();
    let mut worst: Option<Value> = None;
    for mut h in hs {
        h["source"] = json!(why);
        if let Some(r) = hit_me(p, &mut h)
            && worst.as_ref().is_none_or(|w| n(&r, "hp") > n(w, "hp"))
        {
            worst = Some(r);
        }
    }
    let line = match &worst {
        Some(w) => (
            format!("{why}  -  {count} FRAGMENT{}  -  {}", if count > 1 { "S" } else { "" }, region_name(&w["region"])),
            2.0,
        ),
        None => (format!("{why}  -  CLOSE"), 1.2),
    };
    p.svc.said.push(line);
}

/// `--autoaim war` (footauto.rs): the nearest enemy of the war to `from` within `r` m on the frame's snapshot, the
/// point to aim at (a RUNAWAY soldier's chest by his stance, a machine's middle).
pub fn nearest_enemy(from: [f64; 3], r: f64) -> Option<[f64; 3]> {
    let snap = SNAP.lock().ok()?.clone()?;
    let d2 = |p: [f64; 3]| (p[0] - from[0]).powi(2) + (p[2] - from[2]).powi(2);
    let men = snap.marines.iter().filter(|m| m.alive && m.side == 2 && !m.evac).map(|m| {
        let b = &m.body;
        let up = match b.stance.as_str() {
            "prone" => 0.25,
            "crouch" => 0.9,
            _ => 1.3,
        };
        [b.x, b.y + up, b.z]
    });
    let machines =
        snap.machines.iter().filter(|m| m.alive && m.side == 2).map(|m| [m.pos[0], m.pos[1] + 1.6, m.pos[2]]);
    men.chain(machines).filter(|p| d2(*p) < r * r).min_by(|a, b| d2(*a).total_cmp(&d2(*b)))
}

// ---- the vehicles' gunnery on the threaded war (tanks.rs's `GunneryWorld`)

/// A call on the war a vehicle's round makes (handed over by war.rs `launch`).
#[derive(Clone, Copy, Debug)]
pub enum Call {
    Damage(HitT, f64, u8),
    Blast([f64; 3], f64, f64, u8),
}
static CALLS: Mutex<Vec<Call>> = Mutex::new(Vec::new());

/// war.rs: the calls since the last frame.
pub fn take_calls() -> Vec<Call> {
    CALLS.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default()
}
fn call(c: Call) {
    if SNAP.lock().is_ok_and(|g| g.is_some())
        && let Ok(mut g) = CALLS.lock()
        && g.len() < 1024
    {
        g.push(c);
    }
}

/// war.js `hitTest(x, y, z, side, rad)` on the frame's snapshot. The answer the war would give a step ago; the
/// damage goes to the war at the next step ([`damage`]).
/// appmodes1: `Snapshot::hit_test` (sim5: tick.rs `War::hit_test` itself on the snapshot's targets: each unit's own
/// `u.r`, the carrier's island by `snap::Ship::tower`) in place of this file's copy, which guessed a radius by class
/// (6 m aircraft, 7 m helicopters) and left the carrier's island out.
pub fn hit_test(x: f64, y: f64, z: f64, side: u8, rad: f64) -> Option<HitT> {
    let snap = SNAP.lock().ok()?.clone()?;
    snap.hit_test(x, y, z, side, rad)
}

/// `t.dead || t.dying` and `t.sinking !== undefined` on the frame's snapshot.
pub fn hit_dead(t: &HitT) -> (bool, bool) {
    use ngc_sim::UnitState;
    let Some(snap) = SNAP.lock().ok().and_then(|g| g.clone()) else { return (false, false) };
    match *t {
        HitT::Unit(id) => {
            let dead = snap.unit(id).is_some_and(|u| matches!(u.state, UnitState::Dead | UnitState::Dying));
            let sinking = snap.ships.iter().any(|s| s.unit.id == id && s.sinking.is_some());
            (dead, sinking)
        }
        HitT::Gun(id, k) => {
            (snap.ships.iter().find(|s| s.unit.id == id).and_then(|s| s.guns.get(k)).is_none_or(|g| g.dead), false)
        }
        HitT::Struct(i, k) => (snap.islands.get(i).and_then(|isl| isl.structures.get(k)).is_none_or(|s| s.dead), false),
        HitT::Player => (false, false),
    }
}

/// `t.kind || t.type || (t.ship ? "ship gun" : "?")`.
pub fn hit_name(t: &HitT) -> String {
    let Some(snap) = SNAP.lock().ok().and_then(|g| g.clone()) else { return "?".into() };
    match *t {
        HitT::Unit(id) => snap.unit(id).map_or("?".into(), |u| u.kind.clone().unwrap_or_else(|| u.ty.clone())),
        HitT::Gun(..) => "ship gun".into(),
        HitT::Struct(i, k) => {
            snap.islands.get(i).and_then(|isl| isl.structures.get(k)).map_or("?".into(), |s| s.kind.clone())
        }
        HitT::Player => "?".into(),
    }
}

/// `war.damage(t, dmg, side)`: to the war at its next step.
pub fn damage(t: &HitT, dmg: f64, side: u8) {
    call(Call::Damage(*t, dmg, side));
}

/// `war.blast(x, y, z, r, dmg, side)`: to the war at its next step.
pub fn blast(x: f64, y: f64, z: f64, r: f64, dmg: f64, side: u8) {
    call(Call::Blast([x, y, z], r, dmg, side));
}

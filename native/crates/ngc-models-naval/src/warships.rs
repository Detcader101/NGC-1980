//! What `game/js/ships.js` still builds itself for the war (the rest of it wraps the naval and rotary models, and
//! `buildTomcat` is [`crate::escort`]): `buildGun` (the generic gun mount), `buildStructure('shipyard', side)` (the
//! RUNAWAY slipway the LEVIATHAN is built on), `buildRubble` (what a flattened building leaves) and `addLiftFans` (the
//! SKY CARRIER refit's four ducted fans on outriggers). Low-poly, flat, RenderKit `hull` paint (ships.js `M`). The
//! few things war.js does to them (laying a gun, the slipway's hull growing, the team colour on capture, the fans
//! unfolding, spinning, dying) are methods here, written as war.js has them.

use crate::escort::{ships_m, team_hex};
use ngc_core::three::{Color, ObjId, Vector3};
use ngc_geo::gamemats::Opts;
use ngc_geo::primitives::{
    BoxParams, CylinderParams, box_geometry_with, circle_geometry, cylinder_geometry_with, torus_geometry,
};
use ngc_geo::{BufferGeometry, Material, MaterialKind, Model, Side};
use std::f64::consts::PI;

/// ships.js `CARRIER` (what the lift fans read)
pub mod carrier {
    pub const L: f64 = 120.0;
    pub const W: f64 = 28.0;
    pub const DECK: f64 = 8.0;
}
/// ships.js `FAN_POS`: [side, z] of the four fans
pub const FAN_POS: [[f64; 2]; 4] = [[-1.0, -38.0], [1.0, -38.0], [-1.0, 36.0], [1.0, 36.0]];

fn m(md: &mut Model, c: u32, o: &Opts) -> String {
    md.add_material(ships_m(c, o))
}
fn bx(w: f64, h: f64, d: f64) -> BufferGeometry {
    box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() })
}
fn cy(rt: f64, rb: f64, h: f64, seg: f64) -> BufferGeometry {
    cylinder_geometry_with(CylinderParams {
        radius_top: rt,
        radius_bottom: rb,
        height: h,
        radial_segments: seg,
        ..Default::default()
    })
}
/// `box(w, h, d, m, x, y, z, parent)`: a mesh (unnamed) at (x, y, z).
#[allow(clippy::too_many_arguments)]
fn box_at(md: &mut Model, w: f64, h: f64, d: f64, key: &str, x: f64, y: f64, z: f64, parent: ObjId) -> ObjId {
    let o = md.add_mesh(parent, "", bx(w, h, d), key);
    md.graph[o].position = Vector3::new(x, y, z);
    o
}
/// `cyl(rt, rb, h, m, x, y, z, parent, seg = 10)`
#[allow(clippy::too_many_arguments)]
fn cyl_at(
    md: &mut Model,
    rt: f64,
    rb: f64,
    h: f64,
    key: &str,
    x: f64,
    y: f64,
    z: f64,
    parent: ObjId,
    seg: f64,
) -> ObjId {
    let o = md.add_mesh(parent, "", cy(rt, rb, h, seg), key);
    md.graph[o].position = Vector3::new(x, y, z);
    o
}
fn basic(md: &mut Model, c: u32, transparent: bool, opacity: f64, depth_write: bool, side: Side) -> String {
    md.add_material(Material {
        kind: MaterialKind::Basic,
        color: Color::from_hex(c as f64),
        transparent,
        opacity,
        depth_write,
        side,
        ..Material::default()
    })
}
fn set_rot(md: &mut Model, o: ObjId, f: impl FnOnce(&mut ngc_core::three::Euler)) {
    let mut e = md.graph[o].rotation();
    f(&mut e);
    md.graph[o].set_rotation(e);
}

// ------------------------------------------------------------------------------------------- the gun mount

/// `buildGun(side, s = 1)`'s result: the base, the turret (`userData.yaw`: rotation.y), the barrels' cradle
/// (`userData.pitch`: rotation.x), the team paint (`userData.team`).
pub struct Gun {
    pub model: Model,
    pub yaw: ObjId,
    pub pitch: ObjId,
    pub team: String,
}

/// `buildGun(side, s = 1)`: an AA gun, yaw on the base, the twin barrels pitch.
pub fn build_gun(side: u8, s: f64) -> Gun {
    let mut md = Model::new();
    let g = md.root;
    let base = m(&mut md, 0x4a4d4a, &Opts::default());
    let emissive = match side {
        1 => 0x0a2a44,
        2 => 0x440a06,
        _ => 0x222222,
    };
    let team = m(&mut md, team_hex(side), &Opts { emissive: Some(emissive), ..Opts::default() });
    cyl_at(&mut md, 1.5 * s, 1.8 * s, 1.2 * s, &base, 0.0, 0.6 * s, 0.0, g, 8.0);
    let yaw = md.add_group(g, "");
    md.graph[yaw].position.y = 1.2 * s;
    box_at(&mut md, 2.2 * s, 1.3 * s, 2.2 * s, &team, 0.0, 0.65 * s, 0.0, yaw);
    let pitch = md.add_group(yaw, "");
    md.graph[pitch].position = Vector3::new(0.0, 0.8 * s, -0.4 * s);
    for x in [-0.45, 0.45] {
        let bm = m(&mut md, 0x222222, &Opts::default());
        let b = cyl_at(&mut md, 0.14 * s, 0.17 * s, 3.0 * s, &bm, x * s, 0.0, -1.4 * s, pitch, 6.0);
        set_rot(&mut md, b, |e| e.x = PI / 2.0);
    }
    Gun { model: md, yaw, pitch, team }
}

impl Gun {
    /// Laid by the war (`userData.yaw.rotation.y`, `userData.pitch.rotation.x`): `ngc_sim::GunAim::yaw` / `pitch`.
    pub fn lay(&mut self, yaw: f64, pitch: f64) {
        set_rot(&mut self.model, self.yaw, |e| e.y = yaw);
        set_rot(&mut self.model, self.pitch, |e| e.x = pitch);
    }
}

// ------------------------------------------------------------------------------------------- the shipyard

/// `buildStructure('shipyard', side)`'s result (`userData`: `{ team, kind, h, r, hull }`).
pub struct Shipyard {
    pub model: Model,
    pub team: String,
    /// the LEVIATHAN on the slipway (`ud.hull`: `scale.y` grows with the build)
    pub hull: ObjId,
    pub h: f64,
    pub r: f64,
}

/// `buildStructure('shipyard', side)`: the enemy slipway where the battleship is built.
pub fn build_shipyard(side: u8) -> Shipyard {
    let mut md = Model::new();
    let g = md.root;
    let dark = m(&mut md, 0x3a3c3e, &Opts::default());
    let team = m(&mut md, team_hex(side), &Opts { emissive: Some(0x111111), ..Opts::default() });
    for x in [-11.0, 11.0] {
        box_at(&mut md, 1.2, 14.0, 1.2, &dark, x, 7.0, -14.0, g);
        box_at(&mut md, 1.2, 14.0, 1.2, &dark, x, 7.0, 14.0, g);
        box_at(&mut md, 1.2, 1.2, 30.0, &dark, x, 14.0, 0.0, g);
    }
    let y1 = m(&mut md, 0xd0a020, &Opts::default());
    box_at(&mut md, 23.0, 1.2, 1.2, &y1, 0.0, 14.0, -6.0, g);
    let y2 = m(&mut md, 0xd0a020, &Opts::default());
    box_at(&mut md, 23.0, 1.2, 1.2, &y2, 0.0, 14.0, 8.0, g);
    let ways = m(&mut md, 0x55524c, &Opts::default());
    box_at(&mut md, 18.0, 1.0, 34.0, &ways, 0.0, 0.5, 0.0, g);
    box_at(&mut md, 4.0, 4.0, 4.0, &team, -9.0, 2.0, 16.0, g);
    let hm = m(&mut md, 0x3e3a3a, &Opts::default());
    let hull = box_at(&mut md, 8.0, 4.0, 26.0, &hm, 0.0, 3.0, 0.0, g);
    md.graph[hull].scale.y = 0.01;
    Shipyard { model: md, team, hull, h: 14.0, r: 13.0 }
}

impl Shipyard {
    /// war.js:1157: `ud.hull.scale.y = Math.max(0.01, W.E.bship / 100)` (the build's progress, 0..100).
    pub fn set_progress(&mut self, bship: f64) {
        self.model.graph[self.hull].scale.y = ngc_core::jsmath::max(0.01, bship / 100.0);
    }
    /// war.js:244: the team paint takes the new owner's colour (`TEAM[side]`).
    pub fn set_side(&mut self, side: u8) {
        self.model.material_mut(&self.team).unwrap().color = Color::from_hex(team_hex(side) as f64);
    }
}

// ------------------------------------------------------------------------------------------- rubble

/// `buildRubble(r)`: nine dark blocks scattered over the site. `random` is the game's `Math.random` (63 draws).
pub fn build_rubble(r: f64, random: &mut dyn FnMut() -> f64) -> Model {
    let mut md = Model::new();
    let g = md.root;
    let m1 = m(&mut md, 0x2c2a28, &Opts::default());
    let m2 = m(&mut md, 0x46423c, &Opts::default());
    for i in 0..9 {
        let s = r * (0.25 + random() * 0.35);
        let d = s * (0.6 + random());
        let x = (random() - 0.5) * r * 1.4;
        let z = (random() - 0.5) * r * 1.4;
        let b = box_at(&mut md, s, s * 0.5, d, if i % 2 != 0 { &m1 } else { &m2 }, x, s * 0.2, z, g);
        let (rx, ry, rz) = (random() * 0.5, random() * 3.0, random() * 0.5);
        set_rot(&mut md, b, |e| {
            e.x = rx;
            e.y = ry;
            e.z = rz;
        });
    }
    md
}

// ------------------------------------------------------------------------------------------- the SKY CARRIER's fans

/// One fan (`parts.fans[i]`: `{ arm, rotor, glow, disc, sd, z }`) with its two materials.
#[derive(Clone, Debug)]
pub struct LiftFan {
    pub arm: ObjId,
    pub rotor: ObjId,
    pub glow: ObjId,
    pub glow_m: String,
    pub disc: ObjId,
    pub disc_m: String,
    pub sd: f64,
    pub z: f64,
}

/// `addLiftFans(parts)`: the four fans on outriggers off the hull, folded away (scale 0.001, hidden) until the refit
/// unfolds them, added under `g` (the carrier's group).
pub fn add_lift_fans(md: &mut Model, g: ObjId) -> Vec<LiftFan> {
    let steel = m(md, 0x4d5660, &Opts { shininess: Some(40.0), ..Opts::default() });
    let dark = m(md, 0x1c1f23, &Opts::default());
    let glow_base = Material {
        kind: MaterialKind::Basic,
        color: Color::from_hex(0x66ddff as f64),
        transparent: true,
        opacity: 0.0,
        ..Material::default()
    };
    let mut fans = Vec::new();
    for [sd, z] in FAN_POS {
        let arm = md.add_group(g, "");
        md.graph[arm].position = Vector3::new(sd * carrier::W * 0.42, carrier::DECK - 2.5, z);
        let inner = md.add_group(arm, "");
        md.graph[inner].scale.x = sd;
        box_at(md, 12.0, 2.2, 5.0, &steel, 6.0, 0.0, 0.0, inner);
        box_at(md, 12.0, 0.5, 5.6, &dark, 6.0, 1.3, 0.0, inner);
        let fan = md.add_group(inner, "");
        md.graph[fan].position = Vector3::new(17.0, 0.0, 0.0);
        let mut duct = torus_geometry(7.6, 1.0, 8.0, 32.0, PI * 2.0);
        duct.rotate_x(PI / 2.0);
        md.add_mesh(fan, "", duct, &steel);
        // `lip.material = steel.clone(); lip.material.side = DoubleSide`
        let mut lip_m = md.material(&steel).unwrap().clone();
        lip_m.key = String::new();
        lip_m.side = Side::Double;
        let lip_m = md.add_material(lip_m);
        let lip = cylinder_geometry_with(CylinderParams {
            radius_top: 8.2,
            radius_bottom: 8.2,
            height: 2.4,
            radial_segments: 32.0,
            height_segments: 1.0,
            open_ended: true,
            ..Default::default()
        });
        md.add_mesh(fan, "", lip, &lip_m);
        let glow_m = md.add_material(glow_base.clone());
        let mut tg = torus_geometry(7.0, 0.25, 6.0, 32.0, PI * 2.0);
        tg.rotate_x(PI / 2.0);
        let glow = md.add_mesh(fan, "", tg, &glow_m);
        md.graph[glow].position.y = -1.1;
        cyl_at(md, 1.6, 1.6, 2.6, &dark, 0.0, 0.0, 0.0, fan, 12.0);
        for a in [0.0, PI / 2.0] {
            let st = box_at(md, 15.0, 0.3, 0.5, &dark, 0.0, -0.6, 0.0, fan);
            set_rot(md, st, |e| e.y = a);
        }
        let rotor = md.add_group(fan, "");
        md.graph[rotor].position.y = 0.4;
        for i in 0..7 {
            let bm = m(md, 0x8a939c, &Opts::default());
            // (the blade goes into the rotor, then into its pivot: the pivot ends up the rotor's child)
            let piv = md.graph.create();
            set_rot(md, piv, |e| e.y = i as f64 / 7.0 * PI * 2.0);
            md.graph.add(rotor, piv);
            let b = box_at(md, 6.8, 0.15, 1.1, &bm, 4.6, 0.0, 0.0, piv);
            set_rot(md, b, |e| e.x = 0.35);
        }
        let disc_m = basic(md, 0xbbccdd, true, 0.0, false, Side::Double);
        let mut dg = circle_geometry(7.4, 32.0, 0.0, PI * 2.0);
        dg.rotate_x(-PI / 2.0);
        let disc = md.add_mesh(fan, "", dg, &disc_m);
        md.graph[disc].position.y = 0.45;
        md.graph[arm].scale = Vector3::new(0.001, 0.001, 0.001);
        md.graph[arm].visible = false;
        fans.push(LiftFan { arm, rotor, glow, glow_m, disc, disc_m, sd, z });
    }
    fans
}

fn clamp(v: f64, a: f64, b: f64) -> f64 {
    ngc_core::jsmath::min(b, ngc_core::jsmath::max(a, v))
}

/// war.js `skyRefit` (line 374): the last 8 s of the refit the outriggers fold out (`refit_left`: `u.sky.refit`).
pub fn fans_unfold(md: &mut Model, fans: &[LiftFan], refit_left: f64) {
    let k = clamp(1.0 - refit_left / 8.0, 0.0, 1.0);
    for f in fans {
        md.graph[f.arm].visible = k > 0.0;
        let e = k * k * (3.0 - 2.0 * k);
        let s = ngc_core::jsmath::max(0.001, e);
        md.graph[f.arm].scale = Vector3::new(s, s, s);
    }
}

/// war.js `skyVisuals` (lines 435-436): the rotors spin, the blur discs and glow rings brighten with the lift
/// (`spin`: `u.sky.spin`, `lift_v`: `u.sky.liftV`).
pub fn fans_spin(md: &mut Model, fans: &[LiftFan], dt: f64, spin: f64, lift_v: f64) {
    let lifting = 0.5 + 0.5 * clamp(lift_v + 0.6, 0.0, 1.0);
    for f in fans {
        let ry = md.graph[f.rotor].rotation().y + dt * (2.0 + 16.0 * spin * lifting) * f.sd;
        set_rot(md, f.rotor, |e| e.y = ry);
        md.material_mut(&f.disc_m).unwrap().opacity = 0.12 * spin;
        md.material_mut(&f.glow_m).unwrap().opacity = 0.35 + 0.5 * spin * lifting;
    }
}

/// war.js `skyFall` (line 459): shot down, the fans windmill and their glow dies.
pub fn fans_fall(md: &mut Model, fans: &[LiftFan], dt: f64) {
    for f in fans {
        let ry = md.graph[f.rotor].rotation().y + dt * 2.0;
        set_rot(md, f.rotor, |e| e.y = ry);
        md.material_mut(&f.glow_m).unwrap().opacity = 0.0;
    }
}

//! `game/js/units/naval/mounts.js`: the ships' weapon mounts, each a group whose `yaw` child turns about y and whose
//! `pitch` child (under `yaw`) elevates about x (war.js `guns`). `buildPhalanx` / `buildSeaSparrow` are the defence
//! models ([`crate::defence`]) with the caller's team material; `buildRAM` (Mk 49, the KRAKEN's) and `buildLaser` (the
//! RUNAWAY point-defence laser, with its beam) are built here on [`Kit`].
//!
//! A mount is built as its own [`MountModel`] and put on a ship with [`MountModel::attach`], which copies it into the
//! ship's model and returns the [`Gun`] handles (ids in the ship's model) that `tick` / `fire_beam` move.

use crate::defence::{DefMount, build_ciws, build_sparrow};
use crate::navkit::{Kit, glow_mat, graft, hull_mat, shared};
use ngc_core::jsmath as m;
use ngc_core::three::{Color, Graph, Matrix4, ObjId, Quaternion, Vector3};
use ngc_geo::gamemats::{self, Opts, Rk};
use ngc_geo::primitives::{CylinderParams, cylinder_geometry_with, octahedron_geometry};
use ngc_geo::{Blending, Material, MaterialKind, Model};
use std::f64::consts::PI;

const BLACK: u32 = 0x18191b;

/// rig()'s default team material (`pbr(Phong 0x33bbff, 0x33bbff, { rk: 'paint' })`); the ships pass their own.
pub fn team_paint(hex: u32) -> Material {
    gamemats::pbr(
        || unreachable!("RenderKit surface is on"),
        Some(hex),
        &Opts { rk: Rk::Role("paint"), ..Opts::default() },
        "paint",
        None,
    )
}

/// A mount as built (its own model, ids in it).
pub struct MountModel {
    pub model: Model,
    pub kind: &'static str,
    pub yaw: ObjId,
    pub pitch: ObjId,
    pub spin: Vec<ObjId>,
    pub lamp: Option<ObjId>,
    pub flashes: Vec<ObjId>,
    pub cells: Vec<(ObjId, Vector3)>,
    pub muzzles: Vec<Vector3>,
    /// the laser's beam (a unit-length cylinder along -z, hidden)
    pub beam: Option<ObjId>,
    /// the team material's key in `model`
    pub team: String,
}

impl From<DefMount> for MountModel {
    fn from(d: DefMount) -> Self {
        MountModel {
            model: d.model,
            kind: d.kind,
            yaw: d.yaw,
            pitch: d.pitch,
            spin: d.spin,
            lamp: Some(d.lamp),
            flashes: d.flashes,
            cells: d.cells,
            muzzles: d.muzzles,
            beam: None,
            team: d.team,
        }
    }
}

/// A mount on a ship: the handles war.js and the defence port move (ids in the ship's model) and the laser's timer.
#[derive(Clone, Debug, PartialEq)]
pub struct Gun {
    pub kind: &'static str,
    pub node: ObjId,
    pub yaw: ObjId,
    pub pitch: ObjId,
    pub spin: Vec<ObjId>,
    pub lamp: Option<ObjId>,
    pub flashes: Vec<ObjId>,
    pub cells: Vec<(ObjId, Vector3)>,
    pub muzzles: Vec<Vector3>,
    pub beam: Option<ObjId>,
    /// `userData.beamT`
    pub beam_t: f64,
}

impl MountModel {
    /// `parent.add(gun)` with `gun.position.set(pos)` and `gun.userData.yaw.rotation.y = yaw`: the mount copied into
    /// `dst` (its materials keyed `<prefix><key>`, except the shared `hull`, `glow` and `baked`, and the team material,
    /// which becomes `team_key`).
    pub fn attach(
        &self,
        dst: &mut Model,
        parent: ObjId,
        prefix: &str,
        team_key: &str,
        pos: Vector3,
        yaw: Option<f64>,
    ) -> Gun {
        let team = self.team.clone();
        let ids = graft(dst, parent, &self.model, &|k: &str| {
            if k == team {
                team_key.to_string()
            } else if k == "hull" || k == "glow" || k == "baked" {
                k.to_string()
            } else {
                format!("{prefix}{k}")
            }
        });
        let node = ids[&self.model.root];
        // the team material is userData.team even where no mesh wears it (war.js recolours it by identity)
        if dst.material(team_key).is_none()
            && let Some(tm) = self.model.material(&self.team)
        {
            let mut tm = tm.clone();
            tm.key = team_key.to_string();
            dst.add_material(tm);
        }
        dst.graph[node].position = pos;
        if let Some(y) = yaw {
            let o = ids[&self.yaw];
            let mut e = dst.graph[o].rotation();
            e.y = y;
            dst.graph[o].set_rotation(e);
        }
        Gun {
            kind: self.kind,
            node,
            yaw: ids[&self.yaw],
            pitch: ids[&self.pitch],
            spin: self.spin.iter().map(|o| ids[o]).collect(),
            lamp: self.lamp.map(|o| ids[&o]),
            flashes: self.flashes.iter().map(|o| ids[o]).collect(),
            cells: self.cells.iter().map(|(o, p)| (ids[o], *p)).collect(),
            muzzles: self.muzzles.clone(),
            beam: self.beam.map(|o| ids[&o]),
            beam_t: 0.0,
        }
    }
}

impl Gun {
    /// `userData.tick(dt)` (the laser: the beam goes out when its timer runs down; the others have none).
    pub fn tick(&mut self, g: &mut Graph, dt: f64) {
        if let Some(b) = self.beam
            && self.beam_t > 0.0
        {
            self.beam_t -= dt;
            if self.beam_t <= 0.0 {
                g[b].visible = false;
            }
        }
    }

    /// `userData.fireBeam(dist)` (the laser).
    pub fn fire_beam(&mut self, g: &mut Graph, dist: f64) {
        if let Some(b) = self.beam {
            g[b].scale = Vector3::new(1.0, 1.0, m::max(1.0, dist));
            g[b].visible = true;
            self.beam_t = 0.09;
        }
    }
}

/// `rig(team)`: the group, its yaw and pitch groups, the team material.
fn rig(team: Option<Material>) -> (Model, ObjId, ObjId, String) {
    let mut md = Model::new();
    let g = md.root;
    let yaw = md.add_group(g, "");
    let pitch = md.add_group(yaw, "");
    let mut tm = team.unwrap_or_else(|| team_paint(0x33bbff));
    tm.key = "team".into();
    let team = md.add_material(tm);
    (md, yaw, pitch, team)
}

/// `put(parent, kit)`: the kit's mesh (hullMat) added to `parent`.
fn put(md: &mut Model, parent: ObjId, kit: &Kit) -> ObjId {
    let k = shared(md, "hull", hull_mat);
    md.add_mesh(parent, "", kit.geometry(), &k)
}

/// `buildPhalanx(team)`
pub fn build_phalanx(team: Option<Material>) -> MountModel {
    build_ciws(1, team).into()
}

/// `buildSeaSparrow(team)`
pub fn build_sea_sparrow(team: Option<Material>) -> MountModel {
    build_sparrow(1, team).into()
}

/// `buildRAM(team)`: the Mk 49 RAM launcher (21 tubes in a drum on a trainable mount, with its RUNAWAY sensor strips).
pub fn build_ram(team: Option<Material>) -> MountModel {
    let (mut md, yaw, pitch, team) = rig(team);
    let g = md.root;
    let mut base = Kit::with_wear(0.04);
    base.cyl(0.6, 0.75, 0.5, 0x6e767d, 0.0, 0.25, 0.0, 0.0, 0.0, 0.0, 12.0);
    put(&mut md, g, &base);
    md.graph[yaw].position.y = 0.5;
    let mut y = Kit::with_wear(0.04);
    y.bx(0.9, 0.7, 0.9, 0x6e767d, 0.0, 0.35, 0.15);
    y.bx(0.18, 1.1, 0.7, 0x6e767d, -0.75, 0.8, 0.1);
    y.bx(0.18, 1.1, 0.7, 0x6e767d, 0.75, 0.8, 0.1);
    put(&mut md, yaw, &y);
    md.graph[pitch].position = Vector3::new(0.0, 1.15, 0.05);
    let mut p = Kit::with_wear(0.03);
    p.bx(1.15, 1.0, 1.9, 0x7d858c, 0.0, 0.0, -0.2);
    for i in 0..3 {
        for k in 0..7 {
            p.cyl(
                0.07,
                0.07,
                0.05,
                BLACK,
                (k as f64 - 3.0) * 0.15,
                (i as f64 - 1.0) * 0.28,
                -1.17,
                PI / 2.0,
                0.0,
                0.0,
                6.0,
            );
        }
    }
    put(&mut md, pitch, &p);
    let mut glow = Kit::with_wear(0.0);
    glow.bx(0.05, 0.08, 1.6, 0x66eeff, 0.6, 0.35, -0.2);
    glow.bx(0.05, 0.08, 1.6, 0x66eeff, -0.6, 0.35, -0.2);
    let gk = shared(&mut md, "glow", glow_mat);
    md.add_mesh(pitch, "", glow.geometry(), &gk);
    MountModel {
        model: md,
        kind: "ram",
        yaw,
        pitch,
        spin: Vec::new(),
        lamp: None,
        flashes: Vec::new(),
        cells: Vec::new(),
        muzzles: Vec::new(),
        beam: None,
        team,
    }
}

/// `buildLaser(team, s = 1)`: the RUNAWAY point-defence laser (a faceted ceramic turret, a glowing emitter, the beam).
pub fn build_laser(team: Option<Material>, s: f64) -> MountModel {
    let (mut md, yaw, pitch, team) = rig(team);
    let g = md.root;
    let mut base = Kit::with_wear(0.02);
    base.cyl(0.6 * s, 0.75 * s, 0.4 * s, 0xc9ccc8, 0.0, 0.2 * s, 0.0, 0.0, 0.0, 0.0, 6.0);
    put(&mut md, g, &base);
    md.graph[yaw].position.y = 0.4 * s;
    let mut y = Kit::with_wear(0.02);
    let mm = Matrix4::compose(Vector3::new(0.0, 0.45 * s, 0.0), Quaternion::IDENTITY, Vector3::new(1.1, 0.75, 1.2));
    y.add(&octahedron_geometry(0.62 * s, 0), Color::from_hex(0xd6d8d2 as f64), Some(&mm));
    y.bx(0.9 * s, 0.12 * s, 0.9 * s, 0x2a2e33, 0.0, 0.12 * s, 0.0);
    put(&mut md, yaw, &y);
    md.graph[pitch].position = Vector3::new(0.0, 0.6 * s, 0.0);
    let mut p = Kit::with_wear(0.02);
    p.bx(0.28 * s, 0.28 * s, 1.1 * s, 0x30343a, 0.0, 0.0, -0.55 * s);
    p.cyl(0.18 * s, 0.13 * s, 0.25 * s, 0x1b1e22, 0.0, 0.0, -1.15 * s, PI / 2.0, 0.0, 0.0, 6.0);
    put(&mut md, pitch, &p);
    let mut e = Kit::with_wear(0.0);
    e.cyl(0.1 * s, 0.1 * s, 0.06 * s, 0x9ff4ff, 0.0, 0.0, -1.29 * s, PI / 2.0, 0.0, 0.0, 6.0);
    e.bx(0.05 * s, 0.05 * s, 0.9 * s, 0x5fe6ff, 0.15 * s, 0.0, -0.5 * s);
    e.bx(0.05 * s, 0.05 * s, 0.9 * s, 0x5fe6ff, -0.15 * s, 0.0, -0.5 * s);
    let gk = shared(&mut md, "glow", glow_mat);
    md.add_mesh(pitch, "", e.geometry(), &gk);
    let mut bg = cylinder_geometry_with(CylinderParams {
        radius_top: 0.06,
        radius_bottom: 0.06,
        height: 1.0,
        radial_segments: 5.0,
        height_segments: 1.0,
        open_ended: true,
        ..Default::default()
    });
    bg.translate(0.0, 0.5, 0.0);
    bg.rotate_x(-PI / 2.0);
    md.add_material(Material {
        key: "beam".into(),
        kind: MaterialKind::Basic,
        color: Color::from_hex(0x8ff6ff as f64),
        transparent: true,
        opacity: 0.85,
        blending: Blending::Additive,
        depth_write: false,
        ..Material::default()
    });
    let beam = md.add_mesh(pitch, "", bg, "beam");
    md.graph[beam].position.z = -1.32 * s;
    md.graph[beam].visible = false;
    MountModel {
        model: md,
        kind: "laser",
        yaw,
        pitch,
        spin: Vec::new(),
        lamp: None,
        flashes: Vec::new(),
        cells: Vec::new(),
        muzzles: Vec::new(),
        beam: Some(beam),
        team,
    }
}

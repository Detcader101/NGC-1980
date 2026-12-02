//! `game/js/ships.js` `buildTomcat(side)`: the low-poly carrier fighter (Tomcat-like: twin tails, the pancake between
//! the nacelles, tandem canopy, swing wings on pivots) the carrier bakes for the aircraft parked on its aft lift. Nose
//! along -z. `wings[0]` is the right wing, `[1]` the left; `rotation.y` sweeps them.

use ngc_core::three::{Euler, ObjId, Vector2, Vector3};
use ngc_geo::extrude::{ExtrudeOptions, extrude_geometry};
use ngc_geo::gamemats::{self, Opts, Rk};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{
    BoxParams, ConeParams, CylinderParams, SphereParams, box_geometry_with, cone_geometry_with, cylinder_geometry_with,
    sphere_geometry_with,
};
use ngc_geo::{BufferGeometry, Material, MaterialKind, Model};
use std::f64::consts::PI;

/// ships.js `TEAM`.
pub fn team_hex(side: u8) -> u32 {
    match side {
        1 => 0x33bbff,
        2 => 0xff3322,
        _ => 0xc8c8bc,
    }
}

/// ships.js `M(c, o)`: `wrapFactory(Phong..., 'hull')`.
pub fn ships_m(c: u32, o: &Opts) -> Material {
    gamemats::pbr(|| unreachable!("RenderKit surface is on"), Some(c), o, "hull", None)
}

/// What `buildTomcat` returns.
pub struct EscortTomcat {
    pub model: Model,
    /// `wings`: the pivots (right, left).
    pub wings: [ObjId; 2],
    pub nozzles: [Vector3; 2],
    pub tips: [Vector3; 2],
}

/// `buildTomcat(side = 1)`.
pub fn build_tomcat(side: u8) -> EscortTomcat {
    let mut md = Model::new();
    let g = md.root;
    let mut grey = ships_m(0xa7acaf, &Opts { shininess: Some(35.0), ..Opts::default() });
    grey.key = "grey".into();
    let mut dark = ships_m(0x34383c, &Opts::default());
    dark.key = "dark".into();
    let mut glass = ships_m(
        0x203848,
        &Opts { emissive: Some(0x0a1822), shininess: Some(90.0), rk: Rk::Role("lamp"), ..Opts::default() },
    );
    glass.key = "glass".into();
    let mut team = ships_m(
        team_hex(side),
        &Opts { emissive: Some(if side == 1 { 0x0a2a44 } else { 0x440a06 }), ..Opts::default() },
    );
    team.key = "team".into();
    for mm in [grey, dark, glass, team] {
        md.add_material(mm);
    }
    const S: f64 = 0.62;
    let add = |md: &mut Model, geo: BufferGeometry, key: &str, x: f64, y: f64, z: f64| -> ObjId {
        let o = md.add_mesh(g, "", geo, key);
        md.graph[o].position = Vector3::new(x * S, y * S, z * S);
        o
    };
    let cyl = |rt: f64, rb: f64, h: f64, seg: f64| {
        cylinder_geometry_with(CylinderParams {
            radius_top: rt,
            radius_bottom: rb,
            height: h,
            radial_segments: seg,
            ..Default::default()
        })
    };
    let cone = |r: f64, h: f64, seg: f64| {
        cone_geometry_with(ConeParams { radius: r, height: h, radial_segments: seg, ..Default::default() })
    };
    let bx =
        |w: f64, h: f64, d: f64| box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() });
    let rx = |mut geo: BufferGeometry, a: f64| {
        geo.rotate_x(a);
        geo
    };
    add(&mut md, rx(cyl(0.55 * S, 0.75 * S, 7.0 * S, 10.0), PI / 2.0), "grey", 0.0, 0.15, -5.2); // forward fuselage
    add(&mut md, rx(cone(0.55 * S, 2.6 * S, 10.0), -PI / 2.0), "grey", 0.0, 0.15, -10.0); // nose
    add(&mut md, rx(cone(0.2 * S, 0.7 * S, 8.0), -PI / 2.0), "dark", 0.0, 0.15, -11.4); // pitot / radome tip
    let can_geo = sphere_geometry_with(SphereParams {
        radius: 0.62 * S,
        width_segments: 10.0,
        height_segments: 6.0,
        phi_start: 0.0,
        phi_length: PI * 2.0,
        theta_start: 0.0,
        theta_length: PI / 2.0,
    });
    let can = add(&mut md, can_geo, "glass", 0.0, 0.55, -6.2);
    md.graph[can].scale = Vector3::new(0.85, 0.9, 3.2); // tandem canopy
    add(&mut md, bx(3.4 * S, 0.65 * S, 8.5 * S), "grey", 0.0, 0.0, 0.6); // the 'pancake'
    for x in [-1.45f64, 1.45] {
        add(&mut md, rx(cyl(0.72 * S, 0.68 * S, 9.0 * S, 10.0), PI / 2.0), "grey", x, -0.2, 1.4); // nacelles
        add(&mut md, bx(1.05 * S, 1.35 * S, 2.2 * S), "grey", x, -0.15, -3.8); // boxy intakes
        add(&mut md, bx(0.8 * S, 1.0 * S, 0.1 * S), "dark", x, -0.15, -4.92);
        add(&mut md, rx(cyl(0.62 * S, 0.5 * S, 1.0 * S, 10.0), PI / 2.0), "dark", x, -0.2, 6.2); // nozzles
        let sx = ngc_core::jsmath::sign(x);
        let fin = add(&mut md, bx(0.14 * S, 3.0 * S, 2.4 * S), "grey", x, 1.6, 4.4);
        let fz = -sx * 0.17;
        md.graph[fin].set_rotation(Euler::xyz(0.35, 0.0, fz)); // twin canted tails
        let flash = add(&mut md, bx(0.16 * S, 1.1 * S, 1.5 * S), "team", x + sx * 0.08, 2.3, 4.7);
        md.graph[flash].set_rotation(Euler::xyz(0.35, 0.0, fz));
    }
    // gloves (fixed) and the tailerons
    let tri = |md: &mut Model, pts: &[[f64; 2]], key: &str, y: f64| {
        let v: Vec<Vector2> = pts.iter().map(|[a, b]| Vector2::new(a * S, b * S)).collect();
        let sh = Shape::from_points(&v);
        let mut geo =
            extrude_geometry(&[&sh], &ExtrudeOptions { depth: 0.12 * S, bevel_enabled: false, ..Default::default() });
        geo.rotate_x(PI / 2.0);
        let o = md.add_mesh(g, "", geo, key);
        md.graph[o].position.y = y * S;
        o
    };
    tri(&mut md, &[[1.6, -4.5], [3.0, -0.4], [3.0, 1.2], [1.6, 1.2]], "grey", 0.1);
    tri(&mut md, &[[-1.6, -4.5], [-1.6, 1.2], [-3.0, 1.2], [-3.0, -0.4]], "grey", 0.1);
    tri(&mut md, &[[1.9, 4.2], [4.6, 6.4], [4.6, 7.0], [1.9, 6.6]], "grey", 0.0);
    tri(&mut md, &[[-1.9, 4.2], [-1.9, 6.6], [-4.6, 7.0], [-4.6, 6.4]], "grey", 0.0);
    // swing wings
    let mut wings = Vec::new();
    for sd in [1.0f64, -1.0] {
        let piv = md.add_group(g, "");
        md.graph[piv].position = Vector3::new(2.7 * sd * S, 0.12 * S, -0.1 * S);
        let mut pts: Vec<Vector2> = [[0.0, -0.9], [6.4, 0.1], [6.4, 0.95], [0.0, 1.4]]
            .iter()
            .map(|[a, b]| Vector2::new(a * sd * S, b * S))
            .collect();
        if sd < 0.0 {
            pts.reverse();
        }
        let mut geo = extrude_geometry(
            &[&Shape::from_points(&pts)],
            &ExtrudeOptions { depth: 0.1 * S, bevel_enabled: false, ..Default::default() },
        );
        geo.rotate_x(PI / 2.0);
        md.add_mesh(piv, "", geo, "grey");
        wings.push(piv);
        let tip = md.add_material(Material {
            kind: MaterialKind::Basic,
            color: ngc_core::three::Color::from_hex(if sd > 0.0 { 0x30ff40 } else { 0xff3030 } as f64),
            ..Material::default()
        });
        let tl = md.add_mesh(piv, "", bx(0.2 * S, 0.12 * S, 0.3 * S), &tip);
        md.graph[tl].position = Vector3::new(6.3 * sd * S, 0.0, 0.5 * S);
    }
    EscortTomcat {
        model: md,
        wings: [wings[0], wings[1]],
        nozzles: [Vector3::new(-1.45 * S, -0.2 * S, 6.9 * S), Vector3::new(1.45 * S, -0.2 * S, 6.9 * S)],
        tips: [Vector3::new(6.3 * S, 0.0, 0.4 * S), Vector3::new(-6.3 * S, 0.0, 0.4 * S)],
    }
}

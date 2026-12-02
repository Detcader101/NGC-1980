//! The UH-1H's native refit (models-audit-air goal 3; a native departure, not a port): the scale fixes the audit found
//! against TM 55-1520-210-10 (1988), applied to the exact port's model. `build_huey_hifi` stays bit-identical to the
//! JS; `build_huey_hifi_native` is it plus [`refit_huey`].
//!
//! - **The cargo doorway** to fig. 6-8: 74 in wide (the port: 1.96 m), 49 in from the floor to the header (the port:
//!   1.37 m). The skin's opening is cut by its texture's alpha (the port's holeSDF), so the refit closes the excess with
//!   skin and lining strips over the header and the two jambs, and moves what frames the opening onto the new edges:
//!   the door frame seals, the sliding doors (closed frame), their upper track and rollers.
//! - **The cabin ceiling** at 1.36 m over the floor (fig. 6-8: 49 in door + 3 in = 52 in = 1.321 m; 1.5 in more so that
//!   the seated Marine figure, 1.348 m from his boots to his helmet, clears it): the port's cabin is open to the doghouse deck,
//!   1.45 m over the floor.
//! - **The skids** to fig. 2-2's 8 ft 6.6 in over the tubes (the port: 2.707 m): tubes and cross-tube ends 0.05 m in.
//!
//! The far levels (mid, far) keep the port's doorway (0.04 m a side and 0.125 m at the header, below a pixel past
//! their switch distance); the skids are moved in every level.

use crate::hueycabin::CABIN;
use crate::hueygeo::{self as h, GridOpts, steps};
use crate::hueyhifi::{DOORWAY_HY, DOORWAY_HZ, DOORWAY_Y, DOORWAY_Z, HueyHiFi, build_huey_hifi, huey_skin_surface};
use crate::hueymodel::Huey;
use ngc_core::three::math_utils::smoothstep;
use ngc_core::three::{Matrix4, ObjId, Vector3};
use ngc_geo::{BufferAttribute, BufferGeometry, Model, Side};

const IN: f64 = 0.0254;
/// the doorway's half width (fig. 6-8: 74 in)
pub const DOOR_HZ: f64 = 74.0 * IN / 2.0;
/// the door header's height (fig. 6-8: 49 in over the floor)
pub const HEADER_Y: f64 = CABIN.floor + 49.0 * IN;
/// the cabin ceiling (1.36 m = 53.5 in over the floor: 52 in real + 1.5 in so that the seated Marine figure
/// (1.348 m boots to helmet) clears it by 12 mm)
pub const CEILING_Y: f64 = CABIN.floor + 1.36;
/// the skids' and cross-tube ends' move inboard (fig. 2-2: 8 ft 6.6 in over the tubes, the port 2.707 m)
pub const SKID_IN: f64 = (2.707 - (8.0 * 12.0 + 6.6) * IN) / 2.0;
/// the port's opening (holeSDF: the DOORWAY box and its 0.04 m corners)
const OLD_TOP: f64 = DOORWAY_Y + DOORWAY_HY + 0.04;
const OLD_BOTTOM: f64 = DOORWAY_Y - DOORWAY_HY - 0.04;
const OLD_HZ: f64 = DOORWAY_HZ + 0.04;
/// the ceiling's extent: from behind the pilots' heads to the aft cabin bulkhead
const CEIL_Z0: f64 = -1.30;

/// `buildHueyHiFi` plus the native refit.
pub fn build_huey_hifi_native(huey: &Huey) -> HueyHiFi {
    let mut hf = build_huey_hifi(huey);
    refit_huey(&mut hf);
    hf
}

/// The doorway's map of a point near the side skin: the header comes down by HEADER drop, the jambs in to DOOR_HZ,
/// blended out over 0.12 m beyond the old opening so that the frames, track and rollers follow and nothing tears.
fn doorway_warp(p: Vector3) -> Vector3 {
    let drop = (DOORWAY_Y + DOORWAY_HY) - HEADER_Y;
    let dz = p.z - DOORWAY_Z;
    // along the cabin: the doorway's span scaled about its centre, faded out past its ends
    let fade_z = 1.0 - smoothstep(dz.abs(), OLD_HZ, OLD_HZ + 0.12);
    let z = DOORWAY_Z + dz * (1.0 - (1.0 - DOOR_HZ / DOORWAY_HZ) * fade_z);
    // up and down: the upper half of the opening comes down by `drop`, faded in over the middle and out over the track
    let s_y = smoothstep(p.y, -0.2, 0.25) * (1.0 - smoothstep(p.y, 0.47, 0.55));
    Vector3::new(p.x, p.y - drop * s_y * fade_z, z)
}

/// Move a mesh's vertices through `f` (in the frame `frame`: the model frame of the closed door / the root), only
/// those `region` selects there; the normals are left (the moves are small shears).
fn warp_mesh(
    model: &mut Model,
    id: ObjId,
    frame: &Matrix4,
    region: &dyn Fn(Vector3) -> bool,
    f: &dyn Fn(Vector3) -> Vector3,
) {
    let inv = frame.invert();
    let part = model.scene.meshes.get_mut(&id).unwrap();
    let pos = part.geometry.attribute_mut("position").unwrap();
    for i in 0..pos.count() {
        let p = pos.vec3(i).apply_matrix4(frame);
        if region(p) {
            pos.set_vec3(i, f(p).apply_matrix4(&inv));
        }
    }
    part.geometry.bounding_box = None;
    part.geometry.bounding_sphere = None;
}

/// The model-frame matrix of a mesh with every door group at its closed place (position 0).
fn closed_frame(model: &Model, id: ObjId, doors: &[ObjId]) -> Matrix4 {
    let mut chain = vec![];
    let mut at = Some(id);
    while let Some(i) = at {
        chain.push(i);
        at = model.graph[i].parent();
    }
    let mut m = Matrix4::IDENTITY;
    for &i in chain.iter().rev().skip(1) {
        let o = &model.graph[i];
        let mut local = o.matrix;
        if doors.contains(&i) {
            local = Matrix4::compose(Vector3::ZERO, o.quaternion(), o.scale);
        }
        m = m.multiply(&local);
    }
    m
}

fn is_under(model: &Model, mut id: ObjId, anc: ObjId) -> bool {
    loop {
        if id == anc {
            return true;
        }
        match model.graph[id].parent() {
            Some(p) => id = p,
            None => return false,
        }
    }
}

/// A strip of the body surface over [z0, z1] x [y_top, y_bottom] on one side (`sd` +1 right / -1 left), at `off`
/// from the skin, its uvs read `uv_dz` metres along from where it sits (on solid skin).
fn strip(z0: f64, z1: f64, y_top: f64, y_bottom: f64, sd: f64, off: f64, uv: bool) -> BufferGeometry {
    let s = huey_skin_surface();
    let as_ = h::arc_space(&s);
    let zs = steps(z0, z1, ((z1 - z0) / 0.08).ceil().max(2.0) as usize, &[]);
    let ph = steps(s.y_to_phi(DOORWAY_Z, y_top, 1.0), s.y_to_phi(DOORWAY_Z, y_bottom, 1.0), 10, &[]);
    // the painted skin aft of the doorway: same paint, no opening in its alpha
    let uv_of = |z: f64, p: f64| as_.uv(z + 2.0 * OLD_HZ + 0.3, p);
    let g =
        h::grid_geo(&s, &zs, &ph, &GridOpts { off, uv: if uv { Some(&uv_of) } else { None }, ..Default::default() });
    if sd < 0.0 { h::mirror_x(&g) } else { g }
}

/// The refit, applied to a built port.
pub fn refit_huey(hf: &mut HueyHiFi) {
    let lod0 = hf.parts.lod[0];
    let doors = hf.parts.doors.clone();
    let model = &mut hf.model;
    model.update_matrix_world();

    // ---- the skids, every level: tubes and cross-tube ends inboard, faded over the arch
    let below = |p: Vector3| p.y < -1.42 && p.x.abs() > 0.55;
    let skid = |p: Vector3| {
        let k = smoothstep(p.x.abs(), 0.6, 1.2);
        Vector3::new(p.x - p.x.signum() * SKID_IN * k, p.y, p.z)
    };
    let ids: Vec<ObjId> = model.scene.meshes.keys().copied().collect();
    for &id in &ids {
        if model.skins.iter().any(|s| s.mesh == id) {
            continue;
        }
        let frame = closed_frame(model, id, &doors);
        warp_mesh(model, id, &frame, &below, &skid);
    }

    // ---- the doorway, the near level: frames, track, rollers and the closed doors onto the new opening (the skin and
    // its lining keep their surface: they are covered below)
    let near_side =
        |p: Vector3| p.x.abs() > 1.0 && (p.z - DOORWAY_Z).abs() < OLD_HZ + 0.12 && p.y > OLD_BOTTOM - 0.1 && p.y < 0.55;
    for &id in &ids {
        let name = model.graph[id].name.clone();
        if !is_under(model, id, lod0) || matches!(name.as_str(), "fuselage" | "cabinLining" | "noseSkin" | "noseLining")
        {
            continue;
        }
        let frame = closed_frame(model, id, &doors);
        warp_mesh(model, id, &frame, &near_side, &doorway_warp);
    }
    // the upper track runs on aft of the doorway, where the doors slide: all of it comes down with the header
    let drop = (DOORWAY_Y + DOORWAY_HY) - HEADER_Y;
    let track =
        |p: Vector3| p.x.abs() > 1.15 && p.x.abs() < 1.30 && p.y > 0.33 && p.y < 0.47 && p.z > DOORWAY_Z + OLD_HZ;
    for &id in &ids {
        if !is_under(model, id, lod0) || doors.iter().any(|d| is_under(model, id, *d)) {
            continue;
        }
        let frame = closed_frame(model, id, &doors);
        warp_mesh(model, id, &frame, &track, &|p| Vector3::new(p.x, p.y - drop, p.z));
    }

    // ---- skin and lining over what the new edges close: the header band and the two jambs, both sides
    let skin_key = model.mesh_materials(find(model, "fuselage")).first().unwrap().to_string();
    let lining_key = model.mesh_materials(find(model, "cabinLining")).first().unwrap().to_string();
    let mut skin = model.material(&skin_key).unwrap().clone();
    skin.key = format!("{skin_key}+refit");
    skin.alpha_test = 0.0;
    let skin_key = model.add_material(skin);
    let mut ceil = model.material(&lining_key).unwrap().clone();
    ceil.key = format!("{lining_key}+ceiling");
    ceil.side = Side::Double;
    let ceil_key = model.add_material(ceil);
    let (z0, z1) = (DOORWAY_Z - OLD_HZ - 0.01, DOORWAY_Z + OLD_HZ + 0.01);
    let bands = [
        (z0, z1, OLD_TOP + 0.01, HEADER_Y),
        (z0, DOORWAY_Z - DOOR_HZ, HEADER_Y + 0.01, OLD_BOTTOM - 0.01),
        (DOORWAY_Z + DOOR_HZ, z1, HEADER_Y + 0.01, OLD_BOTTOM - 0.01),
    ];
    let mut outer = vec![];
    let mut inner = vec![];
    for sd in [-1.0, 1.0] {
        for &(a, b, top, bottom) in &bands {
            outer.push(strip(a, b, top, bottom, sd, 0.002, true));
            inner.push(strip(a, b, top, bottom, sd, -0.04, false));
        }
    }
    model.add_mesh(lod0, "doorwayRefitSkin", h::merge(outer), &skin_key);
    model.add_mesh(lod0, "doorwayRefitLining", h::merge(inner), &lining_key);

    // ---- the cabin ceiling: a panel between the lining walls, behind the pilots' heads to the aft bulkhead
    let s = huey_skin_surface();
    let zs = steps(CEIL_Z0, CABIN.aft, 24, &[]);
    let mut pos = vec![];
    let mut nor = vec![];
    let mut idx: Vec<u32> = vec![];
    for (i, &z) in zs.iter().enumerate() {
        let hw = s.at(z, s.y_to_phi(z, CEILING_Y, 1.0)).x.abs() - 0.045;
        for x in [-hw, hw] {
            pos.extend_from_slice(&[x as f32, CEILING_Y as f32, z as f32]);
            nor.extend_from_slice(&[0.0, -1.0, 0.0]);
        }
        if i > 0 {
            let k = (2 * i) as u32;
            idx.extend_from_slice(&[k - 2, k, k - 1, k - 1, k, k + 1]);
        }
    }
    let mut g = BufferGeometry::new();
    g.set_attribute("position", BufferAttribute::from_f32(pos, 3));
    g.set_attribute("normal", BufferAttribute::from_f32(nor, 3));
    g.set_index(idx);
    model.add_mesh(lod0, "cabinCeiling", g, &ceil_key);
    model.update_matrix_world();
}

fn find(model: &Model, name: &str) -> ObjId {
    let mut ids: Vec<ObjId> = model.scene.meshes.keys().copied().filter(|id| model.graph[*id].name == name).collect();
    ids.sort();
    ids[0]
}

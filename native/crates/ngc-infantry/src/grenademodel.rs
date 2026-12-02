//! grenademodel.js: source merged M67/M18 geometry and material, shared by people and world grenades.
use crate::meshkit::{Kit, PaintMode};
use ngc_geo::{BufferGeometry, Material, MaterialKind, Model, primitives::torus_geometry};
fn fuze(k: &mut Kit, y0: f64, r: f64, o: [f64; 3], low: bool) {
    let p = |x, y, z| [o[0] + x, o[1] + y, o[2] + z];
    let steel = 0x8a8a82;
    k.cyl(0.009, 0.011, 0.022, steel, p(0.0, y0 + 0.011, 0.0), "y", if low { 6 } else { 8 }, None, false);
    k.box_(0.013, 0.004, 0.024, steel, p(0.0, y0 + 0.022, 0.008), [0.0; 3], 1);
    k.box_(0.013, 0.07, 0.004, steel, p(0.0, y0 - 0.012, r + 0.004), [0.12, 0.0, 0.0], 1);
    if low {
        return;
    }
    k.add(
        torus_geometry(0.012, 0.0018, 4.0, 12.0, std::f64::consts::TAU),
        steel,
        p(-0.018, y0 + 0.014, 0.0),
        [0.0, std::f64::consts::PI / 2.0, 0.0].into(),
        None,
        PaintMode::World,
    );
    k.cyl(0.0012, 0.0012, 0.02, steel, p(-0.008, y0 + 0.014, 0.0), "x", 4, None, false);
}
pub fn m67_into(k: &mut Kit, o: [f64; 3], low: bool) {
    k.sphere(
        0.032,
        0x4d5636,
        o,
        if low { 7 } else { 10 },
        Some([1.0, 1.08, 1.0]),
        [0.0; 3],
        [0.0, std::f64::consts::TAU],
        [0.0, std::f64::consts::PI],
    );
    k.cyl(0.0322, 0.0322, 0.005, 0xc8b45a, [o[0], o[1] + 0.012, o[2]], "y", if low { 8 } else { 12 }, None, true);
    fuze(k, 0.03, 0.032, o, low);
}
pub fn m67_geometry() -> BufferGeometry {
    let mut k = Kit::default();
    m67_into(&mut k, [0.0; 3], false);
    k.geometry()
}
pub fn m18_geometry(top: u32) -> BufferGeometry {
    let mut k = Kit::default();
    k.cyl(0.03, 0.03, 0.115, 0x5c6448, [0.0; 3], "y", 12, None, false);
    k.cyl(0.0303, 0.0303, 0.018, top, [0.0, 0.045, 0.0], "y", 12, None, false);
    for y in [-0.058, 0.058] {
        k.cyl(0.0305, 0.0305, 0.004, 0x4a5038, [0.0, y, 0.0], "y", 12, None, false);
    }
    fuze(&mut k, 0.0575, 0.03, [0.0; 3], false);
    k.geometry()
}
pub fn grenade_material() -> Material {
    Material { kind: MaterialKind::Lambert, vertex_colors: true, flat_shading: true, ..Default::default() }
}
fn build(g: BufferGeometry) -> Model {
    let mut m = Model::new();
    let key = m.add_material(grenade_material());
    m.scene
        .meshes
        .insert(m.root, ngc_geo::merge::MeshPart { geometry: g, material: key, render_order: 0.0, eligible: true });
    m
}
pub fn build_m67() -> Model {
    build(m67_geometry())
}
pub fn build_m18(top: u32) -> Model {
    build(m18_geometry(top))
}

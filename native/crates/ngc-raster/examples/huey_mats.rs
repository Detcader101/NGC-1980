//! Lists the UH-1H cockpit's materials with the triangles that use each (a debugging aid for the program's
//! material mapping).
use ngc_models_air::hueycockpit::build_huey_cockpit;
use std::collections::BTreeMap;

fn main() {
    let ck = build_huey_cockpit();
    let m = &ck.model;
    let mut tris: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for o in m.graph.subtree(m.root) {
        let Some(part) = m.scene.meshes.get(&o) else { continue };
        let n = part.geometry.index_u32().map_or(part.geometry.position().count(), |i| i.len()) / 3;
        for k in m.mesh_materials(o) {
            let e = tris.entry(k.to_string()).or_default();
            e.0 += 1;
            e.1 += n;
        }
    }
    for d in &m.materials {
        let (meshes, t) = tris.get(&d.key).copied().unwrap_or_default();
        println!(
            "{:28} {:?} col {:.2} {:.2} {:.2} em {:.2} {:.2} {:.2} x{:.2} map {:?} emap {:?} a_test {} transp {} op {} side {:?}  [{meshes} meshes, {t} tris]",
            d.key,
            d.kind,
            d.color.r,
            d.color.g,
            d.color.b,
            d.emissive.r,
            d.emissive.g,
            d.emissive.b,
            d.emissive_intensity,
            d.map,
            d.emissive_map,
            d.alpha_test,
            d.transparent,
            d.opacity,
            d.side
        );
    }
}

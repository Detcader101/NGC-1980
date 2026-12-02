//! figinst.js: rest-pose crowds and the vertex weights for the renderer's named limb patch.
use crate::{
    figgeo::FIG_BONES,
    humanfig::{self, HumanFigures},
};
use ngc_geo::{BufferAttribute, BufferGeometry};
pub const SHOULDER: [f64; 3] = [0.19, 1.43, 0.0];
pub const HIP: [f64; 3] = [0.095, 0.92, 0.0];
/// Source restPerson('deck', {lod}); aLimb sums round at every Float32Array += write.
pub fn rest_deck_person(figures: &mut HumanFigures, lod: &str) -> BufferGeometry {
    let key = format!("restPerson|deck|{lod}");
    if let Some(g) = figures.geometries.get(&key) {
        return g.clone();
    }
    let g0 = figures.deck_person_geometry(lod, 0, "open");
    let si = g0.attribute("skinIndex").unwrap();
    let sw = g0.attribute("skinWeight").unwrap();
    let limbs = [
        ["upperArmL", "forearmL", "handL"],
        ["upperArmR", "forearmR", "handR"],
        ["thighL", "shinL", "footL"],
        ["thighR", "shinR", "footR"],
    ]
    .map(|limb| limb.map(|name| FIG_BONES.iter().position(|b| *b == name).unwrap()));
    let mut limb = vec![0.0f32; si.count() * 4];
    for i in 0..si.count() {
        for k in 0..4 {
            let bone = si.get_component(i, k) as usize;
            let w = sw.get_component(i, k);
            for l in 0..4 {
                if limbs[l].contains(&bone) {
                    limb[i * 4 + l] = (limb[i * 4 + l] as f64 + w) as f32;
                }
            }
        }
    }
    let mut g = humanfig::baked_person(&g0, &[], None);
    g.set_attribute("aLimb", BufferAttribute::new(ngc_geo::Array::F32(limb), 4, false));
    figures.geometries.insert(key, g.clone());
    g
}

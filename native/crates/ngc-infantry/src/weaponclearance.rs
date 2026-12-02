//! Preserve the source stock/vest clearance, including its update of the weapon subtree.
use crate::soldiermodel::Skeleton;
pub fn clear_rifle(sk: &mut Skeleton, prone: f64, ads: f64) {
    let group = sk.weapon_model.as_ref().unwrap().group;
    let g = &mut sk.model.graph;
    g[group].position.x += 0.25 * prone;
    g[group].position.y += 0.04 * prone + 0.12 * ads;
    g[group].position.z -= 0.08 * (1.0 - prone);
    g.update_matrix_world(group, true);
}

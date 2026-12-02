//! Look step 17: occlusion baked into a model when it is loaded.
//!
//! **Why.** A unit's shaded side is lit by the sky and by the ground (look step 15), and both are wide, even lights:
//! a wheel arch, the hollow under a tank's sponson, the gap between a helicopter's skid tube and its belly, the
//! inside of an open cabin came out as bright as the open panel beside them, and the whole shaded side read as one
//! flat tone. The screen-space occlusion finds creases a few pixels wide and nothing the size of a wheel arch.
//! Commercial engines bake this into the model (the idea is taken from the vertex inputs of Modern Warfare 2019's
//! shaders, which carry a self-visibility term; nothing of theirs is used). The JS game has no such thing: a
//! departure for the look.
//!
//! **What it does.** Once a model, before its meshes are made: every drawn, opaque triangle of the model's nearest
//! level of detail goes into a tree of boxes; from every vertex of every part that wears a unit's detailed material,
//! [`RAYS`] rays leave over the hemisphere of its normal (more of them near the normal, as light falls), and the
//! share that meets the model within [`REACH`] metres is its occlusion. The value rides in the w of the mesh's
//! tangent (nothing here has a normal map; the engine passes w through its vertex stage untouched but for the sign
//! of a mirrored part), and `unit.wgsl` takes it off the sky's and the ground's light, not the sun's.
//!
//! **What it leaves alone.** Parts with a far level's range and hidden objects neither cast nor receive; glass does
//! not occlude; a cockpit's interior parts (look.rs `INTERIOR`) reach only [`REACH_INSIDE`]: a cabin is enclosed by
//! its own nature, and a full bake would paint it black. The pose is the one the model is loaded in: a rotor blade
//! or a turret occludes from where it stood, which for parts that thin or that central does not show. Instanced
//! meshes, the people and the built world are not baked.

use crate::look;
use crate::model::{drawn, is_mesh, local, lod_range};
use bevy::math::{Mat4, Vec3A};
use bevy::platform::collections::HashMap;
use ngc_core::three::ObjId;
use ngc_geo::Model;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// Rays a vertex.
const RAYS: usize = 20;
/// How far away a surface still occludes (m).
const REACH: f32 = 2.2;
/// The same for a cockpit's interior parts.
const REACH_INSIDE: f32 = 0.35;
/// A ray starts this far off its surface (m).
const BIAS: f32 = 0.012;

/// What the bakes of a run have cost, for the report: vertices, milliseconds.
static VERTICES: AtomicU64 = AtomicU64::new(0);
static MICROS: AtomicU64 = AtomicU64::new(0);

/// For the report beside a picture.
pub fn summary() -> String {
    format!(
        "bake: occlusion for {} vertices in {:.0} ms at load\n",
        VERTICES.load(Ordering::Relaxed),
        MICROS.load(Ordering::Relaxed) as f64 / 1e3
    )
}

/// A box of the tree: a leaf holds `n` triangles from `a`; an inner box has its two children at `a` and `a + 1`.
struct Node {
    min: Vec3A,
    max: Vec3A,
    a: u32,
    n: u32,
}

struct Tree {
    nodes: Vec<Node>,
    tris: Vec<[Vec3A; 3]>,
}

fn centre(t: &[Vec3A; 3]) -> Vec3A {
    (t[0] + t[1] + t[2]) / 3.0
}

impl Tree {
    fn new(mut tris: Vec<[Vec3A; 3]>) -> Tree {
        let mut nodes = vec![Node { min: Vec3A::ZERO, max: Vec3A::ZERO, a: 0, n: 0 }];
        let n = tris.len();
        Self::build(&mut nodes, &mut tris, 0, 0, n);
        Tree { nodes, tris }
    }

    /// Splits `tris[start..end]` at the median of the longest side of their centres' box, down to four a leaf.
    fn build(nodes: &mut Vec<Node>, tris: &mut [[Vec3A; 3]], node: usize, start: usize, end: usize) {
        let (mut min, mut max) = (Vec3A::splat(f32::INFINITY), Vec3A::splat(f32::NEG_INFINITY));
        let (mut cmin, mut cmax) = (min, max);
        for t in &tris[start..end] {
            for p in t {
                min = min.min(*p);
                max = max.max(*p);
            }
            let c = centre(t);
            cmin = cmin.min(c);
            cmax = cmax.max(c);
        }
        nodes[node].min = min;
        nodes[node].max = max;
        let n = end - start;
        if n <= 4 {
            nodes[node].a = start as u32;
            nodes[node].n = n as u32;
            return;
        }
        let e = cmax - cmin;
        let axis = if e.x >= e.y && e.x >= e.z {
            0
        } else if e.y >= e.z {
            1
        } else {
            2
        };
        tris[start..end].select_nth_unstable_by(n / 2, |p, q| centre(p)[axis].total_cmp(&centre(q)[axis]));
        let mid = start + n / 2;
        let left = nodes.len();
        nodes.push(Node { min: Vec3A::ZERO, max: Vec3A::ZERO, a: 0, n: 0 });
        nodes.push(Node { min: Vec3A::ZERO, max: Vec3A::ZERO, a: 0, n: 0 });
        nodes[node].a = left as u32;
        nodes[node].n = 0;
        Self::build(nodes, tris, left, start, mid);
        Self::build(nodes, tris, left + 1, mid, end);
    }

    /// Whether the ray from `o` along `d` (a unit vector) meets a triangle within `reach`.
    fn occluded(&self, o: Vec3A, d: Vec3A, reach: f32) -> bool {
        let inv = d.recip();
        let mut stack = [0u32; 64];
        let mut sp = 1;
        while sp > 0 {
            sp -= 1;
            let nd = &self.nodes[stack[sp] as usize];
            let t0 = (nd.min - o) * inv;
            let t1 = (nd.max - o) * inv;
            let near = t0.min(t1).max_element().max(0.0);
            let far = t0.max(t1).min_element().min(reach);
            // (written so that a NaN, from a ray lying in a box's face, passes the box on to its triangles)
            if near > far {
                continue;
            }
            if nd.n > 0 {
                let (a, n) = (nd.a as usize, nd.n as usize);
                if self.tris[a..a + n].iter().any(|t| hit(t, o, d, reach)) {
                    return true;
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = nd.a;
                stack[sp + 1] = nd.a + 1;
                sp += 2;
            }
        }
        false
    }
}

/// Ray against triangle, either face (Moeller and Trumbore).
fn hit(t: &[Vec3A; 3], o: Vec3A, d: Vec3A, reach: f32) -> bool {
    let e1 = t[1] - t[0];
    let e2 = t[2] - t[0];
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-10 {
        return false;
    }
    let inv = 1.0 / det;
    let s = o - t[0];
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return false;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return false;
    }
    let dist = e2.dot(q) * inv;
    dist > 1e-4 && dist < reach
}

/// The rays' directions about +z, more of them near it (a cosine's weight): a sunflower's spiral on the disc,
/// lifted onto the hemisphere.
fn directions() -> [Vec3A; RAYS] {
    let mut out = [Vec3A::Z; RAYS];
    for (i, d) in out.iter_mut().enumerate() {
        let u = (i as f32 + 0.5) / RAYS as f32;
        let r = u.sqrt();
        let phi = i as f32 * 2.399_963_2;
        *d = Vec3A::new(r * phi.cos(), r * phi.sin(), (1.0 - u).max(0.0).sqrt());
    }
    out
}

/// The share of a point's hemisphere left open (1 = nothing in the way).
fn open(tree: &Tree, dirs: &[Vec3A; RAYS], p: Vec3A, n: Vec3A, reach: f32) -> f32 {
    // a frame about the normal, turned by an angle of the point's own so that neighbours do not share a pattern
    let t = if n.x.abs() < 0.8 { Vec3A::X } else { Vec3A::Y };
    let b1 = n.cross(t).normalize_or_zero();
    let b2 = n.cross(b1);
    let h = ((p.x * 12.9898 + p.y * 78.233 + p.z * 37.719).sin() * 43_758.547).fract() * std::f32::consts::TAU;
    let (s, c) = h.sin_cos();
    let (u, v) = (b1 * c + b2 * s, b2 * c - b1 * s);
    let o = p + n * BIAS;
    let hits =
        dirs.iter().filter(|d| tree.occluded(o, (u * d.x + v * d.y + n * d.z).normalize_or_zero(), reach)).count();
    1.0 - hits as f32 / RAYS as f32
}

/// The occlusion of every vertex of every part of `model` that wears a unit's detailed material, by object: one
/// value a vertex of the object's geometry, 1 = open. Empty when the step is off or the model has no such part.
pub fn bake(model: &Model) -> HashMap<ObjId, Vec<f32>> {
    let mut out = HashMap::default();
    if look::units().bake <= 0.0 {
        return out;
    }
    let start = Instant::now();
    // which parts receive (cheap: the materials only), before anything is gathered: most models have none
    let receives = |o: ObjId| -> Option<f32> {
        let mut reach: Option<f32> = None;
        for key in model.mesh_materials(o) {
            let Some(desc) = model.material(key) else { continue };
            if !is_mesh(desc)
                || !drawn(desc)
                || crate::crew::owns(desc)
                || lod_range(desc).is_some_and(|r| r.near > 0.0)
            {
                continue;
            }
            if look::detail_of(desc) == look::Detail::Unit {
                let r = if desc.patches.iter().any(|p| p == look::INTERIOR) { REACH_INSIDE } else { REACH };
                reach = Some(reach.map_or(r, |q| q.min(r)));
            }
        }
        reach
    };
    let instanced = |o: ObjId| model.instances.iter().any(|(i, _)| *i == o);
    if !model.scene.meshes.keys().any(|&o| !instanced(o) && receives(o).is_some()) {
        return out;
    }
    // every object's place in the model and whether it is shown (THREE.LOD: the nearest level only)
    let far_levels: Vec<ObjId> =
        model.lods.iter().flat_map(|(_, levels)| levels.iter().skip(1).map(|(o, _)| *o)).collect();
    let mut placed: HashMap<ObjId, (Mat4, bool)> = HashMap::default();
    for o in model.graph.subtree(model.root) {
        let node = &model.graph[o];
        let (pm, pv) = match node.parent() {
            Some(p) if o != model.root => placed.get(&p).copied().unwrap_or((Mat4::IDENTITY, true)),
            _ => (Mat4::IDENTITY, true),
        };
        let t = local(model, o);
        let m = Mat4::from_scale_rotation_translation(t.scale, t.rotation, t.translation);
        placed.insert(o, (pm * m, pv && node.visible && !far_levels.contains(&o)));
    }
    // the occluders: every drawn, opaque triangle of the nearest level
    let mut tris: Vec<[Vec3A; 3]> = Vec::new();
    let mut receivers: Vec<(ObjId, f32)> = Vec::new();
    for (&o, part) in &model.scene.meshes {
        let Some(&(m, true)) = placed.get(&o) else { continue };
        if instanced(o) {
            continue;
        }
        let geo = &part.geometry;
        let pos = geo.position();
        let idx: Vec<u32> = geo.index_u32().unwrap_or_else(|| (0..pos.count() as u32).collect());
        let at = |i: u32| {
            let i = i as usize;
            m.transform_point3a(Vec3A::new(
                pos.get_component(i, 0) as f32,
                pos.get_component(i, 1) as f32,
                pos.get_component(i, 2) as f32,
            ))
        };
        let keys = model.mesh_materials(o);
        for (slot, key) in keys.iter().enumerate() {
            let Some(desc) = model.material(key) else { continue };
            if !is_mesh(desc)
                || !drawn(desc)
                || crate::crew::owns(desc)
                || desc.transparent
                || desc.alpha_test != 0.0
                || lod_range(desc).is_some_and(|r| r.near > 0.0)
            {
                continue;
            }
            let ranges: Vec<(usize, usize)> = if keys.len() > 1 {
                geo.groups.iter().filter(|g| g.material_index == slot).map(|g| (g.start, g.count)).collect()
            } else {
                vec![(0, idx.len())]
            };
            for (s, c) in ranges {
                for t in idx[s.min(idx.len())..(s + c).min(idx.len())].as_chunks::<3>().0 {
                    tris.push([at(t[0]), at(t[1]), at(t[2])]);
                }
            }
        }
        if let Some(reach) = receives(o) {
            receivers.push((o, reach));
        }
    }
    if tris.is_empty() || receivers.is_empty() {
        return out;
    }
    let triangles = tris.len();
    let tree = Tree::new(tris);
    let dirs = directions();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12);
    let mut vertices = 0;
    for (o, reach) in receivers {
        let (m, _) = placed[&o];
        let geo = &model.scene.meshes[&o].geometry;
        let pos = geo.position();
        let n = pos.count();
        let at = |i: usize| {
            Vec3A::new(pos.get_component(i, 0) as f32, pos.get_component(i, 1) as f32, pos.get_component(i, 2) as f32)
        };
        // the normals: the geometry's own, or (a flat-shaded part has none) the mean of the faces at each vertex
        let mut normals: Vec<Vec3A> = match geo.attribute("normal") {
            Some(a) => (0..n)
                .map(|i| {
                    Vec3A::new(a.get_component(i, 0) as f32, a.get_component(i, 1) as f32, a.get_component(i, 2) as f32)
                })
                .collect(),
            None => {
                let mut acc = vec![Vec3A::ZERO; n];
                let idx: Vec<u32> = geo.index_u32().unwrap_or_else(|| (0..n as u32).collect());
                for t in idx.as_chunks::<3>().0 {
                    let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
                    let f = (at(b) - at(a)).cross(at(c) - at(a));
                    acc[a] += f;
                    acc[b] += f;
                    acc[c] += f;
                }
                acc
            }
        };
        let points: Vec<(Vec3A, Vec3A)> = (0..n)
            .map(|i| {
                let nrm = m.transform_vector3a(std::mem::take(&mut normals[i])).normalize_or_zero();
                (m.transform_point3a(at(i)), nrm)
            })
            .collect();
        let mut ao = vec![1.0f32; n];
        let chunk = n.div_ceil(threads).max(256);
        std::thread::scope(|s| {
            for (ps, vs) in points.chunks(chunk).zip(ao.chunks_mut(chunk)) {
                let (tree, dirs) = (&tree, &dirs);
                s.spawn(move || {
                    for ((p, nrm), v) in ps.iter().zip(vs) {
                        if *nrm != Vec3A::ZERO {
                            *v = open(tree, dirs, *p, *nrm, reach);
                        }
                    }
                });
            }
        });
        vertices += n;
        out.insert(o, ao);
    }
    let us = start.elapsed().as_micros() as u64;
    VERTICES.fetch_add(vertices as u64, Ordering::Relaxed);
    MICROS.fetch_add(us, Ordering::Relaxed);
    if us > 20_000 {
        bevy::log::info!(
            "bake: {} parts, {vertices} vertices against {triangles} triangles in {:.0} ms",
            out.len(),
            us as f64 / 1e3
        );
    }
    out
}

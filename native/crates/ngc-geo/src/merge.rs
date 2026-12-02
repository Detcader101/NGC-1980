//! The geometry side of `game/js/renderkit/merge.js` (RenderKit's static merge: a model's non-moving parts become one
//! draw per material): `bakeList` (the merged geometry, part-space positions kept in `rkOP0`, the winding flipped for
//! mirrored parts, the Uint16 / Uint32 index rule), the grouping of `mergeStatic` (rigid frames, the size classes,
//! the key per material / render order / heat / attribute layout / class, `minParts`), the merged nodes added under
//! their frames, the parts frozen, `check` (the transform signature), `MOVER_RX` and the part keys.
//!
//! The scene is an `ngc_core::three::Graph`; what three keeps on a `Mesh` (geometry, material, render order, the
//! eligibility tests on layers / skinning / callbacks that only the renderer can answer) comes in a [`Scene`] side
//! table. Left to the renderer: materials (`mergedMaterial`'s shader views), layer masks, `detail` (lod.js),
//! the per-frame watchdog (`watch`, `watchMerges`) and `undo`, which act on layers and materials every frame.

use crate::attribute::{Array, BufferAttribute};
use crate::geometry::BufferGeometry;
use ngc_core::jsutil::js_num_str;
use ngc_core::three::{Graph, Matrix3, Matrix4, ObjId};
use std::collections::{HashMap, HashSet};

/// A mesh in the scene: what `mergeStatic` reads from a `THREE.Mesh`.
#[derive(Clone, Debug)]
pub struct MeshPart {
    pub geometry: BufferGeometry,
    /// the material's identity (`material.uuid`)
    pub material: String,
    pub render_order: f64,
    /// every renderer-side test of the merge rule passed (not instanced / skinned / a line / points / a sprite, one
    /// material, frustum-culled, default render callbacks, material visible, layer mask 1)
    pub eligible: bool,
}

/// The scene's side table: meshes by node, `userData.noMerge`, `userData.heat`.
#[derive(Clone, Debug, Default)]
pub struct Scene {
    pub meshes: HashMap<ObjId, MeshPart>,
    pub no_merge: HashSet<ObjId>,
    pub heat: HashMap<ObjId, f64>,
}

/// A size class `{ r, far }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SizeClass {
    pub r: f64,
    pub far: f64,
}

/// `SMALL_CLASSES`: parts under 12 cm go by 170 m.
pub const SMALL_CLASSES: [SizeClass; 1] = [SizeClass { r: 0.12, far: 170.0 }];

/// `attrSig(g)`: the attribute layout (rkOP0 left out), sorted by name.
pub fn attr_sig(g: &BufferGeometry) -> String {
    let mut keys: Vec<&str> = g.attributes().map(|(k, _)| k).filter(|k| *k != "rkOP0").collect();
    keys.sort();
    keys.iter()
        .map(|k| {
            let a = g.attribute(k).unwrap();
            format!("{k}:{}:{}", a.item_size, if a.normalized { 1 } else { 0 })
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// One item of `bakeList`: a geometry and its matrix into the frame.
pub struct BakeItem<'a> {
    pub geometry: &'a BufferGeometry,
    pub rel: Matrix4,
}

/// `bakeList(items)`: one indexed geometry in the frame's space (same attribute layout as the first item, positions
/// and normals transformed, everything else copied denormalised into Float32, `rkOP0` = the part-space position).
pub fn bake_list(items: &[BakeItem]) -> BufferGeometry {
    let g0 = items[0].geometry;
    let names: Vec<String> = g0.attributes().map(|(k, _)| k.to_string()).filter(|k| k != "rkOP0").collect();
    struct Span {
        start: usize,
        count: usize,
        v0: usize,
    }
    let (mut nv, mut ni) = (0usize, 0usize);
    let spans: Vec<Span> = items
        .iter()
        .map(|it| {
            let g = it.geometry;
            let total = g.index.as_ref().map_or(g.position().count(), |ix| ix.count()) as f64;
            let start = ngc_core::jsmath::max(0.0, g.draw_range.0);
            let dc = if g.draw_range.1.is_finite() { g.draw_range.1 } else { total };
            let count = ngc_core::jsmath::min(total - start, dc);
            let s = Span { start: start as usize, count: count as usize, v0: nv };
            nv += g.position().count();
            ni += count as usize;
            s
        })
        .collect();
    let mut out: Vec<Vec<f32>> = names.iter().map(|k| vec![0f32; nv * g0.attribute(k).unwrap().item_size]).collect();
    let mut op0 = vec![0f32; nv * 3];
    let wide = nv > 65535;
    let mut index = if wide { Array::U32(vec![0; ni]) } else { Array::U16(vec![0; ni]) };
    let mut w = 0usize;
    for (it, s) in items.iter().zip(&spans) {
        let g = it.geometry;
        let n = g.position().count();
        let rel = it.rel;
        let nm = Matrix3::get_normal_matrix(&rel);
        let flip = rel.determinant() < 0.0;
        for (kn, k) in names.iter().enumerate() {
            let a = g.attribute(k).unwrap_or_else(|| panic!("bakeList: a part has no attribute {k}"));
            let sz = a.item_size;
            let dst = &mut out[kn];
            for i in 0..n {
                if k == "position" {
                    let v = a.vec3(i);
                    let o = (s.v0 + i) * 3;
                    op0[o] = v.x as f32;
                    op0[o + 1] = v.y as f32;
                    op0[o + 2] = v.z as f32;
                    let v = v.apply_matrix4(&rel);
                    dst[o] = v.x as f32;
                    dst[o + 1] = v.y as f32;
                    dst[o + 2] = v.z as f32;
                } else if k == "normal" {
                    let v = a.vec3(i).apply_matrix3(&nm).normalize();
                    let o = (s.v0 + i) * 3;
                    dst[o] = v.x as f32;
                    dst[o + 1] = v.y as f32;
                    dst[o + 2] = v.z as f32;
                } else {
                    for c in 0..sz {
                        dst[(s.v0 + i) * sz + c] = a.get_component(i, c) as f32;
                    }
                }
            }
        }
        if let Some(r) = g.attribute("rkOP0") {
            for i in 0..n {
                for c in 0..3 {
                    op0[(s.v0 + i) * 3 + c] = r.get_component(i, c) as f32;
                }
            }
        }
        let idx = g.index.as_ref();
        let at = |k: usize| idx.map_or(k, |ix| ix.get_x(k) as usize);
        let mut t = 0;
        while t < s.count {
            let (a, b, c) = (at(s.start + t), at(s.start + t + 1), at(s.start + t + 2));
            index.set(w, (s.v0 + a) as f64);
            w += 1;
            if flip {
                index.set(w, (s.v0 + c) as f64);
                index.set(w + 1, (s.v0 + b) as f64);
            } else {
                index.set(w, (s.v0 + b) as f64);
                index.set(w + 1, (s.v0 + c) as f64);
            }
            w += 2;
            t += 3;
        }
    }
    let mut geo = BufferGeometry::new();
    for (k, v) in names.iter().zip(out) {
        let sz = g0.attribute(k).unwrap().item_size;
        geo.set_attribute(k, BufferAttribute::new(Array::F32(v), sz, false));
    }
    geo.set_attribute("rkOP0", BufferAttribute::new(Array::F32(op0), 3, false));
    let index = match index {
        Array::U32(mut v) => {
            v.truncate(w);
            Array::U32(v)
        }
        Array::U16(mut v) => {
            v.truncate(w);
            Array::U16(v)
        }
        _ => unreachable!(),
    };
    geo.set_index_attribute(Some(BufferAttribute::new(index, 1, false)));
    geo.compute_bounding_sphere();
    geo.compute_bounding_box();
    geo.name = "rk-merged".into();
    geo
}

/// `MOVER_RX`: names that move or switch in the game's models (each is its own rigid frame).
const MOVER_WORDS: &[&str] = &[
    "rotor",
    "blade",
    "prop",
    "spin",
    "swash",
    "hub",
    "wheel",
    "tyre",
    "tire",
    "rim\\b",
    "steer",
    "track",
    "link",
    "sprocket",
    "idler",
    "turret",
    "cupola",
    "gun",
    "barrel",
    "mantlet",
    "breech",
    "elev",
    "hatch",
    "door",
    "ramp",
    "lid",
    "cover",
    "canopy",
    "hood",
    "top\\b",
    "gear",
    "strut",
    "oleo",
    "flap",
    "slat",
    "aileron",
    "elevon",
    "rudder",
    "stab",
    "wing",
    "sweep",
    "spoiler",
    "brake",
    "hook",
    "probe",
    "nozzle",
    "burner",
    "flame",
    "exhaust",
    "needle",
    "gauge",
    "dial",
    "ball",
    "stick",
    "pedal",
    "throttle",
    "collective",
    "cyclic",
    "lever",
    "switch",
    "knob",
    "lamp",
    "light",
    "beacon",
    "strobe",
    "nav",
    "glow",
    "screen",
    "mfd",
    "hud",
    "radar",
    "dish",
    "antenna",
    "mast",
    "crane",
    "boom",
    "davit",
    "winch",
    "rope",
    "cable",
    "chute",
    "seat",
    "crew",
    "pilot",
    "driver",
    "gunner",
    "commander",
    "figure",
    "marine",
    "interior",
    "cockpit",
    "cabin",
    "shell",
    "damage",
    "wreck",
    "smoke",
    "fire",
    "anim",
    "pivot",
    "arm\\b",
    "leg",
    "head",
    "eye",
];

/// `MOVER_RX.test(name)` (case-insensitive, ASCII folding as a non-unicode JS regex does; `\b` after `rim`, `top`,
/// `arm`).
pub fn mover_rx(name: &str) -> bool {
    let s: Vec<u8> = name.bytes().map(|b| b.to_ascii_lowercase()).collect();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    MOVER_WORDS.iter().any(|w| {
        let (lit, boundary) = match w.strip_suffix("\\b") {
            Some(l) => (l.as_bytes(), true),
            None => (w.as_bytes(), false),
        };
        s.windows(lit.len())
            .enumerate()
            .any(|(i, win)| win == lit && (!boundary || s.get(i + lit.len()).is_none_or(|&c| !word(c))))
    })
}

/// `keyOf(o, root)`: the child indices from the root, joined by '.'.
pub fn key_of(g: &Graph, o: ObjId, root: ObjId) -> String {
    let mut a = Vec::new();
    let mut p = Some(o);
    while let Some(q) = p {
        if q == root {
            break;
        }
        let parent = g[q].parent();
        a.push(match parent {
            Some(pp) => g[pp].children().iter().position(|&c| c == q).map_or(-1, |k| k as i64),
            None => 0,
        });
        p = parent;
    }
    a.reverse();
    a.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(".")
}

/// One merged draw.
#[derive(Clone, Debug)]
pub struct Merged {
    /// the node added under `frame`
    pub id: ObjId,
    pub frame: ObjId,
    pub name: String,
    pub geometry: BufferGeometry,
    pub material: String,
    pub render_order: f64,
    pub heat: Option<f64>,
    pub cls: Option<SizeClass>,
    pub parts: Vec<ObjId>,
}

/// A merged part's snapshot (for `check`).
#[derive(Clone, Debug)]
pub struct Snap {
    pub p: ObjId,
    pub frame: ObjId,
    pub merged: usize,
    pub rel: Matrix4,
    pub material: String,
    pub chain: Vec<ObjId>,
    /// nodes whose matrix code sets directly (matrixAutoUpdate off at the merge)
    pub mx: Vec<bool>,
    pub sig: Vec<f64>,
    pub frozen: bool,
}

/// `mergeStatic`'s record.
#[derive(Clone, Debug, Default)]
pub struct MergeRec {
    pub merged: Vec<Merged>,
    pub parts: Vec<ObjId>,
    pub snap: Vec<Snap>,
    pub small: usize,
    pub frozen: usize,
    pub draws_before: usize,
    pub draws_after: usize,
    pub name: String,
}

/// `mergeStatic`'s options.
pub struct MergeOpts<'a> {
    pub movers: &'a dyn Fn(&Graph, ObjId) -> bool,
    pub keep: Option<&'a dyn Fn(ObjId) -> bool>,
    pub min_parts: usize,
    pub name: String,
    pub classes: &'a [SizeClass],
    /// `learned.get(name)`: part keys seen moving earlier this session
    pub learned: Option<&'a HashSet<String>>,
}

fn heat_of(g: &Graph, sc: &Scene, o: ObjId) -> Option<f64> {
    let mut p = Some(o);
    while let Some(q) = p {
        if let Some(&h) = sc.heat.get(&q) {
            return Some(h);
        }
        p = g[q].parent();
    }
    None
}

fn js_opt(v: Option<f64>) -> String {
    v.map_or_else(|| "undefined".to_string(), js_num_str)
}

/// `sigOf(s)`: position, quaternion, scale, visibility of the part and every node up to its frame, plus the matrix of
/// the nodes whose matrix is set by code.
pub fn sig_of(g: &Graph, chain: &[ObjId], mx: &[bool]) -> Vec<f64> {
    let mut out = Vec::new();
    for (k, &q) in chain.iter().enumerate() {
        let o = &g[q];
        let qq = o.quaternion();
        out.extend_from_slice(&[
            o.position.x,
            o.position.y,
            o.position.z,
            qq.x,
            qq.y,
            qq.z,
            qq.w,
            o.scale.x,
            o.scale.y,
            o.scale.z,
        ]);
        out.push(if o.visible { 1.0 } else { 0.0 });
        if mx[k] {
            out.extend_from_slice(&o.matrix.elements);
        }
    }
    out
}

/// `mergeStatic(root, { movers, keep, minParts, name, classes })`: merges into `g` (new nodes under the frames, the
/// parts frozen) and returns the record. `sc.meshes[..].geometry` gets its bounding sphere computed where missing,
/// as three's does.
pub fn merge_static(g: &mut Graph, sc: &mut Scene, root: ObjId, o: &MergeOpts) -> MergeRec {
    g.update_matrix_world(root, true);
    // frame -> key -> entry, both in first-seen order
    struct Entry {
        key: String,
        material: String,
        heat: Option<f64>,
        render_order: f64,
        cls: Option<SizeClass>,
        list: Vec<ObjId>,
    }
    let mut groups: Vec<(ObjId, Vec<Entry>)> = Vec::new();
    let seen = |gr: &Graph, x: ObjId| o.learned.is_some_and(|l| l.contains(&key_of(gr, x, root)));
    let mut stack: Vec<(ObjId, ObjId, bool)> = vec![(root, root, false)];
    while let Some((ob, frame0, hidden0)) = stack.pop() {
        if sc.no_merge.contains(&ob) {
            continue;
        }
        let frame = if ob != root && (o.movers)(g, ob) { ob } else { frame0 };
        let hidden = hidden0 || (ob != root && !g[ob].visible);
        let keep = o.keep.is_some_and(|k| k(ob));
        if !hidden && !keep && !seen(g, ob) {
            let mw = g[ob].matrix_world;
            let heat = heat_of(g, sc, ob);
            if let Some(mp) = sc.meshes.get_mut(&ob)
                && mp.eligible
                && mp.geometry.has_attribute("position")
                && !mp.geometry.has_attribute("tangent")
            {
                if mp.geometry.bounding_sphere.is_none() {
                    mp.geometry.compute_bounding_sphere();
                }
                let wr = mp.geometry.bounding_sphere.unwrap().radius * mw.get_max_scale_on_axis();
                let cls = o.classes.iter().position(|c| wr < c.r);
                let k = format!(
                    "{}|{}|{}|{}|{}",
                    mp.material,
                    js_num_str(mp.render_order),
                    js_opt(heat),
                    attr_sig(&mp.geometry),
                    cls.map_or(-1, |c| c as i64)
                );
                let fi = match groups.iter().position(|(f, _)| *f == frame) {
                    Some(i) => i,
                    None => {
                        groups.push((frame, Vec::new()));
                        groups.len() - 1
                    }
                };
                let f = &mut groups[fi].1;
                let ei = match f.iter().position(|e| e.key == k) {
                    Some(i) => i,
                    None => {
                        f.push(Entry {
                            key: k,
                            material: mp.material.clone(),
                            heat,
                            render_order: mp.render_order,
                            cls: cls.map(|c| o.classes[c]),
                            list: Vec::new(),
                        });
                        f.len() - 1
                    }
                };
                f[ei].list.push(ob);
            }
        }
        // children in order: push reversed so the first child is visited first
        for &c in g[ob].children().iter().rev() {
            stack.push((c, frame, hidden));
        }
    }

    let mut rec = MergeRec { name: o.name.clone(), ..Default::default() };
    for (frame, entries) in groups {
        let inv = g[frame].matrix_world.invert();
        let mut i = 0;
        for e in entries {
            rec.draws_before += e.list.len();
            if e.list.len() < o.min_parts {
                rec.draws_after += e.list.len();
                continue;
            }
            let rels: Vec<Matrix4> =
                e.list.iter().map(|&p| Matrix4::multiply_matrices(&inv, &g[p].matrix_world)).collect();
            let geo = {
                let items: Vec<BakeItem> = e
                    .list
                    .iter()
                    .zip(&rels)
                    .map(|(p, rel)| BakeItem { geometry: &sc.meshes[p].geometry, rel: *rel })
                    .collect();
                bake_list(&items)
            };
            let fname = if frame == root {
                String::new()
            } else {
                format!("{}:", if g[frame].name.is_empty() { "frame" } else { &g[frame].name })
            };
            let name = format!("{}:merged:{}{}", o.name, fname, i);
            i += 1;
            let id = g.create();
            g[id].name = name.clone();
            g[id].matrix_auto_update = false;
            g.add(frame, id);
            g.update_matrix_world(id, true);
            if e.cls.is_some() {
                rec.small += 1;
            }
            let mi = rec.merged.len();
            rec.draws_after += 1;
            for (&p, rel) in e.list.iter().zip(&rels) {
                let mut chain = Vec::new();
                let mut q = Some(p);
                while let Some(qq) = q {
                    if qq == frame {
                        break;
                    }
                    chain.push(qq);
                    q = g[qq].parent();
                }
                rec.parts.push(p);
                let mx: Vec<bool> = chain.iter().map(|&q| !g[q].matrix_auto_update).collect();
                let sig = sig_of(g, &chain, &mx);
                let mut frozen = false;
                if g[p].matrix_auto_update {
                    g[p].update_matrix();
                    g[p].matrix_auto_update = false;
                    frozen = true;
                    rec.frozen += 1;
                }
                rec.snap.push(Snap {
                    p,
                    frame,
                    merged: mi,
                    rel: *rel,
                    material: e.material.clone(),
                    chain,
                    mx,
                    sig,
                    frozen,
                });
            }
            rec.merged.push(Merged {
                id,
                frame,
                name,
                geometry: geo,
                material: e.material.clone(),
                render_order: e.render_order,
                heat: e.heat,
                cls: e.cls,
                parts: e.list.clone(),
            });
        }
    }
    rec
}

/// `rec.check()`: the parts that moved against their frame, changed visibility or had their material swapped since the
/// merge, as (path from the root, why).
pub fn check(g: &Graph, sc: &Scene, rec: &MergeRec, root: ObjId) -> Vec<(String, &'static str)> {
    let mut bad = Vec::new();
    for s in &rec.snap {
        let now = sig_of(g, &s.chain, &s.mx);
        let why = if now.len() != s.sig.len() {
            "moved"
        } else if now.iter().zip(&s.sig).any(|(a, b)| (a - b).abs() > 1e-5) {
            "moved / hidden"
        } else if sc.meshes.get(&s.p).is_some_and(|m| m.material != s.material) {
            "material swapped"
        } else {
            ""
        };
        if !why.is_empty() {
            bad.push((path_of(g, sc, s.p, root), why));
        }
    }
    bad
}

/// `pathOf(o)`: names (or the type: Mesh / Group) from below the root down to the part.
fn path_of(g: &Graph, sc: &Scene, o: ObjId, root: ObjId) -> String {
    let mut a = Vec::new();
    let mut p = Some(o);
    while let Some(q) = p {
        if q == root {
            break;
        }
        a.push(if g[q].name.is_empty() {
            if sc.meshes.contains_key(&q) { "Mesh".to_string() } else { "Group".to_string() }
        } else {
            g[q].name.clone()
        });
        p = g[q].parent();
    }
    a.reverse();
    a.join("/")
}

/// The game's merge rule for a unit model (`mergeUnit`'s movers): a handle other code holds, any named non-mesh node,
/// a `MOVER_RX` name.
pub fn unit_mover(g: &Graph, sc: &Scene, refs: &HashSet<ObjId>, n: ObjId) -> bool {
    refs.contains(&n) || (!sc.meshes.contains_key(&n) && !g[n].name.is_empty()) || mover_rx(&g[n].name)
}

/// The world-space radius `mergeStatic` sorts a part into its size class by.
pub fn world_radius(geo: &BufferGeometry, matrix_world: &Matrix4) -> f64 {
    geo.bounding_sphere.map_or(f64::NAN, |s| s.radius) * matrix_world.get_max_scale_on_axis()
}

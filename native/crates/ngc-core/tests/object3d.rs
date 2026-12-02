//! ngc_core::three::Graph against THREE.Object3D (r170): native/golden/core/object3d.json (exporter:
//! tools/golden/core/object3d.mjs). A case is a script of operations on a set of objects; each query adds a row.
//! Scripts marked exact contain no operation with a sine or cosine and must give three's bits.

use ngc_core::three::{Euler, Graph, Matrix4, ObjId, Order, Quaternion, Vector3};
use ngc_golden::{Golden, Tol, Value, compare, f64s};

const ORDERS: [Order; 6] = [Order::XYZ, Order::YXZ, Order::ZXY, Order::ZYX, Order::YZX, Order::XZY];

fn v(a: &[f64], i: usize) -> Vector3 {
    Vector3::from_array(a, i)
}
fn q(a: &[f64], i: usize) -> Quaternion {
    Quaternion::from_array(a, i)
}
fn ids(list: &[ObjId]) -> Vec<f64> {
    list.iter().map(|o| o.0 as f64).collect()
}

/// Applies one operation; `Some(row)` when it is a query.
fn apply(g: &mut Graph, op: &str, a: &[f64]) -> Option<Vec<f64>> {
    let o = ObjId(a[0] as u32);
    let flag = |x: f64| x == 1.0;
    match op {
        "pos" => g[o].position = v(a, 1),
        "scl" => g[o].scale = v(a, 1),
        "quat" => g[o].set_quaternion(q(a, 1)),
        "rot" => g[o].set_rotation(Euler::new(a[1], a[2], a[3], ORDERS[a[4] as usize])),
        "rotc" => {
            let mut e = g[o].rotation();
            match a[1] as usize {
                0 => e.x = a[2],
                1 => e.y = a[2],
                _ => e.z = a[2],
            }
            g[o].set_rotation(e);
        }
        "order" => g.set_rotation_order(o, ORDERS[a[1] as usize]),
        "rx" => g[o].rotate_x(a[1]),
        "ry" => g[o].rotate_y(a[1]),
        "rz" => g[o].rotate_z(a[1]),
        "raxis" => g[o].rotate_on_axis(v(a, 1), a[4]),
        "rwaxis" => g[o].rotate_on_world_axis(v(a, 1), a[4]),
        "tx" => g[o].translate_x(a[1]),
        "ty" => g[o].translate_y(a[1]),
        "tz" => g[o].translate_z(a[1]),
        "taxis" => g[o].translate_on_axis(v(a, 1), a[4]),
        "applyq" => g[o].apply_quaternion(q(a, 1)),
        "srfe" => g[o].set_rotation_from_euler(Euler::new(a[1], a[2], a[3], ORDERS[a[4] as usize])),
        "srfaa" => g[o].set_rotation_from_axis_angle(v(a, 1), a[4]),
        "srfq" => g[o].set_rotation_from_quaternion(q(a, 1)),
        "srfm" => g[o].set_rotation_from_matrix(&Matrix4::from_array(a, 1)),
        "applym" => g[o].apply_matrix4(&Matrix4::from_array(a, 1)),
        "up" => g[o].up = v(a, 1),
        "cam" => g[o].is_camera_or_light = flag(a[1]),
        "flag" => match a[1] as usize {
            0 => g[o].matrix_auto_update = flag(a[2]),
            1 => g[o].matrix_world_auto_update = flag(a[2]),
            _ => g[o].visible = flag(a[2]),
        },
        "add" => g.add(o, ObjId(a[1] as u32)),
        "attach" => g.attach(o, ObjId(a[1] as u32)),
        "remove" => g.remove(o, ObjId(a[1] as u32)),
        "rfp" => g.remove_from_parent(o),
        "clear" => g.clear(o),
        "um" => g[o].update_matrix(),
        "umw" => g.update_matrix_world(o, flag(a[1])),
        "uwm" => g.update_world_matrix(o, flag(a[1]), flag(a[2])),
        "lookat" => g.look_at(o, v(a, 1)),
        "clone" => {
            let first = g.len();
            g.clone_object(o, flag(a[1]));
            return Some(vec![first as f64, (g.len() - first) as f64]);
        }
        // ---- queries
        "gwp" => return Some(g.get_world_position(o).to_array().to_vec()),
        "gwq" => return Some(g.get_world_quaternion(o).to_array().to_vec()),
        "gws" => return Some(g.get_world_scale(o).to_array().to_vec()),
        "gwd" => return Some(g.get_world_direction(o).to_array().to_vec()),
        "l2w" => return Some(g.local_to_world(o, v(a, 1)).to_array().to_vec()),
        "w2l" => return Some(g.world_to_local(o, v(a, 1)).to_array().to_vec()),
        "m" => return Some(g[o].matrix.to_array().to_vec()),
        "mw" => return Some(g[o].matrix_world.to_array().to_vec()),
        "q" => return Some(g[o].quaternion().to_array().to_vec()),
        "e" => {
            let e = g[o].rotation();
            let k = ORDERS.iter().position(|&x| x == e.order).unwrap();
            return Some(vec![e.x, e.y, e.z, k as f64]);
        }
        "p" => return Some(g[o].position.to_array().to_vec()),
        "s" => return Some(g[o].scale.to_array().to_vec()),
        "kids" => return Some(ids(g[o].children())),
        "par" => return Some(vec![g[o].parent().map_or(-1.0, |p| p.0 as f64)]),
        "trav" => return Some(ids(&g.subtree(o))),
        "travv" => {
            let mut out = Vec::new();
            g.traverse_visible(o, &mut |x| out.push(x));
            return Some(ids(&out));
        }
        "anc" => {
            let mut out = Vec::new();
            g.traverse_ancestors(o, &mut |x| out.push(x));
            return Some(ids(&out));
        }
        other => panic!("core/object3d.json: no Rust call for operation {other}"),
    }
    None
}

fn op_parts(op: &Value) -> (&str, Vec<f64>) {
    let a = op.as_array().expect("operation");
    (a[0].as_str().expect("operation name"), a[1..].iter().map(|x| x.as_f64().expect("operation argument")).collect())
}

#[test]
fn transform_tree_matches_three_js() {
    let g = Golden::load("core/object3d.json");
    assert_eq!(g.doc["three"].as_str(), Some("170"), "the port follows three r170");
    let (mut exact_values, mut tol_values, mut tol_identical) = (0, 0, 0);
    let mut failures = Vec::new();
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        let exact = c["input"]["exact"].as_bool().unwrap();
        let mut graph = Graph::new();
        for _ in 0..c["input"]["objects"].as_u64().unwrap() {
            graph.create();
        }
        let want_rows: Vec<Vec<f64>> = c["output"]["rows"].as_array().unwrap().iter().map(f64s).collect();
        let (mut got, mut want, mut row) = (Vec::new(), Vec::new(), 0);
        for (n, op) in c["input"]["ops"].as_array().unwrap().iter().enumerate() {
            let (kind, args) = op_parts(op);
            if let Some(r) = apply(&mut graph, kind, &args) {
                assert!(row < want_rows.len(), "{name}: more query rows than the golden has");
                assert_eq!(r.len(), want_rows[row].len(), "{name}: operation {n} ({kind}) row length");
                got.extend(r);
                want.extend(&want_rows[row]);
                row += 1;
            }
        }
        assert_eq!(row, want_rows.len(), "{name}: query rows");
        let st = compare(name, &got, &want, if exact { Tol::EXACT } else { Tol::DEFAULT });
        if exact {
            exact_values += st.n;
        } else {
            tol_values += st.n;
            tol_identical += st.exact;
        }
        if st.bad > 0 {
            failures.push(st.summary());
        }
    }
    println!(
        "Object3D r170: exact scripts {exact_values} values, all bit-identical unless listed; scripts with rotations \
         by angle {tol_values} values, {tol_identical} bit-identical"
    );
    assert!(failures.is_empty(), "scripts off:\n{}", failures.join("\n"));
}

/// `restore_rotation_pair` is not an operation of three: it puts a saved state back. Both halves must come back
/// bit for bit as given (a pair the conversions would not reproduce is used on purpose), and the local matrix must
/// be composed from the quaternion, as three composes it.
#[test]
fn restore_rotation_pair_keeps_both_recorded_values() {
    let mut g = Graph::new();
    let o = g.create();
    // angles and a quaternion as a JS state might hold them: the quaternion is not exactly what from_euler gives
    let e = Euler::new(0.3, -1.1, 2.4, Order::YXZ);
    let exact = Quaternion::from_euler(e);
    let recorded = Quaternion::new(exact.x + 1e-16, exact.y, exact.z - 1e-16, exact.w);
    assert_ne!(
        recorded, exact,
        "the recorded quaternion must differ from the converted one for this test to mean anything"
    );
    g[o].restore_rotation_pair(e, recorded);
    assert_eq!(g[o].rotation(), e);
    assert_eq!(g[o].quaternion(), recorded);
    // the setters, for contrast, rebuild the other half
    let mut h = Graph::new();
    let p = h.create();
    h[p].set_quaternion(recorded);
    assert_ne!(h[p].rotation(), e, "set_quaternion rederives the angles");
    // the matrix comes from the quaternion
    g[o].position = Vector3::new(1.0, 2.0, 3.0);
    g[o].update_matrix();
    assert_eq!(g[o].matrix, Matrix4::compose(Vector3::new(1.0, 2.0, 3.0), recorded, Vector3::ONE));
}

/// `Graph::topology_generation` (native: an importer's aid): it moves for every change of the trees' shape made
/// through the graph's own calls, and for nothing else.
#[test]
fn topology_generation_counts_shape_changes_only() {
    use ngc_core::three::{Graph, Vector3};
    let mut g = Graph::new();
    let g0 = g.topology_generation();
    let (a, b, c) = (g.create(), g.create(), g.create());
    let g1 = g.topology_generation();
    assert_ne!(g0, g1, "insert");
    // nothing about pose, visibility or matrices moves it
    g[a].position = Vector3::new(1.0, 2.0, 3.0);
    g[a].visible = false;
    g.update_matrix_world(a, true);
    assert_eq!(g.topology_generation(), g1);
    // calls that change no parent and no order
    g.add(a, a);
    g.remove(a, b);
    g.remove_from_parent(b);
    g.clear(c);
    assert_eq!(g.topology_generation(), g1, "no-op calls");
    g.add(a, b);
    let g2 = g.topology_generation();
    assert_ne!(g2, g1, "add");
    g.add(a, b);
    assert_eq!(g.topology_generation(), g2, "the last child added again");
    g.add(a, c);
    let g3 = g.topology_generation();
    assert_ne!(g3, g2);
    g.add(a, b);
    let g4 = g.topology_generation();
    assert_ne!(g4, g3, "a reorder of siblings");
    assert_eq!(g[a].children(), &[c, b][..]);
    g.attach(c, b);
    let g5 = g.topology_generation();
    assert_ne!(g5, g4, "attach reparents");
    g.attach(c, b);
    assert_eq!(g.topology_generation(), g5, "attach to the same place");
    let copy = g.clone();
    assert_eq!(copy.topology_generation(), g5, "a clone carries it");
    g.remove(c, b);
    let g6 = g.topology_generation();
    assert_ne!(g6, g5, "remove");
    g.clear(a);
    assert_ne!(g.topology_generation(), g6, "clear");
    assert_eq!(copy.topology_generation(), g5);
}

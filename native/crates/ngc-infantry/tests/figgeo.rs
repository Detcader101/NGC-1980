#[path = "common/figure_fixture.rs"]
mod fixtures;
#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_core::three::{Euler, Matrix4, Quaternion, Vector3};
use ngc_geo::{BufferGeometry, Side, primitives};
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    figgeo::*,
    meshkit::Kit,
    sdfmesh::{Joint, MeshOptions, Skin},
};
use serde_json::{Value, json};
fn build(kind: &str) -> BufferGeometry {
    let mut b = FigBuilder::new();
    if kind != "rigid" {
        b.add_surface(fixtures::fixture("mixed").mesh(0.035, &MeshOptions::default()).as_ref());
    }
    if kind != "surface" {
        let mut k = Kit::default();
        k.rbox(0.1, 0.15, 0.05, 0.01, 0x778899, [0.03, 0.1, 0.02], [0.1, 0.2, 0.3], 1, 1);
        k.ellip(0.03, 0.05, 0.02, 0xccaa88, [-0.03, 0.05, 0.01], [0.1, 0.0, 0.2], 7);
        let skin = if kind == "chain" {
            Skin::Chain {
                bones: vec!["pelvis".into(), "spine".into(), "chest".into()],
                joints: vec![
                    Joint { p: [0.0, 0.05, 0.0], ax: [0.0, 1.0, 0.0], r: 0.03 },
                    Joint { p: [0.0, 0.12, 0.0], ax: [0.0, 1.0, 0.0], r: 0.02 },
                ],
            }
        } else {
            "head".into()
        };
        b.add_kit(
            &k,
            Channels { skin: 0.8, fold: 0.2, rough: 0.6, metal: 0.1, paint: 0.2, ..Channels::default() },
            &skin,
            Some(&Matrix4::make_rotation_y(0.2)),
        );
    }
    b.geometry()
}
#[test]
fn figure_builder_pose_merge_and_materials() {
    let mut tally = geometry::Tally::default();
    let mut mat = Acc::new("figure material parameters", Tol::DEFAULT);
    for c in Golden::load("infantry/figgeo.reference.json").cases() {
        let n = c["name"].as_str().unwrap();
        let a = &c["input"]["args"];
        let g = match c["input"]["fn"].as_str().unwrap() {
            "build" => build(a[0].as_str().unwrap()),
            "bake" => {
                let g = build(a[0].as_str().unwrap());
                let amt = a[1].as_f64().unwrap();
                let (mut bind, mut pose) = (vec![], vec![]);
                for (i, name) in FIG_BONES.iter().enumerate() {
                    let nf = i as f64;
                    bind.push(((*name).into(), Matrix4::make_translation(0.01 * nf, 0.02 * nf, -0.01 * nf)));
                    if i % 3 != 0 {
                        pose.push((
                            (*name).into(),
                            Matrix4::compose(
                                Vector3::new(0.01 * nf + 0.03 * amt, 0.02 * nf - 0.02 * amt, -0.01 * nf),
                                Quaternion::from_euler(Euler::xyz(0.1 * amt * nf, 0.02 * amt * nf, -0.03 * amt * nf)),
                                Vector3::new(1.0 + 0.03 * amt, 1.0, 1.0 - 0.02 * amt),
                            ),
                        ));
                    }
                }
                bake_pose(&g, &bind, &pose)
            }
            "merge" => {
                merge_fig(&[build("surface"), build("rigid"), primitives::box_geometry(0.1, 0.2, 0.3).to_non_indexed()])
            }
            "material" => {
                let m = fig_material(
                    a[0].as_str().unwrap(),
                    a[1].as_f64().unwrap(),
                    a[2].as_u64().unwrap() as u32,
                    Side::Double,
                );
                let mut v = json!({"name":m.name,"roughness":m.roughness,"metalness":m.metalness,"vertexColors":m.vertex_colors,"side":2,"patch":m.patches[0]});
                for (k, s) in &m.extra {
                    v[k] = serde_json::from_str::<Value>(s).unwrap();
                }
                mat.json(&v, &c["output"], n);
                continue;
            }
            _ => unreachable!(),
        };
        tally.add(geometry::check_geometry(n, &g, &c["output"], false));
    }
    println!("{}", tally.summary("figure geometry buffers"));
    assert!(mat.report());
}

#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
mod viewhost_support;
use ngc_core::rng::Mulberry32;
use ngc_geo::{Blending, MaterialKind, Side};
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    bodyvm::BodyOverlay,
    humanfig::HumanFigures,
    throwvm::ThrowOverlay,
    viewmodel::{ViewLibrary, Viewmodel},
};
use serde_json::json;
use viewhost_support as p;
#[test]
fn actual_flash_planes_overlay_constructor_draws_and_default_law_reticle() {
    let mut library = ViewLibrary::default();
    let mut figures = HumanFigures::new();
    let mut rng = Mulberry32::new(19801110);
    let mut calls = 0_u64;
    let mut vm = Viewmodel::new(&mut library, &mut figures, &mut || {
        calls += 1;
        rng.next_f64()
    });
    let mut tally = geometry::Tally::default();
    let mut acc = Acc::new("flash transforms/materials and overlay global cursors", Tol::EXACT);
    for c in Golden::load("infantry/viewhost-effects.reference.json").cases() {
        let op = c["input"]["fn"].as_str().unwrap();
        if c["name"] == "body/1" {
            vm = Viewmodel::new(&mut library, &mut figures, &mut || {
                calls += 1;
                rng.next_f64()
            });
        }
        let before = calls;
        let got = match op {
            "flash" => {
                let mut rows = vec![];
                for (i, id) in vm.model.graph[vm.flash].children().iter().enumerate() {
                    let mesh = &vm.model.scene.meshes[id];
                    tally.add(geometry::check_geometry(
                        &format!("flash/{i}"),
                        &mesh.geometry,
                        &c["output"]["meshes"][i]["geometry"],
                        false,
                    ));
                    let m = vm.model.material(&mesh.material).unwrap();
                    rows.push(json!({"transform":p::transform(&vm.model,*id),"material":{"type":if m.kind==MaterialKind::Basic{"MeshBasicMaterial"}else{panic!()},"color":[m.color.r,m.color.g,m.color.b],"transparent":m.transparent,"opacity":m.opacity,"blending":if m.blending==Blending::Additive{2}else{panic!()},"depthWrite":m.depth_write,"side":if m.side==Side::Double{2}else{panic!()}}}));
                }
                json!({"group":p::transform(&vm.model,vm.flash),"meshes":rows})
            }
            "body" => {
                BodyOverlay::new_counted(&mut vm.model, vm.arms[1].hand, &mut || {
                    calls += 1;
                    rng.next_f64()
                });
                json!({"draws":calls-before,"cursor":rng.state()})
            }
            "throw" => {
                ThrowOverlay::new_counted_in(&mut vm.model, vm.root, &vm.arms, &mut || {
                    calls += 1;
                    rng.next_f64()
                });
                json!({"draws":calls-before,"cursor":rng.state()})
            }
            "law" => {
                vm.law_lines = Some(
                    c["input"]["args"][0]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|row| [row[0].as_f64().unwrap(), row[1].as_f64().unwrap()])
                        .collect(),
                );
                vm.set_weapon("M72A2", false, &mut figures, &mut || {
                    calls += 1;
                    rng.next_f64()
                });
                let ret = vm.weapon().unwrap().part("reticle").unwrap();
                let line = vm.model.graph[ret].children()[0];
                tally.add(geometry::check_geometry(
                    c["name"].as_str().unwrap(),
                    &vm.model.scene.meshes[&line].geometry,
                    &c["output"]["geometry"],
                    false,
                ));
                json!({"draws":calls-before,"cursor":rng.state()})
            }
            _ => unreachable!(),
        };
        let mut want = c["output"].clone();
        if op == "law" {
            want.as_object_mut().unwrap().remove("geometry");
        }
        if op == "flash" {
            for row in want["meshes"].as_array_mut().unwrap() {
                row.as_object_mut().unwrap().remove("geometry");
            }
        }
        acc.json(&got, &want, c["name"].as_str().unwrap());
    }
    println!("{}", tally.summary("actual flash/LAW-reticle buffers"));
    assert!(acc.report());
}

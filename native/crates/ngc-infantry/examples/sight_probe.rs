//! Independently measured live Source/native ready sights. JSON diagnostic; no fixture changes.
#[path = "../tests/native_sights_support/mod.rs"]
mod measurements;
use ngc_core::three::Vector3;
use ngc_infantry::{
    humanfig::HumanFigures,
    rifleman::Rifleman,
    viewmodel::{SightProfile, ViewLibrary, Viewmodel},
    weapons::ItemAllocator,
};
use serde_json::json;
fn a(p: Vector3) -> [f64; 3] {
    [p.x, p.y, p.z]
}
fn main() {
    let mut library = ViewLibrary::default();
    let mut figures = HumanFigures::default();
    let mut rows = vec![];
    for profile in [SightProfile::Source, SightProfile::NativeAligned] {
        let mut vm = Viewmodel::new(&mut library, &mut figures, &mut || 0.5);
        vm.sight_profile = profile;
        for (slot, gl, key, settings) in [
            (0, false, "M16A1", 2),
            (0, true, "M203", 15),
            (1, false, "M60", 10),
            (2, false, "M72A2", 1),
            (3, false, "M1911A1", 1),
        ] {
            let (mut r, _) =
                Rifleman::simple(&json!({"loadout":"range","seed":1980,"swayScale":0}), &mut ItemAllocator::default());
            r.state["slot"] = json!(slot);
            r.state["glMode"] = json!(gl);
            r.soldier.state["ads"] = json!(1);
            if slot == 2 {
                r.slots[slot].state["law"] = json!("armed");
            }
            for setting in 0..settings {
                r.cur_mut().unwrap().state["sight"] = json!(setting);
                vm.update(0.0, &r, &[], &mut library, &mut figures, &mut || 0.5);
                let measured = measurements::measure(&mut vm, gl);
                let w = &vm.weapons[vm.active.unwrap()].1;
                let g = w.group;
                let [rear, front] = match key {
                    "M16A1" => [
                        vm.model.graph.local_to_world(w.part("aperture").unwrap(), Vector3::new(0.0, 0.006, 0.0)),
                        vm.model.graph.local_to_world(g, Vector3::new(0.0, 0.0, -0.5)),
                    ],
                    "M203" => [
                        vm.model.graph.local_to_world(w.part("quadArm").unwrap(), Vector3::new(0.0, 0.006, 0.006)),
                        vm.model.graph.local_to_world(w.part("quadArm").unwrap(), Vector3::new(0.0, 0.012, -0.066)),
                    ],
                    "M60" => [
                        measured[0],
                        vm.model.graph.local_to_world(w.part("barrel").unwrap(), Vector3::new(0.0, 0.073, -0.551)),
                    ],
                    "M72A2" => measured,
                    "M1911A1" => [
                        measured[0],
                        vm.model.graph.local_to_world(w.part("slide").unwrap(), Vector3::new(0.0, 0.0, -0.1735)),
                    ],
                    _ => unreachable!(),
                };
                let p = vm.model.graph[g].position;
                let q = vm.model.graph[g].quaternion();
                rows.push(json!({"profile":format!("{profile:?}"),"key":key,"setting":setting,"eyeRelief":w.sight["eyeRelief"],"elevation":r.cur().unwrap().sight_elevation(None),"weaponPosition":a(p),"weaponQuaternion":[q.x,q.y,q.z,q.w],"rear":a(rear),"front":a(front),"rearOffAxis":rear.x.hypot(rear.y),"frontOffAxis":front.x.hypot(front.y),"rearDistance":rear.length(),"meshFront":a(measured[1])}));
            }
        }
    }
    println!("{}", serde_json::to_string_pretty(&rows).unwrap());
}

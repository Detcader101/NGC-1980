//! Warm retained update, ready ADS, actual weapon/hand/mechanical/effect work. No renderer.
use ngc_infantry::{
    humanfig::HumanFigures,
    rifleman::Rifleman,
    viewmodel::{SightProfile, ViewLibrary, Viewmodel},
    weapons::ItemAllocator,
};
use serde_json::json;
use std::{hint::black_box, time::Instant};
fn main() {
    if cfg!(debug_assertions) {
        panic!("measure with --release");
    }
    let mut library = ViewLibrary::default();
    let mut figures = HumanFigures::default();
    for profile in [SightProfile::Source, SightProfile::NativeAligned] {
        let mut vm = Viewmodel::new(&mut library, &mut figures, &mut || 0.5);
        vm.sight_profile = profile;
        for (slot, gl, name) in
            [(0, false, "M16"), (0, true, "M203"), (1, false, "M60"), (2, false, "LAW"), (3, false, "M1911")]
        {
            let (mut r, _) =
                Rifleman::simple(&json!({"loadout":"range","seed":1980,"swayScale":0}), &mut ItemAllocator::default());
            r.state["slot"] = json!(slot);
            r.state["glMode"] = json!(gl);
            r.soldier.state["ads"] = json!(1);
            if slot == 2 {
                r.slots[slot].state["law"] = json!("armed");
            }
            let mut samples = Vec::with_capacity(4096);
            for i in 0..4352 {
                let at = Instant::now();
                vm.update(1.0 / 150.0, black_box(&r), &[], &mut library, &mut figures, &mut || 0.5);
                black_box(&vm.action.state);
                let us = at.elapsed().as_secs_f64() * 1e6;
                if i >= 256 {
                    samples.push(us);
                }
            }
            println!(
                "retained-ADS/{profile:?}/{name}: samples=4096 min_us={:.6} mean_us={:.6} worst_us={:.6}",
                samples.iter().copied().fold(f64::INFINITY, f64::min),
                samples.iter().sum::<f64>() / 4096.0,
                samples.iter().copied().fold(0.0, f64::max)
            );
        }
    }
}

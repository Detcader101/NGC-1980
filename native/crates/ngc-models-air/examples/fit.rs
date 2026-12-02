//! The three-view fit of each aircraft against its traced drawing (models-audit-air goals 1-2):
//! `cargo run -p ngc-models-air --example fit [-- <aircraft>] [--png <dir>]`. Prints the IoU, the largest edge gap and
//! the worst stations per view, for the ported model and, where one exists, its native refit.
#[path = "../tests/common/fit.rs"]
mod fit;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let png = args.iter().position(|a| a == "--png").map(|i| args[i + 1].clone());
    let only: Vec<&String> = args.iter().skip(1).filter(|a| !a.starts_with("--") && Some(*a) != png.as_ref()).collect();
    if let Some(dir) = png.as_deref() {
        doorway_pictures(dir);
    }
    for ac in fit::AIRCRAFT {
        if !only.is_empty() && !only.iter().any(|o| o.as_str() == ac.name) {
            continue;
        }
        for (variant, views) in fit::fit_aircraft(ac, png.as_deref()) {
            for v in views {
                println!(
                    "{:8} {:7} {:6} n {:5} IoU {:.4}  max gap {:.3} m ({:.2} %) at {:.2} {}  mean {:.3}  worst {}",
                    ac.name,
                    variant,
                    v.view,
                    v.fit.n,
                    v.fit.iou,
                    v.fit.max_gap,
                    100.0 * v.fit.max_gap / ac.length,
                    v.fit.at,
                    v.fit.edge,
                    v.fit.mean_gap,
                    v.fit
                        .worst
                        .iter()
                        .map(|w| format!("{:.2}:{:.3}{}", w.0, w.1, &w.2[..1]))
                        .collect::<Vec<_>>()
                        .join(" ")
                );
            }
        }
    }
}

/// The doorway in side view, doors closed, the skin left out (its opening is cut by its texture): what frames the
/// opening in blue, the refit's skin strips in red (purple where both).
pub fn doorway_pictures(dir: &str) {
    use ngc_models_air::hueyhifi::{HueyLook, build_huey_hifi};
    use ngc_models_air::hueymodel::HUEY;
    use ngc_models_air::hueyrefit::build_huey_hifi_native;
    use ngc_models_air::measure::{Mask, Soup, View};
    for (name, mut hf) in [("port", build_huey_hifi(&HUEY)), ("native", build_huey_hifi_native(&HUEY))] {
        hf.animate(&HueyLook { cargo_door: Some(0.0), ..Default::default() }, 0.0, 0.0, false);
        let all = Soup::of(&mut hf.model, &|p: &str| {
            p.contains("lodNear") && !p.ends_with("/fuselage") && !p.contains("Lining") && !p.contains("doorGun")
        })
        .retain(&|t| t.p.iter().all(|p| p.x > 0.95));
        let doors = all.filter(&|p: &str| !p.contains("cargoDoor"));
        let refit = all.filter(&|p: &str| p.contains("doorwayRefit"));
        let mut a = Mask::new(-2.0, 1.6, -1.4, 0.8, 200.0);
        a.draw_soup(&doors, View::Side);
        let mut b = a.same_grid();
        b.draw_soup(&refit, View::Side);
        let _ = std::fs::write(format!("{dir}/uh1h-{name}-doorway.png"), a.overlay_png(&b));
    }
}

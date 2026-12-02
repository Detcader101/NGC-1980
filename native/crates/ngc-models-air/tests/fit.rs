//! Goals 1-2 (models-audit-air): each aircraft's three-view fit against its traced drawing, pinned. The numbers are
//! the instrument's (`ngc_models_air::measure`, station by station as tools/blueprint/<type>/fitall.mjs compared); a
//! change to a model's shape moves them and fails here until the table in the findings is brought up to date.
mod common;
#[path = "common/fit.rs"]
mod fit;

/// (aircraft, variant, view, IoU, max gap m) as measured at the goal-1 commit.
const PINS: &[(&str, &str, &str, f64, f64)] = &[
    ("uh1h", "port", "side", 0.9808, 0.349),
    ("uh1h", "port", "top", 0.9700, 0.504),
    ("uh1h", "port", "front", 0.9593, 1.113),
    ("uh1h", "native", "side", 0.9812, 0.298),
    ("uh1h", "native", "top", 0.9700, 0.504),
    ("uh1h", "native", "front", 0.9605, 1.113),
    ("fa18a", "port", "side", 0.9639, 0.627),
    ("fa18a", "port", "top", 0.9804, 2.209),
    ("fa18a", "port", "front", 0.9737, 0.341),
    ("f14a", "port", "side", 0.9629, 0.459),
    ("f14a", "port", "top", 0.9821, 0.328),
    ("f14a", "port", "front", 0.9673, 0.383),
    ("ch46e", "port", "side", 0.9706, 1.127),
    ("ch46e", "port", "top", 0.9583, 0.761),
    ("c130", "port", "side", 0.9661, 0.616),
    ("c130", "port", "top", 0.9925, 0.253),
    ("sr71", "port", "side", 0.9819, 0.278),
    ("sr71", "port", "top", 0.9976, 2.037),
    ("sr71", "port", "front", 0.8988, 0.374),
    // the roster's AH-1T (native unit, roster-air): NAVAIR 01-H1AAB-1 fig. 1-2
    ("ah1t", "native", "side", 0.9920, 0.182),
    ("ah1t", "native", "top", 0.9892, 0.107),
    ("ah1t", "native", "front", 0.9602, 0.303),
    // the roster's CH-53D (native unit, roster-air2): the Commons CC BY three-view, Sikorsky's and NASA's figures
    ("ch53d", "native", "side", 0.9826, 0.161),
    ("ch53d", "native", "top", 0.9891, 0.043),
    ("ch53d", "native", "front", 0.9763, 0.175),
];

#[test]
fn three_view_fits() {
    let mut seen = 0;
    for ac in fit::AIRCRAFT {
        for (variant, views) in fit::fit_aircraft(ac, None) {
            for v in views {
                let pin = PINS.iter().find(|p| p.0 == ac.name && p.1 == variant && p.2 == v.view);
                println!(
                    "{} {variant} {}: IoU {:.4} max gap {:.3} at {:.2}",
                    ac.name, v.view, v.fit.iou, v.fit.max_gap, v.fit.at
                );
                let (.., iou, gap) = *pin.unwrap_or_else(|| panic!("{} {variant} {}: not pinned", ac.name, v.view));
                assert!(
                    (v.fit.iou - iou).abs() < 6e-4,
                    "{} {variant} {}: IoU {:.4} (pinned {iou})",
                    ac.name,
                    v.view,
                    v.fit.iou
                );
                assert!(
                    (v.fit.max_gap - gap).abs() < 6e-3,
                    "{} {variant} {}: gap {:.3} (pinned {gap})",
                    ac.name,
                    v.view,
                    v.fit.max_gap
                );
                seen += 1;
            }
        }
    }
    assert_eq!(seen, PINS.len());
}

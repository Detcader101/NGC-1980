//! Goal 0 (models-audit-air): one scale for men, machines and buildings. Prints the table and pins it: every row
//! within 3 % of its real figure except the defects listed (each one is in docs/ngc1980/findings/native-models-audit.md
//! with its cause and who fixes it). A row that drifts, or a listed defect that gets fixed, fails here.
mod common;
#[path = "common/scale.rs"]
mod scale;

/// The rows off by more than 3 % (group, item) and the model / real ratio they have: the goal-0 table, less what the
/// refits fixed (their "... native" rows are held to 3 % like every other row).
const KNOWN: [(&str, &str, f64); 20] = [
    ("Marine", "bideltoid breadth (no vest), sleeves", 1.058),
    ("UH-1H", "width over the skids", 1.039),
    ("UH-1H", "cabin interior height (floor to ceiling)", 1.098),
    ("UH-1H", "cargo door opening width (sliding door)", 1.043),
    ("UH-1H", "cargo door opening height (floor to header)", 1.101),
    ("UH-1H", "pilot seated height, seat to SPH-4 top", 1.061),
    ("UH-1H native", "pilot seated height, seat to SPH-4 top", 1.061),
    ("F/A-18A", "height to the top of the closed canopy", 1.049),
    ("F/A-18A", "design eye above the seat pan", 1.035),
    ("CH-46E", "cabin width (mid cabin, 0.9 m up)", 1.115),
    ("Houses", "house front door: clear height over the floor", 0.921),
    ("Houses", "house front door: clear width", 1.174),
    ("Houses", "window sill over the floor (ground floor)", 0.809),
    ("Houses", "cottage door: clear height over the floor", 0.844),
    ("Houses", "cottage window sill over the floor", 0.751),
    ("Ship", "island port door (watertight): clear height", 1.133),
    ("Ship", "island port door (watertight): clear width", 1.363),
    ("Ship", "flight deck length (Midway CV-41, 1980) at the game's hull scale", 0.422),
    ("Roads", "tarmac (A road) carriageway width", 0.904),
    ("Roads", "lane (minor road) carriageway width", 0.945),
];

#[test]
fn scale_table() {
    let rows = scale::rows();
    println!("{}", ngc_models_air::measure::table(&rows, 0.03));
    for r in &rows {
        assert!(r.model.is_finite() && r.real > 0.0, "{}: not measured", r.what);
        match KNOWN.iter().find(|(g, w, _)| *g == r.group && *w == r.what) {
            Some((_, _, was)) => {
                assert!((r.ratio() - was).abs() < 0.0015, "{}: {:.3} (was {was}): update the list", r.what, r.ratio())
            }
            None => assert!(r.off() <= 0.03, "{}: model / real {:.3}", r.what, r.ratio()),
        }
    }
}

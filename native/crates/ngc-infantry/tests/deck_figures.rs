#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_golden::Golden;
use ngc_infantry::{figinst, humanfig::HumanFigures};
#[test]
fn source_deck_figures_and_rest_limb_weights() {
    let mut figures = HumanFigures::new();
    let mut tally = geometry::Tally::default();
    for c in Golden::load("infantry/deck-figures.reference.json").cases() {
        let a = &c["input"]["args"];
        let g = match c["input"]["fn"].as_str().unwrap() {
            "deck" => figures.deck_person_geometry(
                a[0].as_str().unwrap(),
                a[1].as_u64().unwrap() as usize,
                a[2].as_str().unwrap(),
            ),
            "baked" => figures.deck_crew_person(a[0].as_str().unwrap(), &a[1]),
            "rest" => figinst::rest_deck_person(&mut figures, a[0].as_str().unwrap()),
            _ => unreachable!(),
        };
        tally.add(geometry::check_geometry(c["name"].as_str().unwrap(), &g, &c["output"], false));
    }
    println!("{}", tally.summary("deck source person and rest buffers"));
}

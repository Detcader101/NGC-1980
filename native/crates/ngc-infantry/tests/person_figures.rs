#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_golden::Golden;
use ngc_infantry::humanfig::HumanFigures;
#[test]
fn source_people_roles_and_crew_poses() {
    let mut figures = HumanFigures::new();
    let mut tally = geometry::Tally::default();
    for c in Golden::load("infantry/person-figures.reference.json").cases() {
        let a = &c["input"]["args"];
        let g = match c["input"]["fn"].as_str().unwrap() {
            "person" => figures.person_geometry(a[0].as_str().unwrap(), &a[1]),
            "crew" => figures.crew_person(a[0].as_str().unwrap(), a[1].as_str().unwrap(), &a[2]),
            _ => unreachable!(),
        };
        tally.add(geometry::check_geometry(c["name"].as_str().unwrap(), &g, &c["output"], false));
    }
    println!("{}", tally.summary("all source people roles and baked crews"));
}

#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_golden::{Golden, f64s};
use ngc_infantry::{grenademodel as g, meshkit::Kit};
#[test]
fn source_grenade_geometries() {
    let mut tally = geometry::Tally::default();
    for c in Golden::load("infantry/grenade-figures.reference.json").cases() {
        let a = &c["input"]["args"];
        let geo = match c["input"]["fn"].as_str().unwrap() {
            "m67" => g::m67_geometry(),
            "m18" => g::m18_geometry(a[0].as_u64().unwrap() as u32),
            "into" => {
                let mut k = Kit::default();
                g::m67_into(&mut k, f64s(&a[0]).try_into().unwrap(), a[1] == true);
                k.geometry()
            }
            _ => unreachable!(),
        };
        tally.add(geometry::check_geometry(c["name"].as_str().unwrap(), &geo, &c["output"], false));
    }
    println!("{}", tally.summary("source grenade geometry"));
}

//! The PBR Mk II (`ngc_naval::pbr`, a native unit): her lines against the model crate's, the statics, the gates'
//! neutral, and the validation bench's rows (examples/pbr.rs; findings/native-dyn.md).
#[path = "../examples/pbr.rs"]
#[allow(dead_code)]
mod bench;

use ngc_models_naval::pbrmodel as pm;
use ngc_naval::pbr::{LINES, PbrCtl, PbrSim, draft_for, fig};

#[test]
fn lines_are_the_models() {
    let l = pm::lines();
    for row in LINES {
        let z = row[0];
        for (got, want) in [
            (row[1], pm::keel(&l, z)),
            (row[2], pm::chine(&l, z)),
            (row[3], pm::chine_hw(&l, z)),
            (row[4], l.sheer.at(z).unwrap()),
        ] {
            assert!((got - want).abs() < 6e-4, "z {z}: {got} vs {want}");
        }
    }
    assert_eq!(fig::WATERLINE, pm::pb::WATERLINE);
}

#[test]
fn floats_near_her_draft() {
    // fresh water, her published mass and crew: a level waterline within 6 cm of the drawing's 2 ft
    let d = draft_for(fig::MASS, 1000.0);
    assert!((d - fig::WATERLINE).abs() < 0.06, "draft {d}");
}

#[test]
fn neutral_gates_hold_her_at_rest() {
    let mut b = PbrSim::new();
    let c = PbrCtl { gate: [0.5; 2], ..PbrCtl::ahead(1.0) };
    bench::run(&mut b, &c, 30.0);
    assert!(b.knots() < 0.2, "{} kn", b.knots());
}

#[test]
fn validation_rows() {
    let rows = bench::rows();
    for r in &rows {
        assert!(r.pass(), "{} {} publ {} model {:?}", r.id, r.cond, r.publ, r.model);
    }
    assert_eq!(rows.len(), 5);
}

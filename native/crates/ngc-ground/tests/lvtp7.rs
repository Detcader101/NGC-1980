//! The LVTP-7 (`ngc_ground::lvtp7`, a native unit): her spec against the BRL figures and the validation bench's pass
//! count (examples/lvtp7.rs; findings/native-dyn.md).
#[path = "../examples/lvtp7.rs"]
#[allow(dead_code)]
mod bench;

use ngc_ground::lvtp7::{Lvtp7, fig, spec};

#[test]
fn spec_is_hers() {
    let s = spec();
    assert_eq!(s.mass, 23654.0);
    assert_eq!(s.i, [401793.0, 441336.0, 121069.0]);
    assert_eq!(s.track.wheels.len(), 6);
    // the final drive puts the governed engine at 40 mph in top range
    let v = (fig::GOV_RPM / 9.549) / s.trans.final_ * s.track.sprocket_r;
    assert!((v / 0.44704 - 40.0).abs() < 1e-9);
    // the hull's columns hold her up with freeboard to spare: displaced volume to the deck edge > her mass
    let vol: f64 = s.hull.cols.iter().map(|c| 4.0 * c.ax * c.az * (c.y1 - c.y0)).sum();
    assert!(vol * 1000.0 > s.mass * 1.2, "reserve buoyancy {vol}");
    let _ = Lvtp7::new();
}

#[test]
fn validation_rows() {
    let rows = bench::rows();
    for r in &rows {
        if !r.pass() {
            eprintln!("FAIL {} {} publ {} model {:?}", r.id, r.cond, r.publ, r.model);
        }
    }
    let pass = rows.iter().filter(|r| r.pass()).count();
    assert_eq!(rows.len(), 10);
    assert!(pass >= 9, "{pass} / 10");
    for id in ["w.fb.bow", "w.fb.stern", "w.vmax", "l.grade60", "beach.exit"] {
        assert!(rows.iter().any(|r| r.id == id && r.pass()), "{id}");
    }
}

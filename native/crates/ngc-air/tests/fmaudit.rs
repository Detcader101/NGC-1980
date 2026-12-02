//! fm-audit: the native options pinned. (1) `Tune::source()` is what the JS computes: the constants hueyfm.js uses
//! and factors of exactly 1, and a new sim carries it (the goldens then prove the arithmetic). (2) The validation rows
//! each native option was committed to fix still pass with `Tune::native`, and the rows the port passes still pass
//! in the port (examples/validate, the same code the bench runs).
#[path = "../examples/validate/table.rs"]
#[allow(dead_code)]
mod table;
pub use table::{Model, Row, Tol};
#[allow(unused_imports)]
mod hueypilot;
#[path = "../examples/validate/uh1h.rs"]
#[allow(dead_code)]
mod uh1h;

use ngc_air::huey::{Air, HueySim, Tune, uh1h as U};

#[test]
fn huey_source_tune_is_the_js() {
    let t = Tune::source();
    assert_eq!(t.air, Air { rho: 1.225, delta: 1.0, theta: 1.0, sound: 340.0 });
    assert!(!t.airframe_sigma && !t.lapse && !t.t53_fuel);
    assert_eq!((t.d1, t.mach_k, t.mach_dd, t.power), (U::fus::D1, 0.25, 0.89, 1.0));
    assert_eq!(HueySim::new(9.81).tune, t);
    assert_eq!(Tune::default(), t);
}

#[test]
fn huey_native_rows() {
    let port = uh1h::rows(Model::Port);
    let native = uh1h::rows(Model::Native);
    let get = |v: &[Row], id: &str| v.iter().find(|r| r.id == id).cloned().unwrap_or_else(|| panic!("no row {id}"));
    // every native commit's rows
    for id in [
        "alt.hov.2000",
        "alt.tqa.10000",
        "alt.ceil.10600",
        "alt.hov.6000",
        "alt.hov.10000",
        "lvl.90.8000",
        "lvl.100.8000",
        "lvl.110.8000",
        "lvl.90.9500",
        "lvl.100.9500",
        "lvl.110.9500",
        "lvl.vmax.shp",
        "alt.cru.4000",
        "alt.cru.6000",
        "lvl.vmax.ff",
        "ff.cruise.8000",
        "ff.idle.11000",
        "alt.ff.4000",
        "alt.ff.6000",
    ] {
        let r = get(&native, id);
        assert!(r.pass(), "native {id}: {} published {} model {:?}", r.cond, r.publ, r.model);
    }
    // the port's passes are the port's (the bench is deterministic: this pins the table itself)
    let np = port.iter().filter(|r| r.pass()).count();
    let nn = native.iter().filter(|r| r.pass()).count();
    assert_eq!((np, nn), (49, 66), "port / native passes moved: update the findings file's table");
    // the one row the native set gives up (documented: autorotation already 12 % heavy in the port)
    for r in port.iter().filter(|r| r.pass()) {
        let q = get(&native, r.id);
        assert!(q.pass() || r.id == "auto.80.glide", "native breaks {}: {:?}", r.id, q.model);
    }
}

#[test]
fn airframe_source_tune_is_the_js() {
    use ngc_air::airframe::AfTune;
    assert_eq!(AfTune::source(), AfTune { real_air: false });
    assert_eq!(ngc_air::jet::create_jet_sim(9.0).tune, AfTune::source());
    assert_eq!(ngc_air::tomcat::create_tomcat_sim(9.0, None, None).tune, AfTune::source());
}

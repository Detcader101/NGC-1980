#![recursion_limit = "512"]
//! tyre.js against the JS: native/golden/ground/tyre.json (exporter: tools/golden/ground/tyre.mjs).
//! `cargo test -p ngc-ground --test tyre_golden -- --nocapture` prints the bit-identical shares.

use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_ground::wheeled::tyre::{Surface, TyreState, mf, mf_slope, tyre, tyre_step};

fn surface(v: &Value) -> Surface {
    let n = |k: &str| f64_of(&v[k]);
    let name: &'static str = Box::leak(v["name"].as_str().unwrap().to_string().into_boxed_str());
    Surface {
        name,
        mu: n("mu"),
        cx: n("Cx"),
        ex: n("Ex"),
        cy: n("Cy"),
        ey: n("Ey"),
        crr: n("crr"),
        sink: n("sink"),
        kc: n("kc"),
        rough: n("rough"),
        tread: n("tread"),
        dust: n("dust"),
    }
}

const KEYS: [&str; 15] = [
    "ux", "uy", "sink", "plow", "bull", "kappa", "alpha", "Fx", "Fy", "slide", "mu", "crr", "slipV", "pressure", "flat",
];

fn state(v: &Value) -> TyreState {
    let n = |k: &str| f64_of(&v[k]);
    TyreState {
        ux: n("ux"),
        uy: n("uy"),
        sink: n("sink"),
        plow: n("plow"),
        bull: n("bull"),
        kappa: n("kappa"),
        alpha: n("alpha"),
        fx: n("Fx"),
        fy: n("Fy"),
        slide: n("slide"),
        mu: n("mu"),
        crr: n("crr"),
        slip_v: n("slipV"),
        pressure: n("pressure"),
        flat: n("flat"),
    }
}

fn values(st: &TyreState) -> [f64; 15] {
    [
        st.ux,
        st.uy,
        st.sink,
        st.plow,
        st.bull,
        st.kappa,
        st.alpha,
        st.fx,
        st.fy,
        st.slide,
        st.mu,
        st.crr,
        st.slip_v,
        st.pressure,
        st.flat,
    ]
}

fn check(acc: &mut Acc, name: &str, got: &TyreState, want: &Value) {
    for (i, k) in KEYS.iter().enumerate() {
        acc.val(values(got)[i], &want[*k], || format!("{name}.{k}"));
    }
}

#[test]
fn tyre_golden() {
    let g = Golden::load("ground/tyre.json");
    let mut curve = Acc::new("tyre.js mf / mfSlope", Tol::DEFAULT);
    let mut steps = Acc::new("tyre.js tyreStep (single calls)", Tol::DEFAULT);
    let mut chains = Acc::new("tyre.js tyreStep (chains, one step from each state)", Tol::DEFAULT);
    let (mut ns, mut nc) = (0, 0);
    for c in g.cases() {
        let name = c["name"].as_str().unwrap();
        if name == "mf" {
            let (x, cc, e) = (f64s(&c["input"]["x"]), f64s(&c["input"]["C"]), f64s(&c["input"]["E"]));
            let (want_mf, want_s) = (f64s(&c["output"]["mf"]), f64s(&c["output"]["slope"]));
            for i in 0..x.len() {
                curve.num(mf(x[i], cc[i], e[i]), want_mf[i], || format!("mf[{i}]"));
                curve.num(mf_slope(cc[i], e[i]), want_s[i], || format!("slope[{i}]"));
            }
        } else if name.starts_with("chain/") {
            let tt = tyre(c["input"]["tyre"].as_str().unwrap());
            let surf = surface(&c["input"]["surf"]);
            for (i, s) in c["steps"].as_array().unwrap().iter().enumerate() {
                let mut st = state(&s["before"]);
                let n = |k: &str| f64_of(&s[k]);
                tyre_step(&tt, &mut st, &surf, n("Fz"), n("vx"), n("vy"), n("wr"), n("gamma"), n("dt"));
                check(&mut chains, &format!("{name}#{i}"), &st, &s["after"]);
                nc += 1;
            }
        } else {
            let inp = &c["input"];
            let tt = tyre(inp["tyre"].as_str().unwrap());
            let surf = surface(&inp["surf"]);
            let mut st = state(&inp["before"]);
            let n = |k: &str| f64_of(&inp[k]);
            tyre_step(&tt, &mut st, &surf, n("Fz"), n("vx"), n("vy"), n("wr"), n("gamma"), n("dt"));
            check(&mut steps, name, &st, &c["output"]);
            ns += 1;
        }
    }
    println!("{ns} single steps, {nc} chained steps");
    let ok = [curve.report(), steps.report(), chains.report()];
    assert!(ok.iter().all(|&b| b));
    assert!(ns > 1000 && nc > 1000);
}

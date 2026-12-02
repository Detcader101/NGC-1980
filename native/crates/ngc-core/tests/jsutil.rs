//! ngc_core::jsutil against V8: native/golden/core/jsutil.json (exporter: tools/golden/core/jsutil.mjs).

use ngc_core::jsutil::{js_num_str, v8_sort};
use ngc_golden::{Golden, f64s};

/// The comparators of the exporter, by name.
fn cmp(kind: &str, a: f64, b: f64) -> f64 {
    match kind {
        "sub" => a - b,
        "lt" => {
            if a < b {
                -1.0
            } else {
                1.0
            }
        }
        "gt" => {
            if a > b {
                1.0
            } else {
                -1.0
            }
        }
        "bool" => (a > b) as u8 as f64,
        "rev" => b - a,
        "le" => {
            if a <= b {
                -1.0
            } else {
                1.0
            }
        }
        other => panic!("core/jsutil.json: no comparator {other}"),
    }
}

#[test]
fn sort_leaves_elements_where_v8_leaves_them() {
    let g = Golden::load("core/jsutil.json");
    let mut arrays = 0;
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("sort/")) {
        let kind = c["input"]["kind"].as_str().unwrap();
        let keys = c["input"]["keys"].as_array().unwrap();
        let perms = c["output"]["perm"].as_array().unwrap();
        for (k, want) in keys.iter().zip(perms) {
            let k = f64s(k);
            let mut idx: Vec<usize> = (0..k.len()).collect();
            v8_sort(&mut idx, |&i, &j| cmp(kind, k[i], k[j]));
            let want: Vec<usize> = f64s(want).iter().map(|&v| v as usize).collect();
            assert_eq!(idx, want, "sort/{kind}: keys {k:?}");
            arrays += 1;
        }
    }
    println!("v8_sort: {arrays} arrays of 0..63 elements, six comparators, every permutation equal to V8's");
    assert!(arrays > 1000);
}

#[test]
fn numbers_print_as_in_js() {
    let g = Golden::load("core/jsutil.json");
    let c = g.case("numstr");
    let xs = f64s(&c["input"]["x"]);
    let want = c["output"]["s"].as_array().unwrap();
    for (x, w) in xs.iter().zip(want) {
        assert_eq!(js_num_str(*x), w.as_str().unwrap(), "String({x:e})");
    }
    println!("js_num_str: {} numbers print as in JS", xs.len());
}

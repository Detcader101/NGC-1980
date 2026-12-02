//! tools/fishlooksbench.mjs, the atlas and table checks (16 of its 22), ported as the JS states them. The other six
//! check sealifegfx.js's production uniforms, the shared fish mesh, its shaders and disposal: the renderer's.
//! `cargo test -p ngc-naval --test fishlooksbench -- --nocapture`

use ngc_core::jsmath::{self, pow};
use ngc_naval::fishlooks::*;
use ngc_naval::fishsim::SPECIES;
use std::collections::BTreeSet;

struct Atlas {
    data: Vec<u8>,
    width: usize,
}
fn luma(c: [f64; 3]) -> f64 {
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}
fn mean(a: &[f64]) -> f64 {
    a.iter().fold(0.0, |s, v| s + v) / a.len() as f64
}
fn span(a: &[f64]) -> f64 {
    a.iter().copied().fold(f64::NEG_INFINITY, f64::max) - a.iter().copied().fold(f64::INFINITY, f64::min)
}
/// Reproduce texture filtering, not the pattern generator.
fn sample(at: &Atlas, keys: &[&str], key: &str, s: f64, tone: f64) -> [f64; 3] {
    let idx = keys.iter().position(|k| *k == key).unwrap();
    let x = jsmath::max(0.0, jsmath::min(1.0, s)) * (PATTERN_WIDTH - 1) as f64;
    let y = jsmath::max(0.0, jsmath::min(1.0, tone)) * (PATTERN_ROWS - 1) as f64;
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (fx, fy) = (x - x0 as f64, y - y0 as f64);
    let px =
        |px: usize, py: usize, ch: usize| at.data[((idx * PATTERN_ROWS + py) * at.width + px) * 4 + ch] as f64 / 255.0;
    let x1 = (x0 + 1).min(PATTERN_WIDTH - 1);
    let y1 = (y0 + 1).min(PATTERN_ROWS - 1);
    [0, 1, 2].map(|ch| {
        (px(x0, y0, ch) * (1.0 - fx) + px(x1, y0, ch) * fx) * (1.0 - fy)
            + (px(x0, y1, ch) * (1.0 - fx) + px(x1, y1, ch) * fx) * fy
    })
}

#[test]
fn fishlooksbench() {
    let (mut passed, mut failed) = (0, 0);
    let mut check = |ok: bool, label: &str, detail: String| {
        if ok {
            passed += 1
        } else {
            failed += 1
        }
        println!(
            "{} {label}{}",
            if ok { "PASS" } else { "FAIL" },
            if detail.is_empty() { String::new() } else { format!(" — {detail}") }
        );
    };
    let keys: Vec<&str> = SPECIES.iter().map(|s| s.key).collect();
    let fish_keys: Vec<&str> =
        SPECIES.iter().filter(|s| s.draw == "fish" || s.draw == "school").map(|s| s.key).collect();
    let (data, width, height) = make_fish_pattern_atlas(&keys);
    let at = Atlas { data, width };
    let row = |key: &str, tone: f64| -> Vec<f64> {
        (0..=100).map(|i| luma(sample(&at, &keys, key, 0.25 + (0.75 - 0.25) * i as f64 / 100.0, tone))).collect()
    };
    let s = |key: &str, a: f64, b: f64| sample(&at, &keys, key, a, b);

    let patterns: BTreeSet<&str> = fish_keys.iter().map(|k| fish_look(k).unwrap().pattern).collect();
    check(
        fish_keys.iter().all(|k| fish_look(k).is_some()) && patterns.len() == fish_keys.len(),
        "each of the nine instanced fish types has a distinct appearance family",
        fish_keys.join(", "),
    );
    check(
        at.data.len() <= 192 * 1024 && width == 128 && height == keys.len() * 32,
        "one bounded, generated atlas serves the existing species indices",
        format!("{width}×{height}, {} bytes", at.data.len()),
    );
    check(
        at.data.iter().enumerate().all(|(i, &v)| i % 4 != 3 || v == 255),
        "pigment never creates transparent holes in bodies",
        String::new(),
    );
    let mut packing = 0.0f64;
    for key in &keys {
        for tone in [0.0, 1.0] {
            for x in [0.0, 64.0 / (PATTERN_WIDTH - 1) as f64, 1.0] {
                let (g, w) = (s(key, x, tone), fish_pigment(key, x, tone));
                for i in 0..3 {
                    packing = packing.max((g[i] - w[i]).abs());
                }
            }
        }
    }
    check(packing < 0.012, "half-texel row edges retain their own species colour", format!("max error {packing:.5}"));
    let (mb, mbe) = (row("mackerel", 0.76), row("mackerel", 0.4));
    check(
        span(&mb) > 0.12 && span(&mbe) < 0.015,
        "mackerel bars resolve on the back without migrating onto the belly",
        format!("back range {:.3}", span(&mb)),
    );
    let crosses = |a: &[f64]| {
        let m = mean(a);
        (1..a.len()).filter(|&i| (a[i] > m) != (a[i - 1] > m)).count()
    };
    check(
        crosses(&mb) >= 20 && crosses(&row("bonito", 0.76)) >= 10,
        "atlas resolves many separate mackerel / bonito stripes between sparse mesh rings",
        String::new(),
    );
    let (md, mc) = (row("mullet", 0.5), row("mullet", 0.5625));
    check(
        mean(&mc) > mean(&md) * 1.15 && span(&md) < 0.025,
        "mullet lines run along the flank rather than breaking into transverse bars",
        String::new(),
    );
    let (bm, bh, bt) = (luma(s("bream", 0.48, 0.55)), luma(s("bream", 0.745, 0.55)), luma(s("bream", 0.205, 0.55)));
    check(
        bh < bm * 0.3 && bt < bm * 0.3,
        "bream has two dark bands separated by a silver flank",
        format!("{bh:.3} / {bm:.3} / {bt:.3}"),
    );
    check(
        span(&row("sardine", 0.64)) > 0.13 && span(&row("sardine", 0.45)) < 0.01,
        "pilchard flank spots remain separate from the plain lower flank",
        String::new(),
    );
    let (am, ams) = (s("amberjack", 0.5, 0.56), s("amberjack", 0.5, 0.45));
    check(
        am[0] / am[2] > ams[0] / ams[2] * 1.35 && luma(am) > 0.18,
        "amberjack stripe is warm and restrained, not a dark bream-like bar",
        String::new(),
    );
    let dm = row("damsel", 0.5);
    check(
        span(&dm) > 0.008 && dm.iter().copied().fold(f64::NEG_INFINITY, f64::max) < 0.18,
        "adult damselfish has light scale centres while remaining dark",
        format!("range {:.3}", span(&dm)),
    );
    let (fb, fbe) = (s("flyingfish", 0.5, 0.95), s("flyingfish", 0.5, 0.2));
    check(
        fb[2] > fb[0] * 2.0 && luma(fbe) > luma(fb) * 4.0 && span(&row("flyingfish", 0.6)) < 0.01,
        "flying fish keeps a plain blue back and silver belly",
        String::new(),
    );
    check(
        span(&row("shark", 0.65)) < 0.01,
        "sandbar shark stays unmarked instead of borrowing tropical stripes",
        String::new(),
    );
    let display = |c: f64| if c <= 0.0031308 { 12.92 * c } else { 1.055 * pow(c, 1.0 / 2.4) - 0.055 };
    let uw = |c: [f64; 3]| {
        let (k, f) = ([0.3, 0.65, 0.73], [0.08, 0.3, 0.38]);
        [0, 1, 2].map(|i| display(c[i] * k[i]) * 0.85 + f[i] * 0.15)
    };
    check(
        luma(uw(s("bream", 0.48, 0.55))) - luma(uw(s("bream", 0.745, 0.55))) > 0.18,
        "bream bands retain luminance contrast under shallow-water attenuation and fog",
        String::new(),
    );
    let l = |k: &str| fish_look(k).unwrap();
    check(
        l("bream").shape[0] > l("mackerel").shape[0] * 1.7 && l("damsel").profile[0] > l("mullet").profile[0],
        "deep-bodied bream and fork-tailed damselfish differ from streamlined mackerel and mullet",
        String::new(),
    );
    check(
        l("shark").tail[0] > l("shark").tail[1] * 2.0 && l("flyingfish").tail[1] > l("flyingfish").tail[0] * 1.5,
        "shark and flying fish retain opposite tail-lobe asymmetry",
        String::new(),
    );
    println!(
        "{passed}/{} fish appearance checks passed (of the bench's; its 6 on the production mesh, uniforms and shaders are the renderer's)",
        passed + failed
    );
    assert_eq!(failed, 0);
}

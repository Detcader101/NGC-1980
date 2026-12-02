//! units/naval/navkit.js's drawings against the JS (tools/golden/models/canvas-naval-navkit.mjs): drawStreak,
//! drawText, drawGlyphs, canvasTex and a DecalSheet's canvas after a run of draws, call for call.

use ngc_canvas::{Ctx2d, Measure, stub_measure};
use ngc_golden::{Acc, Golden, Tol, Value, f64_of};
use ngc_models_naval::navkit::{self as k, GlyphOpts, StreakOpts, TextOpts, rng};
use std::sync::Arc;

fn s(v: &Value) -> String {
    v.as_str().unwrap().to_string()
}

#[test]
fn tapes() {
    let g = Golden::load("models/canvas-naval-navkit.json");
    let mut acc = Acc::new("navkit: tapes", Tol::DEFAULT);
    let mut seen = std::collections::BTreeMap::<String, usize>::new();
    let measure: Measure = Arc::new(stub_measure);
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        let input = &case["input"];
        let f = input["fn"].as_str().unwrap();
        let a = input["args"].as_array().cloned().unwrap_or_default();
        let n = |i: usize| f64_of(&a[i]);
        let w = input["w"].as_u64().or(input["size"].as_u64()).unwrap() as u32;
        let h = input["h"].as_u64().or(input["size"].as_u64()).unwrap() as u32;
        let mut c = Ctx2d::new(w, h);
        let got = match f {
            "streak" => {
                k::draw_streak(&mut c, n(1), n(2), &mut rng(n(0)), &StreakOpts::default());
                c.into_tape().to_json()
            }
            "streakFull" => {
                let col = a[3].as_array().unwrap();
                let o = StreakOpts {
                    col: [f64_of(&col[0]), f64_of(&col[1]), f64_of(&col[2])],
                    a: n(4),
                    n: a[5].as_u64().unwrap() as usize,
                };
                k::draw_streak(&mut c, n(1), n(2), &mut rng(n(0)), &o);
                c.into_tape().to_json()
            }
            "text" => {
                k::draw_text(&mut c, n(1), n(2), &s(&a[0]), &TextOpts::default());
                c.into_tape().to_json()
            }
            "textFull" => {
                let o = &a[3];
                let (font, color, family, align) = (s(&o["font"]), s(&o["color"]), s(&o["family"]), s(&o["align"]));
                let shadow = o["shadow"].as_str().map(str::to_string);
                let opts = TextOpts {
                    font: &font,
                    color: &color,
                    shadow: shadow.as_deref(),
                    size: f64_of(&o["size"]),
                    align: &align,
                    family: &family,
                    stretch: f64_of(&o["stretch"]),
                };
                k::draw_text(&mut c, n(1), n(2), &s(&a[0]), &opts);
                c.into_tape().to_json()
            }
            "glyphs" => {
                k::draw_glyphs(&mut c, n(1), n(2), &mut rng(n(0)), &GlyphOpts::default());
                c.into_tape().to_json()
            }
            "glyphsFull" => {
                let color = s(&a[4]);
                let o = GlyphOpts { rows: a[3].as_u64().unwrap() as usize, color: &color };
                k::draw_glyphs(&mut c, n(1), n(2), &mut rng(n(0)), &o);
                c.into_tape().to_json()
            }
            "canvasTex" => k::canvas_tex(w as f64, h as f64, &measure, |c, cw, ch| {
                c.set_fill_style("#3d4044");
                c.fill_rect(0.0, 0.0, cw, ch);
                c.set_fill_style("#fff");
                c.fill_rect(cw / 3.0, ch / 3.0, cw / 7.0, ch / 9.0);
            })
            .to_json(),
            "sheet" => {
                let mut sheet =
                    k::DecalSheet::new(f64_of(&input["size"]), f64_of(&input["cols"]), f64_of(&input["rows"]));
                let mut rects = Vec::new();
                for d in input["draws"].as_array().unwrap() {
                    let (what, arg) = (s(&d[3]), d[4].clone());
                    let r = sheet.draw(
                        d[0].as_u64().unwrap() as usize,
                        f64_of(&d[1]),
                        f64_of(&d[2]),
                        &what.clone(),
                        move |x, w, h| match what.as_str() {
                            "text" => k::draw_text(x, w, h, arg.as_str().unwrap(), &TextOpts::default()),
                            "streak" => k::draw_streak(x, w, h, &mut rng(f64_of(&arg)), &StreakOpts::default()),
                            _ => k::draw_glyphs(x, w, h, &mut rng(f64_of(&arg)), &GlyphOpts::default()),
                        },
                    );
                    rects.push(serde_json::json!({ "u0": r.u0, "v0": r.v0, "u1": r.u1, "v1": r.v1 }));
                }
                serde_json::json!({ "rects": rects, "tape": sheet.tape(&measure).to_json() })
            }
            other => panic!("{name}: no port of {other}"),
        };
        *seen.entry(f.to_string()).or_default() += 1;
        acc.json(&got, &case["output"], name);
    }
    println!("navkit canvas: {} functions over {} cases: {seen:?}", seen.len(), seen.values().sum::<usize>());
    assert!(acc.report());
    assert_eq!(seen.len(), 8, "every exported function was replayed");
}

//! The ships' canvas textures against the JS (tools/golden/models/canvas-naval-<ship>.mjs): each ship built, then
//! every canvas its materials name drawn through `draw_canvas` and compared with the JS's tape call for call.

use ngc_canvas::{Measure, Tape, stub_measure};
use ngc_golden::{Acc, Golden, Tol, Value};
use std::sync::Arc;

fn measure() -> Measure {
    Arc::new(stub_measure)
}

/// Compares the named canvases of one ship with its golden: the names in creation order, then each tape.
fn check(golden: &str, label: &str, names: Vec<String>, draw: impl Fn(&str) -> Option<Tape>) {
    let g = Golden::load(golden);
    println!("{label}:");
    assert!(check_prefixed(&g, "", names, draw));
}

#[test]
fn albatross() {
    use ngc_models_naval::albatross::{AlbOpts, build_albatross};
    let a = build_albatross(1, AlbOpts::default());
    let m = measure();
    check("models/canvas-naval-albatross.json", "albatross canvases", a.canvas_names(), |n| a.draw_canvas(n, &m));
}

/// How many numbers a drawing takes from its generator: the generator's state after the drawing is the same as a
/// fresh one's after that many draws.
fn dice(seed: f64, draw: impl FnOnce(&mut ngc_models_naval::navkit::Lcg)) -> usize {
    use ngc_models_naval::navkit::rng;
    let mut r = rng(seed);
    draw(&mut r);
    let mut q = rng(seed);
    let mut n = 0;
    while q.0 != r.0 {
        q.f();
        n += 1;
        assert!(n < 10_000_000, "the generator never came back");
    }
    n
}

#[test]
fn albatross_deck_dice() {
    use ngc_canvas::Ctx2d;
    use ngc_models_naval::albatross::{DT_H, draw_deck, dt_w};
    let n = dice(42.0, |r| draw_deck(&mut Ctx2d::new(dt_w() as u32, DT_H as u32), dt_w(), DT_H, r));
    println!("deckTexture: {n} numbers from rng(42)");
    // patches 70 x 5, grit 26,000 x 5, tyre marks 90 x 6, oil 40 x 7, scuffs 160 x 6 (every scuff's z is on the deck)
    assert_eq!(n, 70 * 5 + 26000 * 5 + 90 * 6 + 40 * 7 + 160 * 6);
}

#[test]
fn kraken() {
    let k = ngc_models_naval::kraken::build_kraken();
    let m = measure();
    check("models/canvas-naval-kraken.json", "kraken canvases", k.canvas_names(), |n| k.draw_canvas(n, &m));
}

#[test]
fn kraken_deck_dice() {
    use ngc_canvas::Ctx2d;
    use ngc_models_naval::kraken::{DT_H, DT_W, draw_deck};
    let n = dice(81.0, |r| draw_deck(&mut Ctx2d::new(DT_W as u32, DT_H as u32), DT_W, DT_H, r));
    println!("kraken deckTexture: {n} numbers from rng(81)");
    // patches 90 x 5, grit 24,000 x 5, tyre marks 70 x 6, oil and soot 50 x 6
    assert_eq!(n, 90 * 5 + 24000 * 5 + 70 * 6 + 50 * 6);
}

#[test]
fn leviathan() {
    let l = ngc_models_naval::leviathan::build_leviathan();
    let m = measure();
    check("models/canvas-naval-leviathan.json", "leviathan canvases", l.canvas_names(), |n| l.draw_canvas(n, &m));
}

#[test]
fn containership() {
    let c = ngc_models_naval::containership::build_container_ship();
    let m = measure();
    check("models/canvas-naval-containership.json", "container ship canvases", c.canvas_names(), |n| {
        c.draw_canvas(n, &m)
    });
}

/// One model's canvases in a golden that holds several: the cases named `<prefix>...` (bar `steps`, a script). Each
/// canvas is compared on its own and reported (size, calls, values, bit-identical share); true when all pass.
fn check_prefixed(golden: &Golden, prefix: &str, names: Vec<String>, draw: impl Fn(&str) -> Option<Tape>) -> bool {
    let mut acc = Acc::new(&format!("{prefix}names"), Tol::DEFAULT);
    let order: Vec<String> = golden.case(&format!("{prefix}names"))["output"]["order"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().into())
        .collect();
    acc.eq(&names, &order, || format!("{prefix} canvas names"));
    let mut ok = acc.report();
    for case in golden.cases() {
        let Some(name) = case["name"].as_str().unwrap().strip_prefix(prefix) else { continue };
        if name == "names" || name == "steps" {
            continue;
        }
        let tape = draw(name).unwrap_or_else(|| panic!("{prefix}: no canvas {name}"));
        let mut acc = Acc::new(
            &format!("  {prefix}{name} {} x {}, {} calls", tape.width, tape.height, tape.ops.len()),
            Tol::DEFAULT,
        );
        acc.json(&tape.to_json(), &case["output"], name);
        ok &= acc.report();
    }
    assert!(draw("no such canvas").is_none());
    ok
}

#[test]
fn landing_craft() {
    use ngc_models_naval::lcac::build_lcac;
    use ngc_models_naval::lcm8::build_lcm8;
    use ngc_models_naval::rwkit::{StencilOpts, stencil_tex};
    let g = Golden::load("models/canvas-naval-landingcraft.json");
    let m = measure();
    for (num, prefix) in [(None, "lcm8/default/"), (Some("8-12"), "lcm8/8-12/"), (Some(""), "lcm8//")] {
        let l = build_lcm8(num);
        assert!(check_prefixed(&g, prefix, l.canvas_names(), |n| l.draw_canvas(n, &m)));
    }
    let c = build_lcac(Some("ᚱ⟟⋔ 04"));
    assert!(check_prefixed(&g, "lcac/tagged/", c.canvas_names(), |n| c.draw_canvas(n, &m)));
    let plain = build_lcac(None);
    assert!(plain.canvas_names().is_empty() && plain.draw_canvas("rw.stencil:ᚱ⟟⋔ 04:256x64", &m).is_none());
    // rwkit stencilTex on its own
    let mut acc = Acc::new("rwkit stencilTex", Tol::DEFAULT);
    let mut n = 0;
    for case in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("stencilTex#")) {
        let (text, o) = (case["input"]["text"].as_str().unwrap(), &case["input"]["o"]);
        let d = StencilOpts::default();
        let opts = StencilOpts {
            w: o["w"].as_u64().map_or(d.w, |v| v as u32),
            h: o["h"].as_u64().map_or(d.h, |v| v as u32),
            color: o["color"].as_str().unwrap_or(d.color),
            bg: o["bg"].as_str(),
            font: o["font"].as_str().unwrap_or(d.font),
            bars: o["bars"].as_bool().unwrap_or(d.bars),
        };
        acc.json(&stencil_tex(text, &opts, &m).to_json(), &case["output"], case["name"].as_str().unwrap());
        n += 1;
    }
    assert_eq!(n, 5);
    assert!(acc.report());
}

/// Whether a drawing reads any of the state `leak` (left by the drawing before it on the same canvas) before setting
/// it: the state is followed through the tape twice, once from a new context's and once from the leaked, and every
/// call that draws compares what it reads. `Err` names the first call that would draw differently.
fn reads_leaked_state(ops: &[Value], leak: &serde_json::Map<String, Value>) -> Result<(), String> {
    use std::collections::BTreeMap;
    let fresh: BTreeMap<String, Value> = [
        ("fillStyle", serde_json::json!("#000000")),
        ("strokeStyle", serde_json::json!("#000000")),
        ("lineWidth", serde_json::json!(1)),
        ("lineCap", serde_json::json!("butt")),
        ("lineJoin", serde_json::json!("miter")),
        ("miterLimit", serde_json::json!(10)),
        ("setLineDash", serde_json::json!([])),
        ("lineDashOffset", serde_json::json!(0)),
        ("font", serde_json::json!("10px sans-serif")),
        ("textAlign", serde_json::json!("start")),
        ("textBaseline", serde_json::json!("alphabetic")),
        ("globalAlpha", serde_json::json!(1)),
        ("globalCompositeOperation", serde_json::json!("source-over")),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let mut leaked = fresh.clone();
    for (k, v) in leak {
        assert!(leaked.contains_key(k), "leak of an untracked property {k}");
        leaked.insert(k.clone(), v.clone());
    }
    let (mut a, mut b) = (fresh, leaked);
    let (mut sa, mut sb) = (Vec::new(), Vec::new());
    const FILL: &[&str] = &["fillStyle", "globalAlpha", "globalCompositeOperation"];
    const STROKE: &[&str] = &[
        "strokeStyle",
        "lineWidth",
        "lineCap",
        "lineJoin",
        "miterLimit",
        "setLineDash",
        "lineDashOffset",
        "globalAlpha",
        "globalCompositeOperation",
    ];
    const TEXT: &[&str] = &["font", "textAlign", "textBaseline"];
    for (i, op) in ops.iter().enumerate() {
        let name = op[0].as_str().unwrap();
        let reads: Vec<&str> = match name {
            "save" => {
                sa.push(a.clone());
                sb.push(b.clone());
                continue;
            }
            "restore" => {
                if let (Some(x), Some(y)) = (sa.pop(), sb.pop()) {
                    (a, b) = (x, y);
                }
                continue;
            }
            k if a.contains_key(k) => {
                a.insert(k.to_string(), op[1].clone());
                b.insert(k.to_string(), op[1].clone());
                continue;
            }
            "fill" | "fillRect" => FILL.to_vec(),
            "stroke" | "strokeRect" => STROKE.to_vec(),
            "fillText" => [FILL, TEXT].concat(),
            "strokeText" => [STROKE, TEXT].concat(),
            _ => continue,
        };
        for k in reads {
            if a[k] != b[k] {
                return Err(format!(
                    "call {i} {name} reads {k}: {} on a new canvas, {} after the last drawing",
                    a[k], b[k]
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn bridge_faces() {
    use ngc_models_naval::bridgegear::{BridgeUnit, HelmState};
    use ngc_models_naval::shipgeo::{LIVE_FACES, create_bridge_live};
    let g = Golden::load("models/canvas-naval-bridgegear.json");
    let m = measure();
    let mut b = create_bridge_live();
    // as createBridgeLive leaves them
    assert!(check_prefixed(&g, "", b.canvas_names(), |n| b.draw_canvas(n, &m))); // as createBridgeLive leaves them
    // the update script: each redraw against the calls it added to the JS's canvases
    let input = &g.case("steps")["input"];
    let units: Vec<BridgeUnit> = input["U"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| BridgeUnit {
            yaw: u["yaw"].as_f64().unwrap(),
            speed: u["speed"].as_f64().unwrap(),
            deck_status: u.get("deckStatus").and_then(Value::as_str).map(str::to_string),
        })
        .collect();
    let mut acc = Acc::new("bridge faces (redrawn)", Tol::DEFAULT);
    let mut redraws = 0;
    for (i, (st, out)) in input["steps"]
        .as_array()
        .unwrap()
        .iter()
        .zip(g.case("steps")["output"]["steps"].as_array().unwrap())
        .enumerate()
    {
        let u = st[0].as_u64().map(|k| &units[k as usize]);
        let s = st[3]
            .as_object()
            .map(|s| HelmState { tel_v: s["telV"].as_f64().unwrap(), helm_v: s["helmV"].as_f64().unwrap() });
        let near = st[4].as_bool().unwrap();
        let redrawn = b.update_live(u, st[1].as_f64().unwrap(), st[2].as_f64().unwrap(), s, near);
        acc.eq(redrawn, out["redrawn"].as_bool().unwrap(), || format!("step {i}: redrawn"));
        let faces = out["faces"].as_object().unwrap();
        if !redrawn {
            assert!(faces.is_empty(), "step {i}: the JS drew without a redraw");
            continue;
        }
        redraws += 1;
        let names: Vec<String> = faces.keys().map(|k| format!("bridgegear.{k}")).collect();
        let mut live: Vec<String> = LIVE_FACES.iter().map(|s| s.to_string()).collect();
        live.sort();
        acc.eq(&names, &live, || format!("step {i}: the faces redrawn"));
        for (k, f) in faces {
            let tape = b.draw_canvas(&format!("bridgegear.{k}"), &m).unwrap();
            let want = serde_json::json!({ "width": f["width"], "height": f["height"], "ops": f["ops"] });
            acc.json(&tape.to_json(), &want, &format!("step {i} {k}"));
            // the JS draws over its last drawing: it must not read what that left
            reads_leaked_state(f["ops"].as_array().unwrap(), f["leak"].as_object().unwrap())
                .unwrap_or_else(|e| panic!("step {i} {k}: {e}"));
        }
    }
    println!("bridge faces: {redraws} redraws");
    assert!(acc.report());
    assert!(redraws >= 8);
}

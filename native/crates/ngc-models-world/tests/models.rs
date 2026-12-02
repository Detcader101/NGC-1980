//! The building and prop recipes against the JS (native/golden/models/world-models.json, exporter
//! tools/golden/models/world-models.mjs): every recipe built in its local frame on a fresh Geo with the item's
//! generator, arch on (trim into a second Geo) and off; both Geos' build() hash-equal, the returned points equal, the
//! generator left at the same place.

mod common;

use common::{Tally, item};
use ngc_core::jsmath as m;
use ngc_geo::worldkit::{Col, Geo, col};
use ngc_golden::{Golden, Value};
use ngc_models_world::arch::{self, AC, DoorOpts, Gutter, Rect, RoofOpts, RowOpts, WinOpts};
use ngc_models_world::{Rng, models as md, townkit as tk};
use ngc_world::layout::Item;
use std::f64::consts::PI;

/// What a recipe returned, as the JS value reads in JSON.
enum Ret {
    None,
    Pts(Vec<[f64; 3]>),
    Lamp([f64; 3]),
    Mast([f64; 3], [f64; 3]),
}

fn recipe(name: &str, g: &mut Geo, r: &mut Rng, it: &Item) -> Ret {
    let num = |k: &str| it.num(k);
    match name {
        "house" => Ret::Pts(md::house(g, r, it)),
        "cottage" => Ret::Pts(md::cottage(g, r, it)),
        "terrace" => Ret::Pts(md::terrace(g, r, it)),
        "church" => {
            md::church(g, r, it);
            Ret::Pts(vec![])
        }
        "petrol" => {
            md::petrol(g, r, it);
            Ret::Pts(vec![])
        }
        "barn" => {
            md::barn(g, r, it);
            Ret::Pts(vec![])
        }
        "openshed" => {
            md::open_shed(g, r, it);
            Ret::Pts(vec![])
        }
        "silo" => {
            md::silo(g, r, it);
            Ret::Pts(vec![])
        }
        "tractor" => {
            md::tractor(g, r);
            Ret::None
        }
        "boatshed" => {
            md::boat_shed(g, r, it);
            Ret::Pts(vec![])
        }
        "lighthouse" => Ret::Lamp(md::lighthouse(g, r, it)),
        "mast" => {
            let (t, gy) = md::mast(g, r, it);
            Ret::Mast(t, gy)
        }
        "quay" | "jetty" => {
            let sea = -m::max(1.0, num("drop") - num("y"));
            if name == "quay" {
                md::quay_wall(g, r, 8.4, num("drop"), PI / 2.0);
            }
            g.push(0.0, 0.15, if name == "quay" { 7.5 } else { 0.0 }, 0.0, 0.0, 0.0, 1.0);
            md::pier(g, r, num("len"), sea - 0.5);
            g.pop();
            Ret::None
        }
        "pots" => {
            md::lobster_pots(g, r, 10);
            Ret::None
        }
        "memorial" => {
            md::memorial(g, r);
            Ret::None
        }
        "bench" => {
            md::bench(g);
            Ret::None
        }
        "phone" => {
            tk::phone_k6(g);
            Ret::None
        }
        "post" => {
            tk::pillar_box(g);
            Ret::None
        }
        "shelter" => {
            md::bus_shelter(g);
            Ret::None
        }
        "lamp" => {
            tk::lamp_column(g);
            Ret::None
        }
        "sign" => {
            md::road_sign(g, r);
            Ret::None
        }
        "laundry" => {
            md::laundry(g, r, 6.0);
            Ret::None
        }
        "shed" => {
            md::shed(g, r, it);
            Ret::None
        }
        "woodpile" => {
            md::woodpile(g, r);
            Ret::None
        }
        "garage" => {
            md::garage_box(g, r, it);
            Ret::None
        }
        "car" => {
            let k = ["saloon", "hatch", "estate", "saloon", "mini"][((m::to_uint32(num("seed")) >> 3) % 5) as usize];
            tk::car2(g, r, ngc_models_world::hex(num("paint")), k);
            Ret::None
        }
        "pcar" => {
            tk::car2(
                g,
                r,
                ngc_models_world::hex(num("paint")),
                ngc_models_world::str_of(it, "kind").unwrap_or("saloon"),
            );
            Ret::None
        }
        "picnic" => {
            tk::picnic(g, r);
            Ret::None
        }
        "bin" => {
            tk::litter_bin(g);
            Ret::None
        }
        "psign" => {
            tk::post_sign(g, r, ngc_models_world::str_of(it, "kind").unwrap_or(""));
            Ret::None
        }
        "school" => {
            tk::school(g, r, it);
            Ret::None
        }
        "chapel" => {
            tk::chapel(g, r, it);
            Ret::None
        }
        "vhall" => {
            md::hall(g, r, it);
            Ret::Pts(vec![])
        }
        "parlour" => {
            tk::parlour(g, r, it);
            Ret::None
        }
        "office" => {
            tk::harbour_office(g, r, it);
            Ret::None
        }
        "slip" => {
            tk::slipway(g, r, num("len"), num("depth"));
            Ret::None
        }
        "crane" => {
            tk::hand_crane(g);
            Ret::None
        }
        "fishbox" => {
            tk::fish_boxes(g, r, 9);
            Ret::None
        }
        "nets" => {
            tk::net_heap(g, r);
            Ret::None
        }
        "fueltank" => {
            tk::fuel_tank(g);
            Ret::None
        }
        "hboat" => {
            let roll = (r.f() - 0.5) * 0.3;
            g.push(0.0, 0.15, 0.0, 0.0, 0.0, roll, 1.0);
            let l = ngc_models_world::or(num("L"), 4.2);
            tk::boat(g, r, l, l * 0.36, 0.66, None);
            g.pop();
            Ret::None
        }
        "buoy" => {
            tk::buoy(g, r);
            Ret::None
        }
        "balestack" => {
            tk::bale_stack(g, r);
            Ret::None
        }
        "muck" => {
            tk::muck_heap(g);
            Ret::None
        }
        "trough" => {
            tk::trough(g);
            Ret::None
        }
        "trailer" => {
            tk::trailer(g, r);
            Ret::None
        }
        "landrover" => {
            tk::land_rover(g, r, None);
            Ret::None
        }
        "churns" => {
            tk::churn_stand(g, r);
            Ret::None
        }
        "damageOverlay" => {
            tk::damage_overlay(g, r, it);
            Ret::None
        }
        "ruin" => {
            tk::ruin(g, r, it);
            Ret::None
        }
        _ => panic!("no recipe {name}"),
    }
}

fn c(h: u32) -> Col {
    col(h, 1.0)
}

/// The synthetic cases (the exporter's `syn` calls), by name.
#[allow(clippy::unit_arg)]
fn synthetic(name: &str, g: &mut Geo, r: &mut Rng) -> Ret {
    let none = |_: ()| Ret::None;
    match name {
        "car/saloon" => none(md::car(g, r, 0x8a2a20, Some("saloon"))),
        "car/hatch" => none(md::car(g, r, 0x8a2a20, Some("hatch"))),
        "car/estate" => none(md::car(g, r, 0x8a2a20, Some("estate"))),
        "car/undefined" => none(md::car(g, r, 0x8a2a20, None)),
        "bales/3" => none(md::bales(g, r, 3, None)),
        "bales/5" => none(md::bales(g, r, 5, Some(0xb0a040))),
        "phoneBox" => none(md::phone_box(g)),
        "lamp" => none(md::lamp(g)),
        "postBox" => none(md::post_box(g)),
        "pier/12" => none(md::pier(g, r, 12.0, -4.0)),
        "pier/30" => none(md::pier(g, r, 30.0, -6.5)),
        "quayWall" => none(md::quay_wall(g, r, 8.4, 3.2, 1.2)),
        "laundry/9" => none(md::laundry(g, r, 9.0)),
        "paneWin" => none(tk::pane_win(g, 0.4, 1.0, 2.5, 1.4, 2.4, 3, 4, None)),
        "paneWin/frame" => none(tk::pane_win(g, -1.0, 0.8, 0.0, 1.0, 1.2, 2, 2, Some(c(0x3a2c22)))),
        "landRover/paint" => none(tk::land_rover(g, r, Some(0x5a6a4a))),
        "boat/default" => none(tk::boat(g, r, 4.6, 1.6, 0.7, None)),
        "boat/paint" => none(tk::boat(g, r, 5.2, 1.9, 0.8, Some(0xe8e6dc))),
        "fishBoxes/14" => none(tk::fish_boxes(g, r, 14)),
        "lighthouse/h" => {
            Ret::Lamp(md::lighthouse(g, r, &Item::new("", f64::NAN, f64::NAN).n("drop", 0.8).n("h", 21.0)))
        }
        "mast/default" => {
            let (t, gy) = md::mast(g, r, &Item::new("", f64::NAN, f64::NAN).n("drop", 0.5));
            Ret::Mast(t, gy)
        }
        "barn/h" => {
            md::barn(g, r, &Item::new("", f64::NAN, f64::NAN).n("w", 14.0).n("d", 9.0).n("drop", 0.6).n("h", 7.2));
            Ret::Pts(vec![])
        }
        "arch/windowA" => {
            for (k, st) in ["sash", "case", "cot", "pict", "lancet"].iter().enumerate() {
                let kf = k as f64;
                arch::window_a(
                    g,
                    Rect { x0: kf * 1.5, x1: kf * 1.5 + 1.2, y0: 0.9, y1: 2.3 },
                    0.09,
                    &WinOpts {
                        wall: c(0xe6d6a8),
                        frame: AC.white,
                        style: st,
                        bars: Some(if k % 2 == 1 { [2.0, 2.0] } else { [3.0, 2.0] }),
                        sill: if k % 2 == 1 { Some(AC.sill) } else { None },
                        head: if k > 2 { Some(AC.stone) } else { None },
                        head_h: 0.2,
                        surround: if k % 2 == 1 { None } else { Some(AC.cream) },
                        seed: 1000.0 + kf,
                    },
                );
            }
            Ret::None
        }
        "arch/doorA" => {
            for (k, kind) in ["panel", "ledged", "glazed", "shop"].iter().enumerate() {
                let kf = k as f64;
                arch::door_a(
                    g,
                    kf * 1.6,
                    kf * 1.6 + 1.0,
                    2.1 + kf * 0.1,
                    0.09,
                    &DoorOpts {
                        wall: c(0xdcc0a8),
                        leaf: c(0x2f5a3a),
                        frame: if k % 2 == 1 { Some(AC.black) } else { None },
                        kind,
                        fan: if k % 2 == 1 { 0.0 } else { 0.3 },
                        arch: if k == 2 { Some(AC.white) } else { None },
                        step: k != 3,
                        hinge_r: k == 1,
                    },
                );
            }
            Ret::None
        }
        "arch/doorHood" => {
            arch::door_hood(g, 0.0, 2.25, 0.09, 1.0, "gable", AC.white, Some(c(0x4b515b)));
            arch::door_hood(g, 3.0, 2.25, 0.09, 1.0, "flat", AC.fascia_b, None);
            Ret::None
        }
        "arch/roofGable" => {
            arch::roof_gable(
                g,
                0.0,
                5.6,
                0.0,
                8.0,
                6.0,
                2.9,
                c(0x4b515b),
                Some(c(0xe9e5da)),
                0.35,
                &RoofOpts { no_pipes: true, ..RoofOpts::default() },
            );
            arch::roof_gable(
                g,
                12.0,
                3.0,
                0.0,
                6.0,
                5.0,
                2.0,
                c(0xa3553b),
                None,
                0.2,
                &RoofOpts { no_verge: true, gutter: Gutter::Off, barge: Some(AC.black), ..RoofOpts::default() },
            );
            Ret::None
        }
        "arch/roofHip" => {
            arch::roof_hip(g, 0.0, 5.6, 0.0, 9.0, 7.0, 2.8, c(0x575d66), 0.35, &RoofOpts::default());
            arch::roof_hip(
                g,
                14.0,
                3.0,
                0.0,
                6.0,
                6.0,
                2.2,
                c(0x8e4a33),
                0.3,
                &RoofOpts { gutter: Gutter::Off, ..RoofOpts::default() },
            );
            Ret::None
        }
        "arch/stackA" => {
            arch::stack_a(g, 0.0, 5.0, 0.0, 8.5, c(0x9a523e), 2, 0.82, 0.58, AC.pot);
            arch::stack_a(g, 2.0, 5.0, 0.0, 8.2, c(0x86463a), 1, 0.9, 0.62, AC.pot2);
            arch::stack_a(g, 4.0, 5.0, 0.0, 8.9, c(0xa0624a), 3, 0.9, 0.6, AC.pot);
            Ret::None
        }
        "arch/quoins" => {
            arch::quoins(g, 3.0, 2.5, 1.0, 0.25, 5.6, AC.cream);
            arch::quoins(g, -3.0, 2.5, -1.0, 0.25, 2.6, AC.stone);
            Ret::None
        }
        "arch/wallZ" => {
            let holes = [
                Rect { x0: -3.0, x1: -1.8, y0: 0.95, y1: 2.2 },
                Rect { x0: 0.5, x1: 1.5, y0: 0.25, y1: 2.1 },
                Rect { x0: -3.0, x1: -1.8, y0: 3.75, y1: 5.0 },
                Rect { x0: 2.0000004, x1: 3.1, y0: 3.75, y1: 5.0 },
            ];
            arch::wall_z(g, -4.0, 4.0, 0.0, 5.6, 2.5, &holes, c(0xe8e0c8));
            Ret::None
        }
        n if n.starts_with("car2/") => {
            let kind = n.split('/').nth(1).unwrap();
            tk::car2(g, r, 0x2e4a6e, kind);
            Ret::None
        }
        n if n.starts_with("postSign/") => {
            tk::post_sign(g, r, n.split('/').nth(1).unwrap());
            Ret::None
        }
        _ => panic!("no synthetic case {name}"),
    }
}

fn ret_ok(ret: &Ret, want: &Value) -> bool {
    let pt = |p: &[f64; 3], w: &Value| (0..3).all(|k| p[k] == w[k].as_f64().unwrap());
    match ret {
        Ret::None => want.is_null() || want.as_array().is_some_and(|a| a.is_empty()),
        Ret::Pts(v) => {
            let a = want.as_array().unwrap();
            a.len() == v.len() && v.iter().zip(a).all(|(p, w)| pt(p, w))
        }
        Ret::Lamp(p) => pt(p, &want["lamp"]),
        Ret::Mast(t, gy) => pt(t, &want["top"]) && pt(gy, &want["guys"]),
    }
}

/// A colour at Tol::DEFAULT (col()'s sRGB -> linear goes through pow: 1-ulp libm differences), its class exactly.
fn col_ok(cv: &Col, w: &Value) -> bool {
    let a = w.as_array().unwrap();
    let t = ngc_golden::Tol::DEFAULT;
    t.ok(cv.r, a[0].as_f64().unwrap())
        && t.ok(cv.g, a[1].as_f64().unwrap())
        && t.ok(cv.b, a[2].as_f64().unwrap())
        && cv.s as f64 == a[3].as_f64().unwrap()
}
fn opt_col_ok(cv: Option<Col>, w: &Value) -> bool {
    match cv {
        None => w.is_null(),
        Some(cv) => col_ok(&cv, w),
    }
}

#[test]
fn recipes_match_the_js() {
    let gold = Golden::load("models/world-models.json");
    let mut t = Tally::default();
    for case in gold.cases() {
        let name = case["name"].as_str().unwrap();
        let input = &case["input"];
        let out = &case["output"];
        let rname = input["recipe"].as_str().unwrap();
        match rname {
            "styleOf" => {
                let a = input["args"].as_array().unwrap();
                let wc = a[2].as_array().unwrap();
                let wall = Col {
                    r: wc[0].as_f64().unwrap(),
                    g: wc[1].as_f64().unwrap(),
                    b: wc[2].as_f64().unwrap(),
                    s: wc[3].as_f64().unwrap() as i32,
                };
                let st = arch::style_of(a[0].as_f64().unwrap(), wall, a[1].as_str().unwrap());
                let w = &out["style"];
                let bars = w["bars"].as_array().unwrap();
                let ok = st.win == w["win"].as_str().unwrap()
                    && col_ok(&st.frame, &w["frame"])
                    && st.bars[0] == bars[0].as_f64().unwrap()
                    && st.bars[1] == bars[1].as_f64().unwrap()
                    && col_ok(&st.sill, &w["sill"])
                    && opt_col_ok(st.head, &w["head"])
                    && st.head_h == w["headH"].as_f64().unwrap()
                    && opt_col_ok(st.surround, &w["surround"])
                    && col_ok(&st.fascia, &w["fascia"])
                    && col_ok(&st.gutter, &w["gutter"])
                    && opt_col_ok(st.quoins, &w["quoins"])
                    && st.band == w["band"].as_bool().unwrap()
                    && opt_col_ok(st.door_arch, &w["doorArch"])
                    && st.hood == w["hood"].as_str();
                t.cases += 1;
                t.check(ok, || format!("{name}: style {st:?}"));
                continue;
            }
            "rowPos" => {
                let rows = [
                    arch::row_pos(-3.4, 3.4, 2, 2.8, &RowOpts { skip: Some(0.4), ..RowOpts::default() }),
                    arch::row_pos(-2.0, 2.0, 1, 3.0, &RowOpts { spacing: 2.4, w: 0.8, h: 0.95, sill: 0.9, skip: None }),
                    arch::row_pos(-6.0, 6.0, 3, 3.0, &RowOpts::default()),
                ];
                for (k, row) in rows.iter().enumerate() {
                    let w = out["rows"][k].as_array().unwrap();
                    let ok = row.len() == w.len()
                        && row.iter().zip(w).all(|(h, w)| {
                            h.x0 == w["x0"].as_f64().unwrap()
                                && h.x1 == w["x1"].as_f64().unwrap()
                                && h.y0 == w["y0"].as_f64().unwrap()
                                && h.y1 == w["y1"].as_f64().unwrap()
                                && h.f as u64 == w["f"].as_u64().unwrap()
                                && h.i as u64 == w["i"].as_u64().unwrap()
                                && h.cx == w["cx"].as_f64().unwrap()
                        });
                    t.check(ok, || format!("{name}: row {k}"));
                }
                t.cases += 1;
                continue;
            }
            "roofHex" => {
                for e in out["hex"].as_array().unwrap() {
                    let it = item(&e[0]);
                    arch::set_arch(true);
                    let a = md::roof_hex(&it);
                    arch::set_arch(false);
                    let b = md::roof_hex(&it);
                    t.check(a as u64 == e[1].as_u64().unwrap() && b as u64 == e[2].as_u64().unwrap(), || {
                        format!("{name}: roofHex {a:x} {b:x}")
                    });
                }
                t.cases += 1;
                continue;
            }
            _ => {}
        }
        let arch_on = input["arch"].as_bool().unwrap();
        let seed =
            if input["item"].is_object() { item(&input["item"]).num("seed") } else { input["seed"].as_f64().unwrap() };
        arch::set_arch(arch_on);
        let mut g = Geo::new();
        if arch_on {
            g.trim = Some(Box::new(Geo::new()));
        }
        let mut r = Rng::new(seed);
        let ret = if input["item"].is_object() {
            let it = item(&input["item"]);
            recipe(rname, &mut g, &mut r, &it)
        } else {
            synthetic(name, &mut g, &mut r)
        };
        let next = [r.f(), r.f()];
        arch::set_arch(false);
        t.cases += 1;
        let trim = g.trim.take();
        t.geo(&format!("{name} near"), &g.build(), &out["g"]);
        if let Some(tg) = trim {
            t.geo(&format!("{name} trim"), &tg.build(), &out["t"]);
        }
        t.check(g.stack.is_empty(), || format!("{name}: transform stack left at {}", g.stack.len()));
        t.check(ret_ok(&ret, &out["ret"]), || format!("{name}: returned value differs from {}", out["ret"]));
        let wn = out["next"].as_array().unwrap();
        t.check(next[0] == wn[0].as_f64().unwrap() && next[1] == wn[1].as_f64().unwrap(), || {
            format!("{name}: the generator drew a different number of values")
        });
    }
    t.finish("world-models");
}

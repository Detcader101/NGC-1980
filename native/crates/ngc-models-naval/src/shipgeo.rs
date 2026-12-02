//! `game/js/interiors/shipgeo.js` `buildShipGeo(INT)` and `helmWheelGeo()`, with `interiors/bridgegear.js`
//! `bridgeStatic(g)`: the ALBATROSS interior plan ([`crate::shipint`]) as one vertex-coloured world-kit geometry in
//! the ship frame (`ngc_geo::worldkit::Geo`): bulkheads inset inside the model's skin, window bands, deck plates, the
//! inclined ladders as steps, the hangar's deckhead with its beams and lights, the bridge's false deckhead and
//! cableways, and the fittings (the Ouija board, consoles, ready-room chairs, the steering stand and the lee helm, the
//! air boss's chairs, spare engines, tractors, tool boxes, fire stations...).
//!
//! interiors.js draws the build with the world material (`geoFrom`, render order -3): the program does the same with
//! the [`GeoBuild`]. The recipes the plan never places (`helm`, `telegraph`) are not ported; `chartTable` uses
//! furniture.js `RECIPES.counter`, ported here.

use crate::shipint::{Furn, IntPlan, hangar};
use ngc_core::jsmath as m;
use ngc_geo::worldkit::{Col, Geo, GeoBuild, col, shade};
use std::f64::consts::PI;

fn c(h: u32) -> Col {
    col(h, 1.0)
}

struct Pal {
    grey: Col,
    grey_d: Col,
    dark: Col,
    black: Col,
    white: Col,
    yel: Col,
    red: Col,
    green: Col,
    brass: Col,
    tan: Col,
    leather: Col,
    blue: Col,
    bluegrey: Col,
    panel: Col,
    vinyl: Col,
}

fn pal() -> Pal {
    // module-load order of shipgeo.js's constants (kit.js col() caches by key: the order cannot change a value)
    Pal {
        grey: c(0x8c9296),
        grey_d: c(0x5a5f63),
        dark: c(0x1e2022),
        black: c(0x121314),
        white: c(0xe6e6e0),
        yel: c(0xd8b21e),
        red: c(0xa8231b),
        green: c(0x3a7a3a),
        brass: c(0xb08a3a),
        tan: c(0x8a6a48),
        leather: c(0x3a2a1e),
        blue: c(0x2a4a8a),
        bluegrey: c(0x6f8794),
        panel: c(0x2a3036),
        vinyl: c(0x34425e),
    }
}

/// `g.box(x, y0, z, w, h, d, color)` (skip 1: no bottom face).
fn bx(g: &mut Geo, x: f64, y0: f64, z: f64, w: f64, h: f64, d: f64, color: Col) {
    g.box_(x, y0, z, w, h, d, color, 1, None);
}
/// `g.box(..., skip)`
#[allow(clippy::too_many_arguments)]
fn bxs(g: &mut Geo, x: f64, y0: f64, z: f64, w: f64, h: f64, d: f64, color: Col, skip: u32) {
    g.box_(x, y0, z, w, h, d, color, skip, None);
}
/// `g.cyl(x, y0, z, r, h, seg, color)` (caps 2, r1 = r).
#[allow(clippy::too_many_arguments)]
fn cy(g: &mut Geo, x: f64, y0: f64, z: f64, r: f64, h: f64, seg: usize, color: Col) {
    g.cyl(x, y0, z, r, h, seg, color, 2, r, None);
}
#[allow(clippy::too_many_arguments)]
fn cyc(g: &mut Geo, x: f64, y0: f64, z: f64, r: f64, h: f64, seg: usize, color: Col, caps: u32) {
    g.cyl(x, y0, z, r, h, seg, color, caps, r, None);
}
fn push(g: &mut Geo, x: f64, y: f64, z: f64, yaw: f64, pitch: f64) {
    g.push(x, y, z, yaw, pitch, 0.0, 1.0);
}

/// furniture.js `RECIPES.counter(g, { w, c })` (no till).
fn counter(g: &mut Geo, w: f64, cc: u32) {
    let wood_l = c(0x9a7a50);
    let k = c(cc);
    bx(g, 0.0, 0.0, 0.0, w, 0.92, 0.6, k);
    bx(g, 0.0, 0.92, 0.0, w + 0.05, 0.04, 0.65, wood_l);
    bxs(g, 0.0, 0.1, 0.302, w - 0.1, 0.7, 0.01, shade(k, 1.15), 1);
    bx(g, w / 2.0 - 0.4, 0.96, 0.0, 0.35, 0.06, 0.25, c(0xd8d0c0));
    bx(g, 0.1, 0.96, 0.1, 0.25, 0.25, 0.2, c(0xc8a050));
}

fn captain_chair(g: &mut Geo, p: &Pal) {
    let v = p.vinyl;
    bx(g, 0.0, 0.0, 0.0, 0.4, 0.75, 0.4, p.grey_d);
    bx(g, 0.0, 0.75, 0.0, 0.65, 0.14, 0.6, v);
    bx(g, 0.0, 0.85, -0.28, 0.65, 0.7, 0.1, v);
    bx(g, 0.0, 1.55, -0.3, 0.5, 0.06, 0.06, c(0xe6e2d2));
    for s in [-1.0f64, 1.0] {
        bx(g, s * 0.3, 0.89, 0.0, 0.08, 0.2, 0.55, v);
    }
    bx(g, 0.0, 0.35, 0.3, 0.5, 0.05, 0.25, p.grey_d);
}

/// `S[k](g, o)`: the fitting recipes (each at its origin, facing +z). Returns false for a kind it has no recipe for.
fn recipe(g: &mut Geo, p: &Pal, k: &str, ow: Option<f64>) -> bool {
    let w_or = |d: f64| match ow {
        Some(w) if w != 0.0 => w,
        _ => d,
    };
    match k {
        "ouija" => {
            bx(g, 0.0, 0.0, 0.0, 1.9, 0.9, 3.8, p.grey_d);
            bx(g, 0.0, 0.9, 0.0, 2.0, 0.05, 3.9, c(0x2a2e30));
            push(g, 0.0, 0.95, 0.0, 0.0, 0.0);
            bxs(g, 0.0, 0.0, 0.0, 1.4, 0.01, 3.4, c(0x5a5e60), 1);
            bxs(g, 0.42, 0.01, -0.2, 0.32, 0.01, 0.55, p.grey, 1);
            for i in 0..9 {
                let x = -0.5 + (i % 3) as f64 * 0.35;
                let z = -1.4 + (i / 3) as f64 * 0.9;
                push(g, x, 0.012, z, (i as f64 * 0.7) % 1.2, 0.0);
                bxs(g, 0.0, 0.0, 0.0, 0.2, 0.012, 0.3, if i % 4 != 0 { p.white } else { c(0xe8d8a0) }, 1);
                bxs(g, 0.0, 0.012, 0.0, 0.03, 0.02, 0.03, [p.red, p.green, p.yel, p.blue][i % 4], 1);
                g.pop();
            }
            g.pop();
        }
        "shipChair" => {
            cy(g, 0.0, 0.0, 0.0, 0.25, 0.05, 6, p.dark);
            cyc(g, 0.0, 0.05, 0.0, 0.04, 0.4, 5, p.grey_d, 0);
            bx(g, 0.0, 0.45, 0.0, 0.45, 0.08, 0.45, p.leather);
            bx(g, 0.0, 0.53, -0.2, 0.45, 0.45, 0.06, p.leather);
        }
        "plotBoard" => {
            let w = w_or(3.0);
            bx(g, 0.0, 0.6, 0.0, w, 1.6, 0.05, c(0x2a3a3a));
            bxs(g, 0.0, 0.65, 0.03, w - 0.1, 1.5, 0.01, c(0x5a7a7a), 1);
            for i in 0..8 {
                bxs(
                    g,
                    -w / 2.0 + 0.3 + (i % 4) as f64 * (w - 0.6) / 3.0,
                    1.0 + (i / 4) as f64 * 0.5,
                    0.045,
                    0.5,
                    0.04,
                    0.005,
                    if i % 3 != 0 { p.yel } else { c(0xff8a3a) },
                    1,
                );
            }
        }
        "console" => {
            let w = w_or(1.6);
            bx(g, 0.0, 0.0, 0.0, w, 0.95, 0.6, p.grey_d);
            push(g, 0.0, 0.95, 0.05, 0.0, -0.5);
            bx(g, 0.0, 0.0, 0.0, w, 0.04, 0.5, c(0x30353a));
            let n = (w / 0.3).floor() as usize;
            for i in 0..n {
                cy(
                    g,
                    -w / 2.0 + 0.2 + i as f64 * 0.3,
                    0.04,
                    0.0,
                    0.07,
                    0.01,
                    8,
                    if i % 3 != 0 { p.white } else { c(0x8af0a0) },
                );
            }
            g.pop();
        }
        "phones" => {
            bx(g, 0.0, 0.0, 0.0, 0.3, 0.4, 0.15, p.grey_d);
            bx(g, 0.0, 0.1, 0.09, 0.12, 0.22, 0.06, p.black);
        }
        "readyChair" => {
            bx(g, 0.0, 0.42, 0.0, 0.62, 0.14, 0.6, c(0x4a2a1a));
            bx(g, 0.0, 0.5, -0.28, 0.62, 0.62, 0.12, c(0x4a2a1a));
            for s in [-1.0f64, 1.0] {
                bx(g, s * 0.3, 0.42, 0.0, 0.06, 0.28, 0.6, c(0x3a2014));
            }
            bx(g, 0.0, 0.0, 0.0, 0.5, 0.42, 0.5, p.black);
            bx(g, 0.28, 0.66, 0.15, 0.3, 0.03, 0.35, p.tan);
        }
        "statusBoard" => {
            let w = w_or(4.0);
            bx(g, 0.0, 0.8, 0.0, w, 1.4, 0.05, p.black);
            for r in 0..6 {
                for cc in 0..4 {
                    bxs(
                        g,
                        -w / 2.0 + 0.4 + cc as f64 * (w - 0.8) / 3.0,
                        1.0 + r as f64 * 0.2,
                        0.03,
                        0.7,
                        0.04,
                        0.005,
                        if cc != 0 { p.white } else { p.yel },
                        1,
                    );
                }
            }
            bx(g, 0.0, 2.25, 0.02, 1.2, 0.25, 0.02, c(0x8a2a1a));
        }
        "tvSet" => {
            bx(g, 0.0, 0.0, 0.0, 0.55, 0.45, 0.45, c(0x2a2a2a));
            bxs(g, 0.0, 0.06, 0.226, 0.42, 0.32, 0.01, c(0x3a5050), 1);
            bx(g, 0.0, -0.3, -0.1, 0.1, 0.3, 0.1, p.grey_d);
        }
        "plotTable" => {
            bx(g, 0.0, 0.0, 0.0, 1.6, 0.9, 2.4, p.grey_d);
            bx(g, 0.0, 0.9, 0.0, 1.6, 0.06, 2.4, c(0x7a9aa8));
            bxs(g, 0.0, 0.96, 0.0, 1.4, 0.005, 2.2, c(0xc8d8d8), 1);
            for i in 0..6 {
                bxs(
                    g,
                    -0.5 + (i % 3) as f64 * 0.5,
                    0.97,
                    -0.6 + (i / 3) as f64 * 1.1,
                    0.06,
                    0.02,
                    0.06,
                    if i % 2 != 0 { p.red } else { p.blue },
                    1,
                );
            }
        }
        "flagChair" | "captainChair" => captain_chair(g, p),
        "radarRepeater" => {
            bx(g, 0.0, 0.0, 0.0, 0.7, 1.0, 0.7, p.grey_d);
            push(g, 0.0, 1.0, 0.0, 0.0, -0.35);
            cyc(g, 0.0, 0.0, 0.0, 0.3, 0.08, 14, p.black, 2);
            cyc(g, 0.0, 0.08, 0.0, 0.27, 0.005, 14, c(0x1a5a2a), 2);
            g.pop();
            bx(g, 0.0, 1.0, 0.36, 0.7, 0.2, 0.06, p.grey_d);
        }
        "chartTable" => {
            counter(g, 1.6, 0x5a5f63);
            bxs(g, 0.0, 0.97, 0.0, 1.4, 0.005, 0.5, c(0xe0d8b8), 1);
            bxs(g, 0.3, 0.98, 0.05, 0.4, 0.01, 0.03, p.brass, 1);
        }
        "binocs" => {
            cyc(g, 0.0, 0.0, 0.0, 0.1, 1.15, 6, p.grey_d, 0);
            push(g, 0.0, 1.25, 0.0, 0.0, 0.15);
            for s in [-1.0f64, 1.0] {
                push(g, s * 0.09, 0.0, 0.0, 0.0, PI / 2.0);
                cy(g, 0.0, -0.25, 0.0, 0.07, 0.5, 8, p.black);
                g.pop();
            }
            g.pop();
        }
        "sillConsole" => {
            let w = w_or(4.6);
            bx(g, 0.0, 0.0, -0.05, w, 0.78, 0.5, p.bluegrey);
            push(g, 0.0, 0.78, 0.2, 0.0, 0.61);
            bx(g, 0.0, 0.0, -0.19, w, 0.04, 0.42, p.panel);
            g.pop();
            bx(g, 0.0, 1.0, -0.2, w, 0.08, 0.3, p.bluegrey);
            bx(g, 0.0, 0.06, 0.21, w, 0.06, 0.04, p.black);
        }
        "leeHelm" => {
            bx(g, 0.0, 0.0, 0.0, 0.95, 0.85, 0.45, p.bluegrey);
            push(g, 0.0, 0.85, 0.05, 0.0, 0.35);
            bx(g, 0.0, 0.0, 0.0, 0.95, 0.05, 0.5, p.panel);
            g.pop();
            bx(g, 0.0, 0.86, -0.24, 0.95, 0.42, 0.06, p.bluegrey);
        }
        "helmStand" => {
            bx(g, 0.0, 0.0, -0.05, 0.55, 0.9, 0.42, p.bluegrey);
            push(g, 0.0, 0.9, -0.05, 0.0, 0.45);
            bx(g, 0.0, 0.0, 0.0, 0.6, 0.06, 0.5, p.panel);
            g.pop();
            bx(g, 0.0, 0.94, -0.28, 0.6, 0.32, 0.08, p.bluegrey);
            cyc(g, 0.0, 0.95, 0.2, 0.06, 0.12, 8, p.grey_d, 0);
        }
        "pelorus" => {
            cyc(g, 0.0, 0.0, 0.0, 0.09, 1.05, 8, p.grey_d, 0);
            cyc(g, 0.0, 1.05, 0.0, 0.2, 0.12, 12, p.brass, 3);
            cyc(g, 0.0, 1.17, 0.0, 0.18, 0.01, 12, p.white, 2);
            bx(g, 0.0, 1.24, 0.0, 0.42, 0.03, 0.04, p.black);
        }
        "bossChair" => {
            cy(g, 0.0, 0.0, 0.0, 0.28, 0.05, 8, p.dark);
            cyc(g, 0.0, 0.05, 0.0, 0.06, 0.75, 6, p.grey_d, 0);
            bx(g, 0.0, 0.42, 0.12, 0.5, 0.04, 0.2, p.grey_d);
            bx(g, 0.0, 0.8, 0.0, 0.56, 0.12, 0.52, p.vinyl);
            bx(g, 0.0, 0.9, -0.25, 0.56, 0.62, 0.1, p.vinyl);
            for s in [-1.0f64, 1.0] {
                bx(g, s * 0.27, 1.0, 0.0, 0.07, 0.06, 0.45, p.vinyl);
            }
        }
        "priflyConsole" => {
            let w = w_or(4.0);
            bx(g, 0.0, 0.0, 0.0, w, 0.6, 0.45, c(0x7f9a86));
            push(g, 0.0, 0.6, 0.05, 0.0, 0.5);
            bx(g, 0.0, 0.0, 0.0, w, 0.04, 0.45, p.panel);
            g.pop();
        }
        "hdcBooth" => {
            bx(g, 0.0, 0.0, 0.0, 3.0, 1.0, 2.2, p.grey);
            bx(g, 0.0, 2.3, 0.0, 3.0, 0.3, 2.2, p.grey);
            for [x, z] in [[-1.45, -1.05], [1.45, -1.05], [-1.45, 1.05], [1.45, 1.05]] {
                bx(g, x, 1.0, z, 0.1, 1.3, 0.1, p.grey_d);
            }
            bx(g, 0.0, 1.0, 1.0, 2.8, 0.04, 0.3, p.grey_d);
            bx(g, -0.6, 1.04, 0.95, 0.5, 0.3, 0.2, c(0x30353a));
            bx(g, 0.0, 1.0, 1.08, 2.9, 1.3, 0.02, c(0x3a5060));
            bx(g, 0.9, 2.62, 0.0, 1.2, 0.3, 0.05, p.yel);
        }
        "engineStand" => {
            bx(g, 0.0, 0.0, 0.0, 1.2, 0.5, 4.0, p.yel);
            for z in [-1.4, 1.4] {
                bx(g, -0.4, 0.5, z, 0.1, 0.55, 0.1, p.yel);
                bx(g, 0.4, 0.5, z, 0.1, 0.55, 0.1, p.yel);
            }
            push(g, 0.0, 1.15, 0.0, 0.0, PI / 2.0);
            g.cyl(0.0, -1.9, 0.0, 0.45, 3.8, 12, c(0x6a6e70), 3, 0.42, Some(p.dark));
            g.cyl(0.0, 1.9, 0.0, 0.38, 0.3, 12, c(0x2a2a2a), 0, 0.3, None);
            g.pop();
            for s in [-1.0f64, 1.0] {
                cy(g, s * 0.5, 0.0, 1.8, 0.1, 0.12, 8, p.black);
            }
        }
        "tilly" => {
            bx(g, 0.0, 0.3, 0.0, 2.2, 1.2, 3.0, p.yel);
            bx(g, 0.0, 1.5, -0.6, 1.2, 0.9, 1.0, c(0x30353a));
            for [x, z] in [[-1.1, -1.1], [1.1, -1.1], [-1.1, 1.1], [1.1, 1.1]] {
                cyc(g, x, 0.0, z, 0.35, 0.35, 10, p.black, 2);
            }
            g.strut([0.0, 1.5, 0.6], [0.0, 2.6, -2.0], 0.18, p.yel);
            g.strut([0.0, 2.6, -2.0], [0.0, 1.6, -2.3], 0.03, p.dark);
        }
        "tractor" => {
            bx(g, 0.0, 0.25, 0.0, 1.6, 0.6, 2.8, p.yel);
            bx(g, 0.0, 0.85, 0.7, 0.9, 0.35, 0.6, p.yel);
            bx(g, 0.0, 0.85, -0.6, 0.6, 0.12, 0.5, p.black);
            for [x, z] in [[-0.75, -1.0], [0.75, -1.0], [-0.75, 1.0], [0.75, 1.0]] {
                g.push(x, 0.27, z, 0.0, 0.0, PI / 2.0, 1.0);
                cy(g, 0.0, -0.12, 0.0, 0.27, 0.24, 10, p.black);
                g.pop();
            }
            bx(g, 0.0, 0.4, -1.55, 0.3, 0.15, 0.4, p.dark);
        }
        "toolbox" => {
            bx(g, 0.0, 0.1, 0.0, 1.0, 0.9, 0.55, p.red);
            for i in 0..5 {
                bxs(g, 0.0, 0.2 + i as f64 * 0.16, 0.28, 0.9, 0.12, 0.01, shade(p.red, 1.2), 1);
            }
            for s in [-1.0f64, 1.0] {
                cy(g, s * 0.4, 0.0, 0.15, 0.06, 0.1, 6, p.black);
            }
            bx(g, 0.0, 1.0, 0.0, 1.0, 0.04, 0.55, c(0x9a9a9a));
        }
        "drums" => {
            let cs = [c(0x2a5a8a), c(0x3a6a3a), c(0xa82a1a), c(0x2a5a8a)];
            for i in 0..4 {
                cyc(g, (i % 2) as f64 * 0.62 - 0.31, 0.0, (i / 2) as f64 * 0.62 - 0.31, 0.29, 0.88, 10, cs[i], 2);
            }
        }
        "crates" => {
            bx(g, -0.5, 0.0, 0.0, 1.2, 0.9, 1.3, c(0x6a6a48));
            bx(g, 0.65, 0.0, 0.1, 0.9, 1.2, 1.1, c(0x5a5e3e));
            bx(g, -0.45, 0.9, 0.05, 0.9, 0.6, 1.0, c(0x7a7a58));
            for x in [-0.5, 0.65] {
                bxs(g, x, 0.5, 0.66, 0.5, 0.12, 0.01, p.white, 1);
            }
        }
        "fireStation" => {
            bx(g, 0.0, 0.9, 0.0, 1.0, 1.1, 0.2, p.red);
            cyc(g, 0.0, 1.0, 0.12, 0.35, 0.18, 12, p.red, 3);
            cy(g, 0.35, 0.2, 0.15, 0.12, 0.6, 8, p.red);
            bxs(g, 0.0, 2.1, 0.02, 0.8, 0.18, 0.02, p.white, 1);
        }
        _ => return false,
    }
    true
}

/// `wheel(g)`: the steering stand's wheel round its hub (the origin), in the x-y plane: turn it about z.
fn wheel(g: &mut Geo, p: &Pal) {
    let r = 0.25;
    push(g, 0.0, 0.0, 0.0, 0.0, PI / 2.0);
    for i in 0..6 {
        let a = i as f64 * PI / 3.0;
        g.strut([0.0, 0.0, 0.0], [m::cos(a) * r, 0.0, m::sin(a) * r], 0.02, p.brass);
        g.strut(
            [m::cos(a) * r, 0.0, m::sin(a) * r],
            [m::cos(a) * (r + 0.07), 0.0, m::sin(a) * (r + 0.07)],
            0.028,
            p.black,
        );
    }
    for i in 0..16 {
        let a = i as f64 * PI / 8.0;
        let b = (i + 1) as f64 * PI / 8.0;
        g.strut([m::cos(a) * r, 0.0, m::sin(a) * r], [m::cos(b) * r, 0.0, m::sin(b) * r], 0.028, p.black);
    }
    cyc(g, 0.0, -0.04, 0.0, 0.05, 0.08, 8, p.brass, 2);
    g.pop();
}

/// `helmWheelGeo()`: the wheel alone (helm.js turns it; placed at [`IntPlan::wheel_at`]).
pub fn helm_wheel_geo() -> Geo {
    let p = pal();
    let mut g = Geo::new();
    wheel(&mut g, &p);
    g
}

/// The bridge (tower frame) for bridgeStatic.
const BTX: f64 = 10.5;
const BTZ: f64 = 6.0;
const BDK: f64 = 8.0;
const FL: f64 = 9.1;
/// `BRIDGE_DECKHEAD`: the false deckhead above the bridge deck (m).
pub const BRIDGE_DECKHEAD: f64 = 2.65;
/// `PRIFLY_FL`
pub const PRIFLY_FL: f64 = 13.3;
const HATCH: [f64; 4] = [1.55, 2.45, 2.95, 3.9];

/// bridgegear.js `bridgeStatic(g)`: the bridge's deckhead, cableways, fire main, lights, fans, window posts.
pub fn bridge_static(g: &mut Geo) {
    let bxx = |x: f64| BTX + x;
    let byy = |y: f64| BDK + y;
    let bzz = |z: f64| BTZ + z;
    let y = byy(FL + BRIDGE_DECKHEAD);
    let (x0, x1, z0, z1) = (bxx(-2.35), bxx(2.35), bzz(-5.85), bzz(3.85));
    let head = c(0x7d8c92);
    let cable = c(0x3c4044);
    let cable2 = c(0x5f6a70);
    let red = c(0xb02a20);
    let lamp = c(0xf4f2e6);
    let fan = c(0x6a7276);
    let (hx0, hx1, hz0, hz1) = (bxx(HATCH[0]), bxx(HATCH[1]), bzz(HATCH[2]), bzz(HATCH[3]));
    let plate = |g: &mut Geo, a: f64, b: f64, cc: f64, d: f64| {
        if b - a > 0.01 && d - cc > 0.01 {
            g.quad([a, y, d], [a, y, cc], [b, y, cc], [b, y, d], head);
        }
    };
    plate(g, x0, hx0, z0, z1);
    plate(g, hx1, x1, z0, z1);
    plate(g, hx0, hx1, z0, hz0);
    plate(g, hx0, hx1, hz1, z1);
    // the trunk's wall up to the roof
    g.box_(
        (hx0 + hx1) / 2.0,
        y,
        hz0 - 0.02,
        hx1 - hx0,
        13.05 - (FL + BRIDGE_DECKHEAD) + BDK - BDK,
        0.04,
        head,
        0,
        None,
    );
    let mut z = z0 + 0.45;
    while z < z1 {
        g.box_((x0 + x1) / 2.0, y - 0.16, z, x1 - x0, 0.16, 0.1, head, 1, None);
        z += 0.9;
    }
    for (cx, w, cc) in [(-1.6, 0.36, cable), (-0.9, 0.22, cable2), (0.2, 0.42, cable), (1.0, 0.2, cable2)] {
        g.box_(bxx(cx), y - 0.3, (z0 + z1) / 2.0 - 0.4, w, 0.1, z1 - z0 - 1.2, cc, 0, None);
        let mut z = z0 + 0.6;
        while z < z1 - 1.0 {
            g.box_(bxx(cx), y - 0.34, z, w + 0.06, 0.04, 0.03, c(0x9aa4a8), 0, None);
            z += 0.9;
        }
    }
    // the fire main, its valve and the hose rack
    g.push(bxx(-2.12), y - 0.22, (z0 + z1) / 2.0, 0.0, PI / 2.0, 0.0, 1.0);
    g.cyl(0.0, -(z1 - z0) / 2.0, 0.0, 0.06, z1 - z0, 8, red, 0, 0.06, None);
    g.pop();
    g.cyl(bxx(-2.12), y - 0.5, bzz(-2.0), 0.08, 0.3, 8, red, 2, 0.08, None);
    g.box_(bxx(-1.2), byy(FL + 1.1), bzz(3.78), 0.5, 0.5, 0.08, red, 1, None);
    // light boxes, fans, speakers
    for lx in [-1.2, 1.2] {
        let mut z = -5.0;
        while z < 3.5 {
            g.box_(bxx(lx), y - 0.2, bzz(z), 0.3, 0.12, 1.2, c(0x9aa0a4), 1, None);
            g.box_(bxx(lx), y - 0.205, bzz(z), 0.24, 0.01, 1.1, lamp, 0, None);
            z += 2.2;
        }
    }
    for lx in [-1.7, 0.0, 1.7] {
        let fy = byy(FL + 2.42);
        let fz = bzz(-5.62);
        g.cyl(bxx(lx), fy - 0.02, fz + 0.05, 0.03, 0.12, 6, fan, 0, 0.03, None);
        g.push(bxx(lx), fy - 0.14, fz + 0.14, 0.0, PI / 2.0 + 0.5, 0.0, 1.0);
        g.cyl(0.0, 0.0, 0.0, 0.17, 0.06, 12, fan, 2, 0.17, None);
        g.pop();
    }
    for [lx, lz] in [[-2.15, 0.6], [2.15, -2.0]] {
        g.box_(bxx(lx), y - 0.45, bzz(lz), 0.2, 0.28, 0.28, c(0x5a6266), 1, None);
    }
    // the window frames' corner posts, the sill's grab rail
    for i in 0..=5 {
        g.box_(bxx(-2.35 + i as f64 * 0.94), byy(FL + 1.05), bzz(-5.84), 0.07, 1.32, 0.06, c(0x1e2226), 1, None);
    }
    g.strut([bxx(-2.3), byy(FL + 1.12), bzz(-5.6)], [bxx(2.3), byy(FL + 1.12), bzz(-5.6)], 0.025, c(0x9aa4a8));
}

fn steps(g: &mut Geo, f: &crate::shipint::Floor, cc: Col) {
    let ry = f.ry.unwrap();
    let l = f.z1 - f.z0;
    let y_lo = m::min(ry[0], ry[1]);
    let y_hi = m::max(ry[0], ry[1]);
    let rise = y_hi - y_lo;
    let n = m::max(2.0, m::round(rise / 0.2)) as usize;
    let up = if ry[1] > ry[0] { 1.0 } else { -1.0 };
    let tread = shade(cc, 1.2);
    let nf = n as f64;
    for k in 0..n {
        let top = y_lo + (k + 1) as f64 * rise / nf;
        let t0 = k as f64 / nf;
        let t1 = (k + 1) as f64 / nf;
        let s0 = if up > 0.0 { f.z0 + l * t0 } else { f.z1 - l * t1 };
        let s1 = if up > 0.0 { f.z0 + l * t1 } else { f.z1 - l * t0 };
        g.box_((f.x0 + f.x1) / 2.0, top - 0.05, (s0 + s1) / 2.0, f.x1 - f.x0, 0.05, s1 - s0 + 0.02, tread, 0, None);
        g.box_(f.x0 - 0.02, top - 0.25, (s0 + s1) / 2.0, 0.04, 0.25, s1 - s0 + 0.04, cc, 0, None);
        g.box_(f.x1 + 0.02, top - 0.25, (s0 + s1) / 2.0, 0.04, 0.25, s1 - s0 + 0.04, cc, 0, None);
    }
}

/// `buildShipGeo(INT, g)`.
pub fn build_ship_geo(int: &IntPlan) -> Geo {
    let p = pal();
    let mut g = Geo::new();
    // bulkheads
    for w in &int.walls {
        if w.no_draw {
            continue;
        }
        let [x0, x1, z0, z1, y0, y1] = w.b;
        let e = if w.no_draw_out { 0.03 } else { 0.004 };
        let thin_x = x1 - x0 < z1 - z0;
        let e_l = if w.no_draw_out { 0.0 } else { e };
        let cc = c(w.c);
        let cx = (x0 + x1) / 2.0;
        let cz = (z0 + z1) / 2.0;
        let sx = x1 - x0 - 2.0 * (if thin_x { e } else { e_l });
        let sz = z1 - z0 - 2.0 * (if thin_x { e_l } else { e });
        if sx <= 0.0 || sz <= 0.0 {
            continue;
        }
        if let Some([lo, hi]) = w.glass {
            g.box_(cx, y0, cz, sx, lo, sz, cc, 0, None);
            g.box_(cx, y0 + hi, cz, sx, y1 - y0 - hi, sz, cc, 0, None);
            let along = sx > sz;
            let l = if along { sx } else { sz };
            let n = m::max(1.0, m::round(l / 1.2));
            let mut i = 0.0;
            while i <= n {
                let t = -l / 2.0 + i * l / n;
                g.box_(
                    if along { cx + t } else { cx },
                    y0 + lo,
                    if along { cz } else { cz + t },
                    if along { 0.08 } else { sx },
                    hi - lo,
                    if along { sz } else { 0.08 },
                    p.dark,
                    3,
                    None,
                );
                i += 1.0;
            }
            g.box_(
                cx,
                y0 + lo - 0.04,
                cz,
                if along { sx } else { sx + 0.3 },
                0.04,
                if along { sz + 0.3 } else { sz },
                p.grey_d,
                0,
                None,
            );
            continue;
        }
        g.box_(cx, y0, cz, sx, y1 - y0, sz, cc, if w.under { 0 } else { 1 }, None);
    }
    // decks
    for f in &int.floors {
        if f.hatch {
            continue; // `f.when`
        }
        let cc = c(f.c);
        if f.ry.is_some() {
            steps(&mut g, f, cc);
            continue;
        }
        if f.deck {
            continue;
        }
        if f.roof {
            if f.y < 8.0 + 13.5 && !f.no_ceil {
                g.quad(
                    [f.x0, f.y - 0.22, f.z1],
                    [f.x0, f.y - 0.22, f.z0],
                    [f.x1, f.y - 0.22, f.z0],
                    [f.x1, f.y - 0.22, f.z1],
                    c(0x9a9e9c),
                );
            }
            continue;
        }
        let th = if f.hangar { 0.4 } else { 0.15 };
        let lift = 0.015;
        g.box_(
            (f.x0 + f.x1) / 2.0,
            f.y - th + lift,
            (f.z0 + f.z1) / 2.0,
            f.x1 - f.x0,
            th,
            f.z1 - f.z0,
            cc,
            0,
            Some(shade(cc, 1.05)),
        );
    }
    // the hangar's deckhead, beams, lights, fire mains
    use hangar as h;
    g.quad([-h::X, h::TOP, h::Z1], [-h::X, h::TOP, h::Z0], [h::X, h::TOP, h::Z0], [h::X, h::TOP, h::Z1], c(0x9aa0a0));
    let mut z = h::Z0 + 1.2;
    while z < h::Z1 {
        g.box_(0.0, h::TOP - 0.35, z, 2.0 * h::X, 0.35, 0.18, c(0x8a9090), 1, None);
        z += 2.4;
    }
    let mut z = h::Z0 + 2.4;
    while z < h::Z1 {
        for x in [-6.0, 0.0, 6.0] {
            g.box_(x, h::TOP - 0.42, z + 1.2, 1.2, 0.06, 0.12, p.white, 0, None);
        }
        z += 4.8;
    }
    for sd in [-1.0f64, 1.0] {
        g.box_(sd * (h::X - 0.12), h::TOP - 0.8, (h::Z0 + h::Z1) / 2.0, 0.1, 0.1, h::Z1 - h::Z0, p.red, 0, None);
    }
    bridge_static(&mut g);
    // fittings
    for f in &int.furn {
        fitting(&mut g, &p, f);
    }
    g
}

fn fitting(g: &mut Geo, p: &Pal, f: &Furn) {
    use hangar as h;
    match f.k {
        "handrail" => {
            let rc = c(0x3a3e42);
            g.strut([f.x, f.y0, f.z0], [f.x, f.y1, f.z1], 0.04, rc);
            let mut t = 0.0;
            while t <= 1.001 {
                let z = f.z0 + (f.z1 - f.z0) * t;
                let y = f.y0 + (f.y1 - f.y0) * t;
                g.strut([f.x, y - 0.9, z], [f.x, y, z], 0.03, rc);
                t += 0.5;
            }
        }
        "ladderIn" => {
            for s in [-0.25, 0.25] {
                g.strut([f.x + s, f.y0, f.z], [f.x + s, f.y1 + 0.9, f.z], 0.03, p.grey_d);
            }
            let mut y = f.y0 + 0.3;
            while y < f.y1 {
                g.strut([f.x - 0.25, y, f.z - 0.04], [f.x + 0.25, y, f.z - 0.04], 0.022, c(0x7a7e80));
                y += 0.3;
            }
        }
        "divDoor" => {
            let hdr = 0.7;
            let top = f.y + f.h;
            let hz = c(0x7a828a);
            g.box_(f.x, top - hdr, f.z, f.w, hdr, 0.7, hz, 1, None);
            let mut x = -f.w / 2.0 + 0.4;
            while x < f.w / 2.0 {
                g.box_(x, top - hdr - 0.01, f.z + 0.36, 0.4, 0.12, 0.01, p.yel, 1, None);
                g.box_(x + 0.4, top - hdr - 0.01, f.z + 0.36, 0.4, 0.12, 0.01, p.black, 1, None);
                x += 0.8;
            }
            for sd in [-1.0f64, 1.0] {
                let xo = sd * (f.w / 2.0 - 0.62);
                g.box_(xo, f.y, f.z, 1.25, f.h - hdr, 0.7, hz, 1, None);
                g.box_(xo - sd * 0.64, f.y, f.z, 0.06, f.h - hdr, 0.5, c(0x5a6066), 1, None);
                let mut y = f.y + 0.2;
                while y < top - hdr - 0.2 {
                    g.box_(
                        xo - sd * 0.67,
                        y,
                        f.z,
                        0.02,
                        0.25,
                        0.72,
                        if m::round(y * 2.0) % 2.0 != 0.0 { p.yel } else { p.black },
                        0,
                        None,
                    );
                    y += 0.5;
                }
                g.box_(xo, f.y + 2.0, f.z + 0.36 * 1.0, 0.6, 0.6, 0.01, p.white, 1, None);
                g.box_(xo, f.y + 2.0, f.z - 0.36, 0.6, 0.6, 0.01, p.white, 1, None);
            }
            g.box_(f.x, f.y, f.z, f.w - 2.6, 0.01, 0.3, p.yel, 1, None);
        }
        "padeye" => {
            g.box_(f.x, f.y, f.z, 0.18, 0.012, 0.18, c(0x2a2c2e), 1, None);
        }
        "hangarLines" => {
            for x in [-8.5, 8.5] {
                g.box_(x, f.y, (h::Z0 + h::Z1) / 2.0, 0.12, 0.012, h::Z1 - h::Z0 - 1.0, p.yel, 1, None);
            }
            let mut z = h::Z0 + 6.0;
            while z < h::Z1 {
                g.box_(0.0, f.y, z, 6.0, 0.012, 0.12, p.yel, 1, None);
                z += 12.0;
            }
        }
        k => {
            g.push(f.x, f.y, f.z, f.yaw, 0.0, 0.0, 1.0);
            recipe(g, p, k, f.ow);
            g.pop();
        }
    }
}

/// The interior as the program draws it: the plan's geometry and the wheel's, built (interiors.js `geoFrom(g.build())`
/// with the world material, render order -3; the wheel at `wheel_at`, named `helm-wheel`).
pub fn build_ship_interior(int: &IntPlan) -> (GeoBuild, GeoBuild) {
    (build_ship_geo(int).build(), helm_wheel_geo().build())
}

// ---------------------------------------------------------------------------------------- bridgegear.js live parts

/// A canvas face of the bridge (bridgegear.js `face(w, h, pxPerM)`): its texture's name and pixel size (the drawing,
/// from the period instruments' scales, is the renderer's: `sill` (REL WIND, SHIP'S SPEED, 4 x shaft RPM, RUDDER
/// ANGLE, GYRO REPEATER, the clock, the alarm lamps), `helm` (ship's head, rudder), `eot` (four engine order
/// indicators), `scope0` / `scope1` (SPA-25 PPI sweep), `prifly` (deck status, wind over deck, BRC, ship speed, 5MC),
/// `board` (the Pri-Fly status board, drawn once).
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub name: String,
    pub mesh: ngc_core::three::ObjId,
    pub width: u32,
    pub height: u32,
}

/// `createBridgeLive(INT)`: the bridge's live parts as a model (the group `bridge-gear`, ship frame): the canvas faces,
/// the lee helm's four engine order handles, the lit diffusers.
pub struct BridgeLive {
    pub model: ngc_geo::Model,
    /// the four telegraph handles' pivots (rotation.x follows the speed order)
    pub eot: [ngc_core::three::ObjId; 4],
    pub faces: Vec<Face>,
    /// the radar sweep angle (`sweep`)
    pub sweep: f64,
    /// the time to the faces' next redraw (`acc`: every 0.25 s while somebody is near)
    pub acc: f64,
    /// what the live faces show: the inputs of their last redraw (`draw(u, S, t)`; at first `draw(null, null, 0)`)
    pub view: crate::bridgegear::BridgeView,
}

/// `createBridgeLive(INT)`.
pub fn create_bridge_live() -> BridgeLive {
    use ngc_core::three::{Color, Euler, ObjId, Order, Vector3};
    use ngc_geo::primitives::{
        BoxParams, CylinderParams, box_geometry_with, circle_geometry, cylinder_geometry_with, plane_geometry,
    };
    use ngc_geo::{Material, MaterialKind, Model};
    let bxx = |x: f64| BTX + x;
    let byy = |y: f64| BDK + y;
    let bzz = |z: f64| BTZ + z;
    let mut md = Model::new();
    let group = md.root;
    md.graph[group].name = "bridge-gear".into();
    let lambert = |key: &str, hex: u32| Material {
        key: key.to_string(),
        kind: MaterialKind::Lambert,
        color: Color::from_hex(hex as f64),
        ..Material::default()
    };
    md.add_material(lambert("steel", 0x9aa0a4));
    md.add_material(lambert("black", 0x15171a));
    md.add_material(lambert("brass", 0xb08a3a));
    let mut faces: Vec<Face> = Vec::new();
    let mut face = |md: &mut Model, parent: ObjId, name: &str, w: f64, h: f64, px: f64| -> ObjId {
        let cw = m::min(2048.0, m::round(w * px));
        let ch = m::round(cw * h / w);
        let tex = format!("bridgegear.{name}");
        md.add_material(Material {
            key: format!("face.{name}"),
            kind: MaterialKind::Basic,
            map: Some(tex.clone()),
            tone_mapped: false,
            ..Material::default()
        });
        let o = md.add_mesh(parent, "", plane_geometry(w, h, 1.0, 1.0), &format!("face.{name}"));
        md.scene.meshes.get_mut(&o).unwrap().render_order = -2.0;
        faces.push(Face { name: tex, mesh: o, width: cw as u32, height: ch as u32 });
        o
    };
    let rot =
        |md: &mut Model, o: ObjId, x: f64, y: f64, order: Order| md.graph[o].set_rotation(Euler::new(x, y, 0.0, order));
    // 1. the sill console's canted face
    {
        let o = md.add_group(group, "");
        md.graph[o].position = Vector3::new(bxx(0.0), byy(FL + 0.78), bzz(-5.55 + 0.2));
        rot(&mut md, o, 0.61, 0.0, Order::XYZ);
        let f = face(&mut md, o, "sill", 4.6, 0.4, 440.0);
        md.graph[f].position = Vector3::new(0.0, 0.043, -0.19);
        rot(&mut md, f, -PI / 2.0, 0.0, Order::XYZ);
    }
    // 2. the steering stand's canted head
    {
        let o = md.add_group(group, "");
        md.graph[o].position = Vector3::new(bxx(-0.2), byy(FL + 0.9), bzz(-3.75 - 0.05));
        rot(&mut md, o, 0.45, 0.0, Order::XYZ);
        let f = face(&mut md, o, "helm", 0.56, 0.46, 700.0);
        md.graph[f].position = Vector3::new(0.0, 0.062, 0.0);
        rot(&mut md, f, -PI / 2.0, 0.0, Order::XYZ);
    }
    // 3. the lee helm: the dial board and the four handles
    {
        // (the face is made first, placed after the handles' parent is created: the JS order of `place` and `add`)
        let f = face(&mut md, group, "eot", 0.92, 0.4, 700.0);
        md.graph[f].position = Vector3::new(bxx(0.85), byy(FL + 0.86 + 0.2), bzz(-3.7 - 0.205));
        rot(&mut md, f, 0.0, 0.0, Order::YXZ);
    }
    let mut eot = Vec::new();
    {
        let o = md.add_group(group, "");
        md.graph[o].position = Vector3::new(bxx(0.85), byy(FL + 0.85), bzz(-3.7 + 0.05));
        rot(&mut md, o, 0.35, 0.0, Order::XYZ);
        for i in 0..4 {
            let piv = md.add_group(o, "");
            let px = -0.33 + i as f64 * 0.22;
            md.graph[piv].position = Vector3::new(px, 0.05, 0.0);
            let arm = md.add_mesh(
                piv,
                "",
                box_geometry_with(BoxParams { width: 0.035, height: 0.24, depth: 0.035, ..Default::default() }),
                "steel",
            );
            md.graph[arm].position.y = 0.12;
            let mut kg = cylinder_geometry_with(CylinderParams {
                radius_top: 0.035,
                radius_bottom: 0.035,
                height: 0.09,
                radial_segments: 8.0,
                ..Default::default()
            });
            kg.rotate_z(PI / 2.0);
            let knob = md.add_mesh(piv, "", kg, "black");
            md.graph[knob].position.y = 0.25;
            let slot = md.add_mesh(
                o,
                "",
                box_geometry_with(BoxParams { width: 0.03, height: 0.006, depth: 0.36, ..Default::default() }),
                "black",
            );
            md.graph[slot].position.y = 0.002;
            md.graph[slot].position.x = px;
            eot.push(piv);
        }
    }
    // 4. the radar repeaters' scopes
    for (k, [tx, tz, yaw]) in [[1.4, -1.5, -0.6], [-0.75, -1.35, 0.4]].into_iter().enumerate() {
        let o = md.add_group(group, "");
        md.graph[o].position = Vector3::new(bxx(tx), byy(FL + 1.0), bzz(tz));
        rot(&mut md, o, -0.35, yaw, Order::YXZ);
        let f = face(&mut md, o, &format!("scope{k}"), 0.52, 0.52, 500.0);
        md.scene.meshes.get_mut(&f).unwrap().geometry = circle_geometry(0.26, 32.0, 0.0, PI * 2.0);
        md.graph[f].position.y = 0.084;
        rot(&mut md, f, -PI / 2.0, 0.0, Order::XYZ);
    }
    // 5. Pri-Fly's sill console face
    {
        let o = md.add_group(group, "");
        md.graph[o].position = Vector3::new(bxx(-3.0), byy(PRIFLY_FL + 0.6), bzz(2.6));
        rot(&mut md, o, 0.0, -PI / 2.0, Order::YXZ);
        let p = md.add_group(o, "");
        md.graph[p].position.z = 0.05;
        rot(&mut md, p, 0.5, 0.0, Order::XYZ);
        let f = face(&mut md, p, "prifly", 4.1, 0.43, 440.0);
        md.graph[f].position = Vector3::new(0.0, 0.041, 0.0);
        rot(&mut md, f, -PI / 2.0, 0.0, Order::XYZ);
    }
    // the light boxes' diffusers lit
    {
        md.add_material(Material {
            key: "lamp".into(),
            kind: MaterialKind::Basic,
            color: Color::from_hex(0xf2efe2 as f64),
            tone_mapped: false,
            ..Material::default()
        });
        let mut q = plane_geometry(0.24, 1.1, 1.0, 1.0);
        q.rotate_x(PI / 2.0);
        for lx in [-1.2, 1.2] {
            let mut z = -5.0;
            while z < 3.5 {
                let o = md.add_mesh(group, "", q.clone(), "lamp");
                md.graph[o].position = Vector3::new(bxx(lx), byy(FL + BRIDGE_DECKHEAD) - 0.212, bzz(z));
                z += 2.2;
            }
        }
        for [lx, lz] in [[-2.4, 2.6], [-0.9, 1.6], [-0.9, 3.6]] {
            let o = md.add_mesh(group, "", q.clone(), "lamp");
            md.graph[o].position = Vector3::new(bxx(lx), byy(15.8) - 0.235, bzz(lz));
        }
    }
    let b = face(&mut md, group, "board", 2.6, 1.3, 380.0);
    md.graph[b].position = Vector3::new(bxx(-1.65), byy(PRIFLY_FL + 0.8 + 0.7), bzz(4.9 - 0.22 - 0.03));
    rot(&mut md, b, 0.0, PI, Order::YXZ);
    BridgeLive {
        model: md,
        eot: [eot[0], eot[1], eot[2], eot[3]],
        faces,
        sweep: 0.0,
        acc: 0.0,
        view: crate::bridgegear::BridgeView::default(),
    }
}

impl BridgeLive {
    /// `L.update(u, dt, t, S, near)`'s moving parts: the radar sweep advances and the four telegraph handles follow
    /// the speed order `tel` (`S.telV`, 0 without the helm state). The faces' redraw: [`BridgeLive::update_live`].
    pub fn update(&mut self, dt: f64, tel: f64) {
        self.sweep += dt * 2.5;
        for &p in &self.eot {
            let mut e = self.model.graph[p].rotation();
            e.x = -m::max(-1.0, m::min(1.0, tel)) * 0.6;
            self.model.graph[p].set_rotation(e);
        }
    }
}

/// The faces `draw(u, S, t)` redraws (all but the status board), in creation order.
pub const LIVE_FACES: [&str; 6] = [
    "bridgegear.sill",
    "bridgegear.helm",
    "bridgegear.eot",
    "bridgegear.scope0",
    "bridgegear.scope1",
    "bridgegear.prifly",
];

impl BridgeLive {
    /// `L.update(u, dt, t, S, near)`, all of it: the sweep and the telegraph handles ([`BridgeLive::update`] with
    /// `S.telV`, 0 without the helm state), then, while the camera is `near` (in the island's upper levels), the faces
    /// are redrawn every 0.25 s from `u`, `S`, `t`. Returns whether they were: the program then draws
    /// [`LIVE_FACES`] again ([`BridgeLive::draw_canvas`]); the status board never changes.
    pub fn update_live(
        &mut self,
        u: Option<&crate::bridgegear::BridgeUnit>,
        dt: f64,
        t: f64,
        s: Option<crate::bridgegear::HelmState>,
        near: bool,
    ) -> bool {
        self.update(dt, s.map_or(0.0, |s| s.tel_v));
        if !near {
            return false;
        }
        self.acc -= dt;
        if self.acc > 0.0 {
            return false;
        }
        self.acc = 0.25;
        self.view = crate::bridgegear::BridgeView { u: u.cloned(), s, t, sweep: self.sweep };
        true
    }

    /// Every face's canvas name, in creation order (sill, helm, eot, scope0, scope1, prifly, board).
    pub fn canvas_names(&self) -> Vec<String> {
        self.faces.iter().map(|f| f.name.clone()).collect()
    }

    /// The named face as the JS shows it now: the live faces drawn from [`BridgeLive::view`] (the last redraw), the
    /// status board as drawn once. `None` for any other name.
    ///
    /// The JS draws each redraw over the last on the same canvas; every live face's drawing begins with an opaque
    /// fill of the whole canvas, so the last redraw is all that shows, and that is the tape this gives.
    pub fn draw_canvas(&self, name: &str, measure: &ngc_canvas::Measure) -> Option<ngc_canvas::Tape> {
        use crate::bridgegear as bg;
        let f = self.faces.iter().find(|f| f.name == name)?;
        let mut x = ngc_canvas::Ctx2d::with_measure(f.width, f.height, measure.clone());
        let (w, h, v) = (f.width as f64, f.height as f64, &self.view);
        match name.strip_prefix("bridgegear.")? {
            "sill" => bg::draw_sill(&mut x, w, h, v),
            "helm" => bg::draw_helm(&mut x, w, h, v),
            "eot" => bg::draw_eot(&mut x, w, h, v),
            "scope0" | "scope1" => bg::draw_scope(&mut x, w, v),
            "prifly" => bg::draw_prifly(&mut x, w, h, v),
            "board" => bg::draw_board(&mut x, w, h),
            _ => return None,
        }
        Some(x.into_tape())
    }
}

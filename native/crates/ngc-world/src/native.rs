//! The native terrain generator (`TerrainProfile::Native`; no JS counterpart: a native departure). The same islands,
//! coasts, sites and roads as the source ground, reshaped between them by erosion.
//!
//! How it is built (once per process, on first use; `NativeGround::build`):
//! 1. **Constraints.** The lived-in world's network is generated on the source ground out to the far mesh's edge
//!    (12.8 km), and every road, square, quay, yard and building platform is marked on the working grids; with the
//!    sites' basins, the sea and a band along the coast (and the air base outside the zone) they are the pinned
//!    ground. A pin weight goes from 0 on them to 1 some tens of metres away (a distance transform).
//! 2. **Erosion** (`erode`) of the source ground on a 10 m grid over the control zone and a 25 m grid over the wild
//!    land round it, with the pinned cells fixed: erodibility and angle of repose by the region's geology
//!    (`coast::GEOLOGY`), cliffs kept where the source has them. Closed hollows left at the end are filled as flats.
//! 3. **Detail on top.** The change the erosion made, faded out by the pin weight, is added to the source ground at
//!    full resolution: the zone's 2.5 m grid is rebuilt from the source grid plus the change (bilinear), and its
//!    surfaces are worked out again from the new slopes (the source's rules, plus scree under the crags and gravel
//!    in the stream beds); outside the zone the change is added to `wildH` before the air base is flattened in.
//!
//! Queries cost what the source's do: inside the zone a bilinear read of the rebuilt 2.5 m grid; outside `wildH`
//! plus one bilinear read.

use std::sync::OnceLock;

use ngc_core::jsmath::{hypot2, max, min, round};

use crate::airbase::airbase;
use crate::coast::geology_of;
use crate::erode::{Grid, Params};
use crate::net::Net;
use crate::noise::{fbm, noise};
use crate::sites::ISLANDS;
use crate::sm;
use crate::terrain::{ZONE_C, ZONE_E, ZONE_N, zone};

/// The zone's working grid: the plan's 10 m lattice.
pub const ZW_C: f64 = 10.0;
pub const ZW_N: usize = 545;
/// The wild land's working grid: 25 m over +-12.8 km.
pub const FW_C: f64 = 25.0;
pub const FW_E: f64 = 12800.0;
pub const FW_N: usize = 1025;

const S_GRASS: u8 = 0;
const S_SAND: u8 = 1;
const S_WET: u8 = 2;
const S_ROCK: u8 = 3;
const S_MUD: u8 = 4;
const S_DIRT: u8 = 5;
const S_SHINGLE: u8 = 6;
const S_MARSH: u8 = 7;

/// A field on a square lattice (bilinear reads, 0 outside).
pub struct Lattice {
    pub n: usize,
    pub x0: f64,
    pub cell: f64,
    pub v: Vec<f32>,
}

impl Lattice {
    #[inline]
    pub fn at(&self, x: f64, z: f64) -> f64 {
        let gx = (x - self.x0) / self.cell;
        let gz = (z - self.x0) / self.cell;
        let top = (self.n - 1) as f64;
        if !(gx >= 0.0 && gz >= 0.0 && gx < top && gz < top) {
            return 0.0;
        }
        let (i, j) = (gx as usize, gz as usize);
        let (fx, fz) = (gx - i as f64, gz - j as f64);
        let k = j * self.n + i;
        let (a, b, c, d) =
            (self.v[k] as f64, self.v[k + 1] as f64, self.v[k + self.n] as f64, self.v[k + self.n + 1] as f64);
        a + (b - a) * fx + (c - a) * fz + (a - b - c + d) * fx * fz
    }
}

/// The generator's version: the baked asset carries it, and a mismatch builds the ground at load instead.
pub const GENERATOR: u8 = 1;

/// The baked fields (`data/native-ground.bin`, written by `examples/terrain_bake.rs`): what the erosion made,
/// quantised. Both the bake and a build at load go through these, so the ground is the same bits either way.
pub struct Fields {
    /// The zone's change (10 m lattice), centimetres.
    pub zone_d: Vec<i16>,
    /// Drained area on the zone's lattice, in 100 m2 cells (saturating).
    pub zone_area: Vec<u16>,
    /// The wild land's change (25 m lattice), units of 4 cm.
    pub far_d: Vec<i16>,
    /// The wild land's pin weight, 0..255.
    pub far_pin: Vec<u8>,
    /// How much of the hills' corrugations is taken out, 0..255 (all of it but on and next to roads, platforms and
    /// the air base).
    pub far_hatch: Vec<u8>,
}

const MAGIC: &[u8; 7] = b"NGCTERR";

/// The baked ground, compiled in. Empty (or of another generator version): built at load.
static BAKED: &[u8] = include_bytes!("../data/native-ground.bin");

/// The native ground, built once.
pub struct NativeGround {
    /// The zone's heights on the 2.5 m grid (`ZONE_N` per side, as `Zone::grid`).
    pub zone_h: Vec<f32>,
    /// The zone's surface ids on the same grid.
    pub zone_sid: Vec<u8>,
    /// The erosion's change in the zone (10 m), faded by the pins.
    pub zone_d: Lattice,
    /// Drained area (m2) on the zone's working grid: where the streams run.
    pub zone_area: Lattice,
    /// The change of the mountain ranges' relief outside the zone (25 m), faded by the pins.
    pub far_d: Lattice,
    /// The pin weight outside the zone (1 free, 0 held to the source).
    pub far_pin: Lattice,
    /// How much of the hills' corrugations is taken out (1 all, 0 none).
    pub far_hatch: Lattice,
    /// "baked" (read from the compiled-in asset) or "built" (eroded at load).
    pub origin: &'static str,
    /// Seconds: reading or building the fields; the 2.5 m rebuild and its surfaces.
    pub times: [f64; 2],
    pub log: Vec<String>,
}

/// The native ground: the baked asset, or built on first use when it is missing or stale.
pub fn native() -> &'static NativeGround {
    static G: OnceLock<NativeGround> = OnceLock::new();
    G.get_or_init(|| {
        let t = std::time::Instant::now();
        match Fields::decode(BAKED) {
            Some(f) => NativeGround::from_fields(&f, "baked", t.elapsed().as_secs_f64(), Vec::new()),
            None => {
                let mut log = Vec::new();
                let f = Fields::compute(&mut log);
                NativeGround::from_fields(&f, "built", t.elapsed().as_secs_f64(), log)
            }
        }
    })
}

impl Fields {
    /// The asset's bytes: the magic, the generator's version, the two lattices' sizes, then the four fields
    /// little-endian, deflated.
    pub fn encode(&self) -> Vec<u8> {
        use std::io::Write;
        let mut raw = Vec::new();
        for v in &self.zone_d {
            raw.extend_from_slice(&v.to_le_bytes());
        }
        for v in &self.zone_area {
            raw.extend_from_slice(&v.to_le_bytes());
        }
        for v in &self.far_d {
            raw.extend_from_slice(&v.to_le_bytes());
        }
        raw.extend_from_slice(&self.far_pin);
        raw.extend_from_slice(&self.far_hatch);
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        z.write_all(&raw).expect("in memory");
        let mut out = MAGIC.to_vec();
        out.push(GENERATOR);
        out.extend_from_slice(&(ZW_N as u32).to_le_bytes());
        out.extend_from_slice(&(FW_N as u32).to_le_bytes());
        out.extend_from_slice(&z.finish().expect("in memory"));
        out
    }

    /// Reads an asset; None if it is empty, damaged or of another generator version or size.
    pub fn decode(b: &[u8]) -> Option<Fields> {
        use std::io::Read;
        if b.len() < 16 || &b[..7] != MAGIC || b[7] != GENERATOR {
            return None;
        }
        let zn = u32::from_le_bytes(b[8..12].try_into().ok()?) as usize;
        let fnn = u32::from_le_bytes(b[12..16].try_into().ok()?) as usize;
        if zn != ZW_N || fnn != FW_N {
            return None;
        }
        let mut raw = Vec::new();
        flate2::read::ZlibDecoder::new(&b[16..]).read_to_end(&mut raw).ok()?;
        let (a, z2) = (zn * zn, fnn * fnn);
        if raw.len() != a * 2 + a * 2 + z2 * 2 + z2 * 2 {
            return None;
        }
        let i16s = |s: &[u8]| s.as_chunks::<2>().0.iter().map(|c| i16::from_le_bytes(*c)).collect::<Vec<_>>();
        let u16s = |s: &[u8]| s.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>();
        Some(Fields {
            zone_d: i16s(&raw[..a * 2]),
            zone_area: u16s(&raw[a * 2..a * 4]),
            far_d: i16s(&raw[a * 4..a * 4 + z2 * 2]),
            far_pin: raw[a * 4 + z2 * 2..a * 4 + z2 * 3].to_vec(),
            far_hatch: raw[a * 4 + z2 * 3..].to_vec(),
        })
    }
}

/// Squared Euclidean distance transform in one dimension (Felzenszwalb and Huttenlocher 2012, "Distance Transforms of
/// Sampled Functions"). Unmarked cells hold a huge finite value (FAR), which never wins against a marked one.
fn edt1(f: &[f64], d: &mut [f64], v: &mut [usize], zz: &mut [f64]) {
    let n = f.len();
    let mut k = 0usize;
    v[0] = 0;
    zz[0] = f64::NEG_INFINITY;
    zz[1] = f64::INFINITY;
    for q in 1..n {
        let qf = q as f64;
        let mut s;
        loop {
            let p = v[k];
            let pf = p as f64;
            s = ((f[q] + qf * qf) - (f[p] + pf * pf)) / (2.0 * qf - 2.0 * pf);
            if s <= zz[k] && k > 0 {
                k -= 1;
            } else {
                break;
            }
        }
        k += 1;
        v[k] = q;
        zz[k] = s;
        zz[k + 1] = f64::INFINITY;
    }
    k = 0;
    for q in 0..n {
        while zz[k + 1] < q as f64 {
            k += 1;
        }
        let p = v[k];
        d[q] = (q as f64 - p as f64).powi(2) + f[p];
    }
}

const FAR: f64 = 1e20;

/// Distance (in cells) from every cell of an `n` x `n` grid to the nearest marked one.
pub fn distance(n: usize, mark: &[bool]) -> Vec<f64> {
    let mut g: Vec<f64> = mark.iter().map(|&m| if m { 0.0 } else { FAR }).collect();
    let (mut f, mut d, mut v, mut zz) = (vec![0.0; n], vec![0.0; n], vec![0usize; n], vec![0.0; n + 1]);
    for i in 0..n {
        for j in 0..n {
            f[j] = g[j * n + i];
        }
        edt1(&f, &mut d, &mut v, &mut zz);
        for j in 0..n {
            g[j * n + i] = d[j];
        }
    }
    for j in 0..n {
        f.copy_from_slice(&g[j * n..(j + 1) * n]);
        edt1(&f, &mut d, &mut v, &mut zz);
        g[j * n..(j + 1) * n].copy_from_slice(&d);
    }
    g.iter().map(|&v| if v >= FAR * 0.5 { f64::INFINITY } else { v.sqrt() }).collect()
}

/// Marks every node of a lattice (`n`, origin `x0`, `cell`) within `pad` metres of the network's roads, squares and
/// platforms.
fn mark_net(net: &Net, n: usize, x0: f64, cell: f64, pad: f64) -> Vec<bool> {
    let mut m = vec![false; n * n];
    let idx = |x: f64| ((x - x0) / cell).round() as i64;
    let mut put = |i: i64, j: i64| {
        if i >= 0 && j >= 0 && (i as usize) < n && (j as usize) < n {
            m[j as usize * n + i as usize] = true;
        }
    };
    for s in &net.segs {
        let r = s.hw + pad;
        let (lo_x, hi_x) = (s.ax.min(s.bx) - r, s.ax.max(s.bx) + r);
        let (lo_z, hi_z) = (s.az.min(s.bz) - r, s.az.max(s.bz) + r);
        let (dx, dz) = (s.bx - s.ax, s.bz - s.az);
        let ll = dx * dx + dz * dz;
        put(idx(s.ax), idx(s.az));
        for j in idx(lo_z)..=idx(hi_z) {
            for i in idx(lo_x)..=idx(hi_x) {
                let (x, z) = (x0 + i as f64 * cell, x0 + j as f64 * cell);
                let t = if ll > 0.0 { (((x - s.ax) * dx + (z - s.az) * dz) / ll).clamp(0.0, 1.0) } else { 0.0 };
                if hypot2(x - s.ax - dx * t, z - s.az - dz * t) <= r {
                    put(i, j);
                }
            }
        }
    }
    for p in &net.pads {
        let r = p.hu.max(p.hv) * 1.5 + pad;
        put(idx(p.x), idx(p.z));
        for j in idx(p.z - r)..=idx(p.z + r) {
            for i in idx(p.x - r)..=idx(p.x + r) {
                let (x, z) = (x0 + i as f64 * cell, x0 + j as f64 * cell);
                let (ddx, ddz) = (x - p.x, z - p.z);
                let u = (ddx * p.c - ddz * p.s).abs() - p.hu;
                let v = (ddx * p.s + ddz * p.c).abs() - p.hv;
                if hypot2(max(u, 0.0), max(v, 0.0)) <= pad {
                    put(i, j);
                }
            }
        }
    }
    m
}

/// The geology of the ground at a point: the nearest site's (by distance to its edge), as `islandInfo` names it.
fn geology_at(x: f64, z: f64) -> &'static str {
    let mut best = &ISLANDS[0];
    let mut bd = f64::INFINITY;
    for i in ISLANDS.iter() {
        let d = hypot2(x - i.x, z - i.z) - i.r;
        if d < bd {
            bd = d;
            best = i;
        }
    }
    geology_of(best)
}

/// Pin weight of the sites: 0 within 80 % of a site's radius, 1 from 330 m beyond that (the basin, the pad, the cave
/// base and its strip, and the shore the landing hards are planned on).
fn site_free(x: f64, z: f64) -> f64 {
    let mut w = 1.0;
    for i in ISLANDS.iter() {
        let d = hypot2(x - i.x, z - i.z);
        let r0 = i.r * 0.8;
        if d < r0 + 330.0 {
            w *= sm(r0, r0 + 330.0, d);
        }
    }
    w
}

/// The working parameters (see the findings for how they were chosen).
pub const ZONE_PARAMS: Params = Params { steps: 60, k_dt: 0.03, creep: 0.03, slide_passes: 2, slide_rate: 0.6 };
pub const FAR_PARAMS: Params = Params { steps: 50, k_dt: 0.0030, creep: 0.02, slide_passes: 3, slide_rate: 0.6 };

impl Fields {
    /// Runs the generator (steps 1 and 2 of the module comment): several seconds in release.
    pub fn compute(log: &mut Vec<String>) -> Fields {
        let (zp, fp) = (ZONE_PARAMS, FAR_PARAMS);
        let zn = zone();
        // ---- 1. the network on the source ground, out to the far grid's edge
        let t = std::time::Instant::now();
        let mut net = Net::new();
        net.build_ahead(FW_E);
        log.push(format!(
            "network: {} roads, {} segments, {} platforms ({:.2} s)",
            net.roads.len(),
            net.segs.len(),
            net.pads.len(),
            t.elapsed().as_secs_f64()
        ));
        // ---- 2a. the zone at 10 m
        let t = std::time::Instant::now();
        let n = ZW_N;
        let x0 = -ZONE_E;
        let src: Vec<f64> =
            (0..n * n).map(|k| zn.height(x0 + (k % n) as f64 * ZW_C, x0 + (k / n) as f64 * ZW_C)).collect();
        let net_d = distance(n, &mark_net(&net, n, x0, ZW_C, 4.0));
        // (and every water's edge: the estuaries and the tidal rivers inland as well as the coast)
        let wet_d = distance(n, &src.iter().map(|&h| h <= 0.3).collect::<Vec<_>>());
        let mut pin = vec![0f32; n * n];
        let mut g = Grid::new(n, n, ZW_C, src.clone());
        for k in 0..n * n {
            let (x, z) = (x0 + (k % n) as f64 * ZW_C, x0 + (k / n) as f64 * ZW_C);
            let p = zn.plan_at(x, z);
            // (the coast held over 15 to 100 m, and on the beaches 150 m further: the landing hards and the run-ins)
            let w = sm(1.0, 5.5, net_d[k])
                * site_free(x, z)
                * sm(15.0, 100.0 + 150.0 * p.wb, p.s)
                * sm(1.5, 10.0, wet_d[k])
                * sm(0.3, 2.0, src[k]);
            pin[k] = w as f32;
            g.outlet[k] = src[k] <= 0.0;
            g.fixed[k] = w < 0.02;
            let geo = geology_at(x, z);
            g.k[k] = match geo {
                "granite" => 0.6,
                "volcanic" => 0.9,
                "limestone" => 0.75,
                _ => 1.2,
            } * (0.8 + 0.4 * (0.5 + 0.5 * fbm(x / 400.0 + 3.7, z / 400.0 - 1.9, 2)));
            // the angle of repose: soil 35 degrees, crags on the granite and the high spine 50, cliffs kept
            let mut talus = 0.70;
            if geo == "granite" || src[k] > 150.0 {
                talus = 1.2 + 0.4 * sm(150.0, 260.0, src[k]);
            }
            if p.wc > 0.5 && p.s < 80.0 {
                talus = 4.0;
            }
            if geo == "limestone" && src[k] > 60.0 {
                talus = 3.0; // the plateau's escarpment stands
            }
            g.talus[k] = talus;
            g.creep[k] = if src[k] > 200.0 { 0.3 } else { 1.0 };
        }
        let zl = g.erode(&zp);
        g.fill_hollows(0.002 * ZW_C, 6.0);
        log.push(format!("zone erosion (step, cells in still water, m cut, m slid): {zl:?}"));
        let zone_d: Vec<i16> = (0..n * n).map(|k| ((g.h[k] - src[k]) * pin[k] as f64 * 100.0).round() as i16).collect();
        let zone_area: Vec<u16> = {
            let outlet = &g.outlet;
            let fl = crate::hydro::route(n, n, &g.h, &|k| outlet[k], 0.0);
            fl.accumulate(None).iter().map(|&c| c.min(65535.0) as u16).collect()
        };
        log.push(format!("zone: {:.2} s", t.elapsed().as_secs_f64()));

        // ---- 2b. the wild land at 25 m
        let t = std::time::Instant::now();
        let m = FW_N;
        let f0 = -FW_E;
        let ab = airbase();
        let at = |k: usize| (f0 + (k % m) as f64 * FW_C, f0 + (k / m) as f64 * FW_C);
        let parts: Vec<Wild> = (0..m * m)
            .map(|k| {
                let (x, z) = at(k);
                wild_parts(x, z)
            })
            .collect();
        // what may change: away from roads, platforms, the air base, the sea, the zone and the grid's edge
        let mut held = mark_net(&net, m, f0, FW_C, 6.0);
        let mut sea = vec![false; m * m];
        for k in 0..m * m {
            let (x, z) = at(k);
            if ab.keep(x, z, 60.0) {
                held[k] = true;
            }
            sea[k] = parts[k].h <= 0.3;
        }
        let held_d = distance(m, &held);
        let sea_d = distance(m, &sea);
        let mut fpin = vec![0f32; m * m];
        let mut hatch = vec![0f32; m * m];
        for k in 0..m * m {
            let (x, z) = at(k);
            let cheb = x.abs().max(z.abs());
            let edges = sm(ZONE_E + 100.0, ZONE_E + 600.0, cheb) * sm(FW_E, FW_E - 800.0, cheb);
            fpin[k] = (sm(0.5, 2.5, held_d[k]) * sm(0.0, 2.0, sea_d[k]) * edges) as f32;
            hatch[k] = (sm(0.2, 1.2, held_d[k]) * edges) as f32;
        }
        let hatch: Vec<u8> = hatch.iter().map(|&w| (w as f64 * 255.0).round() as u8).collect();
        // the mountain ranges: the steady state of uplift against stream power, the uplift where the source has its
        // ranges (their relief blurred over 300 m), then scaled until each massif's highest summit stands about as high
        // as the source's (a sliding maximum over 1.2 km); the hillslopes at 42 to 52 degrees
        let rsrc: Vec<f64> = parts.iter().map(|p| p.mtn).collect();
        let env = box_blur(m, &rsrc, 12);
        let mut fg = Grid::new(m, m, FW_C, rsrc.clone());
        let mut u = vec![0.0; m * m];
        for k in 0..m * m {
            let (x, z) = at(k);
            let base = env[k] < 2.0 || parts[k].h <= 0.0;
            fg.outlet[k] = base;
            fg.fixed[k] = base;
            if base {
                fg.h[k] = 0.0;
            }
            u[k] = 0.17 * env[k] * (0.85 + 0.3 * (0.5 + 0.5 * fbm(x / 1500.0 + 2.2, z / 1500.0 - 5.5, 2)));
            fg.talus[k] = 0.95 + 0.45 * sm(300.0, 1000.0, env[k]) + 0.1 * noise(x / 700.0 - 1.3, z / 700.0 + 2.9);
        }
        let msrc = max_filter(m, &rsrc, 48);
        let src_top = rsrc.iter().cloned().fold(0.0, f64::max);
        // (where the angle of repose does not limit them, the summits are raised to the source's by a second solve
        // with the uplift scaled by the ratio of the two sliding maxima)
        let mut ratio = vec![1.0; m * m];
        for pass in 0..fp.steps.min(4) {
            let ue: Vec<f64> = u.iter().zip(&ratio).map(|(a, b)| a * b).collect();
            fg.steady(&ue, if pass == 0 { 8 } else { 4 });
            let mss = max_filter(m, &fg.h, 48);
            let q: Vec<f64> = (0..m * m).map(|k| (msrc[k] / mss[k].max(5.0)).clamp(0.5, 3.0)).collect();
            let q = box_blur(m, &q, 12);
            for k in 0..m * m {
                ratio[k] = (ratio[k] * q[k]).clamp(0.1, 6.0);
            }
            let inner = |k: &usize| (40..m - 40).contains(&(k % m)) && (40..m - 40).contains(&(k / m));
            let top = (0..m * m).filter(inner).map(|k| fg.h[k]).fold(0.0, f64::max);
            log.push(format!("ranges pass {pass}: highest {top:.0} m (source {src_top:.0} m)"));
        }
        // soften the crests a little (soil creep, a few steps, no rivers)
        if fp.steps > 0 {
            fg.erode(&Params { steps: 4, k_dt: 0.0, creep: 0.05, slide_passes: 0, slide_rate: 0.0 });
        }
        // the whole ground on the working grid; its closed hollows filled as flats (alluvium, lake beds)
        let lows: Vec<f64> = (0..m * m)
            .map(|k| {
                let (x, z) = at(k);
                let p = &parts[k];
                p.low + p.coast * (hills_native(x, z) - p.hills) * 0.5 * (hatch[k] as f64 / 255.0)
            })
            .collect();
        let mut whole = Grid::new(m, m, FW_C, (0..m * m).map(|k| lows[k] + fg.h[k]).collect());
        for k in 0..m * m {
            whole.outlet[k] = parts[k].h <= 0.0;
            whole.fixed[k] = fpin[k] < 0.02;
        }
        let before: Vec<f64> = whole.h.clone();
        whole.fill_hollows(0.002 * FW_C, 8.0);
        // (the fill softened over a cell each way: its edges on the 25 m lattice would read as kinks)
        let fill: Vec<f64> = whole.h.iter().zip(&before).map(|(a, b)| a - b).collect();
        let fill = box_blur(m, &fill, 1);
        let far_d: Vec<i16> = (0..m * m)
            .map(|k| ((fg.h[k] + fill[k] - rsrc[k]) * fpin[k] as f64 / 0.04).round().clamp(-32767.0, 32767.0) as i16)
            .collect();
        let far_pin: Vec<u8> = fpin.iter().map(|&w| (w as f64 * 255.0).round() as u8).collect();
        log.push(format!("wild land: {:.2} s", t.elapsed().as_secs_f64()));
        Fields { zone_d, zone_area, far_d, far_pin, far_hatch: hatch }
    }
}

impl NativeGround {
    /// The ground from its fields: the lattices, then the zone's 2.5 m grid and its surfaces (step 3).
    pub fn from_fields(f: &Fields, origin: &'static str, t_fields: f64, log: Vec<String>) -> NativeGround {
        let zn = zone();
        let zone_d =
            Lattice { n: ZW_N, x0: -ZONE_E, cell: ZW_C, v: f.zone_d.iter().map(|&v| v as f32 / 100.0).collect() };
        let zone_area = Lattice {
            n: ZW_N,
            x0: -ZONE_E,
            cell: ZW_C,
            v: f.zone_area.iter().map(|&v| v as f32 * (ZW_C * ZW_C) as f32).collect(),
        };
        let far_d = Lattice { n: FW_N, x0: -FW_E, cell: FW_C, v: f.far_d.iter().map(|&v| v as f32 * 0.04).collect() };
        let far_pin =
            Lattice { n: FW_N, x0: -FW_E, cell: FW_C, v: f.far_pin.iter().map(|&v| v as f32 / 255.0).collect() };
        let far_hatch =
            Lattice { n: FW_N, x0: -FW_E, cell: FW_C, v: f.far_hatch.iter().map(|&v| v as f32 / 255.0).collect() };

        // ---- 3. the zone's 2.5 m grid and its surfaces
        let t = std::time::Instant::now();
        let (sh, _) = zn.grid();
        let nn = ZONE_N;
        let mut zone_h = vec![0f32; nn * nn];
        for j in 0..nn {
            let z = -ZONE_E + j as f64 * ZONE_C;
            for i in 0..nn {
                let x = -ZONE_E + i as f64 * ZONE_C;
                let k = j * nn + i;
                let s = sh[k] as f64;
                // the sea bed and the river beds below the sea are the source's; land stays land
                let v = if s <= 0.0 { s } else { max(s + zone_d.at(x, z), min(s, 0.3)) };
                zone_h[k] = v as f32;
            }
        }
        let zone_sid = surfaces(&zone_h, &zone_area);
        NativeGround {
            zone_h,
            zone_sid,
            zone_d,
            zone_area,
            far_d,
            far_pin,
            far_hatch,
            origin,
            times: [t_fields, t.elapsed().as_secs_f64()],
            log,
        }
    }

    /// The natural ground at (x, z) (the native profile's `rawH`).
    #[inline]
    pub fn height(&self, x: f64, z: f64) -> f64 {
        if max(x.abs(), z.abs()) < ZONE_E - 5.0 { self.zone_height(x, z) } else { airbase().h(x, z, self.wild(x, z)) }
    }

    /// The wild land of the native profile: the source's lowland without the hills' regular sine pattern (a natural
    /// roughness in its place), the mountain ranges reshaped, both held to the source where the pins say so.
    pub fn wild(&self, x: f64, z: f64) -> f64 {
        let p = wild_parts(x, z);
        if p.t <= 0.0 {
            return p.h;
        }
        // the hills: the corrugations replaced, but under and beside roads, platforms and the air base
        let low = p.low + p.coast * (hills_native(x, z) - p.hills) * 0.5 * self.far_hatch.at(x, z);
        let mtn = p.mtn + self.far_d.at(x, z);
        let h = crate::mix(crate::sites::SEA_FLOOR - 4.0, low + mtn, p.t);
        // the sea bed is the source's; land stays land
        if p.h > 0.0 { max(h, min(p.h, 0.3)) } else { p.h }
    }

    /// The zone's grid read as `zoneH` reads its own.
    #[inline]
    pub fn zone_height(&self, x: f64, z: f64) -> f64 {
        let n = ZONE_N;
        let gx = (x + ZONE_E) / ZONE_C;
        let gz = (z + ZONE_E) / ZONE_C;
        if !(gx >= 0.0 && gz >= 0.0 && gx < (n - 1) as f64 && gz < (n - 1) as f64) {
            return crate::sites::SEA_FLOOR;
        }
        let (i, j) = (gx as usize, gz as usize);
        let (fx, fz) = (gx - i as f64, gz - j as f64);
        let k = j * n + i;
        let (a, b, c, d) = (
            self.zone_h[k] as f64,
            self.zone_h[k + 1] as f64,
            self.zone_h[k + n] as f64,
            self.zone_h[k + n + 1] as f64,
        );
        a + (b - a) * fx + (c - a) * fz + (a - b - c + d) * fx * fz
    }

    /// The surface id at the nearest zone grid point (sand outside), as `Zone::surf_id`.
    pub fn surf_id(&self, x: f64, z: f64) -> u8 {
        let i = round((x + ZONE_E) / ZONE_C);
        let j = round((z + ZONE_E) / ZONE_C);
        if !(i >= 0.0 && j >= 0.0 && i < ZONE_N as f64 && j < ZONE_N as f64) {
            return S_SAND;
        }
        self.zone_sid[j as usize * ZONE_N + i as usize]
    }
}

/// `wildH` taken apart (noise.rs, expression for expression): the lowland (`low`), the coast weight, the mountain
/// relief before the coast's mix, the mix weight, the whole, and `hills(x, z)`.
pub struct Wild {
    pub low: f64,
    pub coast: f64,
    pub mtn: f64,
    pub t: f64,
    pub h: f64,
    pub hills: f64,
}

/// noise.rs `hills`.
fn hills(x: f64, z: f64) -> f64 {
    use ngc_core::jsmath::{cos, sin};
    14.0 * sin(x * 0.035 + 1.3) * cos(z * 0.04)
        + 9.0 * sin(x * 0.09 + z * 0.07)
        + 5.0 * sin(z * 0.13 - x * 0.05)
        + 2.5 * sin(x * 0.31) * sin(z * 0.27)
        + 8.0
}

/// The native profile's hills: noise.rs's are four sines (an egg-crate of 170 m and corrugations of 55, 45 and 20 m):
/// a regular pattern over every plain, read from the air as a hatch. Here fbm of the same mean and height.
fn hills_native(x: f64, z: f64) -> f64 {
    8.0 + 22.0 * fbm(x / 420.0 + 1.9, z / 420.0 - 7.3, 4)
}

/// `wildH`'s parts; `h` is `wild_h(x, z)` to the bit (tested).
pub fn wild_parts(x: f64, z: f64) -> Wild {
    use crate::noise::ridged;
    use crate::sites::{BOUND, SEA_FLOOR};
    let d = max(x.abs(), z.abs()) - BOUND;
    let near = sm(400.0, 2400.0, d);
    let land = (fbm(x / 7000.0 + 31.7, z / 7000.0 - 12.3, 4) * 1.7 + 0.04) * near - (1.0 - near) * 0.5;
    if land < -0.12 {
        let h = SEA_FLOOR - 26.0 * near * min(1.0, -land * 2.0);
        return Wild { low: h, coast: 0.0, mtn: 0.0, t: 0.0, h, hills: 0.0 };
    }
    let coast = sm(-0.02, 0.25, land);
    let hl = hills(x, z);
    let low = 2.0 + coast * (40.0 + 45.0 * fbm(x / 1900.0 + 3.1, z / 1900.0 - 8.4, 3)) + coast * hl * 0.5;
    let belt = sm(-0.08, 0.24, fbm(x / 8000.0 - 7.1, z / 8000.0 + 3.3, 3));
    let r = ridged(x / 2400.0, z / 2400.0, 5);
    let mtn = belt * coast * r * r * 1700.0;
    let t = sm(-0.12, 0.0, land);
    let h = crate::mix(SEA_FLOOR - 4.0, low + mtn, t);
    Wild { low, coast, mtn, t, h, hills: hl }
}

/// Box blur of an `n` x `n` field, radius `r` cells (separable, the window clipped at the edges).
fn box_blur(n: usize, f: &[f64], r: usize) -> Vec<f64> {
    let pass = |src: &[f64], horiz: bool| -> Vec<f64> {
        let mut out = vec![0.0; n * n];
        let mut pre = vec![0.0; n + 1];
        for line in 0..n {
            let at = |i: usize| if horiz { line * n + i } else { i * n + line };
            for i in 0..n {
                pre[i + 1] = pre[i] + src[at(i)];
            }
            for i in 0..n {
                let (a, b) = (i.saturating_sub(r), (i + r + 1).min(n));
                out[at(i)] = (pre[b] - pre[a]) / (b - a) as f64;
            }
        }
        out
    };
    pass(&pass(f, true), false)
}

/// Sliding maximum over a square window of radius `r` cells.
fn max_filter(n: usize, f: &[f64], r: usize) -> Vec<f64> {
    let pass = |src: &[f64], horiz: bool| -> Vec<f64> {
        let mut out = vec![0.0; n * n];
        let mut dq: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
        for line in 0..n {
            let at = |i: usize| if horiz { line * n + i } else { i * n + line };
            dq.clear();
            let mut next = 0usize;
            for i in 0..n {
                while next < n && next <= i + r {
                    while let Some(&b) = dq.back() {
                        if src[at(b)] <= src[at(next)] {
                            dq.pop_back();
                        } else {
                            break;
                        }
                    }
                    dq.push_back(next);
                    next += 1;
                }
                while let Some(&a) = dq.front() {
                    if a + r < i {
                        dq.pop_front();
                    } else {
                        break;
                    }
                }
                out[at(i)] = src[at(*dq.front().unwrap())];
            }
        }
        out
    };
    pass(&pass(f, true), false)
}

/// The surfaces of the zone's native grid: the source's rules (terrain.rs `Zone::bake`, on the new slopes), then
/// scree below crags and gravel in the stream beds.
fn surfaces(h: &[f32], area: &Lattice) -> Vec<u8> {
    let zn = zone();
    let n = ZONE_N;
    let mut sid = vec![S_SAND; n * n];
    for j in 1..n - 1 {
        let z = -ZONE_E + j as f64 * ZONE_C;
        for i in 1..n - 1 {
            let k = j * n + i;
            let hk = h[k] as f64;
            let x = -ZONE_E + i as f64 * ZONE_C;
            let gx = (h[k + 1] as f64 - h[k - 1] as f64) / (2.0 * ZONE_C);
            let gz = (h[k + n] as f64 - h[k - n] as f64) / (2.0 * ZONE_C);
            let sl = hypot2(gx, gz);
            let p = zn.plan_at(x, z);
            let (wb, s) = (p.wb, p.s);
            if hk <= 0.0 {
                sid[k] = if (wb > 0.4 || hk < -4.0) && sl < 0.45 {
                    S_SAND
                } else if sl > 0.25 || p.wc > 0.5 {
                    S_ROCK
                } else {
                    S_SHINGLE
                };
                continue;
            }
            let n1 = noise(x / 13.0 + 7.7, z / 13.0 - 1.3);
            let a = area.at(x, z);
            sid[k] = if sl > 0.85 || (p.wc > 0.5 && s < 25.0 && sl > 0.45) {
                S_ROCK
            } else if wb > 0.35 && hk < 0.6 && sl < 0.2 {
                S_WET
            } else if wb > 0.3 + 0.25 * n1 && s < 52.0 + 18.0 * n1 && p.r < 30.0 {
                if s > 40.0 && n1 > 0.25 { S_GRASS } else { S_SAND }
            } else if wb < 0.35 && hk < 1.5 && s < 14.0 {
                if sl > 0.5 { S_ROCK } else { S_SHINGLE }
            } else if p.riv > 0.55 && sl < 0.12 && hk < 4.0 {
                S_MARSH
            } else if p.riv > 0.75 && sl < 0.1 {
                S_MUD
            } else if a > 600_000.0 && sl < 0.08 {
                S_MUD // (native) a stream's wet bed and banks
            } else if (sl > 0.6 && n1 > -0.1) || (sl > 0.42 && n1 > 0.3) || (hk > 230.0 && sl > 0.3) {
                S_ROCK
            } else if sl > 0.6 && sl <= 0.85 && hk > 80.0 {
                S_SHINGLE // (native) scree under the crags
            } else if (noise(x / 19.0 - 3.3, z / 19.0 + 6.1) < -0.56 && sl > 0.12 && sl < 0.3)
                || (sl > 0.4 && n1 < -0.4)
            {
                S_DIRT
            } else {
                S_GRASS
            };
        }
    }
    sid
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_distance_transform_is_euclidean() {
        let n = 33;
        let mut m = vec![false; n * n];
        m[16 * n + 16] = true;
        m[0] = true;
        let d = distance(n, &m);
        for j in 0..n {
            for i in 0..n {
                let a = (((i as f64 - 16.0).powi(2) + (j as f64 - 16.0).powi(2)).sqrt())
                    .min(((i * i + j * j) as f64).sqrt());
                assert!((d[j * n + i] - a).abs() < 1e-9, "({i}, {j}): {} vs {a}", d[j * n + i]);
            }
        }
    }
}

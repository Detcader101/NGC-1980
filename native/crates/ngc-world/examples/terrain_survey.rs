//! The terrain instruments, without a window: samples the world's ground over a region and writes a 2 x 2 panel of
//! maps (hillshade; slope; height with contours; drainage) as a PNG, and the numbers (`ngc_world::survey`) as text.
//!
//!   cargo run --release -p ngc-world --example terrain_survey -- [options]
//!     --region zone | far | spine | home | west | x0,z0,x1,z1   (default zone)
//!     --cell <m>            grid spacing (default: the region's)
//!     --profile source | native   (default source)
//!     --ground raw | island       raw: the natural ground (rawH); island: with the lived-in world's beds and
//!                                 platforms (islandH; the network is built for the region first)
//!     --out <dir>           where the PNG and the text go (default .)
//!     --px <n>              each map's side in the panel (default 512)
//!     --coast               also the coast's profile by kind (zone regions)
//!     --cost                also the cost of a height query (rawH and islandH, inside the zone and outside)
//!
//! Map orientation: north (-z) at the top, east (+x) to the right.

use std::io::Write;
use std::time::Instant;

use flate2::{Compression, Crc, write::ZlibEncoder};
use ngc_world::net::Net;
use ngc_world::profile::TerrainProfile;
use ngc_world::survey::{Field, survey};
use ngc_world::{ZONE_E, zone};

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    let mut crc = Crc::new();
    crc.update(kind);
    crc.update(body);
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    out.extend_from_slice(&crc.sum().to_be_bytes());
}

/// 8-bit RGB PNG.
fn png(w: usize, h: usize, rgb: &[[u8; 3]]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for row in 0..h {
        raw.push(0);
        for p in &rgb[row * w..(row + 1) * w] {
            raw.extend_from_slice(p);
        }
    }
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    z.write_all(&raw).unwrap();
    let idat = z.finish().unwrap();
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &idat);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// A colour ramp through stops (value, rgb 0..1).
fn ramp(stops: &[(f64, [f64; 3])], v: f64) -> [f64; 3] {
    if v <= stops[0].0 {
        return stops[0].1;
    }
    for w in stops.windows(2) {
        if v <= w[1].0 {
            return lerp3(w[0].1, w[1].1, (v - w[0].0) / (w[1].0 - w[0].0));
        }
    }
    stops[stops.len() - 1].1
}

const SEA: [f64; 3] = [0.55, 0.68, 0.80];

/// Box-filters an `nx` x `nz` image down to `px` on its longer side.
fn shrink(nx: usize, nz: usize, img: &[[f64; 3]], px: usize) -> (usize, usize, Vec<[f64; 3]>) {
    let s = (nx.max(nz) as f64 / px as f64).max(1.0);
    let (w, h) = (((nx as f64) / s).round() as usize, ((nz as f64) / s).round() as usize);
    let mut out = vec![[0.0; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let (i0, i1) =
                ((x as f64 * s) as usize, (((x + 1) as f64 * s) as usize).min(nx).max((x as f64 * s) as usize + 1));
            let (j0, j1) =
                ((y as f64 * s) as usize, (((y + 1) as f64 * s) as usize).min(nz).max((y as f64 * s) as usize + 1));
            let mut acc = [0.0; 3];
            let mut c = 0.0;
            for j in j0..j1 {
                for i in i0..i1 {
                    let p = img[j * nx + i];
                    acc[0] += p[0];
                    acc[1] += p[1];
                    acc[2] += p[2];
                    c += 1.0;
                }
            }
            out[y * w + x] = [acc[0] / c, acc[1] / c, acc[2] / c];
        }
    }
    (w, h, out)
}

struct Region {
    name: String,
    x0: f64,
    z0: f64,
    x1: f64,
    z1: f64,
    cell: f64,
}

fn region(spec: &str) -> Region {
    let r = |name: &str, x0, z0, x1, z1, cell| Region { name: name.into(), x0, z0, x1, z1, cell };
    match spec {
        "zone" => r("zone", -ZONE_E, -ZONE_E, ZONE_E, ZONE_E, 5.0),
        "far" => r("far", -12000.0, -12000.0, 12000.0, 12000.0, 20.0),
        // the mountain spine across the north of the main island, NORTH ROCK to IRONHOLD
        "spine" => r("spine", -1800.0, -2300.0, 1800.0, -700.0, 2.5),
        // HOME ISLAND and PELICAN
        "home" => r("home", -2400.0, 1000.0, -300.0, 2150.0, 2.5),
        // the granite hills of the west, LOOKOUT and DRIFTWOOD
        "west" => r("west", -2600.0, -900.0, -900.0, 800.0, 2.5),
        s => {
            let v: Vec<f64> = s.split(',').map(|t| t.parse().expect("x0,z0,x1,z1")).collect();
            assert_eq!(v.len(), 4, "a region is zone, far, spine, home, west or x0,z0,x1,z1");
            r("box", v[0], v[1], v[2], v[3], 10.0)
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let flag = |k: &str| args.iter().any(|a| a == k);
    let mut reg = region(&opt("--region").unwrap_or_else(|| "zone".into()));
    if let Some(c) = opt("--cell") {
        reg.cell = c.parse().unwrap();
    }
    let profile = match opt("--profile").as_deref() {
        None | Some("source") => TerrainProfile::Source,
        Some("native") => TerrainProfile::Native,
        Some(p) => panic!("unknown profile {p}"),
    };
    let island = opt("--ground").as_deref() == Some("island");
    let out = opt("--out").unwrap_or_else(|| ".".into());
    let px: usize = opt("--px").map_or(512, |p| p.parse().unwrap());
    let tag = format!("{}-{}{}", reg.name, profile.name(), if island { "-island" } else { "" });

    let t = Instant::now();
    let _ = zone();
    let t_zone = t.elapsed().as_secs_f64();
    let t = Instant::now();
    profile.prepare();
    let t_prep = t.elapsed().as_secs_f64();
    if profile == TerrainProfile::Native {
        let g = ngc_world::native::native();
        eprintln!(
            "native ground ({}): fields {:.2} s, 2.5 m grid and surfaces {:.2} s",
            g.origin, g.times[0], g.times[1]
        );
        for l in &g.log {
            eprintln!("  {l}");
        }
    }
    let nx = ((reg.x1 - reg.x0) / reg.cell).round() as usize + 1;
    let nz = ((reg.z1 - reg.z0) / reg.cell).round() as usize + 1;
    let mut net = Net::with_profile(profile);
    let t = Instant::now();
    if island {
        let r = reg.x0.abs().max(reg.x1.abs()).max(reg.z0.abs()).max(reg.z1.abs());
        net.build_ahead(r);
    }
    let t_net = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let f = if island {
        Field::sample(reg.x0, reg.z0, nx, nz, reg.cell, &mut |x, z| net.island_h(x, z))
    } else {
        Field::sample(reg.x0, reg.z0, nx, nz, reg.cell, &mut |x, z| profile.raw_h(x, z))
    };
    let t_sample = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let flow = f.flow();
    let s = survey(&f, &flow, &|_| true);
    let t_survey = t.elapsed().as_secs_f64();

    let mut txt = String::new();
    use std::fmt::Write as _;
    writeln!(
        txt,
        "# {tag}: x {}..{}, z {}..{}, {} x {} points at {} m",
        reg.x0, reg.x1, reg.z0, reg.z1, nx, nz, reg.cell
    )
    .unwrap();
    write!(txt, "{s}").unwrap();
    writeln!(
        txt,
        "time: zone bake {t_zone:.2} s, profile {t_prep:.2} s, network {t_net:.2} s, sampling {t_sample:.2} s ({:.0} ns a point), survey {t_survey:.2} s",
        t_sample * 1e9 / (nx * nz) as f64
    )
    .unwrap();

    // ---- the maps
    let n = nx * nz;
    let span = s.h_max.max(10.0);
    let shade = f.hillshade(if reg.cell >= 20.0 { 2.0 } else { 1.0 });
    let sl = f.slope_deg();
    let acc = flow.accumulate(None);
    let a_cell = reg.cell * reg.cell;
    let ci = if span < 150.0 {
        5.0
    } else if span < 450.0 {
        10.0
    } else if span < 900.0 {
        25.0
    } else {
        100.0
    };
    let band = |h: f64| (h / ci).floor();
    let mut m_shade = vec![[0.0; 3]; n];
    let mut m_slope = vec![[0.0; 3]; n];
    let mut m_height = vec![[0.0; 3]; n];
    let mut m_drain = vec![[0.0; 3]; n];
    let slope_ramp = [
        (0.0, [0.93, 0.95, 0.88]),
        (5.0, [0.70, 0.86, 0.55]),
        (15.0, [0.95, 0.88, 0.35]),
        (25.0, [0.93, 0.55, 0.22]),
        (35.0, [0.80, 0.15, 0.15]),
        (45.0, [0.45, 0.05, 0.40]),
        (60.0, [0.08, 0.02, 0.08]),
    ];
    let hyps = [
        (0.0, [0.42, 0.62, 0.36]),
        (0.15, [0.66, 0.76, 0.46]),
        (0.35, [0.90, 0.86, 0.58]),
        (0.6, [0.78, 0.60, 0.40]),
        (0.85, [0.62, 0.52, 0.48]),
        (1.0, [0.97, 0.97, 0.97]),
    ];
    for j in 0..nz {
        for i in 0..nx {
            let k = j * nx + i;
            let h = f.h[k];
            let sh = shade[k];
            let wet = h <= 0.0;
            let depth = (-h / 30.0).clamp(0.0, 1.0);
            let sea = lerp3(SEA, [0.25, 0.40, 0.58], depth);
            m_shade[k] = if wet { lerp3(sea, [0.0; 3], 0.4 * (1.0 - sh)) } else { [sh * 0.95 + 0.05; 3] };
            m_slope[k] = if wet { sea } else { ramp(&slope_ramp, sl[k]) };
            let mut c = if wet { sea } else { ramp(&hyps, h / span) };
            if !wet {
                c = lerp3(c, [0.0; 3], 0.35 * (1.0 - sh));
                // a contour where the band changes to the east or south
                let b = band(h);
                let e = if i + 1 < nx { band(f.h[k + 1]) } else { b };
                let so = if j + 1 < nz { band(f.h[k + nx]) } else { b };
                if e != b || so != b {
                    let major = ((b.max(e).max(so)) as i64).rem_euclid(5) == 0;
                    c = lerp3(c, [0.25, 0.15, 0.05], if major { 0.85 } else { 0.45 });
                }
            } else if h > -0.5 {
                c = [0.15, 0.15, 0.2];
            }
            m_height[k] = c;
            let km2 = acc[k] * a_cell / 1e6;
            let mut d = if wet { sea } else { [0.55 + 0.4 * sh; 3] };
            if !wet {
                let hol = flow.filled[k] - h;
                if hol > 0.5 {
                    d = lerp3(d, [0.85, 0.1, 0.1], 0.35 + 0.65 * (hol / 5.0).min(1.0));
                }
                if km2 >= 0.01 {
                    let t = ((km2 / 0.01).log10() / 3.0).clamp(0.0, 1.0);
                    d = lerp3([0.35, 0.6, 0.95], [0.0, 0.1, 0.55], t);
                }
            }
            m_drain[k] = d;
        }
    }
    let maps = [m_shade, m_slope, m_height, m_drain];
    let parts: Vec<(usize, usize, Vec<[f64; 3]>)> = maps.iter().map(|m| shrink(nx, nz, m, px)).collect();
    let (w, h) = (parts[0].0, parts[0].1);
    let gap = 6;
    let (pw, ph) = (w * 2 + gap, h * 2 + gap);
    let mut panel = vec![[255u8; 3]; pw * ph];
    for (q, (_, _, img)) in parts.iter().enumerate() {
        let (ox, oy) = ((q % 2) * (w + gap), (q / 2) * (h + gap));
        for y in 0..h {
            for x in 0..w {
                let c = img[y * w + x];
                panel[(oy + y) * pw + ox + x] = [
                    (c[0].clamp(0.0, 1.0) * 255.0) as u8,
                    (c[1].clamp(0.0, 1.0) * 255.0) as u8,
                    (c[2].clamp(0.0, 1.0) * 255.0) as u8,
                ];
            }
        }
    }
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(format!("{out}/{tag}.png"), png(pw, ph, &panel)).unwrap();
    writeln!(txt, "maps: {tag}.png ({pw} x {ph}): hillshade | slope (white 0, yellow 15, red 35, black 60 deg) / height, contours every {ci} m (bold x5) | drainage (blue: over 0.01 km2 upstream; red: closed hollows)").unwrap();

    if flag("--coast") {
        // the coast's profile, seabed to dune, by kind (the plan's signed distance s to the coast, + inland)
        let zn = zone();
        let bins = 50usize; // -200..+300 in 10 m
        let mut sum = vec![[0.0f64; 3]; bins];
        let mut cnt = vec![[0usize; 3]; bins];
        for j in 0..nz {
            for i in 0..nx {
                let (x, z) = (f.x0 + i as f64 * f.cell, f.z0 + j as f64 * f.cell);
                if x.abs() > ZONE_E - 200.0 || z.abs() > ZONE_E - 200.0 {
                    continue;
                }
                let p = zn.plan_at(x, z);
                if !(-200.0..300.0).contains(&p.s) {
                    continue;
                }
                let kind = if p.wb > 0.5 {
                    0
                } else if p.wc > 0.5 {
                    1
                } else {
                    2
                };
                let b = ((p.s + 200.0) / 10.0) as usize;
                sum[b][kind] += f.h[j * nx + i];
                cnt[b][kind] += 1;
            }
        }
        writeln!(
            txt,
            "coast profile: mean height (m) by signed distance to the coast (m, + inland): beach | cliff | rocky"
        )
        .unwrap();
        for b in 0..bins {
            let s0 = b as f64 * 10.0 - 200.0;
            if !(s0 % 20.0 == 0.0 || (-40.0..80.0).contains(&s0)) {
                continue;
            }
            let c = |q: usize| {
                if cnt[b][q] > 20 { format!("{:7.2}", sum[b][q] / cnt[b][q] as f64) } else { "      -".into() }
            };
            writeln!(txt, "  s {:>5}..{:>4}: {} | {} | {}", s0, s0 + 10.0, c(0), c(1), c(2)).unwrap();
        }
    }

    if flag("--cost") {
        // the cost of one height query: 1,000,000 points in a fixed pseudo-random order
        let pts = |x0: f64, x1: f64, n: usize| -> Vec<(f64, f64)> {
            let mut g = ngc_core::rng::Mulberry32::new(77);
            (0..n).map(|_| (g.range(x0, x1), g.range(x0, x1))).collect()
        };
        let inside = pts(-2400.0, 2400.0, 1_000_000);
        let outside: Vec<(f64, f64)> = pts(-12000.0, 12000.0, 2_000_000)
            .into_iter()
            .filter(|p| p.0.abs().max(p.1.abs()) > 3000.0)
            .take(1_000_000)
            .collect();
        let mut net = Net::with_profile(profile);
        net.build_ahead(12800.0);
        net.freeze(true);
        for (what, set) in [("inside the zone", &inside), ("outside", &outside)] {
            let t = Instant::now();
            let mut acc = 0.0;
            for &(x, z) in set.iter() {
                acc += profile.raw_h(x, z);
            }
            let raw = t.elapsed().as_secs_f64() * 1e9 / set.len() as f64;
            let t = Instant::now();
            for &(x, z) in set.iter() {
                acc += net.island_h(x, z);
            }
            let isl = t.elapsed().as_secs_f64() * 1e9 / set.len() as f64;
            writeln!(txt, "query cost {what}: rawH {raw:.0} ns, islandH {isl:.0} ns (checksum {acc:.3e})").unwrap();
        }
    }
    std::fs::write(format!("{out}/{tag}.txt"), &txt).unwrap();
    print!("{txt}");
}

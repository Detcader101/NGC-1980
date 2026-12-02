//! Glicko-2 against Mark E. Glickman, "Example of the Glicko-2 system" (Boston University, March 22, 2022;
//! https://www.glicko.net/glicko/glicko2.pdf, fetched 2026-11-23), pages 4-6. Every value is pinned to the precision the
//! paper prints it with (half a unit of its last digit), except where the paper computes from its own rounded values
//! (said at each).

use ngc_ladder::glicko2::{Book, Config, Game, Rating, SCALE, Trace, idle, update, update_traced};

fn near(name: &str, got: f64, want: f64, half_unit: f64) {
    assert!((got - want).abs() <= half_unit, "{name}: got {got}, the paper {want} (+- {half_unit})");
}

fn example() -> (Config, Rating, Vec<(Rating, f64)>) {
    let cfg = Config { tau: 0.5, ..Config::default() };
    let p = Rating { r: 1500.0, rd: 200.0, vol: 0.06 };
    let opp = |r: f64, rd: f64| Rating { r, rd, vol: 0.06 };
    (cfg, p, vec![(opp(1400.0, 30.0), 1.0), (opp(1550.0, 100.0), 0.0), (opp(1700.0, 300.0), 0.0)])
}

#[test]
fn glickman_worked_example() {
    let (cfg, p, games) = example();
    let mut t = Trace::default();
    let out = update_traced(&cfg, p, &games, Some(&mut t));
    near("mu", t.mu, 0.0, 0.0);
    near("phi", t.phi, 1.1513, 0.00005);
    let want = [
        [-0.5756, 0.1727, 0.9955, 0.639, 1.0],
        [0.2878, 0.5756, 0.9531, 0.432, 0.0],
        [1.1513, 1.7269, 0.7242, 0.303, 0.0],
    ];
    for (j, (g, w)) in t.opponents.iter().zip(want).enumerate() {
        near(&format!("mu_{j}"), g[0], w[0], 0.00005);
        near(&format!("phi_{j}"), g[1], w[1], 0.00005);
        near(&format!("g_{j}"), g[2], w[2], 0.00005);
        near(&format!("E_{j}"), g[3], w[3], 0.0005);
        near(&format!("s_{j}"), g[4], w[4], 0.0);
    }
    // v, Delta, fA and phi* the paper computes from its own rounded numbers (E to three decimals, phi to four): our
    // unrounded values differ from them by up to 0.11 % (Delta). Two checks instead of one: (1) the paper's arithmetic
    // from its printed inputs reproduces its printed values (so the difference is its rounding, not the method), (2) our
    // values lie within that rounding's reach (0.12 % relative).
    let (g1, g2, g3) = (0.9955f64, 0.9531f64, 0.7242f64);
    let (e1, e2, e3) = (0.639f64, 0.432f64, 0.303f64);
    let v_paper = 1.0 / (g1 * g1 * e1 * (1.0 - e1) + g2 * g2 * e2 * (1.0 - e2) + g3 * g3 * e3 * (1.0 - e3));
    near("v from the paper's rounded inputs", v_paper, 1.7785, 0.00005);
    let d_paper = 1.7785 * (g1 * (1.0 - e1) + g2 * (0.0 - e2) + g3 * (0.0 - e3));
    near("Delta from the paper's rounded inputs", d_paper, -0.4834, 0.00005);
    near("phi* from the paper's rounded inputs", (1.1513f64 * 1.1513 + 0.05999 * 0.05999).sqrt(), 1.152862, 0.0000005);
    let rel = |name: &str, got: f64, want: f64, r: f64| {
        assert!(((got - want) / want).abs() <= r, "{name}: got {got}, the paper {want} (+- {r} relative)")
    };
    rel("v", t.v, 1.7785, 0.0012);
    rel("Delta", t.delta, -0.4834, 0.0012);
    near("phi*", t.phi_star, 1.152862, 0.00001);
    // Step 5: k = 1, the iterations of the paper's table.
    assert_eq!(t.k, 1);
    near("A0", t.iterations[0][0], -5.62682, 0.000005);
    near("B0", t.iterations[0][1], -6.12682, 0.000005);
    rel("fA0", t.iterations[0][2], -0.00053567, 0.0012);
    near("fB0", t.iterations[0][3], 1.999675, 0.0000005);
    near("A1", t.iterations[1][0], -5.62682, 0.000005);
    near("B1", t.iterations[1][1], -5.62696, 0.000005);
    rel("fA1", t.iterations[1][2], -0.00026784, 0.0012);
    rel("fB1", t.iterations[1][3], 0.000000015238, 0.0012);
    near("A2", t.iterations[2][0], -5.62696, 0.000005);
    near("B2", t.iterations[2][1], -5.62696, 0.000005);
    assert_eq!(t.iterations.len(), 3, "the paper converges after two iterations");
    // sigma' = e^(-5.62696/2) = 0.0599960: the paper prints it cut (not rounded) to five decimals, 0.05999.
    assert_eq!((t.sigma * 100000.0).floor() / 100000.0, 0.05999);
    near("phi'", t.phi_new, 0.8722, 0.00005);
    near("mu'", t.mu_new, -0.2069, 0.00005);
    // r' = 173.7178 mu' + 1500: the paper's 1464.06 is from its rounded mu' (-0.2069); mu' known to +- 0.00005 gives
    // r' to +- 0.0087, so r' is checked to 0.01. RD' 151.52 holds to its printed precision.
    near("r'", out.r, 1464.06, 0.01);
    near("RD'", out.rd, 151.52, 0.005);
    assert_eq!(out.vol, t.sigma);
    // Our own unrounded values, pinned (a change in the arithmetic shows here; written down in the findings).
    assert_eq!(out.r, 1464.0506705393013);
    assert_eq!(out.rd, 151.51652412385727);
    assert_eq!(out.vol, 0.059995984286488495);
}

#[test]
fn idle_only_grows_the_deviation() {
    let cfg = Config::default();
    let p = Rating { r: 1600.0, rd: 100.0, vol: 0.06 };
    let q = idle(&cfg, p);
    assert_eq!(q.r, 1600.0);
    assert_eq!(q.vol, 0.06);
    let phi = 100.0 / SCALE;
    assert_eq!(q.rd, (phi * phi + 0.06 * 0.06).sqrt() * SCALE);
    assert_eq!(update(&cfg, p, &[]), q);
    // Never past the initial deviation (the native departure).
    let mut r = Rating { r: 1500.0, rd: 349.0, vol: 0.06 };
    for _ in 0..100 {
        r = idle(&cfg, r);
    }
    assert_eq!(r.rd, 350.0);
}

#[test]
fn book_matches_the_single_update_and_ignores_order() {
    // The paper's example through the book: the opponents' own ratings must be what they are at the period's start.
    let (cfg, _, _) = example();
    let mut book = Book::new(cfg);
    for (id, r, rd) in [("o1", 1400.0, 30.0), ("o2", 1550.0, 100.0), ("o3", 1700.0, 300.0), ("p", 1500.0, 200.0)] {
        book.pin(id, r, rd);
        book.entries.get_mut(id).unwrap().pinned = false;
        book.entries.get_mut(id).unwrap().games = 1;
    }
    let gm = |b: &str, s: f64| Game {
        class: "c".into(),
        event: "e".into(),
        period: 0,
        a: "p".into(),
        b: b.into(),
        score_a: s,
        key: format!("k-{b}"),
    };
    let games = [gm("o1", 1.0), gm("o2", 0.0), gm("o3", 0.0)];
    let mut b1 = book.clone();
    b1.rate_period(0, &games.iter().collect::<Vec<_>>());
    let (cfg2, p, g) = example();
    let want = update(&cfg2, p, &g);
    assert_eq!(b1.rating("p"), want);
    // Shuffled: bit-identical.
    let mut b2 = book.clone();
    b2.rate_period(0, &[&games[2], &games[0], &games[1]]);
    assert_eq!(b1, b2);
}

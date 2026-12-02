//! JavaScript runtime behaviours that are not maths but change results: the order `Array.prototype.sort` leaves
//! elements in, how a number prints, reading past the end of an array. Tested against V8: tools/golden/core/jsutil.mjs.

/// `Array.prototype.sort(cmp)` as V8 runs it, for fewer than 64 elements (TimSort's single-run case:
/// `CountAndMakeRun`, then `BinaryInsertionSort`). `cmp` answers like a JS comparator: negative, zero or positive
/// (a comparator returning a boolean is `true` -> 1, `false` -> 0).
///
/// Why not `sort_by`: with a consistent comparator any stable sort gives V8's result, but the game often writes
/// `a < b ? -1 : 1` or `a > b`, which never answer "equal" consistently, and then the result is whatever V8's exact
/// sequence of comparisons produces. This reproduces that sequence.
///
/// Panics at 64 elements or more: V8 then merges several runs, which is not ported. If the comparator is consistent
/// (`a - b`, or a three-way compare), use a stable `sort_by` there: the result is the same.
pub fn v8_sort<T>(a: &mut [T], mut cmp: impl FnMut(&T, &T) -> f64) {
    let n = a.len();
    if n < 2 {
        return;
    }
    assert!(n < 64, "v8_sort: only the single-run case (< 64 elements) is ported; got {n}");
    // CountAndMakeRun(0, n)
    let mut run = 2;
    let desc = cmp(&a[1], &a[0]) < 0.0;
    let mut idx = 2;
    while idx < n {
        let order = cmp(&a[idx], &a[idx - 1]);
        if desc {
            if order >= 0.0 {
                break;
            }
        } else if order < 0.0 {
            break;
        }
        run += 1;
        idx += 1;
    }
    if desc {
        a[..run].reverse();
    }
    // BinaryInsertionSort(0, run, n)
    let mut start = run;
    while start < n {
        let (mut left, mut right) = (0usize, start);
        while left < right {
            let mid = left + ((right - left) >> 1);
            if cmp(&a[start], &a[mid]) < 0.0 {
                right = mid;
            } else {
                left = mid + 1;
            }
        }
        a[left..=start].rotate_right(1);
        start += 1;
    }
}

/// `String(x)` / `'' + x` / `x.toString()` for a number, as JS prints it: the shortest digits that read back as
/// the same double, in fixed notation for 1e-6 <= |x| < 1e21 and exponent notation (`1.5e-7`, `1e+21`) outside.
///
/// Not Rust's `Display`: when two shortest digit strings are equally near the value (it happens with numbers that
/// came out of a `Float32Array`: 617.58892822265625 is exactly halfway between ...562 and ...563), V8 takes the one
/// whose last digit is even and Rust rounds up.
pub fn js_num_str(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x == 0.0 {
        return "0".to_string(); // also for -0
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    let (digits, exp) = shortest_digits(x.abs());
    let k = digits.len() as i32;
    let n = exp + 1; // digits before the decimal point
    let mut out = String::new();
    if x < 0.0 {
        out.push('-');
    }
    if k <= n && n <= 21 {
        out.push_str(&digits);
        out.extend(std::iter::repeat_n('0', (n - k) as usize));
    } else if 0 < n && n <= 21 {
        out.push_str(&digits[..n as usize]);
        out.push('.');
        out.push_str(&digits[n as usize..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', (-n) as usize));
        out.push_str(&digits);
    } else {
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        out.push(if exp < 0 { '-' } else { '+' });
        out.push_str(&exp.abs().to_string());
    }
    out
}

/// The shortest decimal digits of a positive finite double and the exponent of the first digit (`d.ddd x 10^exp`),
/// with V8's choice when two candidates are equally near: the even last digit.
fn shortest_digits(a: f64) -> (String, i32) {
    let s = format!("{a:e}");
    let (mantissa, e) = s.split_once('e').expect("exponent form");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let exp: i32 = e.parse().expect("exponent");
    let n = digits.len();
    if n < 15 {
        return (digits, exp); // a tie needs both candidates at the limit of a double's precision
    }
    // the exact decimal expansion (a double has at most 767 significant digits)
    let exact = format!("{a:.800e}");
    let (em, ee) = exact.split_once('e').expect("exponent form");
    if ee.parse::<i32>().expect("exponent") != exp {
        return (digits, exp);
    }
    let ed: Vec<u8> = em.bytes().filter(|c| *c != b'.').collect();
    let tie = ed[n] == b'5' && ed[n + 1..].iter().all(|&c| c == b'0');
    if !tie {
        return (digits, exp);
    }
    // the two candidates: the expansion cut after n digits, and that plus one in the last place
    let mut cand = ed[..n].to_vec();
    if (cand[n - 1] - b'0') % 2 == 1 {
        let mut i = n;
        loop {
            if i == 0 {
                return (digits, exp); // 99..9 + 1 changes the exponent: leave it to the formatter
            }
            i -= 1;
            if cand[i] == b'9' {
                cand[i] = b'0';
            } else {
                cand[i] += 1;
                break;
            }
        }
    }
    let cand = String::from_utf8(cand).expect("digits");
    // it must still read back as the same double (the interval is lopsided at a power of two)
    let reads_back = format!("{}.{}e{}", &cand[..1], &cand[1..], exp).parse::<f64>() == Ok(a);
    if reads_back { (cand, exp) } else { (digits, exp) }
}

/// `a[i]` of a JS array of numbers: `undefined` (NaN in arithmetic) before the start or past the end.
#[inline]
pub fn at_or_nan(a: &[f32], i: isize) -> f64 {
    if i < 0 || i as usize >= a.len() { f64::NAN } else { a[i as usize] as f64 }
}

/// `x.toFixed(digits)` (0 to 100 digits), exactly as ECMAScript specifies it: the exact decimal value of the double,
/// rounded to `digits` places with ties going to the larger magnitude ("if there are two such n, pick the larger n",
/// applied to |x|), the sign put back in front (so `(-1e-9).toFixed(5)` is `"-0.00000"`). |x| >= 1e21 and non-finite
/// values print as `String(x)`.
pub fn to_fixed(x: f64, digits: usize) -> String {
    if !x.is_finite() || x.abs() >= 1e21 {
        return js_num_str(x);
    }
    let neg = x < 0.0; // (-0).toFixed is "0.00000": the spec tests x < 0
    let a = x.abs();
    // the exact decimal expansion (a double has at most 1074 fractional digits)
    let s = format!("{a:.1100}");
    let (ip, fp) = s.split_once('.').unwrap();
    let mut digs: Vec<u8> = ip.bytes().chain(fp.bytes().take(digits)).map(|b| b - b'0').collect();
    let round_up = fp.as_bytes()[digits] >= b'5';
    if round_up {
        let mut k = digs.len();
        loop {
            if k == 0 {
                digs.insert(0, 1);
                break;
            }
            k -= 1;
            if digs[k] == 9 {
                digs[k] = 0;
            } else {
                digs[k] += 1;
                break;
            }
        }
    }
    let int_len = digs.len() - digits;
    let mut out = String::with_capacity(digs.len() + 2);
    if neg {
        out.push('-');
    }
    for (i, d) in digs.iter().enumerate() {
        if i == int_len {
            out.push('.');
        }
        out.push((b'0' + d) as char);
    }
    out
}

/// `+x.toFixed(digits)`: the rounded value as a number.
pub fn to_fixed_num(x: f64, digits: usize) -> f64 {
    to_fixed(x, digits).parse().expect("toFixed output parses")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_like_a_sort() {
        let mut g = crate::rng::Mulberry32::new(5);
        for n in 0..40 {
            let mut v: Vec<f64> = (0..n).map(|_| (g.next_f64() * 10.0).floor()).collect();
            let mut w = v.clone();
            v8_sort(&mut v, |a, b| a - b);
            w.sort_by(|a, b| a.partial_cmp(b).unwrap());
            assert_eq!(v, w);
        }
    }

    #[test]
    fn numbers_print_like_js() {
        assert_eq!(js_num_str(5.0), "5");
        assert_eq!(js_num_str(-0.0), "0");
        assert_eq!(js_num_str(0.1f32 as f64), "0.10000000149011612");
        assert_eq!(js_num_str(-1234.5), "-1234.5");
        assert_eq!(js_num_str(1e21), "1e+21");
        assert_eq!(js_num_str(1.5e-7), "1.5e-7");
        assert_eq!(js_num_str(0.000001), "0.000001");
        assert_eq!(js_num_str(f64::NEG_INFINITY), "-Infinity");
        assert_eq!(js_num_str(617.58892822265625), "617.5889282226562"); // a tie: V8 takes the even digit
        assert_eq!(js_num_str(1e20), "100000000000000000000");
        assert_eq!(js_num_str(-1.5e-7), "-1.5e-7");
        assert_eq!(js_num_str(5e-324), "5e-324");
    }
}

#[cfg(test)]
mod to_fixed_tests {
    use super::*;

    #[test]
    fn to_fixed_like_v8() {
        assert_eq!(to_fixed(0.015625, 5), "0.01563"); // an exact tie: the larger n
        assert_eq!(to_fixed(-0.015625, 5), "-0.01563");
        assert_eq!(to_fixed(1.005, 2), "1.00"); // 1.005 is below 1.005 in binary
        assert_eq!(to_fixed(-1e-9, 5), "-0.00000");
        assert_eq!(to_fixed(0.0, 5), "0.00000");
        assert_eq!(to_fixed(-0.0, 5), "0.00000");
        assert_eq!(to_fixed(9.999995, 5), "10.00000"); // V8: 9.999995 is 9.9999950000000002... in binary
        assert_eq!(to_fixed(9.9999951, 5), "10.00000");
        assert_eq!(to_fixed(123.456, 0), "123");
        assert_eq!(to_fixed(2.5, 0), "3");
        assert!(to_fixed_num(-1e-9, 5).is_sign_negative());
    }
}

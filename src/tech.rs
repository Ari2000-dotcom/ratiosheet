#![allow(clippy::excessive_precision)]
//! Engineering functions, the rest of mathematics, and text functions that count bytes.
use crate::{
    book::Book,
    calc::{Addr, E, Expr, V, Val},
    fmt::{self, plain, snap},
    funcs::{R, n, s},
    stats::{gamma_ln, gamma_parts},
};
use std::f64::consts::PI;

pub const LIST: &[(&str, &str, &str)] = &[
    ("ACOSH", "number", "Inverse hyperbolic cosine"),
    ("ACOT", "number", "Angle whose cotangent is the number"),
    ("ACOTH", "number", "Inverse hyperbolic cotangent"),
    ("ARABIC", "text", "Number written in Roman figures"),
    ("ASC", "text", "Wide letters made narrow"),
    ("ASINH", "number", "Inverse hyperbolic sine"),
    ("ATANH", "number", "Inverse hyperbolic tangent"),
    ("BASE", "number, radix, [min_length]", "Number written in another base"),
    ("BESSELI", "x, n", "Modified Bessel function In"),
    ("BESSELJ", "x, n", "Bessel function Jn"),
    ("BESSELK", "x, n", "Modified Bessel function Kn"),
    ("BESSELY", "x, n", "Bessel function Yn"),
    ("BIN2DEC", "number", "Binary to decimal"),
    ("BIN2HEX", "number, [places]", "Binary to hexadecimal"),
    ("BIN2OCT", "number, [places]", "Binary to octal"),
    ("BITAND", "number1, number2", "Bits set in both numbers"),
    ("BITLSHIFT", "number, shift_amount", "Moves bits left"),
    ("BITOR", "number1, number2", "Bits set in one or both numbers"),
    ("BITRSHIFT", "number, shift_amount", "Moves bits right"),
    ("BITXOR", "number1, number2", "Bits set in just one of the numbers"),
    ("CEILING.PRECISE", "number, [significance]", "Rounds up to a multiple"),
    ("COMBINA", "number, number_chosen", "Choices with repetition"),
    ("COMPLEX", "real_num, i_num, [suffix]", "Makes a complex number"),
    ("CONVERT", "number, from_unit, to_unit", "Changes one unit into another"),
    ("COT", "number", "Cotangent"),
    ("COTH", "number", "Hyperbolic cotangent"),
    ("CSC", "number", "Cosecant"),
    ("CSCH", "number", "Hyperbolic cosecant"),
    ("DEC2BIN", "number, [places]", "Decimal to binary"),
    ("DEC2HEX", "number, [places]", "Decimal to hexadecimal"),
    ("DEC2OCT", "number, [places]", "Decimal to octal"),
    ("DECIMAL", "text, radix", "Number from a text in another base"),
    ("DELTA", "number1, [number2]", "1 when two numbers are equal"),
    ("DOLLAR", "number, [decimals]", "Number as an amount of money"),
    ("ERF", "lower_limit, [upper_limit]", "Error function"),
    ("ERF.PRECISE", "x", "Error function"),
    ("ERFC", "x", "1 less the error function"),
    ("ERFC.PRECISE", "x", "1 less the error function"),
    ("FACTDOUBLE", "number", "Product of every second number"),
    ("FINDB", "find_text, within_text, [start_num]", "Place of a text in another, capitals matter"),
    ("FLOOR.PRECISE", "number, [significance]", "Rounds down to a multiple"),
    ("GESTEP", "number, [step]", "1 when a number reaches a step"),
    ("HEX2BIN", "number, [places]", "Hexadecimal to binary"),
    ("HEX2DEC", "number", "Hexadecimal to decimal"),
    ("HEX2OCT", "number, [places]", "Hexadecimal to octal"),
    ("IMABS", "inumber", "Length of a complex number"),
    ("IMAGINARY", "inumber", "Imaginary part"),
    ("IMARGUMENT", "inumber", "Angle of a complex number"),
    ("IMCONJUGATE", "inumber", "Conjugate of a complex number"),
    ("IMCOS", "inumber", "Cosine of a complex number"),
    ("IMCOSH", "inumber", "Hyperbolic cosine of a complex number"),
    ("IMCOT", "inumber", "Cotangent of a complex number"),
    ("IMCSC", "inumber", "Cosecant of a complex number"),
    ("IMCSCH", "inumber", "Hyperbolic cosecant of a complex number"),
    ("IMDIV", "inumber1, inumber2", "Divides complex numbers"),
    ("IMEXP", "inumber", "e to a complex power"),
    ("IMLN", "inumber", "Natural logarithm of a complex number"),
    ("IMLOG10", "inumber", "Logarithm to base 10 of a complex number"),
    ("IMLOG2", "inumber", "Logarithm to base 2 of a complex number"),
    ("IMPOWER", "inumber, number", "Power of a complex number"),
    ("IMPRODUCT", "inumber1, ...", "Multiplies complex numbers"),
    ("IMREAL", "inumber", "Real part"),
    ("IMSEC", "inumber", "Secant of a complex number"),
    ("IMSECH", "inumber", "Hyperbolic secant of a complex number"),
    ("IMSIN", "inumber", "Sine of a complex number"),
    ("IMSINH", "inumber", "Hyperbolic sine of a complex number"),
    ("IMSQRT", "inumber", "Square root of a complex number"),
    ("IMSUB", "inumber1, inumber2", "Subtracts complex numbers"),
    ("IMSUM", "inumber1, ...", "Adds complex numbers"),
    ("IMTAN", "inumber", "Tangent of a complex number"),
    ("ISO.CEILING", "number, [significance]", "Rounds up to a multiple"),
    ("LEFTB", "text, [num_bytes]", "First characters"),
    ("LENB", "text", "Length"),
    ("MIDB", "text, start_num, num_bytes", "Characters from the middle"),
    ("MULTINOMIAL", "number1, ...", "Factorial of a sum divided by the factorials"),
    ("OCT2BIN", "number, [places]", "Octal to binary"),
    ("OCT2DEC", "number", "Octal to decimal"),
    ("OCT2HEX", "number, [places]", "Octal to hexadecimal"),
    ("REPLACEB", "old_text, start_num, num_bytes, new_text", "Replaces characters at a place"),
    ("RIGHTB", "text, [num_bytes]", "Last characters"),
    ("ROMAN", "number, [form]", "Number in Roman figures"),
    ("SEARCHB", "find_text, within_text, [start_num]", "Place of a text in another, * and ? allowed"),
    ("SEC", "number", "Secant"),
    ("SECH", "number", "Hyperbolic secant"),
    ("SERIESSUM", "x, n, m, coefficients", "Sum of a power series"),
    ("SQRTPI", "number", "Square root of a number times pi"),
];

type C = (f64, f64);
fn complex(v: &V) -> R<(C, Option<char>)> {
    let t = match v {
        V::Bool(_) => return Err(E::Value),
        v => v.text()?,
    };
    let t = t.trim();
    if t.is_empty() {
        return Ok(((0., 0.), None));
    }
    let read = |t: &str| t.parse::<f64>().ok().filter(|x| x.is_finite()).ok_or(E::Num);
    let Some(body) = t.strip_suffix(['i', 'j']) else { return Ok(((read(t)?, 0.), None)) };
    let mark = t.chars().last();
    // The sign between the two parts, not one of a power of ten.
    let b = body.as_bytes();
    let cut = (1..b.len()).rev().find(|i| matches!(b[*i], b'+' | b'-') && !matches!(b[*i - 1], b'e' | b'E'));
    let (re, im) = cut.map_or(("", body), |i| body.split_at(i));
    let im = match im {
        "" | "+" => 1.,
        "-" => -1.,
        t => read(t)?,
    };
    Ok(((if re.is_empty() { 0. } else { read(re)? }, im), mark))
}
fn written((re, im): C, mark: char) -> R<V> {
    if !re.is_finite() || !im.is_finite() {
        return Err(E::Num);
    }
    let part = match im {
        1. => mark.to_string(),
        -1. => format!("-{mark}"),
        _ => format!("{}{mark}", plain(im)),
    };
    Ok(s(match (re == 0., im == 0.) {
        (_, true) => plain(re),
        (true, _) => part,
        _ if im > 0. => format!("{}+{part}", plain(re)),
        _ => format!("{}{part}", plain(re)),
    }))
}
fn times(a: C, b: C) -> C {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}
fn over(a: C, b: C) -> R<C> {
    let d = b.0 * b.0 + b.1 * b.1;
    if d == 0. { Err(E::Num) } else { Ok(((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)) }
}
fn sin(z: C) -> C {
    (z.0.sin() * z.1.cosh(), z.0.cos() * z.1.sinh())
}
fn cos(z: C) -> C {
    (z.0.cos() * z.1.cosh(), -z.0.sin() * z.1.sinh())
}
fn sinh(z: C) -> C {
    (z.0.sinh() * z.1.cos(), z.0.cosh() * z.1.sin())
}
fn cosh(z: C) -> C {
    (z.0.cosh() * z.1.cos(), z.0.sinh() * z.1.sin())
}

/// Reads a number in base 2, 8 or 16 with ten figures at most; the highest bit is the sign.
fn based(v: &V, base: u32) -> R<i64> {
    let t = match v {
        V::Bool(_) => return Err(E::Value),
        v => v.text()?,
    };
    if t.len() > 10 {
        return Err(E::Num);
    }
    if t.is_empty() {
        return Ok(0);
    }
    let x = i64::from_str_radix(&t, base).ok().filter(|_| !t.starts_with(['+', '-'])).ok_or(E::Num)?;
    let top = i64::from(base).pow(10);
    Ok(if x >= top / 2 { x - top } else { x })
}
fn in_base(x: i64, base: u32, places: Option<f64>) -> R<V> {
    let top = i64::from(base).pow(10);
    if x < -top / 2 || x >= top / 2 {
        return Err(E::Num);
    }
    let t = digits(if x < 0 { (x + top) as u64 } else { x as u64 }, base);
    match places {
        Some(_) if x < 0 => Ok(s(t)),
        Some(p) if !(1. ..=10.).contains(&p) || (p as usize) < t.len() => Err(E::Num),
        Some(p) => Ok(s(format!("{t:0>w$}", w = p as usize))),
        None => Ok(s(t)),
    }
}
fn digits(mut x: u64, base: u32) -> String {
    let mut out = vec![];
    loop {
        out.push(char::from_digit((x % u64::from(base)) as u32, base).unwrap_or('0').to_ascii_uppercase());
        x /= u64::from(base);
        if x == 0 {
            return out.iter().rev().collect();
        }
    }
}

/// Integral by Gauss's rule on many short pieces.
fn integral(a: f64, b: f64, pieces: u32, f: impl Fn(f64) -> f64) -> f64 {
    const G: [(f64, f64); 4] = [
        (0.1834346424956498, 0.3626837833783620),
        (0.5255324099163290, 0.3137066458778873),
        (0.7966664774136267, 0.2223810344533745),
        (0.9602898564975363, 0.1012285362903763),
    ];
    let h = (b - a) / f64::from(pieces) / 2.;
    (0..pieces)
        .map(|i| {
            let m = a + h * f64::from(2 * i + 1);
            G.iter().map(|(x, w)| w * (f(m - h * x) + f(m + h * x))).sum::<f64>()
        })
        .sum::<f64>()
        * h
}
fn bessel(kind: char, x: f64, k: f64) -> R<f64> {
    if k < 0. || k > 1000. || x.abs() > 5000. {
        return Err(E::Num);
    }
    if "KY".contains(kind) && x <= 0. {
        return Err(E::Num);
    }
    let parts = (x.abs() + k + 40.) as u32;
    // Where e to the minus x cosh t has died out.
    let far = ((750. + 8. * k) / x.max(1e-12)).max(2.).ln() + 1.;
    Ok(match kind {
        'J' => integral(0., PI, parts, |t| (k * t - x * t.sin()).cos()) / PI,
        'I' => integral(0., PI, parts, |t| (x * t.cos()).exp() * (k * t).cos()) / PI,
        'K' => integral(0., far, 600, |t| ((k * t - x * t.cosh()).exp() + (-k * t - x * t.cosh()).exp()) / 2.),
        _ => {
            let sign = if k % 2. == 0. { 1. } else { -1. };
            integral(0., PI, parts, |t| (x * t.sin() - k * t).sin()) / PI
                - integral(0., far, 600, |t| (k * t - x * t.sinh()).exp() + sign * (-k * t - x * t.sinh()).exp()) / PI
        }
    })
}
fn erf(x: f64) -> f64 {
    gamma_parts(0.5, x * x).0 * x.signum()
}

fn roman(mut v: i64, form: usize) -> String {
    const L: [(char, i64); 7] = [('M', 1000), ('D', 500), ('C', 100), ('L', 50), ('X', 10), ('V', 5), ('I', 1)];
    let mut out = String::new();
    for i in 0..4 {
        let mut k = 2 * i;
        let d = v / L[k].1;
        if d % 5 == 4 {
            let big = if d == 4 { k - 1 } else { k - 2 };
            let mut steps = 0;
            while steps < form && k < 6 {
                steps += 1;
                if L[big].1 - L[k + 1].1 <= v { k += 1 } else { steps = form }
            }
            out.push(L[k].0);
            out.push(L[big].0);
            v += L[k].1 - L[big].1;
        } else {
            if d > 4 {
                out.push(L[k - 1].0);
            }
            (0..d % 5).for_each(|_| out.push(L[k].0));
            v %= L[k].1;
        }
    }
    out
}

/// Units of CONVERT: kind, size in the kind's own unit, and whether k, M, m and so on may stand before it.
const UNITS: &[(&str, char, f64, bool)] = &[
    ("g", 'm', 1., true),
    ("sg", 'm', 14593.9029372064, false),
    ("lbm", 'm', 453.59237, false),
    ("u", 'm', 1.66053100460465e-24, true),
    ("ozm", 'm', 28.349523125, false),
    ("grain", 'm', 0.06479891, false),
    ("cwt", 'm', 45359.237, false),
    ("shweight", 'm', 45359.237, false),
    ("uk_cwt", 'm', 50802.34544, false),
    ("lcwt", 'm', 50802.34544, false),
    ("hweight", 'm', 50802.34544, false),
    ("stone", 'm', 6350.29318, false),
    ("ton", 'm', 907184.74, false),
    ("uk_ton", 'm', 1016046.9088, false),
    ("LTON", 'm', 1016046.9088, false),
    ("brton", 'm', 1016046.9088, false),
    ("m", 'l', 1., true),
    ("mi", 'l', 1609.344, false),
    ("Nmi", 'l', 1852., false),
    ("in", 'l', 0.0254, false),
    ("ft", 'l', 0.3048, false),
    ("yd", 'l', 0.9144, false),
    ("ang", 'l', 1e-10, true),
    ("ell", 'l', 1.143, false),
    ("ly", 'l', 9.46073047258080e15, true),
    ("parsec", 'l', 3.08567758128155e16, true),
    ("pc", 'l', 3.08567758128155e16, true),
    ("Picapt", 'l', 0.0254 / 72., false),
    ("Pica", 'l', 0.0254 / 72., false),
    ("pica", 'l', 0.0254 / 6., false),
    ("survey_mi", 'l', 1609.34721869444, false),
    ("yr", 't', 31557600., false),
    ("day", 't', 86400., false),
    ("d", 't', 86400., false),
    ("hr", 't', 3600., false),
    ("mn", 't', 60., false),
    ("min", 't', 60., false),
    ("sec", 't', 1., true),
    ("s", 't', 1., true),
    ("Pa", 'p', 1., true),
    ("p", 'p', 1., true),
    ("atm", 'p', 101325., true),
    ("at", 'p', 101325., true),
    ("mmHg", 'p', 133.322, true),
    ("psi", 'p', 6894.75729316836, false),
    ("Torr", 'p', 133.322368421053, false),
    ("N", 'f', 1., true),
    ("dyn", 'f', 1e-5, true),
    ("dy", 'f', 1e-5, true),
    ("lbf", 'f', 4.4482216152605, false),
    ("pond", 'f', 9.80665e-3, true),
    ("J", 'e', 1., true),
    ("e", 'e', 1e-7, true),
    ("c", 'e', 4.184, true),
    ("cal", 'e', 4.1868, true),
    ("eV", 'e', 1.602176487e-19, true),
    ("ev", 'e', 1.602176487e-19, true),
    ("HPh", 'e', 2684519.53769617, false),
    ("hh", 'e', 2684519.53769617, false),
    ("Wh", 'e', 3600., true),
    ("wh", 'e', 3600., true),
    ("flb", 'e', 1.3558179483314, false),
    ("BTU", 'e', 1055.05585262, false),
    ("btu", 'e', 1055.05585262, false),
    ("HP", 'w', 745.69987158227, false),
    ("h", 'w', 745.69987158227, false),
    ("PS", 'w', 735.49875, false),
    ("W", 'w', 1., true),
    ("w", 'w', 1., true),
    ("T", 'g', 1., true),
    ("ga", 'g', 1e-4, true),
    ("tsp", 'v', 4.92892159375e-6, false),
    ("tspm", 'v', 5e-6, false),
    ("tbs", 'v', 1.478676478125e-5, false),
    ("oz", 'v', 2.95735295625e-5, false),
    ("cup", 'v', 2.365882365e-4, false),
    ("pt", 'v', 4.73176473e-4, false),
    ("us_pt", 'v', 4.73176473e-4, false),
    ("uk_pt", 'v', 5.6826125e-4, false),
    ("qt", 'v', 9.46352946e-4, false),
    ("uk_qt", 'v', 1.1365225e-3, false),
    ("gal", 'v', 3.785411784e-3, false),
    ("uk_gal", 'v', 4.54609e-3, false),
    ("l", 'v', 1e-3, true),
    ("L", 'v', 1e-3, true),
    ("lt", 'v', 1e-3, true),
    ("ang3", 'v', 1e-30, true),
    ("barrel", 'v', 0.158987294928, false),
    ("bushel", 'v', 0.03523907016688, false),
    ("ft3", 'v', 0.028316846592, false),
    ("in3", 'v', 1.6387064e-5, false),
    ("ly3", 'v', 8.46786664623715e47, false),
    ("m3", 'v', 1., true),
    ("mi3", 'v', 4168181825.44058, false),
    ("yd3", 'v', 0.764554857984, false),
    ("Nmi3", 'v', 6352182208., false),
    ("GRT", 'v', 2.8316846592, false),
    ("regton", 'v', 2.8316846592, false),
    ("MTON", 'v', 1.13267386368, false),
    ("uk_acre", 'a', 4046.8564224, false),
    ("us_acre", 'a', 4046.87260987425, false),
    ("ang2", 'a', 1e-20, true),
    ("ar", 'a', 100., true),
    ("ft2", 'a', 0.09290304, false),
    ("ha", 'a', 1e4, false),
    ("in2", 'a', 6.4516e-4, false),
    ("ly2", 'a', 8.95054210748189e31, false),
    ("m2", 'a', 1., true),
    ("Morgen", 'a', 2500., false),
    ("mi2", 'a', 2589988.110336, false),
    ("Nmi2", 'a', 3429904., false),
    ("yd2", 'a', 0.83612736, false),
    ("bit", 'b', 1., true),
    ("byte", 'b', 8., true),
    ("admkn", 's', 0.514773333333333, false),
    ("kn", 's', 1852. / 3600., false),
    ("m/h", 's', 1. / 3600., true),
    ("m/hr", 's', 1. / 3600., true),
    ("m/s", 's', 1., true),
    ("m/sec", 's', 1., true),
    ("mph", 's', 0.44704, false),
];
const PREFIX: &[(&str, f64)] = &[
    ("da", 1e1),
    ("Y", 1e24),
    ("Z", 1e21),
    ("E", 1e18),
    ("P", 1e15),
    ("T", 1e12),
    ("G", 1e9),
    ("M", 1e6),
    ("k", 1e3),
    ("h", 1e2),
    ("e", 1e1),
    ("d", 1e-1),
    ("c", 1e-2),
    ("m", 1e-3),
    ("u", 1e-6),
    ("n", 1e-9),
    ("p", 1e-12),
    ("f", 1e-15),
    ("a", 1e-18),
    ("z", 1e-21),
    ("y", 1e-24),
];
const BITS: &[(&str, i32)] =
    &[("Yi", 80), ("Zi", 70), ("Ei", 60), ("Pi", 50), ("Ti", 40), ("Gi", 30), ("Mi", 20), ("ki", 10)];

fn unit(t: &str) -> Option<(char, f64)> {
    if let Some(u) = UNITS.iter().find(|u| u.0 == t) {
        return Some((u.1, u.2));
    }
    // Areas and volumes: the prefix counts twice or three times.
    let grown = |u: &(&str, char, f64, bool), p: f64| {
        u.2 * if u.0.ends_with('2') {
            p * p
        } else if u.0.ends_with('3') {
            p * p * p
        } else {
            p
        }
    };
    for (p, k) in BITS {
        if let Some(u) = t.strip_prefix(p).and_then(|r| UNITS.iter().find(|u| u.0 == r && u.1 == 'b')) {
            return Some((u.1, u.2 * 2f64.powi(*k)));
        }
    }
    for (p, k) in PREFIX {
        if let Some(u) = t.strip_prefix(p).and_then(|r| UNITS.iter().find(|u| u.0 == r && u.3)) {
            return Some((u.1, grown(u, *k)));
        }
    }
    None
}
/// A temperature in Kelvin, or back from it.
fn heat(x: f64, u: &str, back: bool) -> Option<f64> {
    let (k, zero) = match u {
        "C" | "cel" => (1., 273.15),
        "F" | "fah" => (5. / 9., 459.67),
        "K" | "kel" => (1., 0.),
        "Rank" => (5. / 9., 0.),
        "Reau" => (1.25, 218.52),
        _ => return None,
    };
    Some(if back { x / k - zero } else { (x + zero) * k })
}

/// Functions of single values.
pub fn single(name: &str, a: &[V]) -> Option<R<V>> {
    let num = |i: usize| a.get(i).map_or(Err(E::Value), V::num);
    let text = |i: usize| a.get(i).map_or(Err(E::Value), V::text);
    let or = |i: usize, d: f64| a.get(i).map_or(Ok(d), V::num);
    let int = |i: usize| num(i).map(f64::trunc);
    let math = |f: fn(f64) -> f64| num(0).map(|x| n(f(x)));
    let part = |f: fn(f64) -> f64| num(0).and_then(|x| if f(x) == 0. { Err(E::Div) } else { Ok(n(1. / f(x))) });
    let first = a.first();
    // One complex number in, one out.
    let turn = |f: &dyn Fn(C) -> R<C>| {
        let (z, mark) = complex(first.ok_or(E::Value)?)?;
        written(f(z)?, mark.unwrap_or('i'))
    };
    let base = |c: u8| match c {
        b'B' => 2,
        b'O' => 8,
        _ => 16,
    };
    Some(match name {
        "ACOSH" => math(f64::acosh),
        "ASINH" => math(|x| x.signum() * (x.abs() + (x * x + 1.).sqrt()).ln()),
        "ATANH" => num(0).map(f64::atanh).map(|x| if x.is_finite() { n(x) } else { V::Err(E::Num) }),
        "ACOT" => math(|x| PI / 2. - x.atan()),
        "ACOTH" => math(|x| if x.abs() > 1. { (1. / x).atanh() } else { f64::NAN }),
        "COT" => part(f64::tan),
        "COTH" => part(f64::tanh),
        "CSC" => part(f64::sin),
        "CSCH" => part(f64::sinh),
        "SEC" => part(f64::cos),
        "SECH" => part(f64::cosh),
        "SQRTPI" => math(|x| if x < 0. { f64::NAN } else { (x * PI).sqrt() }),
        "FACTDOUBLE" => int(0).and_then(|x| {
            if !(-1. ..=300.).contains(&x) {
                return Err(E::Num);
            }
            let (mut p, mut k) = (1., x);
            while k > 1. {
                p *= k;
                k -= 2.;
            }
            Ok(n(p))
        }),
        "COMBINA" => (|| {
            let (m, k) = (int(0)?, int(1)?);
            if m < 0. || k < 0. || m == 0. && k > 0. {
                return Err(E::Num);
            }
            let mut p = 1.;
            for i in 0..k.min(1e6) as u32 {
                p = p * (m + f64::from(i)) / f64::from(i + 1);
            }
            Ok(n(p.round()))
        })(),
        "CEILING.PRECISE" | "ISO.CEILING" | "FLOOR.PRECISE" => (|| {
            let (x, m) = (num(0)?, or(1, 1.)?.abs());
            if m == 0. {
                return Ok(n(0.));
            }
            let q = snap(x / m);
            Ok(n(snap(if name.starts_with('F') { q.floor() } else { q.ceil() } * m)))
        })(),
        "ARABIC" => text(0).and_then(|t| {
            let t = t.trim().to_uppercase();
            let (t, sign) = t.strip_prefix('-').map_or((t.as_str(), 1.), |t| (t, -1.));
            let mut v = vec![];
            for c in t.chars() {
                v.push(match c {
                    'M' => 1000.,
                    'D' => 500.,
                    'C' => 100.,
                    'L' => 50.,
                    'X' => 10.,
                    'V' => 5.,
                    'I' => 1.,
                    _ => return Err(E::Value),
                });
            }
            let sum: f64 =
                (0..v.len()).map(|i| if v.get(i + 1).is_some_and(|x| *x > v[i]) { -v[i] } else { v[i] }).sum();
            Ok(n(sum * sign))
        }),
        "ROMAN" => (|| {
            let form = match a.get(1) {
                Some(V::Bool(b)) => {
                    if *b {
                        0.
                    } else {
                        4.
                    }
                }
                _ => or(1, 0.)?.trunc(),
            };
            let x = int(0)?;
            if !(0. ..4000.).contains(&x) || !(0. ..=4.).contains(&form) {
                return Err(E::Value);
            }
            Ok(s(if x == 0. { String::new() } else { roman(x as i64, form as usize) }))
        })(),
        "BASE" => (|| {
            let (x, b, w) = (int(0)?, int(1)?, or(2, 0.)?.trunc());
            if !(0. ..9007199254740992.).contains(&x) || !(2. ..=36.).contains(&b) || !(0. ..=255.).contains(&w) {
                return Err(E::Num);
            }
            Ok(s(format!("{:0>w$}", digits(x as u64, b as u32), w = w as usize)))
        })(),
        "DECIMAL" => (|| {
            let (t, b) = (text(0)?.trim().to_uppercase(), int(1)?);
            if !(2. ..=36.).contains(&b) {
                return Err(E::Num);
            }
            let t = match b as u32 {
                16 => t.strip_prefix("0X").or(t.strip_prefix('X')).unwrap_or(&t),
                2 => t.strip_prefix("0B").unwrap_or(&t),
                _ => &t,
            };
            t.chars().try_fold(0., |v, c| c.to_digit(b as u32).map(|d| v * b + f64::from(d))).map(n).ok_or(E::Num)
        })(),
        "BITAND" | "BITOR" | "BITXOR" | "BITLSHIFT" | "BITRSHIFT" => (|| {
            const TOP: f64 = 281474976710656.;
            let (x, y) = (num(0)?, num(1)?);
            if x.fract() != 0. || !(0. ..TOP).contains(&x) {
                return Err(E::Num);
            }
            if name.ends_with("SHIFT") {
                if y.abs() > 53. {
                    return Err(E::Num);
                }
                let by = if name == "BITLSHIFT" { y.trunc() } else { -y.trunc() };
                let r = (x * 2f64.powf(by)).floor();
                return if r >= TOP { Err(E::Num) } else { Ok(n(r)) };
            }
            if y.fract() != 0. || !(0. ..TOP).contains(&y) {
                return Err(E::Num);
            }
            let (x, y) = (x as u64, y as u64);
            Ok(n(match name {
                "BITAND" => x & y,
                "BITOR" => x | y,
                _ => x ^ y,
            } as f64))
        })(),
        "BIN2DEC" | "OCT2DEC" | "HEX2DEC" => {
            based(first.unwrap_or(&V::Blank), base(name.as_bytes()[0])).map(|x| n(x as f64))
        }
        "DEC2BIN" | "DEC2OCT" | "DEC2HEX" => (|| {
            let x = int(0)?;
            if x.abs() > 1e12 {
                return Err(E::Num);
            }
            in_base(x as i64, base(name.as_bytes()[4]), a.get(1).map(V::num).transpose()?.map(f64::trunc))
        })(),
        "BIN2HEX" | "BIN2OCT" | "HEX2BIN" | "HEX2OCT" | "OCT2BIN" | "OCT2HEX" => (|| {
            let x = based(first.unwrap_or(&V::Blank), base(name.as_bytes()[0]))?;
            in_base(x, base(name.as_bytes()[4]), a.get(1).map(V::num).transpose()?.map(f64::trunc))
        })(),
        "BESSELI" | "BESSELJ" | "BESSELK" | "BESSELY" => {
            (|| Ok(n(bessel(name.chars().last().unwrap_or('J'), num(0)?, int(1)?)?)))()
        }
        "DELTA" => (|| Ok(n(f64::from(u8::from(num(0)? == or(1, 0.)?)))))(),
        "GESTEP" => (|| Ok(n(f64::from(u8::from(num(0)? >= or(1, 0.)?)))))(),
        "ERF" => (|| Ok(n(if a.len() > 1 { erf(num(1)?) - erf(num(0)?) } else { erf(num(0)?) })))(),
        "ERF.PRECISE" => math(erf),
        "ERFC" | "ERFC.PRECISE" => math(|x| if x < 0. { 1. + erf(-x) } else { gamma_parts(0.5, x * x).1 }),
        "COMPLEX" => (|| {
            let mark = a.get(2).map_or(Ok("i".into()), V::text)?;
            match &*mark {
                "" | "i" => written((num(0)?, num(1)?), 'i'),
                "j" => written((num(0)?, num(1)?), 'j'),
                _ => Err(E::Value),
            }
        })(),
        "IMABS" | "IMREAL" | "IMAGINARY" | "IMARGUMENT" => (|| {
            let z = complex(first.ok_or(E::Value)?)?.0;
            Ok(n(match name {
                "IMABS" => z.0.hypot(z.1),
                "IMREAL" => z.0,
                "IMAGINARY" => z.1,
                _ if z == (0., 0.) => return Err(E::Div),
                _ => z.1.atan2(z.0),
            }))
        })(),
        "IMCONJUGATE" => turn(&|z| Ok((z.0, -z.1))),
        "IMSIN" => turn(&|z| Ok(sin(z))),
        "IMCOS" => turn(&|z| Ok(cos(z))),
        "IMTAN" => turn(&|z| over(sin(z), cos(z))),
        "IMSINH" => turn(&|z| Ok(sinh(z))),
        "IMCOSH" => turn(&|z| Ok(cosh(z))),
        "IMCOT" => turn(&|z| over(cos(z), sin(z))),
        "IMSEC" => turn(&|z| over((1., 0.), cos(z))),
        "IMCSC" => turn(&|z| over((1., 0.), sin(z))),
        "IMSECH" => turn(&|z| over((1., 0.), cosh(z))),
        "IMCSCH" => turn(&|z| over((1., 0.), sinh(z))),
        "IMEXP" => turn(&|z| Ok((z.0.exp() * z.1.cos(), z.0.exp() * z.1.sin()))),
        "IMLN" | "IMLOG10" | "IMLOG2" => turn(&|z| {
            if z == (0., 0.) {
                return Err(E::Num);
            }
            let k = match name {
                "IMLN" => 1.,
                "IMLOG10" => std::f64::consts::LN_10,
                _ => std::f64::consts::LN_2,
            };
            Ok((z.0.hypot(z.1).ln() / k, z.1.atan2(z.0) / k))
        }),
        "IMSQRT" => turn(&|z| {
            let (r, t) = (z.0.hypot(z.1).sqrt(), z.1.atan2(z.0) / 2.);
            Ok((r * t.cos(), r * t.sin()))
        }),
        "IMPOWER" => (|| {
            let p = num(1)?;
            turn(&|z| {
                if z == (0., 0.) {
                    return if p > 0. { Ok((0., 0.)) } else { Err(E::Num) };
                }
                let (r, t) = (z.0.hypot(z.1).powf(p), z.1.atan2(z.0) * p);
                Ok((r * t.cos(), r * t.sin()))
            })
        })(),
        "IMDIV" | "IMSUB" => (|| {
            let (y, m) = complex(a.get(1).ok_or(E::Value)?)?;
            let (x, k) = complex(&a[0])?;
            if k.is_some() && m.is_some() && k != m {
                return Err(E::Value);
            }
            written(if name == "IMDIV" { over(x, y)? } else { (x.0 - y.0, x.1 - y.1) }, k.or(m).unwrap_or('i'))
        })(),
        "CONVERT" => (|| {
            let (x, from, to) = (num(0)?, text(1)?, text(2)?);
            if let Some(k) = heat(x, &from, false) {
                return heat(k, &to, true).map(|v| n(snap(v))).ok_or(E::Na);
            }
            match (unit(&from), unit(&to)) {
                (Some(p), Some(q)) if p.0 == q.0 => Ok(n(snap(x * p.1 / q.1))),
                _ => Err(E::Na),
            }
        })(),
        "DOLLAR" => (|| {
            let (x, d) = (num(0)?, or(1, 2.)?.trunc().clamp(-30., 30.));
            let zeros = "0".repeat(d.max(0.) as usize);
            let code = format!("#,##0{}{zeros}", if d > 0. { "." } else { "" });
            // Rupees, with a minus in front as Excel writes them for India.
            fmt::show(&format!("\"\u{20b9}\" {code};\"\u{20b9}\" -{code}"), &n(fmt::round(x, d as i32)))
                .map(s)
                .ok_or(E::Value)
        })(),
        "ASC" => text(0).map(|t| {
            s(t.chars()
                .map(|c| match c {
                    '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
                    '\u{3000}' => ' ',
                    c => c,
                })
                .collect::<String>())
        }),
        "LEFTB" | "LENB" | "MIDB" | "RIGHTB" | "FINDB" | "SEARCHB" | "REPLACEB" => {
            return crate::funcs::plain_text(name.strip_suffix('B').unwrap_or(name), a);
        }
        _ => return None,
    })
}

impl Book {
    pub fn many_tech(&mut self, name: &str, _args: &[Expr], a: &[Val], at: Addr) -> Option<R<Val>> {
        Some(match name {
            "IMSUM" | "IMPRODUCT" => (|| {
                let (mut z, mut mark) = (if name == "IMSUM" { (0., 0.) } else { (1., 0.) }, None);
                for v in a {
                    for v in self.grid(v.clone()).v {
                        if v == V::Blank {
                            continue;
                        }
                        let (x, m) = complex(&v)?;
                        if mark.is_some() && m.is_some() && mark != m {
                            return Err(E::Value);
                        }
                        mark = mark.or(m);
                        z = if name == "IMSUM" { (z.0 + x.0, z.1 + x.1) } else { times(z, x) };
                    }
                }
                written(z, mark.unwrap_or('i')).map(Val::One)
            })(),
            "MULTINOMIAL" => self.nums(a).and_then(|v| {
                if v.iter().any(|x| *x < 0.) {
                    return Err(E::Num);
                }
                let v: Vec<f64> = v.into_iter().map(f64::trunc).collect();
                let r = gamma_ln(v.iter().sum::<f64>() + 1.) - v.iter().map(|x| gamma_ln(x + 1.)).sum::<f64>();
                Ok(V::from(Ok(r.exp())).num().map(|x| if x < 1e14 { x.round() } else { x }).map(n)?.into())
            }),
            "SERIESSUM" => (|| {
                let (x, p, q) =
                    (self.number(a, 0, None, at)?, self.number(a, 1, None, at)?, self.number(a, 2, None, at)?);
                let k = self.nums(a.get(3..4).ok_or(E::Value)?)?;
                Ok(V::from(Ok(k.iter().enumerate().map(|(i, k)| k * x.powf(p + i as f64 * q)).sum())).into())
            })(),
            _ => return None,
        })
    }
}

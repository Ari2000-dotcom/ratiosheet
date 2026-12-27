#![allow(clippy::excessive_precision)]
//! Statistics: distributions and their inverses, tests, regression, and the rest of the summing functions.
use crate::{
    arrays::eliminate,
    book::Book,
    calc::{Addr, E, Expr, Grid, V, Val},
    fmt::snap,
    funcs::{R, bell, mean, n, normal, normal_back, spread, variance},
};
use std::f64::consts::PI;

pub const LIST: &[(&str, &str, &str)] = &[
    ("BETA.DIST", "x, alpha, beta, cumulative, [A], [B]", "Beta distribution"),
    ("BETA.INV", "probability, alpha, beta, [A], [B]", "Inverse of the beta distribution"),
    ("BETADIST", "x, alpha, beta, [A], [B]", "Beta distribution"),
    ("BETAINV", "probability, alpha, beta, [A], [B]", "Inverse of the beta distribution"),
    ("BINOM.DIST", "number_s, trials, probability_s, cumulative", "Chance of so many successes"),
    ("BINOM.DIST.RANGE", "trials, probability_s, number_s, [number_s2]", "Chance of successes between two numbers"),
    ("BINOM.INV", "trials, probability_s, alpha", "Least number of successes for a chance"),
    ("BINOMDIST", "number_s, trials, probability_s, cumulative", "Chance of so many successes"),
    ("CHIDIST", "x, deg_freedom", "Chi-squared, right tail"),
    ("CHIINV", "probability, deg_freedom", "Inverse of chi-squared, right tail"),
    ("CHISQ.DIST", "x, deg_freedom, cumulative", "Chi-squared distribution"),
    ("CHISQ.DIST.RT", "x, deg_freedom", "Chi-squared, right tail"),
    ("CHISQ.INV", "probability, deg_freedom", "Inverse of chi-squared"),
    ("CHISQ.INV.RT", "probability, deg_freedom", "Inverse of chi-squared, right tail"),
    ("CHISQ.TEST", "actual_range, expected_range", "Chi-squared test"),
    ("CHITEST", "actual_range, expected_range", "Chi-squared test"),
    ("CONFIDENCE", "alpha, standard_dev, size", "Half width of the confidence range, normal"),
    ("CONFIDENCE.NORM", "alpha, standard_dev, size", "Half width of the confidence range, normal"),
    ("CONFIDENCE.T", "alpha, standard_dev, size", "Half width of the confidence range, Student"),
    ("COVAR", "array1, array2", "Covariance of all values"),
    ("CRITBINOM", "trials, probability_s, alpha", "Least number of successes for a chance"),
    ("EXPON.DIST", "x, lambda, cumulative", "Exponential distribution"),
    ("EXPONDIST", "x, lambda, cumulative", "Exponential distribution"),
    ("F.DIST", "x, deg_freedom1, deg_freedom2, cumulative", "F distribution"),
    ("F.DIST.RT", "x, deg_freedom1, deg_freedom2", "F distribution, right tail"),
    ("F.INV", "probability, deg_freedom1, deg_freedom2", "Inverse of the F distribution"),
    ("F.INV.RT", "probability, deg_freedom1, deg_freedom2", "Inverse of F, right tail"),
    ("F.TEST", "array1, array2", "Do two lists vary alike?"),
    ("FDIST", "x, deg_freedom1, deg_freedom2", "F distribution, right tail"),
    ("FINV", "probability, deg_freedom1, deg_freedom2", "Inverse of F, right tail"),
    ("FISHER", "x", "Fisher transformation"),
    ("FISHERINV", "y", "Inverse of the Fisher transformation"),
    ("FREQUENCY", "data_array, bins_array", "Counts how many values fall in each class"),
    ("FTEST", "array1, array2", "Do two lists vary alike?"),
    ("GAMMA", "number", "Gamma function"),
    ("GAMMA.DIST", "x, alpha, beta, cumulative", "Gamma distribution"),
    ("GAMMA.INV", "probability, alpha, beta", "Inverse of the gamma distribution"),
    ("GAMMADIST", "x, alpha, beta, cumulative", "Gamma distribution"),
    ("GAMMAINV", "probability, alpha, beta", "Inverse of the gamma distribution"),
    ("GAMMALN", "x", "Natural logarithm of the gamma function"),
    ("GAMMALN.PRECISE", "x", "Natural logarithm of the gamma function"),
    ("GAUSS", "z", "Normal curve between the middle and z"),
    ("GROWTH", "known_y's, [known_x's], [new_x's], [const]", "Values on an exponential curve"),
    ("HYPGEOM.DIST", "sample_s, number_sample, population_s, number_pop, cumulative", "Hypergeometric distribution"),
    ("HYPGEOMDIST", "sample_s, number_sample, population_s, number_pop", "Hypergeometric distribution"),
    ("LINEST", "known_y's, [known_x's], [const], [stats]", "Straight line through points"),
    ("LOGEST", "known_y's, [known_x's], [const], [stats]", "Exponential curve through points"),
    ("LOGINV", "probability, mean, standard_dev", "Inverse of the lognormal distribution"),
    ("LOGNORM.DIST", "x, mean, standard_dev, cumulative", "Lognormal distribution"),
    ("LOGNORM.INV", "probability, mean, standard_dev", "Inverse of the lognormal distribution"),
    ("LOGNORMDIST", "x, mean, standard_dev", "Lognormal distribution"),
    ("MODE.MULT", "number1, ...", "All the most frequent numbers"),
    ("NEGBINOM.DIST", "number_f, number_s, probability_s, cumulative", "Failures before so many successes"),
    ("NEGBINOMDIST", "number_f, number_s, probability_s", "Failures before so many successes"),
    ("PEARSON", "array1, array2", "Correlation"),
    ("PERCENTILE.EXC", "array, k", "Value below which a share lies, without the ends"),
    ("PERCENTOF", "data_subset, data_all", "Share of a total"),
    ("PERCENTRANK", "array, x, [significance]", "Place of a value as a share"),
    ("PERCENTRANK.EXC", "array, x, [significance]", "Place of a value as a share, without the ends"),
    ("PERCENTRANK.INC", "array, x, [significance]", "Place of a value as a share"),
    ("PERMUTATIONA", "number, number_chosen", "Orders with repetition"),
    ("PHI", "x", "Height of the normal curve"),
    ("POISSON", "x, mean, cumulative", "Poisson distribution"),
    ("POISSON.DIST", "x, mean, cumulative", "Poisson distribution"),
    ("PROB", "x_range, prob_range, lower_limit, [upper_limit]", "Chance that a value lies between limits"),
    ("QUARTILE.EXC", "array, quart", "Quarter points, without the ends"),
    ("SKEW.P", "number1, ...", "Lean of a distribution, all values"),
    ("STDEVA", "value1, ...", "Standard deviation, counting text as 0"),
    ("STDEVPA", "value1, ...", "Standard deviation of all, counting text as 0"),
    ("STEYX", "known_y's, known_x's", "Standard error of a straight line"),
    ("SUMX2MY2", "array_x, array_y", "Sum of x\u{b2} - y\u{b2}"),
    ("SUMX2PY2", "array_x, array_y", "Sum of x\u{b2} + y\u{b2}"),
    ("SUMXMY2", "array_x, array_y", "Sum of (x - y)\u{b2}"),
    ("T.DIST", "x, deg_freedom, cumulative", "Student distribution"),
    ("T.DIST.2T", "x, deg_freedom", "Student distribution, both tails"),
    ("T.DIST.RT", "x, deg_freedom", "Student distribution, right tail"),
    ("T.INV", "probability, deg_freedom", "Inverse of the Student distribution"),
    ("T.INV.2T", "probability, deg_freedom", "Inverse of Student, both tails"),
    ("T.TEST", "array1, array2, tails, type", "Have two lists the same average?"),
    ("TDIST", "x, deg_freedom, tails", "Student distribution, one or two tails"),
    ("TINV", "probability, deg_freedom", "Inverse of Student, both tails"),
    ("TREND", "known_y's, [known_x's], [new_x's], [const]", "Values on a straight line"),
    ("TRIMMEAN", "array, percent", "Average without the outermost values"),
    ("TTEST", "array1, array2, tails, type", "Have two lists the same average?"),
    ("VARA", "value1, ...", "Variance, counting text as 0"),
    ("VARPA", "value1, ...", "Variance of all, counting text as 0"),
    ("WEIBULL", "x, alpha, beta, cumulative", "Weibull distribution"),
    ("WEIBULL.DIST", "x, alpha, beta, cumulative", "Weibull distribution"),
    ("Z.TEST", "array, x, [sigma]", "Chance of an average above the sample's"),
    ("ZTEST", "array, x, [sigma]", "Chance of an average above the sample's"),
];

/// Logarithm of the gamma function for x > 0 (Lanczos).
pub fn gamma_ln(x: f64) -> f64 {
    const K: [f64; 14] = [
        57.156235665862923517,
        -59.597960355475491248,
        14.136097974741747174,
        -0.49191381609762019978,
        0.33994649984811888699e-4,
        0.46523628927048575665e-4,
        -0.98374475304879564677e-4,
        0.15808870322491248884e-3,
        -0.21026444172410488319e-3,
        0.21743961811521264320e-3,
        -0.16431810653676389022e-3,
        0.84418223983852743293e-4,
        -0.26190838401581408670e-4,
        0.36899182659531624704e-5,
    ];
    let t = x + 5.2421875;
    let sum = K.iter().enumerate().fold(0.99999999999999709182, |s, (i, k)| s + k / (x + i as f64 + 1.));
    (x + 0.5) * t.ln() - t + (2.506628274631000502 * sum / x).ln()
}
pub fn gamma(x: f64) -> R<f64> {
    if x <= 0. && x.fract() == 0. {
        return Err(E::Num);
    }
    if x.fract() == 0. && x < 171. {
        return Ok((1..x as u32).map(f64::from).product());
    }
    Ok(if x < 0.5 { PI / ((PI * x).sin() * gamma_ln(1. - x).exp()) } else { gamma_ln(x).exp() })
}
/// Incomplete gamma function: the part below x and the part above.
pub fn gamma_parts(a: f64, x: f64) -> (f64, f64) {
    if x <= 0. {
        return (0., 1.);
    }
    let front = (a * x.ln() - x - gamma_ln(a)).exp();
    if x < a + 1. {
        let (mut k, mut term, mut sum) = (a, 1. / a, 1. / a);
        for _ in 0..100_000 {
            k += 1.;
            term *= x / k;
            sum += term;
            if term.abs() < sum.abs() * 1e-17 {
                break;
            }
        }
        let p = sum * front;
        (p, 1. - p)
    } else {
        let mut b = x + 1. - a;
        let mut c = 1e300;
        let mut d = 1. / b;
        let mut h = d;
        for i in 1..100_000 {
            let i = f64::from(i);
            let an = -i * (i - a);
            b += 2.;
            d = 1. / not0(an * d + b);
            c = not0(b + an / c);
            h *= d * c;
            if (d * c - 1.).abs() < 1e-16 {
                break;
            }
        }
        let q = front * h;
        (1. - q, q)
    }
}
fn not0(v: f64) -> f64 {
    if v.abs() < 1e-300 { 1e-300 } else { v }
}
/// Incomplete beta function: the part below x and the part above.
fn beta_parts(a: f64, b: f64, x: f64, y: f64) -> (f64, f64) {
    if x <= 0. {
        return (0., 1.);
    }
    if y <= 0. {
        return (1., 0.);
    }
    let front = (gamma_ln(a + b) - gamma_ln(a) - gamma_ln(b) + a * x.ln() + b * y.ln()).exp();
    let run = |a: f64, b: f64, x: f64| {
        let (mut c, mut d) = (1., 1. / not0(1. - (a + b) * x / (a + 1.)));
        let mut h = d;
        for m in 1..100_000 {
            let m = f64::from(m);
            for k in [
                m * (b - m) * x / ((a - 1. + 2. * m) * (a + 2. * m)),
                -(a + m) * (a + b + m) * x / ((a + 2. * m) * (a + 1. + 2. * m)),
            ] {
                d = 1. / not0(1. + k * d);
                c = not0(1. + k / c);
                h *= d * c;
            }
            if (d * c - 1.).abs() < 1e-16 {
                break;
            }
        }
        h / a
    };
    if x < (a + 1.) / (a + b + 2.) {
        let p = front * run(a, b, x);
        (p, 1. - p)
    } else {
        let q = front * run(b, a, y);
        (1. - q, q)
    }
}
/// Finds x where a rising function reaches p, by halving down to the last digit.
fn invert(mut lo: f64, mut hi: f64, p: f64, f: impl Fn(f64) -> f64) -> R<f64> {
    for _ in 0..1100 {
        if hi.is_finite() {
            break;
        }
        let to = if lo <= 0. { 1. } else { lo * 2. };
        if f(to) >= p {
            hi = to
        } else {
            lo = to
        }
        if to > 1e300 {
            return Err(E::Num);
        }
    }
    for _ in 0..2100 {
        // Small answers are looked for by their size, so that they too get all digits.
        let mid = if lo > 0. && hi / lo > 4. {
            (lo * hi).sqrt()
        } else if lo == 0. && hi > 1e-300 {
            hi / 16.
        } else {
            (lo + hi) / 2.
        };
        if mid <= lo || mid >= hi {
            break;
        }
        if f(mid) < p { lo = mid } else { hi = mid }
    }
    Ok((lo + hi) / 2.)
}

/// Both tails of Student's distribution beyond |t|.
fn student(t: f64, k: f64) -> f64 {
    let d = k + t * t;
    beta_parts(k / 2., 0.5, k / d, t * t / d).0
}
fn student_back(two: f64, k: f64) -> R<f64> {
    if !(two > 0. && two <= 1.) || k < 1. {
        return Err(E::Num);
    }
    if two == 1. {
        return Ok(0.);
    }
    invert(0., f64::INFINITY, -two, |t| -student(t, k))
}
fn f_parts(x: f64, a: f64, b: f64) -> (f64, f64) {
    let d = a * x + b;
    beta_parts(a / 2., b / 2., a * x / d, b / d)
}
fn choose_ln(a: f64, k: f64) -> f64 {
    gamma_ln(a + 1.) - gamma_ln(k + 1.) - gamma_ln(a - k + 1.)
}
fn binomial(k: f64, m: f64, p: f64) -> f64 {
    match () {
        _ if k < 0. || k > m => 0.,
        _ if p == 0. => f64::from(u8::from(k == 0.)),
        _ if p == 1. => f64::from(u8::from(k == m)),
        _ => (choose_ln(m, k) + k * p.ln() + (m - k) * (-p).ln_1p()).exp(),
    }
}
fn binomial_sum(k: f64, m: f64, p: f64) -> f64 {
    match () {
        _ if k < 0. => 0.,
        _ if k >= m => 1.,
        _ => beta_parts(m - k, k + 1., 1. - p, p).0,
    }
}

/// Functions of single values.
pub fn single(name: &str, a: &[V]) -> Option<R<V>> {
    let num = |i: usize| a.get(i).map_or(Err(E::Value), V::num);
    let or = |i: usize, d: f64| a.get(i).map_or(Ok(d), V::num);
    let int = |i: usize| num(i).map(f64::trunc);
    let yes = |i: usize| a.get(i).map_or(Err(E::Value), V::truth);
    let need = |ok: bool| if ok { Ok(()) } else { Err(E::Num) };
    // A probability strictly between 0 and 1.
    let chance = |i: usize| num(i).and_then(|p| if p > 0. && p < 1. { Ok(p) } else { Err(E::Num) });
    Some(
        (|| -> Option<R<f64>> {
            Some(match name {
                "BETA.DIST" | "BETADIST" | "BETA.INV" | "BETAINV" => (|| {
                    let (x, p, q) = (num(0)?, num(1)?, num(2)?);
                    let k = if name == "BETA.DIST" { 4 } else { 3 };
                    let (lo, hi) = (or(k, 0.)?, or(k + 1, 1.)?);
                    need(p > 0. && q > 0. && lo < hi)?;
                    if name.ends_with("INV") {
                        need(x > 0. && x <= 1.)?;
                        return Ok(lo + (hi - lo) * invert(0., 1., x, |v| beta_parts(p, q, v, 1. - v).0)?);
                    }
                    need((lo..=hi).contains(&x))?;
                    let z = (x - lo) / (hi - lo);
                    if name == "BETADIST" || yes(3)? {
                        return Ok(beta_parts(p, q, z, 1. - z).0);
                    }
                    let c = gamma_ln(p + q) - gamma_ln(p) - gamma_ln(q);
                    Ok((c + (p - 1.) * z.ln() + (q - 1.) * (1. - z).ln()).exp() / (hi - lo))
                })(),
                "BINOM.DIST" | "BINOMDIST" => (|| {
                    let (k, m, p) = (int(0)?, int(1)?, num(2)?);
                    need(k >= 0. && k <= m && (0. ..=1.).contains(&p))?;
                    Ok(if yes(3)? { binomial_sum(k, m, p) } else { binomial(k, m, p) })
                })(),
                "BINOM.DIST.RANGE" => (|| {
                    let (m, p, k) = (int(0)?, num(1)?, int(2)?);
                    let to = or(3, k)?.trunc();
                    need(k >= 0. && k <= to && to <= m && (0. ..=1.).contains(&p))?;
                    if to == k {
                        return Ok(binomial(k, m, p));
                    }
                    Ok(binomial_sum(to, m, p) - binomial_sum(k - 1., m, p))
                })(),
                "BINOM.INV" | "CRITBINOM" => (|| {
                    let (m, p, want) = (int(0)?, num(1)?, num(2)?);
                    need(m >= 0. && p > 0. && p < 1. && want > 0. && want < 1.)?;
                    let (mut lo, mut hi) = (0., m);
                    while lo < hi {
                        let mid = ((lo + hi) / 2f64).floor();
                        if binomial_sum(mid, m, p) >= want { hi = mid } else { lo = mid + 1. }
                    }
                    Ok(lo)
                })(),
                "CHISQ.DIST" => (|| {
                    let (x, k) = (num(0)?, int(1)?);
                    need(x >= 0. && (1. ..=1e10).contains(&k))?;
                    if yes(2)? {
                        return Ok(gamma_parts(k / 2., x / 2.).0);
                    }
                    Ok(gamma_height(x, k / 2., 2.))
                })(),
                "CHISQ.DIST.RT" | "CHIDIST" => (|| {
                    let (x, k) = (num(0)?, int(1)?);
                    need(x >= 0. && (1. ..=1e10).contains(&k))?;
                    Ok(gamma_parts(k / 2., x / 2.).1)
                })(),
                "CHISQ.INV" => (|| {
                    let (p, k) = (num(0)?, int(1)?);
                    need((0. ..1.).contains(&p) && k >= 1.)?;
                    invert(0., f64::INFINITY, p, |x| gamma_parts(k / 2., x / 2.).0)
                })(),
                "CHISQ.INV.RT" | "CHIINV" => (|| {
                    let (p, k) = (num(0)?, int(1)?);
                    need(p > 0. && p <= 1. && k >= 1.)?;
                    invert(0., f64::INFINITY, -p, |x| -gamma_parts(k / 2., x / 2.).1)
                })(),
                "CONFIDENCE" | "CONFIDENCE.NORM" | "CONFIDENCE.T" => (|| {
                    let (p, d, k) = (chance(0)?, num(1)?, int(2)?);
                    need(d > 0. && k >= 1.)?;
                    if name == "CONFIDENCE.T" {
                        return if k == 1. { Err(E::Div) } else { Ok(student_back(p, k - 1.)? * d / k.sqrt()) };
                    }
                    Ok(-normal_back(p / 2.)? * d / k.sqrt())
                })(),
                "EXPON.DIST" | "EXPONDIST" => (|| {
                    let (x, l) = (num(0)?, num(1)?);
                    need(x >= 0. && l > 0.)?;
                    Ok(if yes(2)? { -(-l * x).exp_m1() } else { l * (-l * x).exp() })
                })(),
                "F.DIST" | "F.DIST.RT" | "FDIST" => (|| {
                    let (x, p, q) = (num(0)?, int(1)?, int(2)?);
                    need(x >= 0. && p >= 1. && q >= 1.)?;
                    if name != "F.DIST" {
                        return Ok(f_parts(x, p, q).1);
                    }
                    if yes(3)? {
                        return Ok(f_parts(x, p, q).0);
                    }
                    let c = gamma_ln((p + q) / 2.) - gamma_ln(p / 2.) - gamma_ln(q / 2.);
                    Ok((c + p / 2. * (p / q).ln() + (p / 2. - 1.) * x.ln() - (p + q) / 2. * (1. + p * x / q).ln())
                        .exp())
                })(),
                "F.INV" | "F.INV.RT" | "FINV" => (|| {
                    let (v, p, q) = (num(0)?, int(1)?, int(2)?);
                    need(p >= 1. && q >= 1.)?;
                    if name == "F.INV" {
                        need((0. ..1.).contains(&v))?;
                        return invert(0., f64::INFINITY, v, |x| f_parts(x, p, q).0);
                    }
                    need(v > 0. && v <= 1.)?;
                    invert(0., f64::INFINITY, -v, |x| -f_parts(x, p, q).1)
                })(),
                "FISHER" => num(0).and_then(|x| if x.abs() < 1. { Ok(x.atanh()) } else { Err(E::Num) }),
                "FISHERINV" => num(0).map(f64::tanh),
                "GAMMA" => num(0).and_then(gamma),
                "GAMMALN" | "GAMMALN.PRECISE" => {
                    num(0).and_then(|x| if x > 0. { Ok(gamma_ln(x)) } else { Err(E::Num) })
                }
                "GAMMA.DIST" | "GAMMADIST" => (|| {
                    let (x, p, q) = (num(0)?, num(1)?, num(2)?);
                    need(x >= 0. && p > 0. && q > 0.)?;
                    Ok(if yes(3)? { gamma_parts(p, x / q).0 } else { gamma_height(x, p, q) })
                })(),
                "GAMMA.INV" | "GAMMAINV" => (|| {
                    let (v, p, q) = (num(0)?, num(1)?, num(2)?);
                    need((0. ..1.).contains(&v) && p > 0. && q > 0.)?;
                    if v == 0. { Ok(0.) } else { Ok(q * invert(0., f64::INFINITY, v, |x| gamma_parts(p, x).0)?) }
                })(),
                "GAUSS" => num(0).map(|x| normal(x) - 0.5),
                "PHI" => num(0).map(bell),
                "HYPGEOM.DIST" | "HYPGEOMDIST" => (|| {
                    let (k, m, good, all) = (int(0)?, int(1)?, int(2)?, int(3)?);
                    need(m > 0. && m <= all && good > 0. && good <= all && k >= 0. && k <= m.min(good))?;
                    let one = |k: f64| {
                        if k < (m + good - all).max(0.) {
                            0.
                        } else {
                            (choose_ln(good, k) + choose_ln(all - good, m - k) - choose_ln(all, m)).exp()
                        }
                    };
                    need(name == "HYPGEOM.DIST" || k >= m + good - all)?;
                    Ok(if name == "HYPGEOM.DIST" && yes(4)? {
                        (0..=k.min(1e6) as u32).map(|k| one(f64::from(k))).sum()
                    } else {
                        one(k)
                    })
                })(),
                "LOGNORM.DIST" | "LOGNORMDIST" => (|| {
                    let (x, m, d) = (num(0)?, num(1)?, num(2)?);
                    need(x > 0. && d > 0.)?;
                    let z = (x.ln() - m) / d;
                    Ok(if name == "LOGNORMDIST" || yes(3)? { normal(z) } else { bell(z) / (x * d) })
                })(),
                "LOGNORM.INV" | "LOGINV" => (|| {
                    let (p, m, d) = (chance(0)?, num(1)?, num(2)?);
                    need(d > 0.)?;
                    Ok((m + d * normal_back(p)?).exp())
                })(),
                "NEGBINOM.DIST" | "NEGBINOMDIST" => (|| {
                    let (f, k, p) = (int(0)?, int(1)?, num(2)?);
                    need(f >= 0. && k >= 1. && p > 0. && p < 1.)?;
                    if name == "NEGBINOM.DIST" && yes(3)? {
                        return Ok(beta_parts(k, f + 1., p, 1. - p).0);
                    }
                    Ok((choose_ln(f + k - 1., k - 1.) + k * p.ln() + f * (-p).ln_1p()).exp())
                })(),
                "PERMUTATIONA" => (|| {
                    let (m, k) = (int(0)?, int(1)?);
                    need(m >= 0. && k >= 0. && !(m == 0. && k > 0.))?;
                    Ok(m.powf(k))
                })(),
                "POISSON" | "POISSON.DIST" => (|| {
                    let (k, m) = (int(0)?, num(1)?);
                    need(k >= 0. && m >= 0.)?;
                    Ok(match yes(2)? {
                        _ if m == 0. => f64::from(u8::from(k == 0. || yes(2)?)),
                        true => gamma_parts(k + 1., m).1,
                        false => (k * m.ln() - m - gamma_ln(k + 1.)).exp(),
                    })
                })(),
                "T.DIST" => (|| {
                    let (t, k) = (num(0)?, int(1)?);
                    if k < 1. {
                        return Err(if k == 0. { E::Div } else { E::Num });
                    }
                    if yes(2)? {
                        let tail = student(t, k) / 2.;
                        return Ok(if t > 0. { 1. - tail } else { tail });
                    }
                    let c = gamma_ln((k + 1.) / 2.) - gamma_ln(k / 2.);
                    Ok((c - (k + 1.) / 2. * (1. + t * t / k).ln()).exp() / (k * PI).sqrt())
                })(),
                "T.DIST.2T" | "T.DIST.RT" | "TDIST" => (|| {
                    let (t, k) = (num(0)?, int(1)?);
                    let tails = if name == "TDIST" { int(2)? } else { 2. };
                    need(k >= 1. && (t >= 0. || name == "T.DIST.RT") && (tails == 1. || tails == 2.))?;
                    let two = student(t, k);
                    Ok(match name {
                        "T.DIST.RT" if t < 0. => 1. - two / 2.,
                        "T.DIST.RT" => two / 2.,
                        _ => two * tails / 2.,
                    })
                })(),
                "T.INV" => (|| {
                    let (p, k) = (chance(0)?, int(1)?);
                    let t = student_back(2. * p.min(1. - p), k)?;
                    Ok(if p < 0.5 { -t } else { t })
                })(),
                "T.INV.2T" | "TINV" => (|| student_back(num(0)?, int(1)?))(),
                "WEIBULL" | "WEIBULL.DIST" => (|| {
                    let (x, p, q) = (num(0)?, num(1)?, num(2)?);
                    need(x >= 0. && p > 0. && q > 0.)?;
                    let z = (x / q).powf(p);
                    Ok(if yes(3)? { -(-z).exp_m1() } else { p / q * (x / q).powf(p - 1.) * (-z).exp() })
                })(),
                _ => return None,
            })
        })()?
        .map(n),
    )
}
fn gamma_height(x: f64, a: f64, b: f64) -> f64 {
    if x == 0. {
        return if a < 1. {
            f64::INFINITY
        } else if a == 1. {
            1. / b
        } else {
            0.
        };
    }
    ((a - 1.) * x.ln() - x / b - a * b.ln() - gamma_ln(a)).exp()
}

/// Least squares: y from the columns of x. Gives factors (last one the constant) and the inverse matrix.
type Line = (Vec<f64>, Vec<Vec<f64>>);
fn line(y: &[f64], x: &[Vec<f64>], constant: bool) -> R<Line> {
    // Working around the averages keeps the digits.
    let k = x.len();
    let my = if constant { mean(y)? } else { 0. };
    let mx: Vec<f64> = x.iter().map(|c| if constant { mean(c) } else { Ok(0.) }).collect::<R<_>>()?;
    let dot = |i: usize, j: usize| x[i].iter().zip(&x[j]).map(|(a, b)| (a - mx[i]) * (b - mx[j])).sum::<f64>();
    let mut m: Vec<Vec<f64>> = (0..k).map(|i| (0..k).map(|j| dot(i, j)).collect()).collect();
    let mut inv: Vec<Vec<f64>> = (0..k).map(|i| (0..k).map(|j| f64::from(u8::from(i == j))).collect()).collect();
    if eliminate(&mut m, &mut inv) == 0. {
        return Err(E::Num);
    }
    let xy: Vec<f64> = (0..k).map(|i| x[i].iter().zip(y).map(|(a, b)| (a - mx[i]) * (b - my)).sum()).collect();
    let mut b: Vec<f64> = (0..k).map(|i| (0..k).map(|j| inv[i][j] * xy[j]).sum()).collect();
    b.push(my - b.iter().zip(&mx).map(|(b, m)| b * m).sum::<f64>());
    Ok((b, inv))
}

impl Book {
    /// Numbers with text counted as 0 and TRUE as 1, as the functions ending in A do.
    fn nums_a(&mut self, a: &[Val]) -> R<Vec<f64>> {
        let mut out = vec![];
        for v in a {
            match v {
                Val::One(v) => out.push(v.num()?),
                v => {
                    for v in self.grid(v.clone()).v {
                        match v {
                            V::Blank => {}
                            V::Str(_) => out.push(0.),
                            v => out.push(v.num()?),
                        }
                    }
                }
            }
        }
        Ok(out)
    }
    /// The columns of the known x, turned upright when y lies flat; 1, 2, 3 ... when left out.
    fn known_x(&mut self, a: &[Val], args: &[Expr], len: usize, flat: bool) -> R<(Vec<Vec<f64>>, bool)> {
        if a.len() < 2 || matches!(args.get(1), Some(Expr::Missing) | None) {
            return Ok((vec![(1..=len).map(|i| i as f64).collect()], flat));
        }
        let g = self.grid(a[1].clone());
        columns(&g, len, flat)
    }

    pub fn many_stats(&mut self, name: &str, args: &[Expr], a: &[Val], at: Addr) -> Option<R<Val>> {
        let one = |v: R<f64>| Ok(Val::One(V::from(v)));
        Some(match name {
            "CHISQ.TEST" | "CHITEST" => (|| {
                let (x, y) =
                    (self.grid(a.first().ok_or(E::Value)?.clone()), self.grid(a.get(1).ok_or(E::Value)?.clone()));
                if (x.w, x.h) != (y.w, y.h) || x.v.len() < 2 {
                    return Err(E::Na);
                }
                let mut sum = 0.;
                for (x, y) in x.v.iter().zip(&y.v) {
                    let (x, y) = (x.num()?, y.num()?);
                    if y == 0. {
                        return Err(E::Div);
                    }
                    sum += (x - y) * (x - y) / y;
                }
                let k = if x.w > 1 && x.h > 1 { (x.w - 1) * (x.h - 1) } else { x.v.len() - 1 };
                one(Ok(gamma_parts(k as f64 / 2., sum / 2.).1))
            })(),
            "COVAR" => self.many("COVARIANCE.P", args, a, at)?,
            "PEARSON" => self.many("CORREL", args, a, at)?,
            "F.TEST" | "FTEST" => (|| {
                let (x, y) = (self.nums(a.get(..1).ok_or(E::Value)?)?, self.nums(a.get(1..2).ok_or(E::Value)?)?);
                let (p, q) = (variance(&x, true)?, variance(&y, true)?);
                if p == 0. || q == 0. {
                    return Err(E::Div);
                }
                let t = f_parts(p / q, x.len() as f64 - 1., y.len() as f64 - 1.);
                one(Ok(2. * t.0.min(t.1)))
            })(),
            "FREQUENCY" => (|| {
                let (x, b) = (self.nums(a.get(..1).ok_or(E::Value)?)?, self.nums(a.get(1..2).ok_or(E::Value)?)?);
                let mut order: Vec<usize> = (0..b.len()).collect();
                order.sort_by(|i, j| b[*i].total_cmp(&b[*j]));
                let mut k = vec![0.; b.len() + 1];
                for x in x {
                    k[order.iter().find(|i| x <= b[**i]).copied().unwrap_or(b.len())] += 1.;
                }
                Ok(Val::Many(Grid { w: 1, h: k.len(), v: k.into_iter().map(n).collect() }))
            })(),
            "LINEST" | "LOGEST" | "TREND" | "GROWTH" => (|| {
                let g = self.grid(a.first().ok_or(E::Value)?.clone());
                let power = name == "LOGEST" || name == "GROWTH";
                let mut y = vec![];
                for v in &g.v {
                    let V::Num(x) = v else { return Err(E::Value) };
                    if power && *x <= 0. {
                        return Err(E::Num);
                    }
                    y.push(if power { x.ln() } else { *x });
                }
                let (x, flat) = self.known_x(a, args, y.len(), g.h == 1 && g.w > 1)?;
                let line_only = name.ends_with("EST");
                let given = |i: usize| a.get(i).is_some() && !matches!(args.get(i), Some(Expr::Missing) | None);
                let k = if line_only { 2 } else { 3 };
                let constant = if given(k) { self.first(a, k, at).truth()? } else { true };
                let (b, inv) = line(&y, &x, constant)?;
                let of = |row: &dyn Fn(usize) -> f64| (0..x.len()).map(|i| b[i] * row(i)).sum::<f64>() + b[x.len()];
                let back = |v: f64| if power { v.exp() } else { v };
                if !line_only {
                    let (new, flat) = if given(2) {
                        let g = self.grid(a[2].clone());
                        let len = if x.len() == 1 {
                            g.v.len()
                        } else if flat {
                            g.w
                        } else {
                            g.h
                        };
                        let shape = if x.len() == 1 {
                            (g.w, g.h)
                        } else if flat {
                            (len, 1)
                        } else {
                            (1, len)
                        };
                        (columns(&g, len, flat)?.0, shape)
                    } else {
                        (x.clone(), if flat { (y.len(), 1) } else { (1, y.len()) })
                    };
                    let v = (0..new[0].len()).map(|r| n(snap(back(of(&|i| new[i][r]))))).collect();
                    return Ok(Val::Many(Grid { w: flat.0, h: flat.1, v }));
                }
                let m = x.len();
                let w = m + 1;
                let mut v: Vec<V> = (0..m).rev().map(|i| n(back(b[i]))).chain([n(back(b[m]))]).collect();
                let more = given(3) && self.first(a, 3, at).truth()?;
                if more {
                    let my = if constant { mean(&y)? } else { 0. };
                    let rest: f64 = (0..y.len()).map(|r| (y[r] - of(&|i| x[i][r])).powi(2)).sum();
                    let all: f64 = y.iter().map(|v| (v - my).powi(2)).sum();
                    let free = y.len() as f64 - m as f64 - f64::from(u8::from(constant));
                    let s2 = rest / free;
                    let mx: Vec<f64> = x.iter().map(|c| mean(c)).collect::<R<_>>()?;
                    let tail = 1. / y.len() as f64
                        + (0..m)
                            .flat_map(|i| (0..m).map(move |j| (i, j)))
                            .map(|(i, j)| mx[i] * mx[j] * inv[i][j])
                            .sum::<f64>();
                    v.extend((0..m).rev().map(|i| V::from(Ok((s2 * inv[i][i]).sqrt()))));
                    v.push(if constant { V::from(Ok((s2 * tail).sqrt())) } else { V::Err(E::Na) });
                    let rows = [[1. - rest / all, s2.sqrt()], [(all - rest) / m as f64 / s2, free], [all - rest, rest]];
                    for r in rows {
                        v.extend((0..w).map(|i| if i < 2 { V::from(Ok(r[i])) } else { V::Err(E::Na) }));
                    }
                }
                Ok(Val::Many(Grid { w, h: if more { 5 } else { 1 }, v }))
            })(),
            "MODE.MULT" => (|| {
                let v = self.nums(a)?;
                let count = |x: &f64| v.iter().filter(|y| *y == x).count();
                let most = v.iter().map(count).max().unwrap_or(0);
                if most < 2 {
                    return Err(E::Na);
                }
                let mut out: Vec<f64> = vec![];
                for x in &v {
                    if count(x) == most && !out.contains(x) {
                        out.push(*x);
                    }
                }
                Ok(Val::Many(Grid { w: 1, h: out.len(), v: out.into_iter().map(n).collect() }))
            })(),
            "PERCENTILE.EXC" | "QUARTILE.EXC" => (|| {
                let mut v = self.nums(a.get(..1).ok_or(E::Value)?)?;
                let k = self.number(a, 1, None, at)?;
                let k = if name.starts_with('Q') { k.trunc() / 4. } else { k };
                v.sort_by(f64::total_cmp);
                let p = snap(k * (v.len() as f64 + 1.));
                if !(k > 0. && k < 1.) || p < 1. || p > v.len() as f64 {
                    return Err(E::Num);
                }
                let i = p.floor() as usize;
                one(Ok(v[i - 1] + if i < v.len() { (p - p.floor()) * (v[i] - v[i - 1]) } else { 0. }))
            })(),
            "PERCENTOF" => (|| {
                let (x, y) = (self.nums(a.get(..1).ok_or(E::Value)?)?, self.nums(a.get(1..2).ok_or(E::Value)?)?);
                let all: f64 = y.iter().sum();
                if all == 0. { Err(E::Div) } else { one(Ok(x.iter().sum::<f64>() / all)) }
            })(),
            "PERCENTRANK" | "PERCENTRANK.INC" | "PERCENTRANK.EXC" => (|| {
                let mut v = self.nums(a.get(..1).ok_or(E::Value)?)?;
                let (x, d) = (self.number(a, 1, None, at)?, self.number(a, 2, Some(3.), at)?.trunc());
                v.sort_by(f64::total_cmp);
                if v.is_empty() || d < 1. {
                    return Err(E::Num);
                }
                if x < v[0] || x > v[v.len() - 1] {
                    return Err(E::Na);
                }
                let i = v.iter().rposition(|y| *y <= x).unwrap_or(0);
                let first = v.iter().position(|y| *y == v[i]).unwrap_or(i);
                let place = if v[i] == x { first as f64 } else { i as f64 + (x - v[i]) / (v[i + 1] - v[i]) };
                let k = v.len() as f64;
                let p = match name {
                    "PERCENTRANK.EXC" => (place + 1.) / (k + 1.),
                    _ if v.len() == 1 => 1.,
                    _ => place / (k - 1.),
                };
                let ten = 10f64.powf(d.min(15.));
                one(Ok(snap((snap(p * ten)).floor() / ten)))
            })(),
            "PROB" => (|| {
                let (x, p) = self.two(a, 0)?;
                let lo = self.number(a, 2, None, at)?;
                let hi = self.number(a, 3, Some(lo), at)?;
                if p.iter().any(|p| !(*p > 0. && *p <= 1.)) || (p.iter().sum::<f64>() - 1.).abs() > 1e-9 {
                    return Err(E::Num);
                }
                one(Ok(x.iter().zip(&p).filter(|(x, _)| (lo..=hi).contains(*x)).map(|(_, p)| p).sum()))
            })(),
            "SKEW.P" => one(self.nums(a).and_then(|v| {
                let d = variance(&v, false)?.sqrt();
                if d == 0. || v.len() < 3 { Err(E::Div) } else { Ok(spread(&v, 3)? / v.len() as f64 / d.powi(3)) }
            })),
            "STDEVA" | "VARA" | "STDEVPA" | "VARPA" => one(self.nums_a(a).and_then(|v| {
                let v = variance(&v, !name.ends_with("PA"))?;
                Ok(if name.starts_with('S') { v.sqrt() } else { v })
            })),
            "STEYX" => (|| {
                let (y, x) = self.two(a, 0)?;
                if x.len() < 3 {
                    return Err(E::Div);
                }
                let (my, mx) = (mean(&y)?, mean(&x)?);
                let both: f64 = x.iter().zip(&y).map(|(x, y)| (x - mx) * (y - my)).sum();
                let dx = spread(&x, 2)?;
                if dx == 0. {
                    return Err(E::Div);
                }
                one(Ok(((spread(&y, 2)? - both * both / dx) / (x.len() as f64 - 2.)).sqrt()))
            })(),
            "SUMX2MY2" | "SUMX2PY2" | "SUMXMY2" => one(self.two(a, 0).map(|(x, y)| {
                x.iter()
                    .zip(&y)
                    .map(|(x, y)| match name {
                        "SUMX2MY2" => x * x - y * y,
                        "SUMX2PY2" => x * x + y * y,
                        _ => (x - y) * (x - y),
                    })
                    .sum()
            })),
            "T.TEST" | "TTEST" => (|| {
                let (tails, kind) = (self.number(a, 2, None, at)?.trunc(), self.number(a, 3, None, at)?.trunc());
                if tails != 1. && tails != 2. {
                    return Err(E::Num);
                }
                let (t, k) = if kind == 1. {
                    let (x, y) = self.two(a, 0)?;
                    let d: Vec<f64> = x.iter().zip(&y).map(|(x, y)| x - y).collect();
                    let k = d.len() as f64;
                    (mean(&d)? / (variance(&d, true)? / k).sqrt(), k - 1.)
                } else {
                    let (x, y) = (self.nums(&a[..1])?, self.nums(&a[1..2])?);
                    let (p, q) = (x.len() as f64, y.len() as f64);
                    let (u, v) = (variance(&x, true)?, variance(&y, true)?);
                    let d = mean(&x)? - mean(&y)?;
                    match kind as i64 {
                        2 => {
                            let s = ((p - 1.) * u + (q - 1.) * v) / (p + q - 2.);
                            (d / (s * (1. / p + 1. / q)).sqrt(), p + q - 2.)
                        }
                        3 => {
                            let (e, f) = (u / p, v / q);
                            (d / (e + f).sqrt(), (e + f) * (e + f) / (e * e / (p - 1.) + f * f / (q - 1.)))
                        }
                        _ => return Err(E::Num),
                    }
                };
                if !t.is_finite() { Err(E::Div) } else { one(Ok(student(t, k) * tails / 2.)) }
            })(),
            "TRIMMEAN" => (|| {
                let mut v = self.nums(a.get(..1).ok_or(E::Value)?)?;
                let p = self.number(a, 1, None, at)?;
                if !(0. ..1.).contains(&p) || v.is_empty() {
                    return Err(E::Num);
                }
                v.sort_by(f64::total_cmp);
                let k = (snap(v.len() as f64 * p) / 2.).floor() as usize;
                one(mean(&v[k..v.len() - k]))
            })(),
            "Z.TEST" | "ZTEST" => (|| {
                let v = self.nums(a.get(..1).ok_or(E::Value)?)?;
                let x = self.number(a, 1, None, at)?;
                let d = if a.len() > 2 { self.number(a, 2, None, at)? } else { variance(&v, true)?.sqrt() };
                if v.is_empty() {
                    return Err(E::Na);
                }
                if d == 0. {
                    return Err(E::Div);
                }
                one(Ok(normal(-(mean(&v)? - x) / (d / (v.len() as f64).sqrt()))))
            })(),
            _ => return None,
        })
    }
}
/// The columns of a table of x values, `len` values each; true when the table lies flat.
fn columns(g: &Grid, len: usize, flat: bool) -> R<(Vec<Vec<f64>>, bool)> {
    let v: Vec<f64> = g.v.iter().map(|v| if let V::Num(x) = v { Ok(*x) } else { Err(E::Value) }).collect::<R<_>>()?;
    if v.len() == len {
        return Ok((vec![v], flat));
    }
    if flat && g.w == len {
        return Ok((v.chunks(g.w).map(<[f64]>::to_vec).collect(), true));
    }
    if g.h == len && !flat {
        return Ok(((0..g.w).map(|x| (0..g.h).map(|y| v[y * g.w + x]).collect()).collect(), false));
    }
    Err(E::Ref)
}

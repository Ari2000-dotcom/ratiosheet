//! Financial functions and the ways of counting days that go with them.
use crate::{
    book::Book,
    calc::{Addr, E, Expr, V, Val},
    fmt::{serial, ymd},
    funcs::{R, future, months_on, n, payment, solve, weekday},
};

pub const LIST: &[(&str, &str, &str)] = &[
    (
        "ACCRINT",
        "issue, first_interest, settlement, rate, par, frequency, [basis], [calc_method]",
        "Interest gathered on a bond",
    ),
    ("ACCRINTM", "issue, settlement, rate, par, [basis]", "Interest gathered, paid at the end"),
    ("AMORDEGRC", "cost, date_purchased, first_period, salvage, period, rate, [basis]", "French write-off, falling"),
    ("AMORLINC", "cost, date_purchased, first_period, salvage, period, rate, [basis]", "French write-off, even"),
    ("COUPDAYBS", "settlement, maturity, frequency, [basis]", "Days from the last coupon to settlement"),
    ("COUPDAYS", "settlement, maturity, frequency, [basis]", "Days in the coupon period"),
    ("COUPDAYSNC", "settlement, maturity, frequency, [basis]", "Days from settlement to the next coupon"),
    ("COUPNCD", "settlement, maturity, frequency, [basis]", "Next coupon date"),
    ("COUPNUM", "settlement, maturity, frequency, [basis]", "Coupons still to be paid"),
    ("COUPPCD", "settlement, maturity, frequency, [basis]", "Last coupon date"),
    ("CUMIPMT", "rate, nper, pv, start_period, end_period, type", "Interest paid between two payments"),
    ("CUMPRINC", "rate, nper, pv, start_period, end_period, type", "Loan paid back between two payments"),
    ("DAYS360", "start_date, end_date, [method]", "Days between dates, 30 to a month"),
    ("DB", "cost, salvage, life, period, [month]", "Write-off by a fixed rate"),
    ("DDB", "cost, salvage, life, period, [factor]", "Write-off by double the rate"),
    ("DISC", "settlement, maturity, pr, redemption, [basis]", "Discount rate of a security"),
    ("DOLLARDE", "fractional_dollar, fraction", "Price in fractions to decimals"),
    ("DOLLARFR", "decimal_dollar, fraction", "Price in decimals to fractions"),
    ("DURATION", "settlement, maturity, coupon, yld, frequency, [basis]", "Macaulay duration of a bond"),
    ("FVSCHEDULE", "principal, schedule", "Later value at changing rates"),
    ("INTRATE", "settlement, maturity, investment, redemption, [basis]", "Interest rate of a security"),
    ("ISPMT", "rate, per, nper, pv", "Interest with even paying back"),
    ("MDURATION", "settlement, maturity, coupon, yld, frequency, [basis]", "Modified duration of a bond"),
    ("MIRR", "values, finance_rate, reinvest_rate", "Rate of return with reinvesting"),
    ("NETWORKDAYS.INTL", "start_date, end_date, [weekend], [holidays]", "Working days, own weekend"),
    ("PDURATION", "rate, pv, fv", "Periods until a value is reached"),
    ("PRICE", "settlement, maturity, rate, yld, redemption, frequency, [basis]", "Price of a bond"),
    ("PRICEDISC", "settlement, maturity, discount, redemption, [basis]", "Price of a discounted security"),
    ("PRICEMAT", "settlement, maturity, issue, rate, yld, [basis]", "Price with interest at the end"),
    ("RECEIVED", "settlement, maturity, investment, discount, [basis]", "Amount received at the end"),
    ("RRI", "nper, pv, fv", "Rate for a growing value"),
    ("SYD", "cost, salvage, life, per", "Write-off by the sum of the years"),
    ("TBILLEQ", "settlement, maturity, discount", "Yield of a treasury bill like a bond"),
    ("TBILLPRICE", "settlement, maturity, discount", "Price of a treasury bill"),
    ("TBILLYIELD", "settlement, maturity, pr", "Yield of a treasury bill"),
    ("VDB", "cost, salvage, life, start_period, end_period, [factor], [no_switch]", "Write-off between two times"),
    ("WORKDAY.INTL", "start_date, days, [weekend], [holidays]", "Date after working days, own weekend"),
    ("XIRR", "values, dates, [guess]", "Rate of return at any dates"),
    ("XNPV", "rate, values, dates", "Present value at any dates"),
    ("YEARFRAC", "start_date, end_date, [basis]", "Years between dates, with a fraction"),
    ("YIELD", "settlement, maturity, rate, pr, redemption, frequency, [basis]", "Yield of a bond"),
    ("YIELDDISC", "settlement, maturity, pr, redemption, [basis]", "Yield of a discounted security"),
    ("YIELDMAT", "settlement, maturity, issue, rate, pr, [basis]", "Yield with interest at the end"),
];

fn leap(y: i64) -> bool {
    y % 4 == 0 && y % 100 != 0 || y % 400 == 0
}
/// Days from `a` to `b` with 30 days to every month: the American way or the European.
fn thirty(a: f64, b: f64, europe: bool) -> f64 {
    let ((y0, m0, mut d0), (y1, m1, mut d1)) = (ymd(a), ymd(b));
    let last_feb = |y: i64, m: i64, d: i64| m == 2 && d == if leap(y) { 29 } else { 28 };
    if europe {
        (d0, d1) = (d0.min(30), d1.min(30));
    } else {
        if last_feb(y0, m0, d0) {
            if last_feb(y1, m1, d1) {
                d1 = 30;
            }
            d0 = 30;
        }
        if d1 == 31 && d0 >= 30 {
            d1 = 30;
        }
        d0 = d0.min(30);
    }
    ((y1 - y0) * 360 + (m1 - m0) * 30 + d1 - d0) as f64
}
/// Days between two dates, and days in a year, by the chosen way of counting.
fn count(a: f64, b: f64, basis: f64) -> (f64, f64) {
    match basis as i64 {
        0 => (thirty(a, b, false), 360.),
        4 => (thirty(a, b, true), 360.),
        2 => (b - a, 360.),
        3 => (b - a, 365.),
        _ => {
            let ((y0, m0, d0), (y1, m1, d1)) = (ymd(a), ymd(b));
            let year = if y0 == y1 {
                if leap(y0) { 366. } else { 365. }
            } else if y1 == y0 + 1 && (m0, d0) >= (m1, d1) {
                let hit = leap(y0) && (m0, d0) <= (2, 29) || leap(y1) && (m1, d1) >= (2, 29);
                if hit { 366. } else { 365. }
            } else {
                (serial(y1 + 1, 1, 1) - serial(y0, 1, 1)) / (y1 - y0 + 1) as f64
            };
            (b - a, year)
        }
    }
}
fn years(a: f64, b: f64, basis: f64) -> f64 {
    let (d, y) = count(a, b, basis);
    d / y
}

struct Coupon {
    last: f64,
    next: f64,
    left: f64,
    /// Days in the period, gone by, and still to go.
    all: f64,
    gone: f64,
    ahead: f64,
}
fn coupon(settle: f64, end: f64, f: f64, basis: f64) -> R<Coupon> {
    let step = 12. / f;
    let (y, m, d) = ymd(end);
    let month_end = ymd(end + 1.).1 != m;
    let back = |k: f64| {
        let v = months_on(end, -k * step, month_end)?;
        // The day of the month comes from the last date, however short a month between them is.
        let _ = (y, d);
        Ok(v)
    };
    let mut k = ((end - settle) / 365.25 * f).floor().max(1.) - 1.;
    while back(k + 1.)? > settle {
        k += 1.;
    }
    while k > 0. && back(k)? <= settle {
        k -= 1.;
    }
    let (last, next) = (back(k + 1.)?, back(k)?);
    let all = match basis as i64 {
        1 => next - last,
        3 => 365. / f,
        _ => 360. / f,
    };
    let gone = count(last, settle, basis).0;
    let ahead = if basis == 0. || basis == 4. { all - gone } else { next - settle };
    Ok(Coupon { last, next, left: k + 1., all, gone, ahead })
}
/// Price of a bond for each 100 of its face.
fn price(c: &Coupon, rate: f64, y: f64, back: f64, f: f64) -> f64 {
    let pay = 100. * rate / f;
    // What is left of the period counts as the rest of it, also where the two ways of counting differ.
    let part = 1. - c.gone / c.all;
    let owed = pay * c.gone / c.all;
    if c.left == 1. {
        return (back + pay) / (1. + part * y / f) - owed;
    }
    let g = 1. + y / f;
    let coupons: f64 = (0..c.left as u32).map(|k| pay / g.powf(f64::from(k) + part)).sum();
    back / g.powf(c.left - 1. + part) + coupons - owed
}
fn duration(c: &Coupon, rate: f64, y: f64, f: f64) -> f64 {
    let (g, pay) = (1. + y / f, 100. * rate / f);
    let part = 1. - c.gone / c.all;
    let (mut sum, mut worth) = (0., 0.);
    for k in 0..c.left as u32 {
        let t = f64::from(k) + part;
        let v = (pay + if f64::from(k) + 1. == c.left { 100. } else { 0. }) / g.powf(t);
        sum += t * v;
        worth += v;
    }
    sum / worth / f
}

/// Double-declining write-off in one period.
fn falling(cost: f64, rest: f64, life: f64, at: f64, factor: f64) -> f64 {
    let rate = (factor / life).min(1.);
    let old = cost * (1. - rate).powf(at - 1.);
    let old = if rate == 1. { if at == 1. { cost } else { 0. } } else { old };
    let new = cost * (1. - rate).powf(at);
    (old - new.max(rest)).max(0.)
}
fn between(cost: f64, rest: f64, life: f64, from: f64, to: f64, factor: f64, stay: bool) -> f64 {
    let rate = (factor / life).min(1.);
    // One period from time `k`, for what the thing is still worth then.
    let one = |value: f64, k: f64| {
        let ddb = (value * rate).min(value - rest).max(0.);
        let left = life - k;
        let line = if left <= 1. { value - rest } else { (value - rest) / left };
        if stay || line <= ddb { ddb } else { line }
    };
    let mut value = cost;
    let mut k = 0.;
    while k + 1. <= from {
        value -= one(value, k);
        k += 1.;
    }
    value -= one(value, k) * (from - k);
    // From there on in whole steps; the last one counts by its share.
    let (mut sum, mut k) = (0., from);
    while k < to {
        let d = one(value, k);
        sum += d * (to - k).min(1.);
        value -= d;
        k += 1.;
    }
    sum
}

/// Functions of single values.
pub fn single(name: &str, a: &[V]) -> Option<R<V>> {
    let num = |i: usize| a.get(i).map_or(Err(E::Value), V::num);
    let or = |i: usize, d: f64| a.get(i).map_or(Ok(d), V::num);
    let date = |i: usize| num(i).and_then(|d| if (0. ..2958466.).contains(&d) { Ok(d.floor()) } else { Err(E::Num) });
    let basis = |i: usize| or(i, 0.).and_then(|b| if (0. ..5.).contains(&b) { Ok(b.trunc()) } else { Err(E::Num) });
    let need = |ok: bool| if ok { Ok(()) } else { Err(E::Num) };
    let often =
        |i: usize| num(i).and_then(|f| if [1., 2., 4.].contains(&f.trunc()) { Ok(f.trunc()) } else { Err(E::Num) });
    // Settlement before maturity.
    let two = || {
        let (x, y) = (date(0)?, date(1)?);
        need(x < y).map(|()| (x, y))
    };
    let r = (|| -> Option<R<f64>> {
        Some(match name {
            "DAYS360" => (|| {
                let (x, y) = (date(0)?, date(1)?);
                if a.get(2).map_or(Ok(false), V::truth)? {
                    return Ok(thirty(x, y, true));
                }
                let ((y0, m0, d0), (y1, m1, d1)) = (ymd(x), ymd(y));
                let d0 = if ymd(x + 1.).1 != m0 { 30 } else { d0 };
                // The 31st counts as the 1st of the next month, unless the start is a month's end too.
                let (m1, d1) = if d1 == 31 { if d0 < 30 { (m1 + 1, 1) } else { (m1, 30) } } else { (m1, d1) };
                Ok(((y1 - y0) * 360 + (m1 - m0) * 30 + d1 - d0) as f64)
            })(),
            "YEARFRAC" => (|| {
                let (x, y, b) = (date(0)?, date(1)?, basis(2)?);
                Ok(if x == y { 0. } else { years(x.min(y), x.max(y), b) })
            })(),
            "ACCRINT" => (|| {
                let (from, to) = (date(0)?, date(2)?);
                let (r, par, f, b) = (num(3)?, or(4, 1000.)?, often(5)?, basis(6)?);
                need(from < to && r > 0. && par > 0.)?;
                // Whole and broken coupon periods, counted back from the first interest day.
                let first = date(1)?;
                let step = 12. / f;
                let end = ymd(first + 1.).1 != ymd(first).1;
                let mut k = 0.;
                while months_on(first, k * step, end)? < to {
                    k += 1.;
                }
                let mut sum = 0.;
                loop {
                    let (lo, hi) = (months_on(first, (k - 1.) * step, end)?, months_on(first, k * step, end)?);
                    let all = match b as i64 {
                        1 => hi - lo,
                        3 => 365. / f,
                        _ => 360. / f,
                    };
                    let (x, y) = (from.max(lo), to.min(hi));
                    if y > x {
                        sum += count(x, y, b).0 / all;
                    }
                    if lo <= from {
                        break;
                    }
                    k -= 1.;
                }
                Ok(par * r / f * sum)
            })(),
            "ACCRINTM" => (|| {
                let ((x, y), r, par) = (two()?, num(2)?, or(3, 1000.)?);
                need(r > 0. && par > 0.)?;
                Ok(par * r * years(x, y, basis(4)?))
            })(),
            "AMORLINC" | "AMORDEGRC" => (|| {
                let (cost, x, y, rest) = (num(0)?, date(1)?, date(2)?, num(3)?);
                let (at, rate, b) = (num(4)?.trunc(), num(5)?, basis(6)?);
                need(cost > 0. && rest >= 0. && rest <= cost && at >= 0. && rate > 0. && x <= y && b != 2.)?;
                if name == "AMORLINC" {
                    let one = cost * rate;
                    let first = one * years(x, y, b);
                    let full = ((cost - rest - first) / one).floor();
                    return Ok(match () {
                        _ if at == 0. => first.min(cost - rest),
                        _ if at <= full => one,
                        _ if at == full + 1. => (cost - rest - first - one * full).max(0.),
                        _ => 0.,
                    });
                }
                let life = 1. / rate;
                let k = match () {
                    _ if life < 3. => 1.,
                    _ if life < 5. => 1.5,
                    _ if life <= 6. => 2.,
                    _ => 2.5,
                };
                let rate = rate * k;
                let mut now = (years(x, y, b) * rate * cost).round();
                let mut value = cost - now;
                let mut left = value - rest;
                for i in 0..at as u32 {
                    now = (rate * value).round();
                    left -= now;
                    if left < 0. {
                        return Ok(if at as u32 - i <= 1 { (value * 0.5).round() } else { 0. });
                    }
                    value -= now;
                }
                Ok(now)
            })(),
            "COUPDAYBS" | "COUPDAYS" | "COUPDAYSNC" | "COUPNCD" | "COUPNUM" | "COUPPCD" => (|| {
                let (x, y) = two()?;
                let c = coupon(x, y, often(2)?, basis(3)?)?;
                Ok(match name {
                    "COUPDAYBS" => c.gone,
                    "COUPDAYS" => c.all,
                    "COUPDAYSNC" => c.ahead,
                    "COUPNCD" => c.next,
                    "COUPPCD" => c.last,
                    _ => c.left,
                })
            })(),
            "PRICE" | "YIELD" => (|| {
                let ((x, y), r, v, back, f, b) = (two()?, num(2)?, num(3)?, num(4)?, often(5)?, basis(6)?);
                need(r >= 0. && back > 0.)?;
                let c = coupon(x, y, f, b)?;
                if name == "PRICE" {
                    need(v >= 0.)?;
                    return Ok(price(&c, r, v, back, f));
                }
                need(v > 0.)?;
                if c.left == 1. {
                    let (pay, gone) = (100. * r / f, c.gone / c.all);
                    let paid = v + gone * pay;
                    return Ok((back + pay - paid) / paid * f * c.all / (c.all - c.gone));
                }
                // The price falls as the yield rises: halve until nothing is left between.
                let (mut lo, mut hi) = (-0.99 * f, 1.);
                while price(&c, r, hi, back, f) > v {
                    hi *= 2.;
                    need(hi < 1e6)?;
                }
                for _ in 0..200 {
                    let m = (lo + hi) / 2.;
                    if price(&c, r, m, back, f) > v { lo = m } else { hi = m }
                }
                Ok((lo + hi) / 2.)
            })(),
            "DURATION" | "MDURATION" => (|| {
                let ((x, y), r, v, f, b) = (two()?, num(2)?, num(3)?, often(4)?, basis(5)?);
                need(r >= 0. && v >= 0.)?;
                let d = duration(&coupon(x, y, f, b)?, r, v, f);
                Ok(if name == "DURATION" { d } else { d / (1. + v / f) })
            })(),
            "DISC" | "INTRATE" | "YIELDDISC" => (|| {
                let ((x, y), p, back) = (two()?, num(2)?, num(3)?);
                need(p > 0. && back > 0.)?;
                let t = years(x, y, basis(4)?);
                Ok(if name == "DISC" { (back - p) / back / t } else { (back - p) / p / t })
            })(),
            "PRICEDISC" | "RECEIVED" => (|| {
                let ((x, y), t) = (two()?, basis(4)?);
                let t = years(x, y, t);
                let (p, q) = (num(2)?, num(3)?);
                need(p > 0. && q > 0.)?;
                if name == "PRICEDISC" {
                    return Ok(q - p * q * t);
                }
                need(q * t < 1.)?;
                Ok(p / (1. - q * t))
            })(),
            "PRICEMAT" | "YIELDMAT" => (|| {
                let ((x, y), from, r, v, b) = (two()?, date(2)?, num(3)?, num(4)?, basis(5)?);
                need(r >= 0. && v >= 0. && from <= x)?;
                // Every length by the year that belongs to issue and maturity.
                let year = count(from, y, b).1;
                let (whole, gone, rest) =
                    (count(from, y, b).0 / year, count(from, x, b).0 / year, count(x, y, b).0 / year);
                Ok(if name == "PRICEMAT" {
                    (100. + whole * r * 100.) / (1. + rest * v) - gone * r * 100.
                } else {
                    let paid = v / 100. + gone * r;
                    (1. + whole * r - paid) / paid / rest
                })
            })(),
            "TBILLPRICE" | "TBILLYIELD" | "TBILLEQ" => (|| {
                let ((x, y), v) = (two()?, num(2)?);
                let d = y - x;
                need(v > 0. && y <= months_on(x, 12., false)?)?;
                match name {
                    "TBILLPRICE" => {
                        let p = 100. * (1. - v * d / 360.);
                        need(p > 0.).map(|()| p)
                    }
                    "TBILLYIELD" => Ok((100. - v) / v * 360. / d),
                    _ if d <= 182. => Ok(365. * v / (360. - v * d)),
                    _ => {
                        let p = 1. - v * d / 360.;
                        let t = d / if d == 366. { 366. } else { 365. };
                        Ok((-2. * t + 2. * (t * t - (2. * t - 1.) * (1. - 1. / p)).sqrt()) / (2. * t - 1.))
                    }
                }
            })(),
            "CUMIPMT" | "CUMPRINC" => (|| {
                let (r, k, pv, x, y, due) = (num(0)?, num(1)?, num(2)?, num(3)?.ceil(), num(4)?.floor(), num(5)?);
                need(r > 0. && k > 0. && pv > 0. && x >= 1. && y >= x && y <= k && (due == 0. || due == 1.))?;
                let pay = payment(r, k, pv, 0., due)?;
                let mut sum = 0.;
                for i in x as u32..=y.min(1e6) as u32 {
                    let mut p = future(r, f64::from(i) - 1., pay, pv, due) * r;
                    if due != 0. {
                        p = if i == 1 { 0. } else { p / (1. + r) };
                    }
                    sum += if name == "CUMIPMT" { p } else { pay - p };
                }
                Ok(sum)
            })(),
            "DB" => (|| {
                let (cost, rest, life, at, m) = (num(0)?, num(1)?, num(2)?, num(3)?.trunc(), or(4, 12.)?.trunc());
                need(cost >= 0. && rest >= 0. && life > 0. && at >= 1. && (1. ..=12.).contains(&m))?;
                need(at <= life + f64::from(u8::from(m < 12.)))?;
                if cost == 0. {
                    return Ok(0.);
                }
                let rate = ((1. - (rest / cost).powf(1. / life)) * 1000.).round() / 1000.;
                let mut one = cost * rate * m / 12.;
                let mut sum = one;
                for i in 2..=at as u32 {
                    one = (cost - sum) * rate * if f64::from(i) > life { (12. - m) / 12. } else { 1. };
                    sum += one;
                }
                Ok(one)
            })(),
            "DDB" => (|| {
                let (cost, rest, life, at, k) = (num(0)?, num(1)?, num(2)?, num(3)?, or(4, 2.)?);
                need(cost >= 0. && rest >= 0. && life > 0. && at > 0. && at <= life && k > 0.)?;
                Ok(falling(cost, rest, life, at, k))
            })(),
            "VDB" => (|| {
                let (cost, rest, life, x, y, k) = (num(0)?, num(1)?, num(2)?, num(3)?, num(4)?, or(5, 2.)?);
                let stay = a.get(6).map_or(Ok(false), V::truth)?;
                need(cost >= 0. && rest >= 0. && life > 0. && life < 1e5 && x >= 0. && y >= x && y <= life && k > 0.)?;
                Ok(between(cost, rest, life, x, y, k, stay))
            })(),
            "SYD" => (|| {
                let (cost, rest, life, at) = (num(0)?, num(1)?, num(2)?, num(3)?);
                need(rest >= 0. && life > 0. && at > 0. && at <= life)?;
                Ok((cost - rest) * (life - at + 1.) * 2. / (life * (life + 1.)))
            })(),
            "DOLLARDE" | "DOLLARFR" => (|| {
                let (x, f) = (num(0)?, num(1)?.trunc());
                need(f >= 0.)?;
                if f == 0. {
                    return Err(E::Div);
                }
                let ten = 10f64.powf(f.log10().ceil());
                Ok(x.trunc() + if name == "DOLLARDE" { x.fract() * ten / f } else { x.fract() * f / ten })
            })(),
            "ISPMT" => (|| {
                let (r, at, k, pv) = (num(0)?, num(1)?, num(2)?, num(3)?);
                if k == 0. { Err(E::Div) } else { Ok(pv * r * (at / k - 1.)) }
            })(),
            "PDURATION" => (|| {
                let (r, p, f) = (num(0)?, num(1)?, num(2)?);
                need(r > 0. && p > 0. && f > 0.)?;
                Ok((f.ln() - p.ln()) / r.ln_1p())
            })(),
            "RRI" => (|| {
                let (k, p, f) = (num(0)?, num(1)?, num(2)?);
                need(k > 0. && p != 0.)?;
                Ok((f / p).powf(1. / k) - 1.)
            })(),
            _ => return None,
        })
    })()?;
    Some(r.map(n))
}

/// Free days of the week, Monday first: a number of Excel's list, or seven signs such as 0000011.
fn weekend(v: &V) -> R<[bool; 7]> {
    let mut out = [false; 7];
    match v {
        V::Blank => out[5..].fill(true),
        V::Str(t) if t.len() == 7 && t.bytes().all(|b| b == b'0' || b == b'1') => {
            t.bytes().enumerate().for_each(|(i, b)| out[i] = b == b'1');
        }
        V::Str(_) => return Err(E::Value),
        v => match v.num()?.trunc() as i64 {
            k @ 1..=7 => {
                out[(k as usize + 4) % 7] = true;
                out[(k as usize + 5) % 7] = true;
            }
            k @ 11..=17 => out[(k as usize - 11 + 6) % 7] = true,
            _ => return Err(E::Num),
        },
    }
    Ok(out)
}

impl Book {
    pub fn many_money(&mut self, name: &str, args: &[Expr], a: &[Val], at: Addr) -> Option<R<Val>> {
        let one = |v: R<f64>| Ok(Val::One(V::from(v)));
        Some(match name {
            "FVSCHEDULE" => (|| {
                let x = self.number(a, 0, None, at)?;
                let v = self.nums(a.get(1..2).ok_or(E::Value)?)?;
                one(Ok(v.iter().fold(x, |x, r| x * (1. + r))))
            })(),
            "MIRR" => (|| {
                let v = self.nums(a.get(..1).ok_or(E::Value)?)?;
                let (p, q) = (self.number(a, 1, None, at)?, self.number(a, 2, None, at)?);
                let k = v.len() as f64;
                let worth = |r: f64, up: bool| {
                    v.iter()
                        .enumerate()
                        .filter(|(_, x)| (**x > 0.) == up)
                        .map(|(i, x)| x / (1. + r).powi(i as i32 + 1))
                        .sum::<f64>()
                };
                let (good, bad) = (worth(q, true), worth(p, false));
                if good == 0. || bad == 0. {
                    return Err(E::Div);
                }
                one(Ok((-good * (1. + q).powf(k) / (bad * (1. + p))).powf(1. / (k - 1.)) - 1.))
            })(),
            "XNPV" | "XIRR" => (|| {
                let find = name == "XIRR";
                let from = usize::from(!find);
                let v = self.nums(a.get(from..from + 1).ok_or(E::Value)?)?;
                let d = self.nums(a.get(from + 1..from + 2).ok_or(E::Value)?)?;
                if v.len() != d.len() || v.is_empty() || d.iter().any(|x| *x < d[0].floor()) {
                    return Err(E::Num);
                }
                let worth = |r: f64| {
                    v.iter().zip(&d).map(|(v, x)| v / (1. + r).powf((x.floor() - d[0].floor()) / 365.)).sum::<f64>()
                };
                if !find {
                    let r = self.number(a, 0, None, at)?;
                    return if r <= -1. { Err(E::Num) } else { one(Ok(worth(r))) };
                }
                let guess = self.number(a, 2, Some(0.1), at)?;
                if guess <= -1. || !v.iter().any(|x| *x > 0.) || !v.iter().any(|x| *x < 0.) {
                    return Err(E::Num);
                }
                one(solve(guess, worth))
            })(),
            "NETWORKDAYS.INTL" | "WORKDAY.INTL" => (|| {
                let (from, to) = (self.number(a, 0, None, at)?.floor(), self.number(a, 1, None, at)?.trunc());
                let rest = match args.get(2) {
                    Some(Expr::Missing) | None => V::Blank,
                    _ => self.one(a[2].clone(), at),
                };
                let free = weekend(&rest)?;
                let off = self.nums(a.get(3..).unwrap_or(&[]))?;
                let work = |d: f64| !free[weekday(d) as usize] && !off.iter().any(|h| h.floor() == d);
                let fits = |d: f64| if (0. ..2958466.).contains(&d) { Ok(()) } else { Err(E::Num) };
                fits(from)?;
                if name == "NETWORKDAYS.INTL" {
                    fits(to)?;
                    let k = (from.min(to) as i64..=from.max(to) as i64).filter(|d| work(*d as f64)).count() as f64;
                    return one(Ok(if to < from { -k } else { k }));
                }
                if free.iter().all(|f| *f) {
                    return Err(E::Value);
                }
                let (mut d, mut left) = (from, to.abs());
                while left > 0. {
                    d += to.signum();
                    fits(d)?;
                    left -= f64::from(u8::from(work(d)));
                }
                one(Ok(d))
            })(),
            _ => return None,
        })
    }
}

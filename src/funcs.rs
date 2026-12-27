//! The Excel functions. `FUNCS` is the list the user sees; `call` works them out.
use crate::{
    arrays,
    book::Book,
    calc::{Addr, COLS, E, Expr, Grid, ROWS, Rng, V, Val, cell, letters, operate, parse, power},
    fmt::{self, hms, now, serial, ymd},
    money, stats, tech,
};
use std::cmp::Ordering;

/// Name, what goes in the brackets, what it does.
const LIST: &[(&str, &str, &str)] = &[
    ("ABS", "number", "Number without its sign"),
    ("ACOS", "number", "Angle whose cosine is the number"),
    ("ADDRESS", "row, column, [type], [a1], [sheet]", "Cell address as text"),
    ("AGGREGATE", "function, options, range, [k]", "Total that can skip errors: 14 largest, 15 smallest, 9 sum"),
    ("AND", "logical1, ...", "TRUE when all are true"),
    ("ASIN", "number", "Angle whose sine is the number"),
    ("ATAN", "number", "Angle whose tangent is the number"),
    ("ATAN2", "x, y", "Angle of the point x, y"),
    ("AVEDEV", "number1, ...", "Average distance from the average"),
    ("AVERAGE", "number1, ...", "Average"),
    ("AVERAGEA", "value1, ...", "Average, counting text as 0"),
    ("AVERAGEIF", "range, criteria, [average_range]", "Average of the cells that fit"),
    ("AVERAGEIFS", "average_range, range1, criteria1, ...", "Average of the cells that fit every rule"),
    ("CEILING", "number, significance", "Rounds up to a multiple"),
    ("CEILING.MATH", "number, [significance], [mode]", "Rounds up to a multiple"),
    ("CHAR", "number", "Character of a code from 1 to 255"),
    ("CHOOSE", "index, value1, ...", "Takes the value at that place"),
    ("CLEAN", "text", "Removes characters that cannot be printed"),
    ("CODE", "text", "Code of the first character"),
    ("COLUMN", "[reference]", "Column number"),
    ("COLUMNS", "array", "How many columns"),
    ("COMBIN", "number, chosen", "Ways to choose, order not counted"),
    ("CONCAT", "text1, ...", "Joins text"),
    ("CONCATENATE", "text1, ...", "Joins text"),
    ("CORREL", "array1, array2", "Correlation"),
    ("COS", "number", "Cosine"),
    ("COSH", "number", "Hyperbolic cosine"),
    ("COUNT", "value1, ...", "How many numbers"),
    ("COUNTA", "value1, ...", "How many cells are not empty"),
    ("COUNTBLANK", "range", "How many cells are empty"),
    ("COUNTIF", "range, criteria", "How many cells fit"),
    ("COUNTIFS", "range1, criteria1, ...", "How many rows fit every rule"),
    ("COVARIANCE.P", "array1, array2", "Covariance of everything"),
    ("COVARIANCE.S", "array1, array2", "Covariance of a sample"),
    ("DATE", "year, month, day", "Makes a date"),
    ("DATEDIF", "start, end, unit", "Time between dates in \"d\", \"m\" or \"y\""),
    ("DATEVALUE", "text", "Reads a date from text"),
    ("DAY", "date", "Day of the month"),
    ("DAYS", "end, start", "Days between two dates"),
    ("DEGREES", "angle", "Radians to degrees"),
    ("DEVSQ", "number1, ...", "Sum of squared distances from the average"),
    ("EDATE", "start, months", "Date that many months later"),
    ("EFFECT", "nominal_rate, npery", "Yearly rate with compounding"),
    ("EOMONTH", "start, months", "Last day of the month"),
    ("ERROR.TYPE", "error", "Number of an error"),
    ("EVEN", "number", "Rounds away from 0 to an even number"),
    ("EXACT", "text1, text2", "TRUE when equal, capitals included"),
    ("EXP", "number", "e to a power"),
    ("FACT", "number", "Factorial"),
    ("FALSE", "", "FALSE"),
    ("FIND", "find_text, within_text, [start]", "Place of a text, capitals matter"),
    ("FIXED", "number, [decimals], [no_commas]", "Number as text with fixed decimals"),
    ("FLOOR", "number, significance", "Rounds down to a multiple"),
    ("FLOOR.MATH", "number, [significance], [mode]", "Rounds down to a multiple"),
    ("FORECAST", "x, known_ys, known_xs", "Value on the straight line at x"),
    ("FORECAST.LINEAR", "x, known_ys, known_xs", "Value on the straight line at x"),
    ("FORMULATEXT", "reference", "Formula of a cell as text"),
    ("FV", "rate, nper, pmt, [pv], [type]", "Future value"),
    ("GCD", "number1, ...", "Greatest common divisor"),
    ("GEOMEAN", "number1, ...", "Geometric mean"),
    ("HARMEAN", "number1, ...", "Harmonic mean"),
    ("HLOOKUP", "value, table, row, [range_lookup]", "Finds in the first row, returns from a row below"),
    ("HOUR", "time", "Hour, 0 to 23"),
    ("IF", "test, value_if_true, [value_if_false]", "One value when true, another when false"),
    ("IFERROR", "value, value_if_error", "Replaces an error"),
    ("IFNA", "value, value_if_na", "Replaces #N/A"),
    ("IFS", "test1, value1, ...", "Value of the first test that is true"),
    ("INDEX", "array, row, [column]", "Value at a row and column"),
    ("INDIRECT", "ref_text, [a1]", "Cell whose address is written in text"),
    ("INT", "number", "Rounds down to a whole number"),
    ("INTERCEPT", "known_ys, known_xs", "Where the straight line crosses 0"),
    ("IPMT", "rate, per, nper, pv, [fv], [type]", "Interest part of a payment"),
    ("IRR", "values, [guess]", "Rate at which payments add to 0"),
    ("ISBLANK", "value", "TRUE for an empty cell"),
    ("ISERR", "value", "TRUE for an error other than #N/A"),
    ("ISERROR", "value", "TRUE for any error"),
    ("ISEVEN", "number", "TRUE for an even number"),
    ("ISFORMULA", "reference", "TRUE when the cell has a formula"),
    ("ISLOGICAL", "value", "TRUE for TRUE or FALSE"),
    ("ISNA", "value", "TRUE for #N/A"),
    ("ISNONTEXT", "value", "TRUE when not text"),
    ("ISNUMBER", "value", "TRUE for a number"),
    ("ISODD", "number", "TRUE for an odd number"),
    ("ISOWEEKNUM", "date", "ISO week number"),
    ("ISREF", "value", "TRUE for a reference"),
    ("ISTEXT", "value", "TRUE for text"),
    ("KURT", "number1, ...", "Kurtosis"),
    ("LARGE", "array, k", "k-th largest number"),
    ("LCM", "number1, ...", "Least common multiple"),
    ("LEFT", "text, [num_chars]", "First characters"),
    ("LEN", "text", "How many characters"),
    ("LN", "number", "Natural logarithm"),
    ("LOG", "number, [base]", "Logarithm, base 10 unless given"),
    ("LOG10", "number", "Logarithm, base 10"),
    ("LOOKUP", "value, lookup_vector, [result_vector]", "Finds in a sorted row or column"),
    ("LOWER", "text", "Small letters"),
    ("MATCH", "value, lookup_array, [match_type]", "Place of a value in a list"),
    ("MAX", "number1, ...", "Largest number"),
    ("MAXA", "value1, ...", "Largest value, text as 0"),
    ("MAXIFS", "max_range, range1, criteria1, ...", "Largest of the cells that fit"),
    ("MEDIAN", "number1, ...", "Middle number"),
    ("MID", "text, start, num_chars", "Characters from the middle"),
    ("MIN", "number1, ...", "Smallest number"),
    ("MINA", "value1, ...", "Smallest value, text as 0"),
    ("MINIFS", "min_range, range1, criteria1, ...", "Smallest of the cells that fit"),
    ("MINUTE", "time", "Minute, 0 to 59"),
    ("MOD", "number, divisor", "Rest after dividing"),
    ("MODE", "number1, ...", "Number that comes most often"),
    ("MODE.SNGL", "number1, ...", "Number that comes most often"),
    ("MONTH", "date", "Month, 1 to 12"),
    ("MROUND", "number, multiple", "Rounds to the nearest multiple"),
    ("N", "value", "Value as a number"),
    ("NA", "", "The error #N/A"),
    ("NETWORKDAYS", "start, end, [holidays]", "Working days between two dates"),
    ("NOMINAL", "effect_rate, npery", "Yearly rate without compounding"),
    ("NORM.DIST", "x, mean, standard_dev, cumulative", "Normal distribution"),
    ("NORM.INV", "probability, mean, standard_dev", "Normal distribution, backwards"),
    ("NORM.S.DIST", "z, cumulative", "Standard normal distribution"),
    ("NORM.S.INV", "probability", "Standard normal distribution, backwards"),
    ("NORMDIST", "x, mean, standard_dev, cumulative", "Normal distribution"),
    ("NORMINV", "probability, mean, standard_dev", "Normal distribution, backwards"),
    ("NORMSDIST", "z", "Standard normal distribution"),
    ("NORMSINV", "probability", "Standard normal distribution, backwards"),
    ("NOT", "logical", "Turns TRUE into FALSE"),
    ("NOW", "", "Date and time now"),
    ("NPER", "rate, pmt, pv, [fv], [type]", "How many payments"),
    ("NPV", "rate, value1, ...", "Present value of payments"),
    ("NUMBERVALUE", "text, [decimal], [group]", "Text to number"),
    ("ODD", "number", "Rounds away from 0 to an odd number"),
    ("OFFSET", "reference, rows, cols, [height], [width]", "Range moved from a start"),
    ("OR", "logical1, ...", "TRUE when any is true"),
    ("PERCENTILE", "array, k", "Value below which k of the numbers lie"),
    ("PERCENTILE.INC", "array, k", "Value below which k of the numbers lie"),
    ("PERMUT", "number, chosen", "Ways to choose, order counted"),
    ("PI", "", "3.14159265358979"),
    ("PMT", "rate, nper, pv, [fv], [type]", "Payment of a loan"),
    ("POWER", "number, power", "Number to a power"),
    ("PPMT", "rate, per, nper, pv, [fv], [type]", "Repaid part of a payment"),
    ("PRODUCT", "number1, ...", "Multiplies numbers"),
    ("PROPER", "text", "First letters capital"),
    ("PV", "rate, nper, pmt, [fv], [type]", "Present value"),
    ("QUARTILE", "array, quart", "Quartile"),
    ("QUARTILE.INC", "array, quart", "Quartile"),
    ("QUOTIENT", "numerator, denominator", "Whole part of a division"),
    ("RADIANS", "angle", "Degrees to radians"),
    ("RAND", "", "Random number from 0 to 1"),
    ("RANDBETWEEN", "bottom, top", "Random whole number"),
    ("RANK", "number, ref, [order]", "Place of a number in a list"),
    ("RANK.AVG", "number, ref, [order]", "Place in a list, average for equals"),
    ("RANK.EQ", "number, ref, [order]", "Place of a number in a list"),
    ("RATE", "nper, pmt, pv, [fv], [type], [guess]", "Interest rate"),
    ("REPLACE", "old_text, start, num_chars, new_text", "Replaces characters by place"),
    ("REPT", "text, times", "Repeats text"),
    ("RIGHT", "text, [num_chars]", "Last characters"),
    ("ROUND", "number, num_digits", "Rounds"),
    ("ROUNDDOWN", "number, num_digits", "Rounds towards 0"),
    ("ROUNDUP", "number, num_digits", "Rounds away from 0"),
    ("ROW", "[reference]", "Row number"),
    ("ROWS", "array", "How many rows"),
    ("RSQ", "known_ys, known_xs", "R squared of the straight line"),
    ("RTD", "prog_id, server, topic1, ...", "Live data; #N/A until a feed is connected"),
    ("SEARCH", "find_text, within_text, [start]", "Place of a text, capitals do not matter"),
    ("SECOND", "time", "Second, 0 to 59"),
    ("SIGN", "number", "1, 0 or -1"),
    ("SIN", "number", "Sine"),
    ("SINH", "number", "Hyperbolic sine"),
    ("SKEW", "number1, ...", "Skewness"),
    ("SLN", "cost, salvage, life", "Straight-line depreciation"),
    ("SLOPE", "known_ys, known_xs", "Slope of the straight line"),
    ("SMALL", "array, k", "k-th smallest number"),
    ("SQRT", "number", "Square root"),
    ("STANDARDIZE", "x, mean, standard_dev", "Distance from the mean in deviations"),
    ("STDEV", "number1, ...", "Standard deviation of a sample"),
    ("STDEV.P", "number1, ...", "Standard deviation of everything"),
    ("STDEV.S", "number1, ...", "Standard deviation of a sample"),
    ("STDEVP", "number1, ...", "Standard deviation of everything"),
    ("SUBSTITUTE", "text, old_text, new_text, [instance]", "Replaces text"),
    ("SUBTOTAL", "function, range1, ...", "Total: 9 sum, 1 average, 4 max, 5 min"),
    ("SUM", "number1, ...", "Adds numbers"),
    ("SUMIF", "range, criteria, [sum_range]", "Adds the cells that fit"),
    ("SUMIFS", "sum_range, range1, criteria1, ...", "Adds the cells that fit every rule"),
    ("SUMPRODUCT", "array1, ...", "Multiplies side by side, then adds"),
    ("SUMSQ", "number1, ...", "Adds squares"),
    ("SWITCH", "value, match1, result1, ..., [default]", "Result of the first match"),
    ("T", "value", "Value if it is text"),
    ("TAN", "number", "Tangent"),
    ("TANH", "number", "Hyperbolic tangent"),
    ("TEXT", "value, format_text", "Number as text, such as \"0.00\" or \"dd-mm-yy\""),
    ("TEXTJOIN", "delimiter, ignore_empty, text1, ...", "Joins text with something between"),
    ("TIME", "hour, minute, second", "Makes a time"),
    ("TIMEVALUE", "text", "Reads a time from text"),
    ("TODAY", "", "Today's date"),
    ("TRIM", "text", "Removes extra spaces"),
    ("TRUE", "", "TRUE"),
    ("TRUNC", "number, [num_digits]", "Cuts off decimals"),
    ("TYPE", "value", "1 number, 2 text, 4 logical, 16 error"),
    ("UNICHAR", "number", "Character of a Unicode number"),
    ("UNICODE", "text", "Unicode number of the first character"),
    ("UPPER", "text", "Capital letters"),
    ("VALUE", "text", "Text to number"),
    ("VAR", "number1, ...", "Variance of a sample"),
    ("VAR.P", "number1, ...", "Variance of everything"),
    ("VAR.S", "number1, ...", "Variance of a sample"),
    ("VARP", "number1, ...", "Variance of everything"),
    ("VLOOKUP", "value, table, column, [range_lookup]", "Finds in the first column, returns from the same row"),
    ("WEEKDAY", "date, [return_type]", "Day of the week as a number"),
    ("WEEKNUM", "date, [return_type]", "Week of the year"),
    ("WORKDAY", "start, days, [holidays]", "Date that many working days later"),
    ("XLOOKUP", "value, lookup, return, [if_not_found], [match], [search]", "Finds in any row or column"),
    ("XMATCH", "value, lookup_array, [match], [search]", "Place of a value in a list"),
    ("XOR", "logical1, ...", "TRUE when an odd number are true"),
    ("YEAR", "date", "Year"),
];

/// Every function: name, arguments, what it does; in the order of the alphabet.
pub static FUNCS: std::sync::LazyLock<Vec<(&str, &str, &str)>> = std::sync::LazyLock::new(|| {
    let mut v = [LIST, arrays::LIST, stats::LIST, money::LIST, tech::LIST].concat();
    v.sort();
    v
});
pub fn known(name: &str) -> bool {
    FUNCS.binary_search_by_key(&name, |f| f.0).is_ok()
}
/// Works value by value, so a range gives as many results.
pub fn simple(name: &str) -> bool {
    one_by_one(name, &[]).is_some() || ["IF", "IFERROR", "IFNA", "IFS", "SWITCH", "ROW", "COLUMN"].contains(&name)
}
pub fn plain_text(name: &str, a: &[V]) -> Option<R<V>> {
    single(name, a)
}
fn one_by_one(name: &str, a: &[V]) -> Option<R<V>> {
    single(name, a)
        .or_else(|| arrays::single(name, a))
        .or_else(|| stats::single(name, a))
        .or_else(|| money::single(name, a))
        .or_else(|| tech::single(name, a))
}

pub type R<T> = Result<T, E>;
pub fn n(v: f64) -> V {
    V::from(Ok(v))
}
pub fn s(v: impl AsRef<str>) -> V {
    // Excel cells hold up to 32767 characters.
    if v.as_ref().len() > 32767 { V::Err(E::Value) } else { V::Str(v.as_ref().into()) }
}

/// Text with * and ? as in Excel's searches; ~ makes the next one plain. `s` and `p` in small letters.
pub fn wild(p: &[char], t: &[char]) -> bool {
    let (mut i, mut j, mut back) = (0, 0, None);
    while j < t.len() {
        match p.get(i) {
            Some('*') => {
                back = Some((i + 1, j));
                i += 1;
                continue;
            }
            Some('~') if p.get(i + 1) == Some(&t[j]) => {
                (i, j) = (i + 2, j + 1);
                continue;
            }
            Some('?') => {
                (i, j) = (i + 1, j + 1);
                continue;
            }
            Some(c) if *c == t[j] => {
                (i, j) = (i + 1, j + 1);
                continue;
            }
            _ => {}
        }
        let Some((a, b)) = back else { return false };
        back = Some((a, b + 1));
        (i, j) = (a, b + 1);
    }
    p[i.min(p.len())..].iter().all(|c| *c == '*')
}
pub fn low(t: &str) -> Vec<char> {
    t.to_lowercase().chars().collect()
}
fn like(pattern: &V, v: &V) -> bool {
    match (pattern, v) {
        (V::Str(p), V::Str(t)) if p.contains(['*', '?', '~']) => wild(&low(p), &low(t)),
        _ => alike(pattern, v),
    }
}
pub fn alike(a: &V, b: &V) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b) && a.order(b) == Ordering::Equal
}
/// A rule such as ">100", "NIFTY*" or 5.
pub fn rule(c: &V) -> impl Fn(&V) -> bool + use<> {
    let (op, want) = match c {
        V::Str(t) => {
            let op = ["<>", "<=", ">=", "=", "<", ">"].into_iter().find(|o| t.starts_with(o)).unwrap_or("");
            (op, fmt::read(&t[op.len()..]).0)
        }
        V::Blank => ("", V::Num(0.)),
        v => ("", v.clone()),
    };
    let number = matches!(want, V::Num(_));
    move |v: &V| {
        // Numbers written as text count as numbers here.
        let own = match v {
            V::Str(t) if number => fmt::number(t).map_or(v.clone(), |x| V::Num(x.0)),
            v => v.clone(),
        };
        let same = match &want {
            V::Blank if op.is_empty() => matches!(v, V::Blank) || matches!(v, V::Str(t) if t.is_empty()),
            V::Blank => matches!(v, V::Blank),
            w => like(w, &own),
        };
        match op {
            "" | "=" => same,
            "<>" => !same,
            _ => {
                let o = own.order(&want);
                let kind = std::mem::discriminant(&own) == std::mem::discriminant(&want);
                kind && match op {
                    "<" => o == Ordering::Less,
                    ">" => o == Ordering::Greater,
                    "<=" => o != Ordering::Greater,
                    _ => o != Ordering::Less,
                }
            }
        }
    }
}

pub fn mean(v: &[f64]) -> R<f64> {
    if v.is_empty() { Err(E::Div) } else { Ok(v.iter().sum::<f64>() / v.len() as f64) }
}
/// Sum of the distances from the mean, each to the power `p`.
pub fn spread(v: &[f64], p: i32) -> R<f64> {
    let m = mean(v)?;
    Ok(v.iter().map(|x| (x - m).powi(p)).sum())
}
pub fn variance(v: &[f64], sample: bool) -> R<f64> {
    let k = v.len() as f64 - f64::from(u8::from(sample));
    if k <= 0. { Err(E::Div) } else { Ok(spread(v, 2)? / k) }
}
pub fn percentile(v: &mut [f64], k: f64) -> R<f64> {
    if v.is_empty() || !(0. ..=1.).contains(&k) {
        return Err(E::Num);
    }
    v.sort_by(f64::total_cmp);
    let at = k * (v.len() - 1) as f64;
    let i = at.floor() as usize;
    let a = v[i];
    Ok(a + (at - i as f64) * (v.get(i + 1).unwrap_or(&a) - a))
}
/// The functions SUBTOTAL and AGGREGATE share.
pub fn total(which: i64, v: &mut [f64]) -> R<f64> {
    let most = |f: fn(f64, f64) -> f64| v.iter().copied().reduce(f).unwrap_or(0.);
    match which {
        1 => mean(v),
        2 => Ok(v.len() as f64),
        4 => Ok(most(f64::max)),
        5 => Ok(most(f64::min)),
        6 => Ok(if v.is_empty() { 0. } else { v.iter().product() }),
        7 => variance(v, true).map(f64::sqrt),
        8 => variance(v, false).map(f64::sqrt),
        9 => Ok(v.iter().sum()),
        10 => variance(v, true),
        11 => variance(v, false),
        12 => percentile(v, 0.5),
        _ => Err(E::Value),
    }
}
fn kth(v: &mut [f64], k: f64, large: bool) -> R<f64> {
    v.sort_by(f64::total_cmp);
    let k = k.ceil();
    if k < 1. || k > v.len() as f64 {
        return Err(E::Num);
    }
    Ok(v[if large { v.len() - k as usize } else { k as usize - 1 }])
}

/// Area under the normal curve left of `x` (West's method, about 15 digits).
pub fn normal(x: f64) -> f64 {
    let z = x.abs();
    let mut c = 0.;
    if z <= 37. {
        let e = (-z * z / 2.).exp();
        c = if z < 7.07106781186547 {
            let up = [
                3.52624965998911e-02,
                0.700383064443688,
                6.37396220353165,
                33.912866078383,
                112.079291497871,
                221.213596169931,
                220.206867912376,
            ];
            let down = [
                8.83883476483184e-02,
                1.75566716318264,
                16.064177579207,
                86.7807322029461,
                296.564248779674,
                637.333633378831,
                793.826512519948,
                440.413735824752,
            ];
            let poly = |k: &[f64]| k.iter().fold(0., |a, b| a * z + b);
            e * poly(&up) / poly(&down)
        } else {
            e / (z + 1. / (z + 2. / (z + 3. / (z + 4. / (z + 0.65))))) / 2.506628274631
        };
    }
    if x > 0. { 1. - c } else { c }
}
pub fn bell(x: f64) -> f64 {
    (-x * x / 2.).exp() / (2. * std::f64::consts::PI).sqrt()
}
/// Acklam's start value, then two steps of Halley's method.
pub fn normal_back(p: f64) -> R<f64> {
    if !(p > 0. && p < 1.) {
        return Err(E::Num);
    }
    let poly = |k: &[f64], x: f64| k.iter().fold(0., |a, b| a * x + b);
    let c = [
        -7.784894002430293e-03,
        -3.223964580411365e-01,
        -2.400758277161838,
        -2.549732539343734,
        4.374664141464968,
        2.938163982698783,
    ];
    let d = [7.784695709041462e-03, 3.224671290700398e-01, 2.445134137142996, 3.754408661907416, 1.];
    let tail = |p: f64| {
        let q = (-2. * p.ln()).sqrt();
        poly(&c, q) / poly(&d, q)
    };
    let mut x = if p < 0.02425 {
        tail(p)
    } else if p > 0.97575 {
        -tail(1. - p)
    } else {
        let a = [
            -3.969683028665376e+01,
            2.209460984245205e+02,
            -2.759285104469687e+02,
            1.38357751867269e+02,
            -3.066479806614716e+01,
            2.506628277459239,
        ];
        let b = [
            -5.447609879822406e+01,
            1.615858368580409e+02,
            -1.556989798598866e+02,
            6.680131188771972e+01,
            -1.328068155288572e+01,
            1.,
        ];
        let (q, r) = (p - 0.5, (p - 0.5) * (p - 0.5));
        poly(&a, r) * q / poly(&b, r)
    };
    for _ in 0..2 {
        let u = (normal(x) - p) / bell(x);
        x -= u / (1. + x * u / 2.);
    }
    Ok(x)
}

pub fn payment(rate: f64, count: f64, pv: f64, fv: f64, due: f64) -> R<f64> {
    if count == 0. {
        return Err(E::Num);
    }
    if rate == 0. {
        return Ok(-(pv + fv) / count);
    }
    let g = (1. + rate).powf(count);
    Ok(-(pv * g + fv) * rate / ((1. + rate * due) * (g - 1.)))
}
pub fn future(rate: f64, count: f64, pay: f64, pv: f64, due: f64) -> f64 {
    if rate == 0. {
        return -(pv + pay * count);
    }
    let g = (1. + rate).powf(count);
    -(pv * g + pay * (1. + rate * due) * (g - 1.) / rate)
}
/// Finds where `f` is 0 from a first guess.
pub fn solve(guess: f64, f: impl Fn(f64) -> f64) -> R<f64> {
    let mut x = guess;
    for _ in 0..200 {
        let y = f(x);
        let h = 1e-6 * x.abs().max(1e-3);
        let slope = (f(x + h) - f(x - h)) / (2. * h);
        if !y.is_finite() || !slope.is_finite() || slope == 0. {
            break;
        }
        let to = (x - y / slope).max(-0.999999);
        if (to - x).abs() < 1e-12 {
            return Ok(to);
        }
        x = to;
    }
    Err(E::Num)
}

pub fn months_on(d: f64, by: f64, end: bool) -> R<f64> {
    if d < 0. {
        return Err(E::Num);
    }
    let (y, m, day) = ymd(d);
    let m = m + (by.trunc().clamp(-100000., 100000.)) as i64;
    let last = serial(y, m + 1, 0);
    let r = if end { last } else { serial(y, m, day).min(last) };
    if (0. ..2958466.).contains(&r) { Ok(r) } else { Err(E::Num) }
}
/// 0 is Monday.
pub fn weekday(d: f64) -> i64 {
    (d.floor() as i64 + 5).rem_euclid(7)
}
fn iso_week(d: f64) -> f64 {
    let thursday = d.floor() - weekday(d) as f64 + 3.;
    ((thursday - serial(ymd(thursday).0, 1, 1)) / 7.).floor() + 1.
}
fn multiple(x: f64, by: f64, f: fn(f64) -> f64) -> f64 {
    fmt::snap(f(fmt::snap(x / by)) * by)
}

/// Functions of single values. Given a range, each of its values is worked out by itself.
fn single(name: &str, a: &[V]) -> Option<R<V>> {
    let num = |i: usize| a.get(i).map_or(Err(E::Value), V::num);
    let or = |i: usize, d: f64| a.get(i).map_or(Ok(d), V::num);
    let text = |i: usize| a.get(i).map_or(Err(E::Value), V::text);
    let date = |i: usize| num(i).and_then(|d| if (0. ..2958466.).contains(&d) { Ok(d) } else { Err(E::Num) });
    let math = |f: fn(f64) -> f64| num(0).map(|x| n(f(x)));
    let int = |i: usize| num(i).map(f64::trunc);
    let whole = |b: bool| Ok(V::Bool(b));
    let first = a.first();
    use std::f64::consts::PI;
    let r = (|| -> Option<R<V>> {
        Some(match name {
            "ABS" => math(f64::abs),
            "SIGN" => math(|x| if x == 0. { 0. } else { x.signum() }),
            "SQRT" => math(|x| if x < 0. { f64::NAN } else { x.sqrt() }),
            "EXP" => math(f64::exp),
            "LN" => math(|x| if x > 0. { x.ln() } else { f64::NAN }),
            "LOG10" => math(|x| if x > 0. { x.log10() } else { f64::NAN }),
            "LOG" => (|| {
                let (x, b) = (num(0)?, or(1, 10.)?);
                match (x > 0. && b > 0., b == 1.) {
                    (false, _) => Err(E::Num),
                    (_, true) => Err(E::Div),
                    _ if b == 10. => Ok(n(x.log10())),
                    _ if b == 2. => Ok(n(x.log2())),
                    _ => Ok(n(fmt::snap(x.ln() / b.ln()))),
                }
            })(),
            "SIN" => math(f64::sin),
            "COS" => math(f64::cos),
            "TAN" => math(f64::tan),
            "ASIN" => math(f64::asin),
            "ACOS" => math(f64::acos),
            "ATAN" => math(f64::atan),
            "SINH" => math(f64::sinh),
            "COSH" => math(f64::cosh),
            "TANH" => math(f64::tanh),
            "ATAN2" => (|| {
                let (x, y) = (num(0)?, num(1)?);
                if x == 0. && y == 0. { Err(E::Div) } else { Ok(n(y.atan2(x))) }
            })(),
            "RADIANS" => math(|x| x * PI / 180.),
            "DEGREES" => math(|x| x * 180. / PI),
            "INT" => math(|x| fmt::snap(x).floor()),
            "EVEN" => math(|x| x.signum() * (x.abs() / 2.).ceil() * 2.),
            "ODD" => math(|x| if x == 0. { 1. } else { x.signum() * (((x.abs() - 1.) / 2.).ceil().max(0.) * 2. + 1.) }),
            "FACT" => math(|x| {
                if (0. ..171.).contains(&x) { (1..=x as u32).map(f64::from).product() } else { f64::NAN }
            }),
            "COMBIN" | "PERMUT" => (|| {
                let (a, k) = (int(0)?, int(1)?);
                if a < 0. || k < 0. || k > a {
                    return Err(E::Num);
                }
                let least = if name == "COMBIN" { k.min(a - k) } else { k };
                let mut r = 1.;
                for i in 0..least.min(100_000.) as u32 {
                    r *= a - f64::from(i);
                    if name == "COMBIN" {
                        r /= f64::from(i + 1);
                    }
                }
                Ok(n(r.round()))
            })(),
            "MOD" => (|| {
                let (x, y) = (num(0)?, num(1)?);
                if y == 0. { Err(E::Div) } else { Ok(operate("-", &n(x), &n(y * fmt::snap(x / y).floor()))) }
            })(),
            "QUOTIENT" => (|| {
                let (x, y) = (num(0)?, num(1)?);
                if y == 0. { Err(E::Div) } else { Ok(n((x / y).trunc())) }
            })(),
            "POWER" => (|| Ok(V::from(power(num(0)?, num(1)?))))(),
            "ROUND" => (|| Ok(n(fmt::round(num(0)?, int(1)? as i32))))(),
            "ROUNDUP" | "ROUNDDOWN" | "TRUNC" => (|| {
                let (x, d) = (num(0)?, if name == "TRUNC" { or(1, 0.)?.trunc() } else { int(1)? });
                let p = 10f64.powi(d.abs().min(300.) as i32);
                let y = fmt::snap(if d < 0. { x / p } else { x * p });
                let y = if name == "ROUNDUP" { y.signum() * y.abs().ceil() } else { y.trunc() };
                Ok(n(fmt::snap(if d < 0. { y * p } else { y / p })))
            })(),
            "MROUND" => (|| {
                let (x, m) = (num(0)?, num(1)?);
                if x * m < 0. { Err(E::Num) } else { Ok(n(if m == 0. { 0. } else { multiple(x, m, f64::round) })) }
            })(),
            "CEILING" | "FLOOR" => (|| {
                let (x, m) = (num(0)?, num(1)?);
                let up = name == "CEILING";
                match () {
                    _ if x == 0. || m == 0. && up => Ok(n(0.)),
                    _ if m == 0. => Err(E::Div),
                    _ if x > 0. && m < 0. => Err(E::Num),
                    _ => Ok(n(multiple(x, m, if up { f64::ceil } else { f64::floor }))),
                }
            })(),
            "CEILING.MATH" | "FLOOR.MATH" => (|| {
                let (x, m, mode) = (num(0)?, or(1, 1.)?.abs(), or(2, 0.)?);
                if m == 0. {
                    return Ok(n(0.));
                }
                let up = (name == "CEILING.MATH") != (x < 0. && mode != 0.);
                Ok(n(multiple(x, m, if up { f64::ceil } else { f64::floor })))
            })(),
            "ISEVEN" => int(0).map(|x| V::Bool(x % 2. == 0.)),
            "ISODD" => int(0).map(|x| V::Bool(x % 2. != 0.)),
            "NOT" => first.map_or(Err(E::Value), V::truth).map(|b| V::Bool(!b)),
            "ISBLANK" => whole(matches!(first, Some(V::Blank))),
            "ISERROR" => whole(matches!(first, Some(V::Err(_)))),
            "ISERR" => whole(matches!(first, Some(V::Err(e)) if *e != E::Na)),
            "ISNA" => whole(matches!(first, Some(V::Err(E::Na)))),
            "ISNUMBER" => whole(matches!(first, Some(V::Num(_)))),
            "ISTEXT" => whole(matches!(first, Some(V::Str(_)))),
            "ISNONTEXT" => whole(!matches!(first, Some(V::Str(_)))),
            "ISLOGICAL" => whole(matches!(first, Some(V::Bool(_)))),
            "TYPE" => Ok(n(match first {
                Some(V::Str(_)) => 2.,
                Some(V::Bool(_)) => 4.,
                Some(V::Err(_)) | None => 16.,
                _ => 1.,
            })),
            "ERROR.TYPE" => match first {
                Some(V::Err(E::Spill)) => Ok(n(9.)),
                Some(V::Err(E::Calc)) => Ok(n(14.)),
                Some(V::Err(e)) => Ok(n(*e as u8 as f64 + 1.)),
                _ => Err(E::Na),
            },
            "N" => match first {
                Some(V::Err(e)) => Err(*e),
                Some(V::Str(_)) => Ok(n(0.)),
                Some(v) => v.num().map(n),
                None => Err(E::Value),
            },
            "T" => match first {
                Some(V::Err(e)) => Err(*e),
                Some(V::Str(t)) => Ok(V::Str(t.clone())),
                _ => Ok(s("")),
            },
            "LEN" => text(0).map(|t| n(t.encode_utf16().count() as f64)),
            "UPPER" => text(0).map(|t| s(t.to_uppercase())),
            "LOWER" => text(0).map(|t| s(t.to_lowercase())),
            "PROPER" => text(0).map(|t| {
                let mut start = true;
                s(t.chars().flat_map(|c| {
                    let up = std::mem::replace(&mut start, !c.is_alphabetic());
                    if up { c.to_uppercase().collect::<Vec<_>>() } else { c.to_lowercase().collect() }
                }).collect::<String>())
            }),
            "TRIM" => text(0).map(|t| s(t.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "))),
            "CLEAN" => text(0).map(|t| s(t.chars().filter(|c| *c >= ' ').collect::<String>())),
            "EXACT" => (|| Ok(V::Bool(text(0)? == text(1)?)))(),
            "LEFT" | "RIGHT" => (|| {
                let (t, k) = (text(0)?, or(1, 1.)?);
                if k < 0. {
                    return Err(E::Value);
                }
                let c: Vec<char> = t.chars().collect();
                let k = (k as usize).min(c.len());
                Ok(s((if name == "LEFT" { &c[..k] } else { &c[c.len() - k..] }).iter().collect::<String>()))
            })(),
            "MID" => (|| {
                let (t, from, k) = (text(0)?, int(1)?, int(2)?);
                if from < 1. || k < 0. {
                    return Err(E::Value);
                }
                Ok(s(t.chars().skip(from as usize - 1).take(k as usize).collect::<String>()))
            })(),
            "REPT" => (|| {
                let (t, k) = (text(0)?, int(1)?);
                if k < 0. || t.len() as f64 * k > 32767. { Err(E::Value) } else { Ok(s(t.repeat(k as usize))) }
            })(),
            "FIND" | "SEARCH" => (|| {
                let (f, t, from) = (text(0)?, text(1)?, or(2, 1.)?.trunc());
                let (f, t) = if name == "FIND" { (f.chars().collect(), t.chars().collect()) } else { (low(&f), low(&t)) };
                if from < 1. || from > t.len() as f64 + 1. {
                    return Err(E::Value);
                }
                let open = name == "SEARCH" && f.iter().any(|c| "*?~".contains(*c));
                let mut p = f.clone();
                p.push('*');
                let hit = (from as usize - 1..=t.len())
                    .find(|i| if open { wild(&p, &t[*i..]) } else { t[*i..].starts_with(&f) });
                hit.map(|i| n(i as f64 + 1.)).ok_or(E::Value)
            })(),
            "SUBSTITUTE" => (|| {
                let (t, old, new) = (text(0)?, text(1)?, text(2)?);
                if old.is_empty() {
                    return Ok(V::Str(t));
                }
                let Some(k) = a.get(3) else { return Ok(s(t.replace(&*old, &new))) };
                let k = k.num()?.trunc();
                if k < 1. {
                    return Err(E::Value);
                }
                Ok(match t.match_indices(&*old).nth(k as usize - 1) {
                    Some((i, _)) => s(format!("{}{new}{}", &t[..i], &t[i + old.len()..])),
                    None => V::Str(t),
                })
            })(),
            "REPLACE" => (|| {
                let (t, from, k, new) = (text(0)?, int(1)?, int(2)?, text(3)?);
                if from < 1. || k < 0. {
                    return Err(E::Value);
                }
                let c: Vec<char> = t.chars().collect();
                let i = (from as usize - 1).min(c.len());
                let j = i.saturating_add(k as usize).min(c.len());
                Ok(s(format!("{}{new}{}", c[..i].iter().collect::<String>(), c[j..].iter().collect::<String>())))
            })(),
            "TEXT" => (|| {
                let f = text(1)?;
                let v = match first.unwrap_or(&V::Blank) {
                    V::Blank => V::Num(0.),
                    V::Str(t) => fmt::number(t).map_or(V::Str(t.clone()), |x| V::Num(x.0)),
                    v => v.clone(),
                };
                if let V::Err(e) = v {
                    return Err(e);
                }
                fmt::show(&f, &v).map(s).ok_or(E::Value)
            })(),
            "VALUE" => match first {
                Some(V::Bool(_)) | None => Err(E::Value),
                Some(v) => v.num().map(n),
            },
            "NUMBERVALUE" => (|| {
                let mark = |i: usize, d: char| a.get(i).map_or(Ok(d), |v| v.text().map(|t| t.chars().next().unwrap_or(d)));
                let (dot, group) = (mark(1, '.')?, mark(2, ',')?);
                let t: String = text(0)?.chars().filter(|c| *c != ' ' && *c != group).collect();
                let t = t.replace(dot, ".");
                if t.is_empty() { Ok(n(0.)) } else { fmt::number(&t).map(|x| n(x.0)).ok_or(E::Value) }
            })(),
            "FIXED" => (|| {
                let (x, d) = (num(0)?, or(1, 2.)?.trunc().clamp(-30., 30.));
                let plain = a.get(2).map_or(Ok(false), V::truth)?;
                let zeros = "0".repeat(d.max(0.) as usize);
                let code = format!("{}{}{zeros}", if plain { "0" } else { "#,##0" }, if d > 0. { "." } else { "" });
                fmt::show(&code, &n(fmt::round(x, d as i32))).map(s).ok_or(E::Value)
            })(),
            "CHAR" | "UNICHAR" => int(0).and_then(|x| {
                let top = if name == "CHAR" { 255. } else { 1114111. };
                // The upper half of Windows' own character set.
                const HIGH: &str = "\u{20ac}\u{81}\u{201a}\u{192}\u{201e}\u{2026}\u{2020}\u{2021}\u{2c6}\u{2030}\u{160}\u{2039}\u{152}\u{8d}\u{17d}\u{8f}\u{90}\u{2018}\u{2019}\u{201c}\u{201d}\u{2022}\u{2013}\u{2014}\u{2dc}\u{2122}\u{161}\u{203a}\u{153}\u{9d}\u{17e}\u{178}";
                if !(1. ..=top).contains(&x) {
                    return Err(E::Value);
                }
                let c = if name == "CHAR" && (128. ..160.).contains(&x) {
                    HIGH.chars().nth(x as usize - 128)
                } else {
                    char::from_u32(x as u32)
                };
                c.map(|c| s(c.to_string())).ok_or(E::Value)
            }),
            "CODE" | "UNICODE" => text(0).and_then(|t| t.chars().next().map(|c| n(c as u32 as f64)).ok_or(E::Value)),
            "DATE" => (|| {
                let (y, m, d) = (int(0)?, int(1)?, int(2)?);
                let y = if (0. ..1900.).contains(&y) { y + 1900. } else { y };
                if !(0. ..10000.).contains(&y) || m.abs() > 1e5 || d.abs() > 4e6 {
                    return Err(E::Num);
                }
                let r = serial(y as i64, m as i64, d as i64);
                if (0. ..2958466.).contains(&r) { Ok(n(r)) } else { Err(E::Num) }
            })(),
            "TIME" => (|| {
                let t = int(0)? * 3600. + int(1)? * 60. + int(2)?;
                if t < 0. { Err(E::Num) } else { Ok(n(t % 86400. / 86400.)) }
            })(),
            "YEAR" => date(0).map(|d| n(ymd(d).0 as f64)),
            "MONTH" => date(0).map(|d| n(ymd(d).1 as f64)),
            "DAY" => date(0).map(|d| n(ymd(d).2 as f64)),
            "HOUR" => date(0).map(|d| n(hms(d).0 as f64)),
            "MINUTE" => date(0).map(|d| n(hms(d).1 as f64)),
            "SECOND" => date(0).map(|d| n(hms(d).2 as f64)),
            "DAYS" => (|| Ok(n(date(0)?.floor() - date(1)?.floor())))(),
            "EDATE" => (|| Ok(n(months_on(date(0)?.floor(), num(1)?, false)?)))(),
            "EOMONTH" => (|| Ok(n(months_on(date(0)?.floor(), num(1)?, true)?)))(),
            "DATEVALUE" => text(0).and_then(|t| match fmt::number(&t) {
                Some((x, Some(f))) if f.contains('y') => Ok(n(x.floor())),
                _ => Err(E::Value),
            }),
            "TIMEVALUE" => text(0).and_then(|t| match fmt::number(&t) {
                Some((x, Some(f))) if fmt::is_date(f) => Ok(n(x - x.floor())),
                _ => Err(E::Value),
            }),
            "WEEKDAY" => (|| {
                let (d, k) = (weekday(date(0)?), or(1, 1.)? as i64);
                Ok(n(match k {
                    1 => (d + 1) % 7 + 1,
                    2 => d + 1,
                    3 => d,
                    11..=17 => (d - (k - 11)).rem_euclid(7) + 1,
                    _ => return Err(E::Num),
                } as f64))
            })(),
            "WEEKNUM" => (|| {
                let (d, k) = (date(0)?.floor(), or(1, 1.)? as i64);
                let first = match k {
                    1 | 17 => 6,
                    2 | 11 => 0,
                    12..=16 => k - 11,
                    21 => return Ok(n(iso_week(d))),
                    _ => return Err(E::Num),
                };
                let jan = serial(ymd(d).0, 1, 1);
                let lead = (weekday(jan) - first).rem_euclid(7) as f64;
                Ok(n(((d - jan + lead) / 7.).floor() + 1.))
            })(),
            "ISOWEEKNUM" => date(0).map(|d| n(iso_week(d))),
            "DATEDIF" => (|| {
                let (a, b, u) = (date(0)?.floor(), date(1)?.floor(), text(2)?.to_uppercase());
                if a > b {
                    return Err(E::Num);
                }
                let ((y0, m0, d0), (y1, m1, d1)) = (ymd(a), ymd(b));
                let months = (y1 - y0) * 12 + m1 - m0 - i64::from(d1 < d0);
                Ok(n(match u.as_str() {
                    "D" => b - a,
                    "M" => months as f64,
                    "Y" => (months / 12) as f64,
                    "YM" => (months % 12) as f64,
                    "YD" => b - serial(y0 + months / 12, m0, d0),
                    "MD" => b - if d1 >= d0 { serial(y1, m1, d0) } else { serial(y1, m1 - 1, d0) },
                    _ => return Err(E::Num),
                }))
            })(),
            "NORM.DIST" | "NORMDIST" => (|| {
                let (x, m, d) = (num(0)?, num(1)?, num(2)?);
                if d <= 0. {
                    return Err(E::Num);
                }
                let z = (x - m) / d;
                Ok(n(if a.get(3).map_or(Err(E::Value), V::truth)? { normal(z) } else { bell(z) / d }))
            })(),
            "NORM.S.DIST" => (|| {
                let z = num(0)?;
                Ok(n(if a.get(1).map_or(Err(E::Value), V::truth)? { normal(z) } else { bell(z) }))
            })(),
            "NORMSDIST" => math(normal),
            "NORM.S.INV" | "NORMSINV" => num(0).and_then(normal_back).map(n),
            "NORM.INV" | "NORMINV" => (|| {
                let (p, m, d) = (num(0)?, num(1)?, num(2)?);
                if d <= 0. { Err(E::Num) } else { Ok(n(normal_back(p)? * d + m)) }
            })(),
            "STANDARDIZE" => (|| {
                let (x, m, d) = (num(0)?, num(1)?, num(2)?);
                if d <= 0. { Err(E::Num) } else { Ok(n((x - m) / d)) }
            })(),
            "PMT" => (|| Ok(n(payment(num(0)?, num(1)?, num(2)?, or(3, 0.)?, or(4, 0.)?)?)))(),
            "FV" => (|| Ok(n(future(num(0)?, num(1)?, num(2)?, or(3, 0.)?, or(4, 0.)?))))(),
            "PV" => (|| {
                let (r, k, p, f, due) = (num(0)?, num(1)?, num(2)?, or(3, 0.)?, or(4, 0.)?);
                if r == 0. {
                    return Ok(n(-(f + p * k)));
                }
                let g = (1. + r).powf(k);
                Ok(n(-(f + p * (1. + r * due) * (g - 1.) / r) / g))
            })(),
            "NPER" => (|| {
                let (r, p, pv, f, due) = (num(0)?, num(1)?, num(2)?, or(3, 0.)?, or(4, 0.)?);
                if r == 0. {
                    return if p == 0. { Err(E::Num) } else { Ok(n(-(pv + f) / p)) };
                }
                let q = p * (1. + r * due) / r;
                Ok(n(((q - f) / (q + pv)).ln() / (1. + r).ln()))
            })(),
            "RATE" => (|| {
                let (k, p, pv, f, due, g) = (num(0)?, num(1)?, num(2)?, or(3, 0.)?, or(4, 0.)?, or(5, 0.1)?);
                Ok(n(solve(g, |r| {
                    if r.abs() < 1e-11 { pv + p * k + f } else { -future(r, k, p, pv, due) + f }
                })?))
            })(),
            "IPMT" | "PPMT" => (|| {
                let (r, at, k, pv, f, due) = (num(0)?, num(1)?, num(2)?, num(3)?, or(4, 0.)?, or(5, 0.)?);
                if at < 1. || at > k {
                    return Err(E::Num);
                }
                let pay = payment(r, k, pv, f, due)?;
                let mut i = future(r, at - 1., pay, pv, due) * r;
                if due != 0. {
                    i = if at == 1. { 0. } else { i / (1. + r) };
                }
                Ok(n(if name == "IPMT" { i } else { pay - i }))
            })(),
            "SLN" => (|| {
                let life = num(2)?;
                if life == 0. { Err(E::Div) } else { Ok(n((num(0)? - num(1)?) / life)) }
            })(),
            "EFFECT" | "NOMINAL" => (|| {
                let (r, k) = (num(0)?, int(1)?);
                if r <= 0. || k < 1. {
                    return Err(E::Num);
                }
                Ok(n(if name == "EFFECT" { (1. + r / k).powf(k) - 1. } else { k * ((1. + r).powf(1. / k) - 1.) }))
            })(),
            "RANDBETWEEN" => (|| {
                let (a, b) = (num(0)?.ceil(), num(1)?.floor());
                if a > b { Err(E::Num) } else { Ok(n(a + (random() * (b - a + 1.)).floor())) }
            })(),
            "ADDRESS" => (|| {
                let (r, c, k) = (int(0)?, int(1)?, or(2, 1.)?.trunc());
                if !(1. ..=ROWS as f64).contains(&r) || !(1. ..=COLS as f64).contains(&c) || !(1. ..=4.).contains(&k) {
                    return Err(E::Value);
                }
                let (x, y) = (if k == 1. || k == 3. { "$" } else { "" }, if k <= 2. { "$" } else { "" });
                let mut t = format!("{x}{}{y}{r}", letters(c as u32));
                if !a.get(3).map_or(Ok(true), |v| if *v == V::Blank { Ok(true) } else { v.truth() })? {
                    let part = |abs: bool, v: f64| if abs { format!("{v}") } else { format!("[{v}]") };
                    t = format!("R{}C{}", part(k <= 2., r), part(k == 1. || k == 3., c));
                }
                if let Some(v) = a.get(4) {
                    let v = v.text()?;
                    let quote = !v.chars().all(|c| c.is_alphanumeric() || c == '_');
                    t = if quote { format!("'{v}'!{t}") } else { format!("{v}!{t}") };
                }
                Ok(s(t))
            })(),
            _ => return None,
        })
    })()?;
    // An error given in is the answer, except for the functions that ask about it.
    if !matches!(
        name,
        "ISBLANK"
            | "ISERROR"
            | "ISERR"
            | "ISNA"
            | "ISNUMBER"
            | "ISTEXT"
            | "ISNONTEXT"
            | "ISLOGICAL"
            | "TYPE"
            | "ERROR.TYPE"
    ) && let Some(V::Err(e)) = a.iter().find(|v| matches!(v, V::Err(_)))
    {
        return Some(Err(*e));
    }
    Some(r)
}

pub fn random() -> f64 {
    use std::cell::Cell;
    thread_local!(static SEED: Cell<u64> = const { Cell::new(0) });
    SEED.with(|c| {
        let mut x = c.get();
        if x == 0 {
            x = (now() * 1e10) as u64 | 1;
        }
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        c.set(x);
        (x >> 11) as f64 / (1u64 << 53) as f64
    })
}

impl Book {
    /// Numbers of the arguments. In ranges text and logicals are passed over; written directly they count.
    /// Ranges without the rows a filter hides, for SUBTOTAL.
    fn unhidden(&self, a: &[Val]) -> Vec<Val> {
        let mut out = vec![];
        for v in a {
            let Val::Ref(r) = v else {
                out.push(v.clone());
                continue;
            };
            let mut from = r.r0;
            let gone = self.gone(r.s).iter().copied().filter(|g| (r.r0..=r.r1).contains(g));
            for g in gone.chain([r.r1 + 1]) {
                if g > from {
                    out.push(Val::Ref(Rng { r0: from, r1: g - 1, ..*r }));
                }
                from = g + 1;
            }
        }
        out
    }
    pub fn nums(&mut self, a: &[Val]) -> R<Vec<f64>> {
        let mut out = vec![];
        for v in a {
            match v {
                Val::One(v) => out.push(v.num()?),
                v => {
                    for v in self.grid(v.clone()).v {
                        match v {
                            V::Num(x) => out.push(x),
                            V::Err(e) => return Err(e),
                            _ => {}
                        }
                    }
                }
            }
        }
        Ok(out)
    }
    pub fn first(&mut self, a: &[Val], i: usize, at: Addr) -> V {
        a.get(i).map_or(V::Err(E::Value), |v| self.one(v.clone(), at))
    }
    pub fn number(&mut self, a: &[Val], i: usize, or: Option<f64>, at: Addr) -> R<f64> {
        match (a.get(i), or) {
            (None, Some(d)) => Ok(d),
            _ => self.first(a, i, at).num(),
        }
    }
    /// Pairs of numbers from two equally long lists.
    pub fn two(&mut self, a: &[Val], i: usize) -> R<(Vec<f64>, Vec<f64>)> {
        let (Some(x), Some(y)) = (a.get(i), a.get(i + 1)) else { return Err(E::Value) };
        let (x, y) = (self.grid(x.clone()).v, self.grid(y.clone()).v);
        if x.len() != y.len() {
            return Err(E::Na);
        }
        let mut out = (vec![], vec![]);
        for p in x.iter().zip(&y) {
            match p {
                (V::Num(x), V::Num(y)) => {
                    out.0.push(*x);
                    out.1.push(*y);
                }
                (V::Err(e), _) | (_, V::Err(e)) => return Err(*e),
                _ => {}
            }
        }
        if out.0.is_empty() { Err(E::Div) } else { Ok(out) }
    }
    /// Places that fit every rule in `a[from..]`, given as range, rule, range, rule.
    fn fit(&mut self, a: &[Val], at: Addr) -> R<Vec<bool>> {
        let mut ok: Option<Vec<bool>> = None;
        if a.is_empty() || a.len() % 2 != 0 {
            return Err(E::Value);
        }
        for p in a.as_chunks::<2>().0 {
            let test = rule(&self.one(p[1].clone(), at));
            let g = self.grid(p[0].clone());
            let hit: Vec<bool> = g.v.iter().map(test).collect();
            ok = Some(match ok {
                None => hit,
                Some(o) if o.len() == hit.len() => o.iter().zip(hit).map(|(a, b)| *a && b).collect(),
                _ => return Err(E::Value),
            });
        }
        ok.ok_or(E::Value)
    }
    /// The cells to add up: `take`, but in the shape of `like`.
    fn shaped(&mut self, take: &Val, like: &Val) -> Vec<V> {
        let v = match (take, like) {
            (Val::Ref(t), Val::Ref(l)) => {
                let l = self.used(*l);
                Val::Ref(Rng { c1: t.c0 + l.c1 - l.c0, r1: t.r0 + l.r1 - l.r0, ..*t })
            }
            (t, _) => t.clone(),
        };
        self.grid(v).v
    }
    fn chosen(&mut self, v: Vec<V>, ok: &[bool]) -> R<Vec<f64>> {
        let mut out = vec![];
        for (v, ok) in v.iter().zip(ok) {
            match v {
                V::Num(x) if *ok => out.push(*x),
                V::Err(e) if *ok => return Err(*e),
                _ => {}
            }
        }
        Ok(out)
    }
    /// Place of `want` in a row or column. `kind`: 0 equal, 1 equal or next smaller, -1 equal or next larger.
    /// `sorted` uses Excel's quick search, which trusts that the list is in order.
    fn place(&mut self, want: &V, list: &Val, kind: i32, sorted: bool, open: bool) -> R<usize> {
        if let V::Err(e) = want {
            return Err(*e);
        }
        let want = if *want == V::Blank { V::Num(0.) } else { want.clone() };
        let pattern = matches!(&want, V::Str(t) if open && t.contains(['*', '?', '~']));
        if kind == 0
            && !pattern
            && let Val::Ref(r) = list
            && r.w() == 1
        {
            let r = self.used(*r);
            return self.index(r, &want).map(|y| (y - r.r0) as usize).ok_or(E::Na);
        }
        let g = self.grid(list.clone());
        if g.w != 1 && g.h != 1 {
            return Err(E::Na);
        }
        if kind == 0 {
            return g.v.iter().position(|v| if open { like(&want, v) } else { alike(&want, v) }).ok_or(E::Na);
        }
        let same = |v: &V| std::mem::discriminant(v) == std::mem::discriminant(&want);
        if sorted {
            // Last one not beyond the wanted value; a falling list for -1.
            let (mut lo, mut hi, mut best) = (0isize, g.v.len() as isize - 1, None);
            while lo <= hi {
                let mid = (lo + hi) / 2;
                // Other kinds of values are stepped over.
                let Some(k) = (mid..=hi).find(|k| same(&g.v[*k as usize])) else {
                    hi = mid - 1;
                    continue;
                };
                let o = g.v[k as usize].order(&want);
                let o = if kind < 0 { o.reverse() } else { o };
                if o == Ordering::Greater {
                    hi = mid - 1;
                } else {
                    (best, lo) = (Some(k as usize), k + 1);
                }
            }
            return best.ok_or(E::Na);
        }
        let mut best: Option<usize> = None;
        for (i, v) in g.v.iter().enumerate().filter(|x| same(x.1)) {
            let o = v.order(&want);
            if o == Ordering::Equal {
                return Ok(i);
            }
            let side = if kind > 0 { Ordering::Less } else { Ordering::Greater };
            if o == side && best.is_none_or(|b| v.order(&g.v[b]) == side.reverse()) {
                best = Some(i);
            }
        }
        best.ok_or(E::Na)
    }

    pub fn call(&mut self, name: &str, args: &[Expr], at: Addr) -> Val {
        if crate::track::is_loose(name)
            && let Some(a) = self.reads.reader
        {
            self.reads.loose.insert(a);
        }
        if let Some((_, f)) = self.scope.iter().rev().find(|s| s.0 == name) {
            let f = f.clone();
            let a = args.iter().map(|e| self.eval(e, at)).collect();
            return self.apply_fun(&f, a, at);
        }
        if name == "TYPE" && args.first().is_some_and(|e| self.eval(e, at).many()) {
            return V::Num(64.).into();
        }
        if name == "SINGLE" {
            let v = args.first().map(|e| self.eval(e, at)).unwrap_or(V::Err(E::Value).into());
            return self.one(v, at).into();
        }
        match self.lazy(name, args, at).or_else(|| self.lazy_more(name, args, at)) {
            Some(Ok(v)) => return v,
            Some(Err(e)) => return V::Err(e).into(),
            None => {}
        }
        let mut a: Vec<Val> = Vec::with_capacity(args.len());
        for e in args {
            // The same cells on several sheets count as several ranges.
            match e {
                Expr::Span(l) => a.extend(l.iter().map(|e| self.eval(e, at))),
                e => a.push(self.eval(e, at)),
            }
        }
        if !known(name) {
            // A defined name can hold a LAMBDA.
            return match self.meaning(name, at) {
                Some(f) => self.apply_fun(&f, a, at),
                None => V::Err(E::Name).into(),
            };
        }
        if let Some(v) = self.lift(name, &a, at) {
            return v;
        }
        let more = |b: &mut Self| {
            b.many(name, args, &a, at)
                .or_else(|| b.many_more(name, args, &a, at))
                .or_else(|| b.many_stats(name, args, &a, at))
                .or_else(|| b.many_money(name, args, &a, at))
                .or_else(|| b.many_tech(name, args, &a, at))
        };
        if let Some(r) = more(self) {
            return r.unwrap_or_else(|e| V::Err(e).into());
        }
        // Functions of single values, one by one for a range.
        if !a.iter().any(Val::many) {
            let v: Vec<V> = a.into_iter().map(|v| self.one(v, at)).collect();
            return one_by_one(name, &v).map_or(V::Err(E::Name), |r| r.unwrap_or_else(V::Err)).into();
        }
        let g: Vec<Grid> = a.into_iter().map(|v| self.grid(v)).collect();
        let (w, h) = g.iter().fold((1, 1), |m, g| (m.0.max(g.w), m.1.max(g.h)));
        let mut out = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let v: Vec<V> = g.iter().map(|g| g.at(x, y)).collect();
                match one_by_one(name, &v) {
                    None => return V::Err(E::Name).into(),
                    Some(r) => out.push(r.unwrap_or_else(V::Err)),
                }
            }
        }
        Val::Many(Grid { w, h, v: out })
    }

    /// Functions that do not look at all their arguments.
    fn lazy(&mut self, name: &str, args: &[Expr], at: Addr) -> Option<R<Val>> {
        let arg = |i: usize| args.get(i);
        Some(match name {
            "IF" => (|| {
                let t = self.eval(arg(0).ok_or(E::Value)?, at);
                let pick = |b: &mut Self, yes: bool| match arg(if yes { 1 } else { 2 }) {
                    Some(Expr::Missing) => V::Num(0.).into(),
                    Some(e) => b.eval(e, at),
                    None => V::Bool(yes).into(),
                };
                if !t.many() {
                    let yes = self.one(t, at).truth()?;
                    return Ok(pick(self, yes));
                }
                let (y, o) = (pick(self, true), pick(self, false));
                let (t, y, o) = (self.grid(t), self.grid(y), self.grid(o));
                let (w, h) = (t.w.max(y.w).max(o.w), t.h.max(y.h).max(o.h));
                let v = (0..w * h).map(|i| match t.at(i % w, i / w).truth() {
                    Ok(true) => y.at(i % w, i / w),
                    Ok(false) => o.at(i % w, i / w),
                    Err(e) => V::Err(e),
                });
                Ok(Val::Many(Grid { w, h, v: v.collect() }))
            })(),
            "IFERROR" | "IFNA" => (|| {
                let v = self.eval(arg(0).ok_or(E::Value)?, at);
                let bad = |v: &V| matches!(v, V::Err(e) if name == "IFERROR" || *e == E::Na);
                let blank = |v: V| if v == V::Blank { V::Num(0.) } else { v };
                if v.many() {
                    let mut g = self.grid(v);
                    let o = self.eval(arg(1).ok_or(E::Value)?, at);
                    let o = self.one(o, at);
                    g.v.iter_mut().filter(|v| bad(v)).for_each(|v| *v = o.clone());
                    return Ok(Val::Many(g));
                }
                let v = self.one(v, at);
                if !bad(&v) {
                    return Ok(blank(v).into());
                }
                let o = self.eval(arg(1).ok_or(E::Value)?, at);
                Ok(blank(self.one(o, at)).into())
            })(),
            "IFS" => (|| {
                for p in args.as_chunks::<2>().0 {
                    let t = self.eval(&p[0], at);
                    if self.one(t, at).truth()? {
                        return Ok(self.eval(&p[1], at));
                    }
                }
                Err(E::Na)
            })(),
            "SWITCH" => (|| {
                let v = self.eval(arg(0).ok_or(E::Value)?, at);
                let v = self.one(v, at);
                if let V::Err(e) = v {
                    return Err(e);
                }
                for p in args[1..].chunks(2) {
                    let [m, r] = p else { return Ok(self.eval(&p[0], at)) };
                    let m = self.eval(m, at);
                    if alike(&self.one(m, at), &v) {
                        return Ok(self.eval(r, at));
                    }
                }
                Err(E::Na)
            })(),
            "CHOOSE" => (|| {
                let i = self.eval(arg(0).ok_or(E::Value)?, at);
                let i = self.one(i, at).num()?.trunc();
                if i < 1. || i >= args.len() as f64 {
                    return Err(E::Value);
                }
                Ok(self.eval(&args[i as usize], at))
            })(),
            _ => return None,
        })
    }

    /// Functions that take whole ranges.
    pub fn many(&mut self, name: &str, args: &[Expr], a: &[Val], at: Addr) -> Option<R<Val>> {
        let one = |v: R<f64>| Ok(Val::One(V::from(v)));
        Some(match name {
            "SUM" => one(self.nums(a).map(|v| v.iter().sum())),
            "SUMSQ" => one(self.nums(a).map(|v| v.iter().map(|x| x * x).sum())),
            "PRODUCT" => one(self.nums(a).map(|v| if v.is_empty() { 0. } else { v.iter().product() })),
            "AVERAGE" => one(self.nums(a).and_then(|v| mean(&v))),
            "MAX" => one(self.nums(a).map(|v| v.into_iter().reduce(f64::max).unwrap_or(0.))),
            "MIN" => one(self.nums(a).map(|v| v.into_iter().reduce(f64::min).unwrap_or(0.))),
            "MEDIAN" => one(self.nums(a).and_then(|mut v| percentile(&mut v, 0.5))),
            "STDEV" | "STDEV.S" => one(self.nums(a).and_then(|v| variance(&v, true)).map(f64::sqrt)),
            "STDEVP" | "STDEV.P" => one(self.nums(a).and_then(|v| variance(&v, false)).map(f64::sqrt)),
            "VAR" | "VAR.S" => one(self.nums(a).and_then(|v| variance(&v, true))),
            "VARP" | "VAR.P" => one(self.nums(a).and_then(|v| variance(&v, false))),
            "DEVSQ" => one(self.nums(a).and_then(|v| spread(&v, 2)).map_err(|e| if e == E::Div { E::Num } else { e })),
            "AVEDEV" => one(self.nums(a).and_then(|v| {
                let m = mean(&v).map_err(|_| E::Num)?;
                mean(&v.iter().map(|x| (x - m).abs()).collect::<Vec<_>>())
            })),
            "GEOMEAN" | "HARMEAN" => one(self.nums(a).and_then(|v| {
                if v.is_empty() || v.iter().any(|x| *x <= 0.) {
                    return Err(E::Num);
                }
                let k = v.len() as f64;
                Ok(if name == "GEOMEAN" {
                    (v.iter().map(|x| x.ln()).sum::<f64>() / k).exp()
                } else {
                    k / v.iter().map(|x| 1. / x).sum::<f64>()
                })
            })),
            "SKEW" | "KURT" => one(self.nums(a).and_then(|v| {
                let k = v.len() as f64;
                let sd = variance(&v, true)?.sqrt();
                if sd == 0. || k < if name == "SKEW" { 3. } else { 4. } {
                    return Err(E::Div);
                }
                Ok(if name == "SKEW" {
                    k / ((k - 1.) * (k - 2.)) * spread(&v, 3)? / sd.powi(3)
                } else {
                    k * (k + 1.) / ((k - 1.) * (k - 2.) * (k - 3.)) * spread(&v, 4)? / sd.powi(4)
                        - 3. * (k - 1.) * (k - 1.) / ((k - 2.) * (k - 3.))
                })
            })),
            "MODE" | "MODE.SNGL" => one(self.nums(a).and_then(|v| {
                let count = |x: &f64| v.iter().filter(|y| *y == x).count();
                let most = v.iter().map(count).max().unwrap_or(0);
                if most < 2 { Err(E::Na) } else { v.iter().find(|x| count(x) == most).copied().ok_or(E::Na) }
            })),
            "GCD" | "LCM" => one(self.nums(a).and_then(|v| {
                if v.iter().any(|x| !(0. ..9.1e15).contains(x)) {
                    return Err(E::Num);
                }
                let gcd = |mut a: f64, mut b: f64| {
                    while b > 0. {
                        (a, b) = (b, a % b);
                    }
                    a
                };
                let v = v.into_iter().map(f64::trunc);
                Ok(if name == "GCD" {
                    v.fold(0., gcd)
                } else {
                    v.fold(1., |a, b| if a == 0. || b == 0. { 0. } else { a / gcd(a, b) * b })
                })
            })),
            "COUNT" => {
                let mut k = 0;
                for v in a {
                    k += match v {
                        Val::One(v) => usize::from(matches!(v, V::Num(_) | V::Bool(_) | V::Blank) || v.num().is_ok()),
                        v => self.grid(v.clone()).v.iter().filter(|v| matches!(v, V::Num(_))).count(),
                    };
                }
                one(Ok(k as f64))
            }
            "COUNTA" => {
                let mut k = 0;
                for v in a {
                    k += match v {
                        Val::One(_) => 1,
                        v => self.grid(v.clone()).v.iter().filter(|v| **v != V::Blank).count(),
                    };
                }
                one(Ok(k as f64))
            }
            "COUNTBLANK" => match a.first() {
                Some(v) => {
                    let all = if let Val::Ref(r) = v { r.w() * r.h() } else { self.grid(v.clone()).v.len() };
                    let g = self.grid(v.clone());
                    let full = g.v.iter().filter(|v| !matches!(v, V::Blank) && !matches!(v, V::Str(t) if t.is_empty()));
                    one(Ok(all as f64 - full.count() as f64))
                }
                None => Err(E::Value),
            },
            "AVERAGEA" | "MAXA" | "MINA" => (|| {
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
                one(match name {
                    "AVERAGEA" => mean(&out),
                    "MAXA" => Ok(out.into_iter().reduce(f64::max).unwrap_or(0.)),
                    _ => Ok(out.into_iter().reduce(f64::min).unwrap_or(0.)),
                })
            })(),
            "AND" | "OR" | "XOR" => (|| {
                let (mut yes, mut all) = (0, 0);
                for v in a {
                    match v {
                        Val::One(v) => {
                            yes += u32::from(v.truth()?);
                            all += 1;
                        }
                        v => {
                            for v in self.grid(v.clone()).v {
                                if !matches!(v, V::Blank | V::Str(_)) {
                                    yes += u32::from(v.truth()?);
                                    all += 1;
                                }
                            }
                        }
                    }
                }
                if all == 0 {
                    return Err(E::Value);
                }
                Ok(V::Bool(match name {
                    "AND" => yes == all,
                    "OR" => yes > 0,
                    _ => yes % 2 == 1,
                })
                .into())
            })(),
            "SUMPRODUCT" => (|| {
                let g: Vec<Grid> = a.iter().map(|v| self.grid(v.clone())).collect();
                let f = g.first().ok_or(E::Value)?;
                if g.iter().any(|x| (x.w, x.h) != (f.w, f.h)) {
                    return Err(E::Value);
                }
                let mut sum = 0.;
                for i in 0..f.v.len() {
                    let mut p = 1.;
                    for x in &g {
                        p *= match &x.v[i] {
                            V::Num(x) => *x,
                            V::Err(e) => return Err(*e),
                            _ => 0.,
                        };
                    }
                    sum += p;
                }
                one(Ok(sum))
            })(),
            "LARGE" | "SMALL" => (|| {
                let mut v = self.nums(a.get(..1).ok_or(E::Value)?)?;
                let k = self.number(a, 1, None, at)?;
                one(kth(&mut v, k, name == "LARGE"))
            })(),
            "PERCENTILE" | "PERCENTILE.INC" | "QUARTILE" | "QUARTILE.INC" => (|| {
                let mut v = self.nums(a.get(..1).ok_or(E::Value)?)?;
                let k = self.number(a, 1, None, at)?;
                one(percentile(&mut v, if name.starts_with('Q') { k.trunc() / 4. } else { k }))
            })(),
            "RANK" | "RANK.EQ" | "RANK.AVG" => (|| {
                let x = self.number(a, 0, None, at)?;
                let v = self.nums(a.get(1..2).ok_or(E::Value)?)?;
                let up = self.number(a, 2, Some(0.), at)? != 0.;
                let same = v.iter().filter(|y| **y == x).count();
                if same == 0 {
                    return Err(E::Na);
                }
                let before = v.iter().filter(|y| if up { **y < x } else { **y > x }).count();
                let extra = if name == "RANK.AVG" { (same - 1) as f64 / 2. } else { 0. };
                one(Ok(before as f64 + 1. + extra))
            })(),
            "SUBTOTAL" => (|| {
                let k = self.number(a, 0, None, at)? as i64 % 100;
                if k == 3 {
                    let list = self.unhidden(a.get(1..).unwrap_or(&[]));
                    return self.many("COUNTA", args, &list, at).unwrap_or(Err(E::Value));
                }
                let list = self.unhidden(a.get(1..).unwrap_or(&[]));
                let mut v = self.nums(&list)?;
                one(total(k, &mut v))
            })(),
            "AGGREGATE" => (|| {
                let (f, o) = (self.number(a, 0, None, at)? as i64, self.number(a, 1, None, at)? as i64);
                let list = a.get(2..3).ok_or(E::Value)?;
                let list = if o % 2 == 1 { self.unhidden(list) } else { list.to_vec() };
                let mut v = vec![];
                for x in list.into_iter().flat_map(|l| self.grid(l).v).collect::<Vec<_>>() {
                    match x {
                        V::Num(x) => v.push(x),
                        V::Err(e) if ![2, 3, 6, 7].contains(&o) => return Err(e),
                        _ => {}
                    }
                }
                let k = if f >= 14 { self.number(a, 3, None, at)? } else { 0. };
                one(match f {
                    14 => kth(&mut v, k, true),
                    15 => kth(&mut v, k, false),
                    16 => percentile(&mut v, k),
                    17 => percentile(&mut v, k.trunc() / 4.),
                    3 => Ok(v.len() as f64),
                    f => total(f, &mut v),
                })
            })(),
            "COUNTIF" | "COUNTIFS" => (|| {
                let blank = match (a.first(), name) {
                    // Empty cells below the content of a whole column.
                    (Some(Val::Ref(r)), "COUNTIF") => {
                        r.w() * r.h() - {
                            let u = self.used(*r);
                            u.w() * u.h()
                        }
                    }
                    _ => 0,
                };
                let ok = self.fit(a, at)?;
                let extra = if blank > 0 && rule(&self.first(a, 1, at))(&V::Blank) { blank } else { 0 };
                one(Ok((ok.iter().filter(|x| **x).count() + extra) as f64))
            })(),
            "SUMIF" | "AVERAGEIF" => (|| {
                let ok = self.fit(a.get(..2).ok_or(E::Value)?, at)?;
                let v = self.shaped(a.get(2).unwrap_or(&a[0]), &a[0]);
                let v = self.chosen(v, &ok)?;
                one(if name == "SUMIF" { Ok(v.iter().sum()) } else { mean(&v) })
            })(),
            "SUMIFS" | "AVERAGEIFS" | "MAXIFS" | "MINIFS" => (|| {
                let ok = self.fit(a.get(1..).unwrap_or(&[]), at)?;
                let g = self.grid(a[0].clone()).v;
                if g.len() != ok.len() {
                    return Err(E::Value);
                }
                let v = self.chosen(g, &ok)?;
                one(match name {
                    "SUMIFS" => Ok(v.iter().sum()),
                    "AVERAGEIFS" => mean(&v),
                    "MAXIFS" => Ok(v.into_iter().reduce(f64::max).unwrap_or(0.)),
                    _ => Ok(v.into_iter().reduce(f64::min).unwrap_or(0.)),
                })
            })(),
            "CORREL" | "SLOPE" | "INTERCEPT" | "RSQ" | "COVARIANCE.P" | "COVARIANCE.S" | "FORECAST"
            | "FORECAST.LINEAR" => (|| {
                let skip = usize::from(name.starts_with('F'));
                let x0 = if skip == 1 { self.number(a, 0, None, at)? } else { 0. };
                let (y, x) = self.two(a, skip)?;
                let (my, mx) = (mean(&y)?, mean(&x)?);
                let both: f64 = x.iter().zip(&y).map(|(x, y)| (x - mx) * (y - my)).sum();
                let (dx, dy) = (spread(&x, 2)?, spread(&y, 2)?);
                let k = x.len() as f64;
                let part = |a: f64, b: f64| if b == 0. { Err(E::Div) } else { Ok(a / b) };
                one(match name {
                    "CORREL" => part(both, (dx * dy).sqrt()),
                    "RSQ" => part(both * both, dx * dy),
                    "SLOPE" => part(both, dx),
                    "INTERCEPT" => part(both, dx).map(|s| my - s * mx),
                    "COVARIANCE.P" => part(both, k),
                    "COVARIANCE.S" => part(both, k - 1.),
                    _ => part(both, dx).map(|s| my + s * (x0 - mx)),
                })
            })(),
            "NPV" => (|| {
                let r = self.number(a, 0, None, at)?;
                let v = self.nums(a.get(1..).unwrap_or(&[]))?;
                one(Ok(v.iter().enumerate().map(|(i, x)| x / (1. + r).powi(i as i32 + 1)).sum()))
            })(),
            "IRR" => (|| {
                let v = self.nums(a.get(..1).ok_or(E::Value)?)?;
                let g = self.number(a, 1, Some(0.1), at)?;
                if !v.iter().any(|x| *x > 0.) || !v.iter().any(|x| *x < 0.) {
                    return Err(E::Num);
                }
                one(solve(g, |r| v.iter().enumerate().map(|(i, x)| x / (1. + r).powi(i as i32)).sum()))
            })(),
            "CONCAT" | "CONCATENATE" | "TEXTJOIN" => (|| {
                let join = name == "TEXTJOIN";
                let (mark, skip) = if join {
                    (self.first(a, 0, at).text()?, self.first(a, 1, at).truth()?)
                } else {
                    ("".into(), false)
                };
                let mut t = vec![];
                for v in a.get(if join { 2 } else { 0 }..).unwrap_or(&[]) {
                    let list =
                        if name == "CONCATENATE" { vec![self.one(v.clone(), at)] } else { self.grid(v.clone()).v };
                    for v in list {
                        let v = v.text()?;
                        if !(skip && v.is_empty()) {
                            t.push(v);
                        }
                    }
                }
                Ok(s(t.join(&*mark)).into())
            })(),
            "VLOOKUP" | "HLOOKUP" => (|| {
                let want = self.first(a, 0, at);
                let table = a.get(1).ok_or(E::Value)?;
                let k = self.number(a, 2, None, at)?.trunc();
                let near = match a.get(3) {
                    Some(v) => self.one(v.clone(), at).truth()?,
                    None => true,
                };
                let down = name == "VLOOKUP";
                if k < 1. {
                    return Err(E::Value);
                }
                let k = k as usize - 1;
                if let Val::Ref(r) = table {
                    if k >= if down { r.w() } else { r.h() } {
                        return Err(E::Ref);
                    }
                    let list = if down { Rng { c1: r.c0, ..*r } } else { Rng { r1: r.r0, ..*r } };
                    let i = self.place(&want, &Val::Ref(list), i32::from(near), true, true)? as u32;
                    let k = k as u32;
                    let (c, y) = if down { (r.c0 + k, r.r0 + i) } else { (r.c0 + i, r.r0 + k) };
                    return Ok(Val::Ref(Rng::new(r.s, (c, y), (c, y))));
                }
                let g = self.grid(table.clone());
                if k >= if down { g.w } else { g.h } {
                    return Err(E::Ref);
                }
                let len = if down { g.h } else { g.w };
                let list = (0..len).map(|i| if down { g.at(0, i) } else { g.at(i, 0) }).collect();
                let i = self.place(&want, &Val::Many(Grid { w: 1, h: len, v: list }), i32::from(near), true, true)?;
                Ok(if down { g.at(k, i) } else { g.at(i, k) }.into())
            })(),
            "MATCH" => (|| {
                let want = self.first(a, 0, at);
                let k = self.number(a, 2, Some(1.), at)?;
                let k = if k > 0. {
                    1
                } else if k < 0. {
                    -1
                } else {
                    0
                };
                let i = self.place(&want, a.get(1).ok_or(E::Value)?, k, true, true)?;
                one(Ok(i as f64 + 1.))
            })(),
            "XMATCH" | "XLOOKUP" => (|| {
                let find = name == "XLOOKUP";
                let skip = if find { 2 } else { 0 };
                let want = self.first(a, 0, at);
                let kind = self.number(a, 2 + skip, Some(0.), at)?;
                let last = self.number(a, 3 + skip, Some(1.), at)? < 0.;
                let list = a.get(1).ok_or(E::Value)?.clone();
                let (list, len) = if last {
                    let mut g = self.grid(list);
                    g.v.reverse();
                    let k = g.v.len();
                    (Val::Many(g), k)
                } else {
                    (list, 0)
                };
                let k = if kind == 2. { 0 } else { -(kind as i32).signum() };
                let i = self.place(&want, &list, k, false, kind == 2.).map(|i| if last { len - 1 - i } else { i });
                if !find {
                    return one(i.map(|i| i as f64 + 1.));
                }
                match (i, args.get(3)) {
                    (Err(E::Na), Some(e)) if !matches!(e, Expr::Missing) => return Ok(self.eval(e, at)),
                    (Err(e), _) => return Err(e),
                    _ => {}
                }
                let i = i?;
                let down = match &list {
                    Val::Ref(r) => r.w() == 1,
                    Val::Many(g) => g.w == 1,
                    _ => true,
                };
                let g = self.grid(a.get(2).ok_or(E::Value)?.clone());
                if i >= if down { g.h } else { g.w } {
                    return Err(E::Value);
                }
                Ok(Val::Many(if down {
                    Grid { w: g.w, h: 1, v: (0..g.w).map(|x| g.at(x, i)).collect() }
                } else {
                    Grid { w: 1, h: g.h, v: (0..g.h).map(|y| g.at(i, y)).collect() }
                }))
            })(),
            "LOOKUP" => (|| {
                let want = self.first(a, 0, at);
                let g = self.grid(a.get(1).ok_or(E::Value)?.clone());
                let across = g.w > g.h;
                let len = if across { g.w } else { g.h };
                let line =
                    |k: usize| (0..len).map(|i| if across { g.at(i, k) } else { g.at(k, i) }).collect::<Vec<_>>();
                let i = self.place(&want, &Val::Many(Grid { w: 1, h: len, v: line(0) }), 1, true, false)?;
                let v = match a.get(2) {
                    Some(r) => self.grid(r.clone()).v,
                    None => line(if across { g.h } else { g.w } - 1),
                };
                v.get(i).cloned().map(Val::One).ok_or(E::Na)
            })(),
            "INDEX" => (|| {
                let list = a.first().ok_or(E::Value)?;
                let (w, h) = match list {
                    Val::Ref(r) => (r.w(), r.h()),
                    v => {
                        let g = self.grid(v.clone());
                        (g.w, g.h)
                    }
                };
                let (mut y, mut x) =
                    (self.number(a, 1, Some(0.), at)?.trunc(), self.number(a, 2, Some(0.), at)?.trunc());
                if a.len() < 3 && h == 1 && w > 1 {
                    (x, y) = (y, 1.);
                }
                if x < 0. || y < 0. {
                    return Err(E::Value);
                }
                if x > w as f64 || y > h as f64 {
                    return Err(E::Ref);
                }
                let (x, y) = (x as usize, y as usize);
                // 0 means the whole row or column.
                let (x0, x1) = if x == 0 { (0, w - 1) } else { (x - 1, x - 1) };
                let (y0, y1) = if y == 0 { (0, h - 1) } else { (y - 1, y - 1) };
                Ok(match list {
                    Val::Ref(r) => Val::Ref(Rng {
                        s: r.s,
                        c0: r.c0 + x0 as u32,
                        r0: r.r0 + y0 as u32,
                        c1: r.c0 + x1 as u32,
                        r1: r.r0 + y1 as u32,
                    }),
                    v => {
                        let g = self.grid(v.clone());
                        let v =
                            (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y))).map(|(x, y)| g.at(x, y)).collect();
                        Val::Many(Grid { w: x1 - x0 + 1, h: y1 - y0 + 1, v })
                    }
                })
            })(),
            "ROW" | "COLUMN" => match a.first() {
                None => one(Ok(f64::from(if name == "ROW" { at.r } else { at.c }))),
                Some(Val::Ref(r)) => {
                    let r = self.used(*r);
                    let (from, k) = if name == "ROW" { (r.r0, r.h()) } else { (r.c0, r.w()) };
                    let v = (0..k).map(|i| V::Num((from as usize + i) as f64)).collect();
                    let (w, h) = if name == "ROW" { (1, k) } else { (k, 1) };
                    Ok(if k == 1 { V::Num(f64::from(from)).into() } else { Val::Many(Grid { w, h, v }) })
                }
                _ => Err(E::Value),
            },
            "ROWS" | "COLUMNS" => match a.first() {
                Some(Val::Ref(r)) => one(Ok(if name == "ROWS" { r.h() } else { r.w() } as f64)),
                Some(v) => {
                    let g = self.grid(v.clone());
                    one(Ok(if name == "ROWS" { g.h } else { g.w } as f64))
                }
                None => Err(E::Value),
            },
            "OFFSET" => (|| {
                let Some(Val::Ref(r)) = a.first().cloned() else { return Err(E::Value) };
                let (y, x) = (self.number(a, 1, None, at)?.trunc(), self.number(a, 2, None, at)?.trunc());
                let size = |b: &mut Self, i: usize, d: usize| match args.get(i) {
                    Some(Expr::Missing) | None => Ok(d as f64),
                    _ => b.number(a, i, None, at).map(f64::trunc),
                };
                let (h, w) = (size(self, 3, r.h())?, size(self, 4, r.w())?);
                let (c0, r0) = (f64::from(r.c0) + x, f64::from(r.r0) + y);
                let (c1, r1) = (c0 + w - w.signum(), r0 + h - h.signum());
                let fits = |v: f64, top: u32| (1. ..=f64::from(top)).contains(&v);
                if w == 0. || h == 0. || !fits(c0, COLS) || !fits(c1, COLS) || !fits(r0, ROWS) || !fits(r1, ROWS) {
                    return Err(E::Ref);
                }
                Ok(Val::Ref(Rng::new(r.s, (c0 as u32, r0 as u32), (c1 as u32, r1 as u32))))
            })(),
            "INDIRECT" => (|| {
                let t = self.first(a, 0, at).text()?;
                match parse(&t, self, at.s) {
                    Ok(Expr::Ref(r)) => Ok(Val::Ref(r)),
                    Ok(e @ Expr::Name(_)) => match self.eval(&e, at) {
                        v @ Val::Ref(_) => Ok(v),
                        _ => Err(E::Ref),
                    },
                    _ => Err(E::Ref),
                }
            })(),
            "FORMULATEXT" | "ISFORMULA" => match a.first() {
                Some(Val::Ref(r)) => {
                    let t = self.text(Addr { s: r.s, c: r.c0, r: r.r0 });
                    let f = t.starts_with('=');
                    match (name, f) {
                        ("ISFORMULA", f) => Ok(V::Bool(f).into()),
                        (_, true) => Ok(s(t).into()),
                        _ => Err(E::Na),
                    }
                }
                _ => Err(E::Value),
            },
            "ISREF" => Ok(V::Bool(matches!(a.first(), Some(Val::Ref(_)))).into()),
            "NETWORKDAYS" | "WORKDAY" => (|| {
                let (from, to) = (self.number(a, 0, None, at)?.floor(), self.number(a, 1, None, at)?);
                let off = self.nums(a.get(2..).unwrap_or(&[]))?;
                let work = |d: f64| weekday(d) < 5 && !off.iter().any(|h| h.floor() == d);
                if !(0. ..2958466.).contains(&from) {
                    return Err(E::Num);
                }
                if name == "NETWORKDAYS" {
                    if !(0. ..2958466.).contains(&to) {
                        return Err(E::Num);
                    }
                    let (a, b) = (from.min(to.floor()) as i64, from.max(to.floor()) as i64);
                    let k = (a..=b).filter(|d| work(*d as f64)).count() as f64;
                    return one(Ok(if to.floor() < from { -k } else { k }));
                }
                let (mut d, mut left) = (from, to.trunc().abs());
                while left > 0. {
                    d += to.signum();
                    if !(0. ..2958466.).contains(&d) {
                        return Err(E::Num);
                    }
                    left -= f64::from(u8::from(work(d)));
                }
                one(Ok(d))
            })(),
            "PI" => one(Ok(std::f64::consts::PI)),
            "TRUE" | "FALSE" => Ok(V::Bool(name == "TRUE").into()),
            "NA" | "RTD" => Err(E::Na),
            "NOW" => one(Ok(now())),
            "TODAY" => one(Ok(now().floor())),
            "RAND" => one(Ok(random())),
            _ => return None,
        })
    }
}

/// Reads a cell address or range typed by the user, such as DV7 or A1:C9.
pub fn range(t: &str) -> Option<((u32, u32), (u32, u32))> {
    let (a, b) = t.split_once(':').unwrap_or((t, t));
    Some((cell(a.trim())?, cell(b.trim())?))
}

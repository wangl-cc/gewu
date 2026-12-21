//! Project a literal to the first and last floating values it can include.

pub(crate) fn explicit_infinity(text: &str) -> bool {
    let magnitude = text.strip_prefix(['+', '-']).unwrap_or(text);
    magnitude.eq_ignore_ascii_case("inf") || magnitude.eq_ignore_ascii_case("infinity")
}

pub(crate) fn endpoints(text: &str, rounded: f64) -> (f64, f64) {
    // A finite literal beyond f64::MAX still lies strictly below positive
    // infinity. The two inclusive cuts straddle that gap, likewise for -∞.
    if rounded.is_infinite() && !explicit_infinity(text) {
        return if rounded.is_sign_positive() {
            (rounded, f64::MAX)
        } else {
            (f64::MIN, rounded)
        };
    }
    text.parse::<i64>()
        .map(i128::from)
        .or_else(|_| text.parse::<u64>().map(i128::from))
        .map_or((rounded, rounded), |value| {
            integer_endpoints(value, rounded)
        })
}

pub(crate) fn integer_endpoints(integer: i128, rounded: f64) -> (f64, f64) {
    match (rounded as i128).cmp(&integer) {
        std::cmp::Ordering::Less => (rounded.next_up(), rounded),
        std::cmp::Ordering::Greater => (rounded, rounded.next_down()),
        std::cmp::Ordering::Equal => (rounded, rounded),
    }
}

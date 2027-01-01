//! Small helpers shared by the graded converter.

/// First non-negative integer `i` with `accept(i)`.
pub fn first(mut accept: impl FnMut(i64) -> bool) -> Result<i64, String> {
    let mut lo = -1i64;
    let mut hi = 0i64;
    while !accept(hi) {
        if super::budget::expired() {
            return Err(super::budget::exceeded());
        }
        lo = hi;
        hi = 1.max(
            hi.checked_mul(2)
                .ok_or_else(|| "search index overflow".to_string())?,
        );
    }
    while hi - lo > 1 {
        if super::budget::expired() {
            return Err(super::budget::exceeded());
        }
        let mid = (lo + hi) / 2;
        if accept(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Ok(hi)
}

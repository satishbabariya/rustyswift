//! Index/count conversion helpers shared by all modules (Swift `Int` = `i64`).

use std::ops::Range;

/// Converts a Swift `Int` index into a `usize` index into a collection of
/// `len` elements, trapping like Swift on a negative or out-of-bounds index.
#[track_caller]
#[inline]
pub(crate) fn index(i: i64, len: usize) -> usize {
    match usize::try_from(i) {
        Ok(u) if u < len => u,
        _ => panic!("Fatal error: Index out of range"),
    }
}

/// Like [`index`] but also accepts `len` (the "end index"), as used by
/// `insert(_:at:)`.
#[track_caller]
#[inline]
pub(crate) fn insertion_index(i: i64, len: usize) -> usize {
    match usize::try_from(i) {
        Ok(u) if u <= len => u,
        _ => panic!("Fatal error: Array index is out of range"),
    }
}

/// Validates the half-open Swift range `lo..<hi` against `len`.
#[track_caller]
pub(crate) fn bounds(lo: i64, hi: i64, len: usize) -> Range<usize> {
    if lo < 0 || hi < lo || hi as u64 > len as u64 {
        panic!("Fatal error: Range out of bounds");
    }
    lo as usize..hi as usize
}

/// Converts an inclusive upper bound into an exclusive one.
#[track_caller]
pub(crate) fn inclusive_end(hi: i64) -> i64 {
    hi.checked_add(1)
        .unwrap_or_else(|| panic!("Fatal error: Range end index has no valid successor"))
}

/// Validates a Swift element count argument such as `prefix(_:)`'s.
#[track_caller]
pub(crate) fn count(n: i64, what: &str) -> usize {
    usize::try_from(n)
        .unwrap_or_else(|_| panic!("Fatal error: Can't {what} a negative number of elements"))
}

/// `usize` → Swift `Int`.
#[inline]
pub(crate) fn int(n: usize) -> i64 {
    n as i64
}

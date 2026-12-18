//! Byte-offset spans into a single source file.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    pub lo: u32,
    pub hi: u32,
}

impl Span {
    pub const DUMMY: Span = Span { lo: 0, hi: 0 };

    pub fn new(lo: u32, hi: u32) -> Span {
        Span { lo, hi }
    }
    /// Smallest span covering both.
    pub fn to(self, other: Span) -> Span {
        Span { lo: self.lo.min(other.lo), hi: self.hi.max(other.hi) }
    }
    pub fn shrink_to_lo(self) -> Span {
        Span { lo: self.lo, hi: self.lo }
    }
    pub fn shrink_to_hi(self) -> Span {
        Span { lo: self.hi, hi: self.hi }
    }
    /// The span `by` bytes later.
    pub fn shifted(self, by: u32) -> Span {
        Span { lo: self.lo + by, hi: self.hi + by }
    }
}

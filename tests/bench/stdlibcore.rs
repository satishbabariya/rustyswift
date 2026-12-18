// min/max/sqrt/floor/ceil, a two-ended partition and strides in hot loops.
fn lcg(state: &mut i64) -> i64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*state >> 33) & 0xffff
}

fn numbers(n: usize) {
    let mut state = 7i64;
    let (mut lo, mut hi, mut spread, mut acc) = (i64::MAX, i64::MIN, 0i64, 0.0f64);
    for _ in 0..n {
        let a = lcg(&mut state);
        let b = lcg(&mut state);
        let c = lcg(&mut state);
        lo = lo.min(a);
        hi = hi.max(b);
        spread = spread.wrapping_add(a.max(b).max(c)).wrapping_sub(a.min(b).min(c).min(hi));
        let d = a as f64;
        acc += d.sqrt() + (d / 3.0).floor() - (d / 7.0).ceil() + d.min(100.0);
    }
    println!("{lo} {hi} {spread} {acc}");
}

/// Swift's `partition(by:)`: walk in from both ends.
fn partition(xs: &mut [i64], second: impl Fn(i64) -> bool) -> usize {
    let (mut lo, mut hi) = (0, xs.len());
    loop {
        loop {
            if lo == hi {
                return lo;
            }
            if second(xs[lo]) {
                break;
            }
            lo += 1;
        }
        loop {
            hi -= 1;
            if lo == hi {
                return lo;
            }
            if !second(xs[hi]) {
                break;
            }
        }
        xs.swap(lo, hi);
        lo += 1;
    }
}

fn partitions(n: usize, rounds: i64) {
    let mut state = 11i64;
    let mut xs: Vec<i64> = (0..n).map(|_| lcg(&mut state)).collect();
    let mut check = 0i64;
    for r in 0..rounds {
        let pivot = (r * 7919) & 0xffff;
        let p = partition(&mut xs, |x| x >= pivot);
        check = check.wrapping_add(p as i64).wrapping_add(xs[p / 2]);
    }
    println!("{check}");
}

fn strides(n: i64, rounds: i64) {
    let mut total = 0i64;
    for r in 1..=rounds {
        for i in (0..n).step_by(r as usize) {
            assert!(i < n, "out of range");
            total = total.wrapping_add(i);
        }
        for i in (0..=n).rev().step_by(r as usize) {
            total = total.wrapping_sub(i / 2);
        }
    }
    let mut acc = 0.0f64;
    let mut x = 0.0f64;
    while x <= n as f64 {
        acc += x;
        x += 0.5;
    }
    println!("{total} {acc:?}");
}

fn main() {
    numbers(30_000_000);
    partitions(1_000_000, 200);
    strides(1_000_000, 100);
}

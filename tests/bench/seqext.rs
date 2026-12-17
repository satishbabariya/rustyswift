// Baseline for seqext.swift: the same generic members over Rust iterators.
use std::collections::HashSet;

fn sum_of_squares(it: impl Iterator<Item = i64>) -> i64 {
    let mut s: i64 = 0;
    for x in it {
        s = s.wrapping_add(x.wrapping_mul(x));
    }
    s
}

fn count_odd(it: impl Iterator<Item = i64>) -> i64 {
    it.fold(0, |n, x| if x % 2 == 1 { n + 1 } else { n })
}

fn largest<T: PartialOrd>(it: impl Iterator<Item = T>) -> Option<T> {
    let mut best: Option<T> = None;
    for x in it {
        if let Some(b) = &best {
            if *b >= x {
                continue;
            }
        }
        best = Some(x);
    }
    best
}

fn main() {
    let mut xs: Vec<i64> = Vec::new();
    let mut seed: i64 = 7;
    for _ in 0..200_000 {
        seed = (seed.wrapping_mul(1103515245).wrapping_add(12345)) & 0x7fffffff;
        xs.push(seed % 1000);
    }
    let set: HashSet<i64> = xs.iter().cloned().collect();
    let text = "rustyswift sequence ".repeat(500);

    let mut checksum: i64 = 0;
    for round in 0..60 {
        checksum = checksum
            .wrapping_add(sum_of_squares(xs.iter().cloned()))
            .wrapping_add(count_odd(xs.iter().cloned()))
            .wrapping_add(largest(xs.iter().cloned()).unwrap());
        checksum = checksum.wrapping_add(sum_of_squares(0..(100_000 + round))).wrapping_add(count_odd(1..=50_000));
        checksum = checksum.wrapping_add(sum_of_squares(set.iter().cloned())).wrapping_add(largest(set.iter().cloned()).unwrap());
        checksum = checksum.wrapping_add(largest(text.chars()).unwrap() as i64);
    }
    println!("checksum: {}", checksum);
}

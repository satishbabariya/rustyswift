// sorting with closures: a Vec of structs sorted by several keys, plus map/filter/fold
// pipelines over the result.
#[derive(Clone)]
struct Record {
    name: String,
    group: i64,
    score: f64,
    id: i64,
}

fn main() {
    let mut seed: i64 = 3;
    let mut next = || {
        seed = (seed.wrapping_mul(1103515245).wrapping_add(12345)) & 0x7fffffff;
        seed >> 8
    };
    let syllables = ["ka", "lo", "mi", "ne", "ru", "sa", "to", "vi"];
    let mut records = Vec::new();
    for i in 0..300_000 {
        let mut name = String::new();
        for _ in 0..3 {
            name += syllables[next() as usize % syllables.len()];
        }
        let group = next() % 50;
        let score = (next() % 10_000) as f64 / 100.0;
        records.push(Record { name, group, score, id: i });
    }

    let mut checksum: i64 = 0;
    for round in 0..4 {
        let mut sorted = records.clone();
        sorted.sort_by(|a, b| {
            a.group
                .cmp(&b.group)
                .then_with(|| b.score.partial_cmp(&a.score).unwrap())
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
        let best: Vec<i64> = sorted.iter().filter(|r| r.score > 90.0).map(|r| r.id).collect();
        let total: i64 = sorted.iter().fold(0, |acc, r| acc + r.id % (round + 7));
        checksum = checksum.wrapping_add(best.len() as i64).wrapping_add(total).wrapping_add(sorted[round as usize * 1000].id);
    }
    let mut by_id = records.clone();
    by_id.sort_by(|a, b| b.id.cmp(&a.id));
    let mut names: Vec<&str> = records.iter().map(|r| r.name.as_str()).collect();
    names.sort();
    println!("checksum: {checksum}");
    println!("first: {}, last: {}, top id: {}", names[0], names[names.len() - 1], by_id[0].id);
}

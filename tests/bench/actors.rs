// actors and task groups, written as the plain sequential Rust one would write for this
// workload: the "actor" is a struct owned by the loop and each "task" is a function call. rustyswift
// runs its tasks on one thread in a fixed order, so this measures the overhead of its tasks,
// awaits and actor calls.
struct Tally {
    count: i64,
    sum: i64,
    buckets: [i64; 16],
}

impl Tally {
    fn record(&mut self, value: i64) {
        self.count += 1;
        self.sum = self.sum.wrapping_add(value);
        self.buckets[(value & 15) as usize] += 1;
    }
}

fn work(seed: i64) -> i64 {
    let mut x = seed;
    for _ in 0..1000 {
        x = (x.wrapping_mul(1103515245).wrapping_add(12345)) & 0x7fffffff;
    }
    x
}

fn main() {
    let mut tally = Tally { count: 0, sum: 0, buckets: [0; 16] };
    let mut checksum: i64 = 0;
    for round in 0..20 {
        let mut total = 0;
        for i in 0..10_000 {
            let v = work(round * 10_000 + i);
            tally.record(v);
            total += v & 0xff;
        }
        checksum = checksum.wrapping_add(total);
    }
    let top = tally.buckets.iter().max().copied().unwrap_or(0);
    println!("tasks: {}, sum: {}, top bucket: {top}, checksum: {checksum}", tally.count, tally.sum);
}

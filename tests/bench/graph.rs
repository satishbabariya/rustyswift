// dictionary and set workload: a random graph as HashMap<usize, Vec<usize>>, components found
// with a worklist and a HashSet of visited nodes, and degree statistics in another HashMap.
use std::collections::{HashMap, HashSet};

fn main() {
    let mut seed: i64 = 7;
    let mut next = || {
        seed = (seed.wrapping_mul(1103515245).wrapping_add(12345)) & 0x7fffffff;
        (seed >> 8) as usize
    };
    let nodes = 600_000;
    let edges = 900_000;
    let mut adjacency: HashMap<usize, Vec<usize>> = HashMap::new();
    for _ in 0..edges {
        let a = next() % nodes;
        let b = next() % nodes;
        adjacency.entry(a).or_default().push(b);
        adjacency.entry(b).or_default().push(a);
    }

    let empty = Vec::new();
    let mut visited = HashSet::new();
    let mut sizes: HashMap<usize, usize> = HashMap::new();
    let mut components = 0;
    for start in 0..nodes {
        if !visited.insert(start) {
            continue;
        }
        components += 1;
        let mut stack = vec![start];
        let mut size = 0;
        while let Some(node) = stack.pop() {
            size += 1;
            for &other in adjacency.get(&node).unwrap_or(&empty) {
                if visited.insert(other) {
                    stack.push(other);
                }
            }
        }
        *sizes.entry(size).or_insert(0) += 1;
    }

    let mut degrees: HashMap<usize, usize> = HashMap::new();
    for list in adjacency.values() {
        *degrees.entry(list.len()).or_insert(0) += 1;
    }
    let largest = sizes.keys().max().copied().unwrap_or(0);
    println!("components: {components}, largest: {largest}, singletons: {}", sizes.get(&1).unwrap_or(&0));
    let mut ds: Vec<_> = degrees.keys().copied().collect();
    ds.sort();
    for d in ds.iter().take(6) {
        println!("degree {d}: {}", degrees[d]);
    }
}

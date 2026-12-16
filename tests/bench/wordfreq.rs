// word frequency: build a large text, split it into words, normalize them and count them in a
// HashMap; print the most frequent ones.
use std::collections::HashMap;

fn main() {
    let vocabulary = ["The", "quick", "brown", "fox", "jumps", "over", "lazy", "dog", "Swift", "Rust",
                      "ownership", "borrow", "value", "type", "struct", "enum", "protocol", "closure",
                      "café", "naïve", "résumé", "Straße", "über", "señor", "jalapeño", "piñata"];
    let punctuation = [",", ".", ";", "!", "?", ""];
    let mut seed: i64 = 42;
    let mut next = || {
        seed = (seed.wrapping_mul(1103515245).wrapping_add(12345)) & 0x7fffffff;
        (seed >> 8) as usize
    };
    let mut text = String::new();
    for i in 0..2_000_000 {
        text += vocabulary[next() % vocabulary.len()];
        text += punctuation[next() % punctuation.len()];
        text += if i % 12 == 11 { "\n" } else { " " };
    }

    let mut counts: HashMap<String, i64> = HashMap::new();
    let mut total = 0;
    for line in text.split('\n').filter(|l| !l.is_empty()) {
        for raw in line.split(' ').filter(|w| !w.is_empty()) {
            let word: String = raw.to_lowercase().chars().filter(|c| c.is_alphabetic()).collect();
            if word.is_empty() {
                continue;
            }
            *counts.entry(word).or_insert(0) += 1;
            total += 1;
        }
    }
    let mut top: Vec<(&String, &i64)> = counts.iter().collect();
    top.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    println!("words: {total}, distinct: {}", counts.len());
    for (word, n) in top.iter().take(10) {
        println!("{word}: {n}");
    }
}

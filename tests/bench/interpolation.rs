// string interpolation: format many lines of mixed values into a growing report with `write!`.
use std::fmt::{self, Write};

struct Point {
    x: i64,
    y: i64,
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}

fn main() {
    let mut report = String::new();
    let mut lines = 0;
    let mut bytes = 0;
    for i in 0..600_000i64 {
        let p = Point { x: i % 97, y: i % 89 };
        let ratio = (i % 1000) as f64 / 8.0;
        let label = if i % 3 == 0 { "fizz" } else { "buzz" };
        let maybe = if i % 5 == 0 { None } else { Some(i) };
        // Swift prints a whole Double with ".0"
        let ratio_text = if ratio.fract() == 0.0 { format!("{ratio:.1}") } else { format!("{ratio}") };
        let line = format!(
            "#{i} {label} at {p} ratio={ratio_text} even={} value={}\n",
            i % 2 == 0,
            maybe.unwrap_or(-1)
        );
        bytes += line.len();
        let _ = report.write_str(&line);
        lines += 1;
        if report.len() > 1 << 16 {
            report.clear();
        }
    }
    println!("lines: {lines}, bytes: {bytes}, tail: {}", report.len());
}

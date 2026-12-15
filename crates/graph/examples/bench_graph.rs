//! Time the layout of a synthetic 100,000-commit history with frequent merges:
//! `cargo run --release -p headspace-graph --example bench_graph`

use std::time::Instant;

use headspace_graph::{Node, layout};

fn main() {
    let n: u32 = 100_000;
    // Every 7th commit merges a short side branch that started 20 commits earlier.
    let nodes: Vec<Node> = (0..n)
        .map(|i| {
            let mut parents = vec![];
            if i + 1 < n {
                parents.push(i + 1);
            }
            if i % 7 == 0 && i + 20 < n {
                parents.push(i + 20);
            }
            Node { parents }
        })
        .collect();
    let start = Instant::now();
    let rows = layout(&nodes);
    let max_width = rows.iter().map(|r| r.width).max().unwrap_or(0);
    println!(
        "{} rows in {:?} (max width {max_width})",
        rows.len(),
        start.elapsed()
    );
}

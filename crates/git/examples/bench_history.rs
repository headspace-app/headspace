//! Time loading the commit list of a repository:
//! `cargo run --release -p headspace-git --example bench_history -- <repo>`
//! (`scripts/make-big-repo.py` builds a 100,000-commit test repository.)

use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let start = Instant::now();
    let mut repo = headspace_git::Repository::open(path.as_ref()).expect("open repository");
    let history = repo.history().expect("read history");
    let loaded = start.elapsed();
    let refs = repo.refs().expect("read refs");
    println!(
        "{} commits, {} branches, max graph width {} — history {:?}, refs {:?}",
        history.len(),
        refs.branches.len(),
        history.rows.iter().map(|r| r.width).max().unwrap_or(0),
        loaded,
        start.elapsed() - loaded,
    );
}

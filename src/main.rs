// Mastermind solver (4 positions, 6 colors) - Rust port of the C version.
//
// Usage: mastermind [--depth|-d <n>]
//   --depth: maximum number of guesses, 5 or more (default 6)
// For now the program prints only the summary of the tree (like --verify in C).

mod evaluation;
mod solution;
mod symmetry;
mod verify;

use solution::Solver;
use std::time::Instant;

// Parameters (C: mastermind.h)
pub const POSITIONS: usize = 4;
pub const COLORS: usize = 6;
pub const CODES: usize = 1296; // COLORS ^ POSITIONS (C: PERMUTATIONS)
pub const RESPONSES: usize = 14; // possible responses (C: COLUMNS)

fn main() {
    // Read the command line.
    let args: Vec<String> = std::env::args().collect();
    let mut depth_max = 6;
    let mut i = 1;
    while i < args.len() {
        if (args[i] == "--depth" || args[i] == "-d") && i + 1 < args.len() {
            match args[i + 1].parse() {
                Ok(n) if n >= 5 => depth_max = n,
                _ => usage(),
            }
            i += 2;
        } else {
            usage();
        }
    }

    let start = Instant::now();
    let solver = Solver::new(depth_max);
    let root = match solver.solve() {
        Some(root) => root,
        None => {
            println!("no solution");
            std::process::exit(1);
        }
    };
    let (errors, summary) = verify::verify(&solver.evaluation, &root, depth_max);
    println!("{}", summary);
    println!("time={:.1}s", start.elapsed().as_secs_f64());
    if errors > 0 {
        std::process::exit(1);
    }
}

fn usage() {
    eprintln!("Usage: mastermind [--depth|-d <n>]   (n >= 5, default 6)");
    std::process::exit(1);
}

// Mastermind solver (4 positions, 6 colors) - Rust port of the C version.

mod evaluation;
mod output;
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

const USAGE: &str = "Usage: mastermind-optimal-solver [options]
  --depth|-d <n>   maximum number of guesses, at least 5 (default 6)
  --yaml|-y        print the tree as YAML
  --irving|-i      print the tree in the nested-bracket notation of Irving / Koyama & Lai
  --verify|-v      print only a summary (check of the tree)
  --char|-c <c>    letter for the first color (default a; 1 gives digits as in the papers)
  --out|-o <file>  write the output to a file
Without --yaml, --irving or --verify the tree is printed as a table.";

/// What to print.
enum Format {
    Table,
    Yaml,
    Irving,
    Verify,
}

fn main() {
    // Read the command line.
    let args: Vec<String> = std::env::args().collect();
    let mut depth_max = 6;
    let mut format = Format::Table;
    let mut first = 'a';
    let mut out_file = String::new(); // empty: print to the screen
    let mut i = 1;
    while i < args.len() {
        let option = args[i].as_str();
        // the value after options like --depth 5 (empty if missing)
        let mut value = String::new();
        if i + 1 < args.len() {
            value = args[i + 1].clone();
        }
        match option {
            "--yaml" | "-y" => format = Format::Yaml,
            "--irving" | "-i" => format = Format::Irving,
            "--verify" | "-v" => format = Format::Verify,
            "--depth" | "-d" => {
                match value.parse() {
                    Ok(n) if n >= 5 => depth_max = n,
                    _ => usage(),
                }
                i += 1;
            }
            "--char" | "-c" => {
                if value.chars().count() != 1 {
                    usage();
                }
                first = value.chars().next().unwrap();
                i += 1;
            }
            "--out" | "-o" => {
                if value.is_empty() {
                    usage();
                }
                out_file = value;
                i += 1;
            }
            _ => usage(),
        }
        i += 1;
    }

    // Search.
    let start = Instant::now();
    let solver = Solver::new(depth_max);
    let root = match solver.solve() {
        Some(root) => root,
        None => {
            eprintln!("no solution");
            std::process::exit(1);
        }
    };

    // Output.
    let mut errors = 0;
    let text = match format {
        Format::Table => output::table(&root, first),
        Format::Yaml => output::yaml(&root, first),
        Format::Irving => output::irving(&root, first),
        Format::Verify => {
            let (e, summary) = verify::verify(&solver.evaluation, &root, depth_max);
            errors = e;
            format!("{}\ntime={:.1}s\n", summary, start.elapsed().as_secs_f64())
        }
    };
    if out_file.is_empty() {
        print!("{}", text);
    } else if let Err(error) = std::fs::write(&out_file, text) {
        eprintln!("Cannot write {}: {}", out_file, error);
        std::process::exit(1);
    }
    if errors > 0 {
        std::process::exit(1);
    }
}

fn usage() {
    eprintln!("{}", USAGE);
    std::process::exit(1);
}

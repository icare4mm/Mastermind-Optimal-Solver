// Mastermind solver (4 positions, 6 colors) - Rust port of the C version.

mod evaluation;
mod interactive;
mod output;
mod server;
mod situation;
mod solution;
mod symmetry;
mod verify;

use situation::Situation;
use solution::Solver;
use std::time::Instant;

// Parameters (C: mastermind.h)
pub const POSITIONS: usize = 4;
pub const COLORS: usize = 6;
pub const CODES: usize = 1296; // COLORS ^ POSITIONS (C: PERMUTATIONS)
pub const RESPONSES: usize = 14; // possible responses (C: COLUMNS)

/// Default for the maximum number of guesses, situations included.
/// Optimal play needs only 5 or 6, but the guesses of a situation are
/// often not optimal, so we allow more. Raise this value if needed
/// (the search is not slower for the full game: 6, 7 and 8 give the same tree).
const DEPTH_MAX_DEFAULT: usize = 8;

const USAGE: &str = "Usage: mastermind-optimal-solver [options]
  --situation|-s <code:response>
                   a guess already played, e.g. -s aabb:10 (1 peg right color
                   and position, 0 pegs right color only); may be repeated
  --depth|-d <n>   maximum number of guesses, situations included,
                   at least 5 (default 8)
  --interactive|-I enter situations while the program runs and analyse
                   the game (type 'help' there for the commands)
  --serve          start the web server for the analysis in the browser
  --port <n>       port of the web server (default 8080)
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
    let mut depth_max = DEPTH_MAX_DEFAULT;
    let mut situation_texts: Vec<String> = Vec::new(); // read after --char is known
    let mut format = Format::Table;
    let mut interactive_mode = false;
    let mut serve = false;
    let mut port: u16 = 8080;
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
            "--interactive" | "-I" => interactive_mode = true,
            "--serve" => serve = true,
            "--port" => {
                match value.parse() {
                    Ok(n) => port = n,
                    Err(_) => usage(),
                }
                i += 1;
            }
            "--depth" | "-d" => {
                match value.parse() {
                    Ok(n) if n >= 5 => depth_max = n,
                    _ => usage(),
                }
                i += 1;
            }
            "--situation" | "-s" => {
                if value.is_empty() {
                    usage();
                }
                situation_texts.push(value);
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

    // Situations: the codes that are still possible.
    let start = Instant::now();
    let solver = Solver::new(depth_max);
    let mut situations: Vec<Situation> = Vec::new();
    for k in 0..situation_texts.len() {
        match situation::parse(&situation_texts[k], first) {
            Ok(situation) => situations.push(situation),
            Err(message) => fail(&message),
        }
    }
    let candidates = match situation::candidates(&solver.evaluation, &situations, first) {
        Ok(candidates) => candidates,
        Err(message) => fail(&message),
    };

    if serve {
        server::run(&solver, first, port);
        return;
    }
    if interactive_mode {
        interactive::run(&solver, situations, first);
        return;
    }

    // Search.
    let root = match solver.solve_from(situations.len(), &candidates) {
        Some(root) => root,
        None => fail(&format!("no solution within {} guesses", depth_max)),
    };

    // Output.
    let mut errors = 0;
    let text = match format {
        Format::Table => output::table(&root, first),
        Format::Yaml => output::yaml(&root, first),
        Format::Irving => output::irving(&root, first),
        Format::Verify => {
            let (e, summary) = verify::verify(&solver.evaluation, &root, &candidates, depth_max);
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

/// Prints the message and ends the program.
/// (The return type `!` means: this function never returns. That is why
/// it can stand in a `match` where a value is expected.)
fn fail(message: &str) -> ! {
    eprintln!("{}", message);
    std::process::exit(1);
}

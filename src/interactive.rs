// Interactive mode (option -I): the user enters situations one by one
// while the program runs and looks at the game after each of them.
// New in the Rust version.
//
// Commands (one per line):
//   aabb:10    add a situation (checked against the ones before)
//   undo       take back the last situation
//   list       the codes that are still possible
//   tree       the optimal tree from here (as a table)
//   stats      summary of the optimal tree (as with -v)
//   rank [n]   the n best next guesses (default 20, "rank all" for all)
//   help       this list
//   quit       end the program

use crate::output::{code_text, table};
use crate::situation;
use crate::situation::{Situation, situation_text};
use crate::solution::Solver;
use crate::verify::verify;
use std::io::Write; // needed for flush() below
use std::time::Instant;

const HELP: &str = "Commands:
  aabb:10    add a situation: guess aabb got 1 peg right color and position,
             0 pegs right color only
  undo       take back the last situation
  list       the codes that are still possible
  tree       the optimal tree from here (as a table)
  stats      summary of the optimal tree
  rank [n]   the n best next guesses (default 20; 'rank all' for all)
  help       this list
  quit       end the program";

/// Runs the interactive mode, starting with `situations` (from -s).
pub fn run(solver: &Solver, situations: Vec<Situation>, first: char) {
    let mut situations = situations;
    println!("Mastermind analysis. Type 'help' for the commands.");
    loop {
        // The codes that are still possible. The situations were checked
        // when they were added, so this cannot fail.
        let candidates = match situation::candidates(&solver.evaluation, &situations, first) {
            Ok(candidates) => candidates,
            Err(message) => panic!("{}", message),
        };

        // Prompt: the situations so far and the number of codes left.
        let mut prompt = String::new();
        for i in 0..situations.len() {
            prompt.push_str(&situation_text(&situations[i], first));
            prompt.push(' ');
        }
        print!("[{}{} codes] > ", prompt, candidates.len());
        // print! does not end the line, so the text may wait in a buffer:
        // flush() writes it to the screen now.
        std::io::stdout().flush().unwrap();

        // Read one line. 0 bytes: end of input (e.g. Ctrl+Z on Windows).
        let mut line = String::new();
        match std::io::stdin().read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(error) => {
                eprintln!("cannot read input: {}", error);
                break;
            }
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        if words.is_empty() {
            continue;
        }

        let start = Instant::now();
        match words[0] {
            "quit" | "exit" | "q" => break,
            "help" | "?" => println!("{}", HELP),
            "undo" => {
                if situations.is_empty() {
                    println!("no situation to take back");
                } else {
                    situations.pop();
                }
            }
            "list" => print_codes(&candidates, first),
            "tree" => match solver.solve_from(situations.len(), &candidates) {
                Some(root) => print!("{}", table(&root, first)),
                None => println!("no tree finds all codes within {} guesses", solver.depth_max),
            },
            "stats" => match solver.solve_from(situations.len(), &candidates) {
                Some(root) => {
                    let (_, summary) = verify(&solver.evaluation, &root, &candidates, solver.depth_max);
                    println!("best guess {}: {}", code_text(root.guess, first), summary);
                    println!("time={:.1}s", start.elapsed().as_secs_f64());
                }
                None => println!("no tree finds all codes within {} guesses", solver.depth_max),
            },
            "rank" => {
                let mut count = 20;
                if words.len() > 1 {
                    if words[1] == "all" {
                        count = usize::MAX;
                    } else {
                        match words[1].parse() {
                            Ok(n) => count = n,
                            Err(_) => {
                                println!("usage: rank [n | all]");
                                continue;
                            }
                        }
                    }
                }
                print_ranking(solver, situations.len(), &candidates, count, first);
                println!("time={:.1}s", start.elapsed().as_secs_f64());
            }
            _ => {
                // Not a command: it should be a situation like aabb:10.
                match situation::parse(words[0], first) {
                    Err(message) => println!("{} (type 'help' for the commands)", message),
                    Ok(new) => {
                        situations.push(new);
                        // Undo it if it contradicts the situations before.
                        match situation::candidates(&solver.evaluation, &situations, first) {
                            Ok(_) => {}
                            Err(message) => {
                                println!("{}", message);
                                situations.pop();
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Prints the codes, 12 per line.
fn print_codes(codes: &Vec<usize>, first: char) {
    for i in 0..codes.len() {
        print!("{}", code_text(codes[i], first));
        if i % 12 == 11 || i == codes.len() - 1 {
            println!();
        } else {
            print!(" ");
        }
    }
}

/// Prints the `count` best next guesses (see Solver::rank).
fn print_ranking(solver: &Solver, depth: usize, candidates: &Vec<usize>, count: usize, first: char) {
    let ranking = solver.rank(depth, candidates);
    if ranking.is_empty() {
        println!("no guess finds all codes within {} guesses", solver.depth_max);
        return;
    }
    let n = candidates.len();
    // avg guesses: expected number of guesses for the whole game
    // equivalent:  other codes that are just as good (by symmetry)
    println!("rank guess  avg guesses  max  candidate  equivalent");
    for i in 0..ranking.len() {
        if i >= count {
            println!("... {} more (rank all)", ranking.len() - count);
            break;
        }
        let (score, max, guess, codes) = ranking[i];
        // score counts from 0: + n gives the total number of guesses
        let average = (score + n) as f64 / n as f64;
        let mut is_candidate = "no";
        for k in 0..n {
            if candidates[k] == guess {
                is_candidate = "yes";
            }
        }
        println!(
            "{:4} {}  {:11.4}  {:3}  {:9}  {:10}",
            i + 1,
            code_text(guess, first),
            average,
            max + 1,
            is_candidate,
            codes - 1
        );
    }
}

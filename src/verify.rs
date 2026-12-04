// Checks a strategy tree by playing every secret code through it.
// Port of verify.c.
//
// Known optimal totals for 4 positions / 6 colors (Koyama & Lai 1993):
//   max 5 guesses: total 5626, max 6 guesses: total 5625.

use crate::evaluation::Evaluation;
use crate::solution::{Child, Node};

/// Plays all `candidates` (all codes, or the codes left after some
/// situations, see situation.rs). Returns the number of codes the tree does
/// not solve within `depth_max` guesses, and a summary line like the C version:
/// codes=1296 errors=0 total=5625 max=6 avg=4.3403 dist=1:1,2:8,...
/// The guesses are counted from the start of the game, so the guesses of
/// the situations are included.
pub fn verify(evaluation: &Evaluation, root: &Node, candidates: &Vec<usize>, depth_max: usize) -> (usize, String) {
    let mut count = vec![0; depth_max + 1]; // count[g]: codes found with g guesses
    let mut total = 0;
    let mut errors = 0;
    let mut max = 0;

    for i in 0..candidates.len() {
        let secret = candidates[i];
        let mut node = root;
        let mut guesses = root.depth + 1; // root.depth guesses already played
        loop {
            if node.guess == secret {
                break; // guessed it
            }
            let response = evaluation.eval(node.guess, secret);
            match &node.children[response] {
                Child::Subtree(subtree) => {
                    node = subtree; // next guess
                    guesses += 1;
                }
                Child::Leaf(code) => {
                    if *code == secret {
                        guesses += 1; // the last guess
                    } else {
                        guesses = 0; // wrong leaf: error
                    }
                    break;
                }
                Child::Impossible => {
                    guesses = 0; // dead end: error
                    break;
                }
            }
        }

        if guesses < 1 || guesses > depth_max {
            errors += 1;
            continue;
        }
        count[guesses] += 1;
        total += guesses;
        if guesses > max {
            max = guesses;
        }
    }

    let average = total as f64 / candidates.len() as f64;
    let mut line = format!("codes={} errors={} total={} max={} avg={:.4} dist=", candidates.len(), errors, total, max, average);
    for g in root.depth + 1..=max {
        if g > root.depth + 1 {
            line.push(',');
        }
        line.push_str(&format!("{}:{}", g, count[g]));
    }
    (errors, line)
}

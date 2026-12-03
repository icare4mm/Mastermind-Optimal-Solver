// Mastermind solver (4 positions, 6 colors) - Rust port of the C version.

mod evaluation;
mod symmetry;

use evaluation::{Evaluation, colors_of};
use symmetry::{SYMMETRIES, Symmetries};

// Parameters (C: mastermind.h)
pub const POSITIONS: usize = 4;
pub const COLORS: usize = 6;
pub const CODES: usize = 1296; // COLORS ^ POSITIONS (C: PERMUTATIONS)
pub const RESPONSES: usize = 14; // possible responses (C: COLUMNS)

/// Code as letters, e.g. 51 -> "abcd".
fn letters(code: usize) -> String {
    let mut text = String::new();
    for color in colors_of(code) {
        text.push((b'a' + color as u8) as char);
    }
    text
}

fn main() {
    let evaluation = Evaluation::new();
    let symmetries = Symmetries::new();

    // Demo: which first guesses are really different?
    // A guess is skipped if a symmetry maps it to a smaller code
    // (the same rule as in enumerate in solution.c).
    println!("Different first guesses:");
    for guess in 0..CODES {
        let mut smallest = true;
        for s in 0..SYMMETRIES {
            if symmetries.apply(s, guess) < guess {
                smallest = false;
                break;
            }
        }
        if smallest {
            let mut size = [0; RESPONSES];
            for secret in 0..CODES {
                size[evaluation.eval(guess, secret)] += 1;
            }
            println!("  {}  groups: {:?}", letters(guess), size);
        }
    }
}

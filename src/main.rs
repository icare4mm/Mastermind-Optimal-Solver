// Mastermind solver (4 positions, 6 colors) - Rust port of the C version.

mod evaluation;

use evaluation::Evaluation;

// Parameters (C: mastermind.h)
pub const POSITIONS: usize = 4;
pub const COLORS: usize = 6;
pub const CODES: usize = 1296; // COLORS ^ POSITIONS (C: PERMUTATIONS)
pub const RESPONSES: usize = 14; // possible responses (C: COLUMNS)

fn main() {
    let evaluation = Evaluation::new();

    // Demo: how the first guess "aabb" splits all codes into groups.
    let guess = 0 * 216 + 0 * 36 + 1 * 6 + 1; // "aabb"
    let mut size = [0; RESPONSES];
    for secret in 0..CODES {
        size[evaluation.eval(guess, secret)] += 1;
    }
    println!("First guess aabb, size of each response group:");
    for response in 0..RESPONSES {
        println!("  response {:2}: {:4} codes", response, size[response]);
    }
}

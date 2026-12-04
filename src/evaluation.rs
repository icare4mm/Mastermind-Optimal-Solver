// Evaluation: the response (pegs) to a guess for a given secret code.
// Port of evaluation.c.
//
// Codes are numbers from 0 to CODES-1, written in base COLORS.
// The first position is the most significant digit, e.g. with 6 colors
// the code "abcd" (colors 0, 1, 2, 3) is 0*216 + 1*36 + 2*6 + 3 = 51.
//
// A response is a number from 0 to RESPONSES-1. It is the index of the
// child in the strategy tree, in this order ('X' = right color and
// right position, 'O' = right color only):
//
//   0 ----   1 O---   2 OO--   3 OOO-   4 OOOO
//   5 X---   6 XO--   7 XOO-   8 XOOO
//   9 XX--  10 XXO-  11 XXOO
//  12 XXX-
//  13 XXXX  (the guess is the secret)

use crate::{CODES, COLORS, POSITIONS, RESPONSES};

/// Table with the response for every pair of codes.
/// Computed once at start, afterwards `eval` only looks it up.
pub struct Evaluation {
    // CODES * CODES entries: the response for (guess, secret) is at
    // index guess * CODES + secret. 1296 * 1296 = 1.7 MB.
    // (The C version stores only half the table because eval is symmetric;
    // we keep the full table, which is simpler and small enough for 4x6.)
    table: Vec<u8>,
}

impl Evaluation {
    /// Builds the table (C: mkeval).
    pub fn new() -> Evaluation {
        let mut table = vec![0; CODES * CODES];
        for guess in 0..CODES {
            for secret in 0..CODES {
                table[guess * CODES + secret] = compute_response(guess, secret) as u8;
            }
        }
        Evaluation { table }
    }

    /// Response to `guess` if the secret is `secret` (C: eval).
    pub fn eval(&self, guess: usize, secret: usize) -> usize {
        self.table[guess * CODES + secret] as usize
    }
}

/// Splits a code into its colors, first position first.
/// Example (6 colors): 51 -> [0, 1, 2, 3]
pub fn colors_of(code: usize) -> [usize; POSITIONS] {
    let mut colors = [0; POSITIONS];
    let mut rest = code;
    for position in (0..POSITIONS).rev() {
        colors[position] = rest % COLORS;
        rest = rest / COLORS;
    }
    colors
}

/// Joins colors into a code, the opposite of `colors_of`.
/// Example (6 colors): [0, 1, 2, 3] -> 51
pub fn code_of(colors: [usize; POSITIONS]) -> usize {
    let mut code = 0;
    for position in 0..POSITIONS {
        code = code * COLORS + colors[position];
    }
    code
}

/// Computes the response directly, without the table.
fn compute_response(guess: usize, secret: usize) -> usize {
    let guess_colors = colors_of(guess);
    let secret_colors = colors_of(secret);

    // 1. Right color at the right position ('X').
    //    The other positions are counted per color.
    let mut exact = 0;
    let mut guess_count = [0; COLORS];
    let mut secret_count = [0; COLORS];
    for position in 0..POSITIONS {
        if guess_colors[position] == secret_colors[position] {
            exact += 1;
        } else {
            guess_count[guess_colors[position]] += 1;
            secret_count[secret_colors[position]] += 1;
        }
    }

    // 2. Right color at a wrong position ('O'): for every color, the
    //    smaller of the two counts.
    let mut color_only = 0;
    for color in 0..COLORS {
        if guess_count[color] < secret_count[color] {
            color_only += guess_count[color];
        } else {
            color_only += secret_count[color];
        }
    }

    // 3. Number of the response (see the list at the top of the file).
    match response_number(exact, color_only) {
        Some(response) => response,
        None => panic!("impossible response: {} X, {} O", exact, color_only),
    }
}

/// Number of the response with `exact` pegs 'X' and `color_only` pegs 'O'
/// (see the list at the top of the file). None if no secret can give
/// this response, e.g. 3 X and 1 O. (No C function: C has it inline.)
pub fn response_number(exact: usize, color_only: usize) -> Option<usize> {
    let response = match (exact, color_only) {
        (0, 0) => 0,
        (0, 1) => 1,
        (0, 2) => 2,
        (0, 3) => 3,
        (0, 4) => 4,
        (1, 0) => 5,
        (1, 1) => 6,
        (1, 2) => 7,
        (1, 3) => 8,
        (2, 0) => 9,
        (2, 1) => 10,
        (2, 2) => 11,
        (3, 0) => 12,
        (4, 0) => 13,
        _ => return None,
    };
    assert!(response < RESPONSES);
    Some(response)
}

/// The opposite of `response_number`: (pegs 'X', pegs 'O') of a response.
/// Example: 6 (XO--) -> (1, 1)
pub fn pegs_of(response: usize) -> (usize, usize) {
    for exact in 0..=POSITIONS {
        for color_only in 0..=POSITIONS {
            if response_number(exact, color_only) == Some(response) {
                return (exact, color_only);
            }
        }
    }
    panic!("no response number {}", response);
}

// Tests: run with `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;

    // Code from letters, e.g. "abcd" -> 51 (only for the tests).
    fn code(letters: &str) -> usize {
        let mut code = 0;
        for letter in letters.chars() {
            code = code * COLORS + (letter as usize - 'a' as usize);
        }
        code
    }

    #[test]
    fn colors_of_splits_code() {
        assert_eq!(colors_of(code("abcd")), [0, 1, 2, 3]);
        assert_eq!(colors_of(code("ffff")), [5, 5, 5, 5]);
    }

    #[test]
    fn single_responses() {
        let evaluation = Evaluation::new();
        assert_eq!(evaluation.eval(code("abcd"), code("abcd")), 13); // XXXX
        assert_eq!(evaluation.eval(code("abcd"), code("eeff")), 0); // ----
        assert_eq!(evaluation.eval(code("abcd"), code("dcba")), 4); // OOOO
        assert_eq!(evaluation.eval(code("aabb"), code("abab")), 11); // XXOO
        assert_eq!(evaluation.eval(code("aabb"), code("aaaa")), 9); // XX--
        assert_eq!(evaluation.eval(code("abcd"), code("abdc")), 11); // XXOO
        assert_eq!(evaluation.eval(code("aaab"), code("abcc")), 6); // XO--
    }

    #[test]
    fn response_numbers_and_pegs() {
        assert_eq!(response_number(2, 1), Some(10)); // XXO-
        assert_eq!(response_number(3, 1), None); // impossible
        assert_eq!(response_number(0, 5), None);
        for response in 0..RESPONSES {
            let (exact, color_only) = pegs_of(response);
            assert_eq!(response_number(exact, color_only), Some(response));
        }
    }

    #[test]
    fn eval_is_symmetric() {
        let evaluation = Evaluation::new();
        for guess in 0..CODES {
            for secret in 0..CODES {
                assert_eq!(evaluation.eval(guess, secret), evaluation.eval(secret, guess));
            }
        }
    }

    // Largest group of remaining codes after the first guess
    // (Knuth 1976, table of first guesses).
    #[test]
    fn largest_group_after_first_guess() {
        let evaluation = Evaluation::new();
        let examples = [("aaaa", 625), ("aaab", 317), ("aabb", 256), ("aabc", 276), ("abcd", 312)];
        for (guess, expected) in examples {
            let mut size = [0; RESPONSES];
            for secret in 0..CODES {
                size[evaluation.eval(code(guess), secret)] += 1;
            }
            let mut largest = 0;
            for response in 0..RESPONSES {
                if size[response] > largest {
                    largest = size[response];
                }
            }
            assert_eq!(largest, expected, "first guess {}", guess);
        }
    }
}

// Symmetries: ways to rename colors and reorder positions.
// Port of symmetry.c.
//
// Example: if we swap the colors a and b and then swap the first two
// positions, "aabc" becomes "bbac" and then "bbac" (no change by the
// second step). Such a symmetry does not change the rules of the game:
// eval(s(guess), s(secret)) == eval(guess, secret).
//
// The search uses this to skip guesses that are equivalent to a guess
// it has already tried (see enumerate in solution.c).
//
// There are 4! = 24 position symmetries and 6! = 720 color symmetries,
// combined 24 * 720 = 17280. Every symmetry has a number:
//   symmetry = position_symmetry + POSITION_SYMMETRIES * color_symmetry
// Symmetry 0 is the identity (changes nothing).

use crate::evaluation::{code_of, colors_of};
use crate::{CODES, COLORS, POSITIONS};

pub const POSITION_SYMMETRIES: usize = 24; // 4! (C: POSFAC)
pub const COLOR_SYMMETRIES: usize = 720; // 6! (C: COLORFAC)
pub const SYMMETRIES: usize = POSITION_SYMMETRIES * COLOR_SYMMETRIES;

/// Tables: for every symmetry, the image of every code.
pub struct Symmetries {
    // by_position[p][code]: code after reordering positions with
    // position symmetry p (C: psymmetry)
    by_position: Vec<Vec<usize>>,
    // by_color[c][code]: code after renaming colors with
    // color symmetry c (C: csymmetry)
    by_color: Vec<Vec<usize>>,
}

impl Symmetries {
    /// Builds the tables (C: mksymmetry).
    pub fn new() -> Symmetries {
        // Position symmetry: the new position k gets the color of
        // the old position order[k].
        // Example: order [1, 0, 2, 3] swaps the first two positions.
        let mut by_position = Vec::new();
        for order in all_permutations(POSITIONS) {
            let mut table = Vec::new();
            for code in 0..CODES {
                let old = colors_of(code);
                let mut new = [0; POSITIONS];
                for k in 0..POSITIONS {
                    new[k] = old[order[k]];
                }
                table.push(code_of(new));
            }
            by_position.push(table);
        }

        // Color symmetry: color c is renamed to rename[c].
        // Example: rename [1, 0, 2, 3, 4, 5] swaps the colors a and b.
        let mut by_color = Vec::new();
        for rename in all_permutations(COLORS) {
            let mut table = Vec::new();
            for code in 0..CODES {
                let old = colors_of(code);
                let mut new = [0; POSITIONS];
                for k in 0..POSITIONS {
                    new[k] = rename[old[k]];
                }
                table.push(code_of(new));
            }
            by_color.push(table);
        }

        assert_eq!(by_position.len(), POSITION_SYMMETRIES);
        assert_eq!(by_color.len(), COLOR_SYMMETRIES);
        Symmetries { by_position, by_color }
    }

    /// Applies symmetry number `symmetry` to `code` (C: permutate).
    /// First the colors are renamed, then the positions reordered.
    pub fn apply(&self, symmetry: usize, code: usize) -> usize {
        let position_symmetry = symmetry % POSITION_SYMMETRIES;
        let color_symmetry = symmetry / POSITION_SYMMETRIES;
        let renamed = self.by_color[color_symmetry][code];
        self.by_position[position_symmetry][renamed]
    }
}

/// All orderings of the numbers 0 .. n-1, in lexicographic order
/// (the same order as the nested loops in symmetry.c).
/// Example: n = 3 -> [0,1,2], [0,2,1], [1,0,2], [1,2,0], [2,0,1], [2,1,0]
fn all_permutations(n: usize) -> Vec<Vec<usize>> {
    let mut result = Vec::new();
    let mut current = Vec::new();
    let mut used = vec![false; n];
    extend(n, &mut current, &mut used, &mut result);
    result
}

// Helper for all_permutations (recursive): `current` holds the numbers
// chosen so far, `used[x]` tells whether x is already in `current`.
// Tries every unused number as the next one.
fn extend(n: usize, current: &mut Vec<usize>, used: &mut Vec<bool>, result: &mut Vec<Vec<usize>>) {
    if current.len() == n {
        result.push(current.clone()); // complete: store a copy
        return;
    }
    for x in 0..n {
        if !used[x] {
            used[x] = true;
            current.push(x);
            extend(n, current, used, result);
            current.pop(); // undo, then try the next number
            used[x] = false;
        }
    }
}

// Tests: run with `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::evaluation::Evaluation;

    // Code from letters, e.g. "abcd" -> 51 (only for the tests).
    fn code(letters: &str) -> usize {
        let mut code = 0;
        for letter in letters.chars() {
            code = code * COLORS + (letter as usize - 'a' as usize);
        }
        code
    }

    #[test]
    fn permutations_in_lexicographic_order() {
        let p = all_permutations(3);
        assert_eq!(p, vec![vec![0, 1, 2], vec![0, 2, 1], vec![1, 0, 2], vec![1, 2, 0], vec![2, 0, 1], vec![2, 1, 0]]);
        assert_eq!(all_permutations(4).len(), 24);
        assert_eq!(all_permutations(6).len(), 720);
    }

    #[test]
    fn symmetry_zero_is_identity() {
        let symmetries = Symmetries::new();
        for c in 0..CODES {
            assert_eq!(symmetries.apply(0, c), c);
        }
    }

    #[test]
    fn single_symmetries() {
        let symmetries = Symmetries::new();
        // position symmetry 6 = order [1, 0, 2, 3]: swap the first two positions
        assert_eq!(symmetries.apply(6, code("abcd")), code("bacd"));
        // color symmetry 120 = rename [1, 0, 2, 3, 4, 5]: swap colors a and b
        assert_eq!(symmetries.apply(120 * POSITION_SYMMETRIES, code("aabc")), code("bbac"));
    }

    // How many different codes a code can be turned into.
    // aaaa: 6 colors; aabb: 6 orders * 15 color pairs; abcd: 6*5*4*3.
    #[test]
    fn number_of_equivalent_codes() {
        let symmetries = Symmetries::new();
        let examples = [("aaaa", 6), ("aaab", 120), ("aabb", 90), ("aabc", 720), ("abcd", 360)];
        for (letters, expected) in examples {
            let mut reached = vec![false; CODES];
            for s in 0..SYMMETRIES {
                reached[symmetries.apply(s, code(letters))] = true;
            }
            let mut count = 0;
            for c in 0..CODES {
                if reached[c] {
                    count += 1;
                }
            }
            assert_eq!(count, expected, "code {}", letters);
        }
    }

    // A symmetry does not change any response.
    #[test]
    fn symmetries_keep_responses() {
        let evaluation = Evaluation::new();
        let symmetries = Symmetries::new();
        for s in 0..SYMMETRIES {
            for guess in (0..CODES).step_by(101) {
                for secret in (0..CODES).step_by(103) {
                    assert_eq!(
                        evaluation.eval(symmetries.apply(s, guess), symmetries.apply(s, secret)),
                        evaluation.eval(guess, secret)
                    );
                }
            }
        }
    }
}

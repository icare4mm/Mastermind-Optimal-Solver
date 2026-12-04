// Situations: guesses that were already played, with their responses.
// New in the Rust version (the C program always starts with all codes).
//
// A situation is written as "code:response", e.g. "aabb:10":
// the guess aabb got 1 peg for right color and right position and
// 0 pegs for right color at a wrong position. (We write the two numbers
// instead of "X---" because the order of the pegs says nothing about the
// positions in the code.)
//
// From the situations we get the candidates: the codes that could still
// be the secret. The search then starts with these candidates instead of
// all 1296 codes.

use crate::evaluation::{Evaluation, code_of, pegs_of, response_number};
use crate::output::code_text;
use crate::{CODES, COLORS, POSITIONS};

/// One guess with its response.
pub struct Situation {
    pub guess: usize,    // the code that was guessed
    pub response: usize, // number of the response, see evaluation.rs
}

/// Reads a situation like "aabb:10". `first` is the letter for color 0
/// (as in the option --char). Returns a message if the text is not valid.
pub fn parse(text: &str, first: char) -> Result<Situation, String> {
    let text = text.trim();
    let parts: Vec<&str> = text.split(':').collect();
    if parts.len() != 2 {
        return Err(format!("'{}': expected code:response, e.g. aabb:10", text));
    }

    // The code: POSITIONS letters, each one of the COLORS colors.
    let letters: Vec<char> = parts[0].chars().collect();
    if letters.len() != POSITIONS {
        return Err(format!("'{}': the code must have {} colors", text, POSITIONS));
    }
    let mut colors = [0; POSITIONS];
    for position in 0..POSITIONS {
        let letter = letters[position];
        if letter < first || letter as usize >= first as usize + COLORS {
            return Err(format!("'{}': '{}' is not a color", text, letter));
        }
        colors[position] = letter as usize - first as usize;
    }
    let guess = code_of(colors);

    // The response: two digits, pegs 'X' and pegs 'O'.
    let digits: Vec<char> = parts[1].chars().collect();
    if digits.len() != 2 || !digits[0].is_ascii_digit() || !digits[1].is_ascii_digit() {
        return Err(format!("'{}': the response must be two digits, e.g. 10", text));
    }
    let exact = digits[0] as usize - '0' as usize;
    let color_only = digits[1] as usize - '0' as usize;
    let response = match response_number(exact, color_only) {
        Some(response) => response,
        None => return Err(format!("'{}': the response {}{} is impossible", text, exact, color_only)),
    };
    if exact == POSITIONS {
        return Err(format!("'{}': the secret is already found", text));
    }
    Ok(Situation { guess, response })
}

/// Situation as text, e.g. "aabb:10" (the opposite of `parse`).
pub fn situation_text(situation: &Situation, first: char) -> String {
    let (exact, color_only) = pegs_of(situation.response);
    format!("{}:{}{}", code_text(situation.guess, first), exact, color_only)
}

/// The codes that fit all situations, in ascending order.
/// If the situations contradict each other, returns a message that
/// names the first situation after which no code is left.
pub fn candidates(evaluation: &Evaluation, situations: &Vec<Situation>, first: char) -> Result<Vec<usize>, String> {
    let mut candidates = Vec::new();
    for code in 0..CODES {
        candidates.push(code);
    }
    for i in 0..situations.len() {
        let situation = &situations[i];
        // keep the codes that give the same response to this guess
        let mut fitting = Vec::new();
        for k in 0..candidates.len() {
            if evaluation.eval(situation.guess, candidates[k]) == situation.response {
                fitting.push(candidates[k]);
            }
        }
        if fitting.is_empty() {
            return Err(format!(
                "situation {} ({}) contradicts the situations before it: no code is left",
                i + 1,
                situation_text(situation, first)
            ));
        }
        candidates = fitting;
    }
    Ok(candidates)
}

// Tests: run with `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;

    fn situations(texts: &[&str]) -> Vec<Situation> {
        let mut list = Vec::new();
        for text in texts {
            list.push(parse(text, 'a').expect("valid situation"));
        }
        list
    }

    #[test]
    fn parse_valid() {
        let situation = parse("abcd:21", 'a').unwrap();
        assert_eq!(situation.guess, 51); // see evaluation.rs
        assert_eq!(situation.response, 10); // XXO-
        assert_eq!(situation_text(&situation, 'a'), "abcd:21");
        let digits = parse("1234:21", '1').unwrap();
        assert_eq!(digits.guess, 51);
    }

    #[test]
    fn parse_invalid() {
        assert!(parse("abcd", 'a').is_err()); // no response
        assert!(parse("abc:10", 'a').is_err()); // too short
        assert!(parse("abcg:10", 'a').is_err()); // g is not a color
        assert!(parse("abcd:31", 'a').is_err()); // impossible response
        assert!(parse("abcd:1", 'a').is_err()); // one digit
        assert!(parse("abcd:40", 'a').is_err()); // already solved
    }

    #[test]
    fn candidates_after_situations() {
        let evaluation = Evaluation::new();
        // no a, no b: 4 colors on 4 positions
        let list = candidates(&evaluation, &situations(&["aabb:00"]), 'a').unwrap();
        assert_eq!(list.len(), 256);
        // no situation: all codes
        assert_eq!(candidates(&evaluation, &Vec::new(), 'a').unwrap().len(), CODES);
    }

    #[test]
    fn contradiction_is_found() {
        let evaluation = Evaluation::new();
        let result = candidates(&evaluation, &situations(&["aabb:00", "cdef:00", "abcd:10"]), 'a');
        match result {
            Ok(_) => panic!("contradiction not found"),
            Err(message) => assert!(message.starts_with("situation 2 (cdef:00)"), "{}", message),
        }
    }
}

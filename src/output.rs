// Output of the strategy tree in three formats. Port of output.c,
// plus the notation of Irving (1978) used by Koyama & Lai (1993).
//
// Every function builds the whole text in a String; main prints it or
// writes it to a file. `first` is the letter for color 0 ('a' gives
// "abcd", '1' gives "1234" as in the papers).

use crate::RESPONSES;
use crate::evaluation::colors_of;
use crate::solution::{Child, Node};

/// Names of the responses, in the order of the children
/// ('X' = right color and position, 'O' = right color only).
const RESPONSE_NAMES: [&str; RESPONSES] = [
    "----", "O---", "OO--", "OOO-", "OOOO", "X---", "XO--", "XOO-", "XOOO", "XX--", "XXO-", "XXOO", "XXX-", "XXXX",
];

/// Code as text, e.g. 51 -> "abcd" (C: printperm).
pub fn code_text(code: usize, first: char) -> String {
    let mut text = String::new();
    for color in colors_of(code) {
        text.push((first as u8 + color as u8) as char);
    }
    text
}

// ---------------------------------------------------------------------------
// 1. Table (C: printsolution)
//
//                ---- O--- OO-- ... XXXX
//     000 1 aabc >001 >002 >003 ... aabc
//
// One line per node: number, guess number (1 = first guess), the guess,
// then for every response: ">nnn" = go on with node nnn, a code = guess
// this code next (it is the only one left), "----" = impossible.
// The nodes are numbered in the order they are printed (depth first).

pub fn table(root: &Node, first: char) -> String {
    let mut out = String::new();
    out.push_str("          ");
    for response in 0..RESPONSES {
        out.push(' ');
        out.push_str(RESPONSE_NAMES[response]);
    }
    out.push('\n');
    let mut next = 1; // next free node number
    table_rows(root, 0, first, &mut next, &mut out);
    out
}

fn table_rows(node: &Node, number: usize, first: char, next: &mut usize, out: &mut String) {
    // Give the subtrees their numbers.
    let mut numbers = [0; RESPONSES];
    for response in 0..RESPONSES {
        match &node.children[response] {
            Child::Subtree(_) => {
                numbers[response] = *next;
                *next += 1;
            }
            _ => {}
        }
    }

    // The line for this node.
    out.push_str(&format!("{:03} {} {}", number, node.depth + 1, code_text(node.guess, first)));
    for response in 0..RESPONSES {
        match &node.children[response] {
            Child::Subtree(_) => out.push_str(&format!(" >{:03}", numbers[response])),
            Child::Leaf(code) => out.push_str(&format!(" {}", code_text(*code, first))),
            Child::Impossible => out.push_str(" ----"),
        }
    }
    out.push('\n');

    // Then the lines of the subtrees.
    for response in 0..RESPONSES {
        match &node.children[response] {
            Child::Subtree(subtree) => table_rows(subtree, numbers[response], first, next, out),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// 2. YAML (C: printyamlsolution), input for other programs.
//
// A node is a list of two items: the guess, then a map from each
// possible response to what follows (a code, or again a node).
// The response XXXX is left out.
//
//     ---
//     - aabc
//     - ----:
//         - ddef
//         - OO--:
//             - deee
//             - O---: fffd
//               X---: fffe

pub fn yaml(root: &Node, first: char) -> String {
    let mut out = String::new();
    out.push_str("---\n");
    out.push_str(&format!("- {}\n", code_text(root.guess, first)));
    yaml_children(root, 0, true, first, &mut out);
    out
}

// The map of `node`. `indent` = spaces before the first key.
// The C version indents the subtrees of the root a little differently
// (`is_root`); we keep that so both versions give the same file.
fn yaml_children(node: &Node, indent: usize, is_root: bool, first: char, out: &mut String) {
    let mut first_key = true;
    for response in 0..RESPONSES - 1 {
        let key_indent = if first_key { indent } else { indent + 2 };
        match &node.children[response] {
            Child::Impossible => continue,
            Child::Leaf(code) => {
                out.push_str(&spaces(key_indent));
                if first_key {
                    out.push_str("- ");
                }
                out.push_str(&format!("{}: {}\n", RESPONSE_NAMES[response], code_text(*code, first)));
            }
            Child::Subtree(subtree) => {
                out.push_str(&spaces(key_indent));
                if first_key {
                    out.push_str("- ");
                }
                out.push_str(&format!("{}:\n", RESPONSE_NAMES[response]));
                let value_indent = if is_root { 4 } else { key_indent + 4 };
                out.push_str(&spaces(value_indent));
                out.push_str(&format!("- {}\n", code_text(subtree.guess, first)));
                yaml_children(subtree, value_indent, false, first, out);
            }
        }
        first_key = false;
    }
}

fn spaces(n: usize) -> String {
    " ".repeat(n)
}

// ---------------------------------------------------------------------------
// 3. Nested brackets: the notation of Irving (1978), used by
//    Koyama & Lai (1993) for their optimal strategy. n = number of
//    codes still possible (candidates):
//
//    0 or 1               if n <= 1
//    n(yyyy)              if the response to yyyy tells the secret
//    n(yyyy: a04, a03, a02, a01, a00; a13, a12, a11, a10; a22, a21, a20; a30; a40)
//                         otherwise; aij = what follows after the response
//                         with i X and j O
//    A '*' after yyyy in the short form means: yyyy itself is not a candidate.
//
//    Example: 1296(1123: 2(2311), 44(...), ...; 20(...); 1)

/// Order of the responses in the notation: a04, a03, ... a40.
const IRVING_ORDER: [usize; RESPONSES] = [4, 3, 2, 1, 0, 8, 7, 6, 5, 11, 10, 9, 12, 13];

pub fn irving(root: &Node, first: char) -> String {
    let mut out = String::new();
    irving_node(root, first, &mut out);
    out.push('\n');
    out
}

fn irving_node(node: &Node, first: char, out: &mut String) {
    out.push_str(&format!("{}({}", count_codes(node), code_text(node.guess, first)));

    // Does the response tell the secret (no subtrees)?
    let mut has_subtree = false;
    for response in 0..RESPONSES {
        match &node.children[response] {
            Child::Subtree(_) => has_subtree = true,
            _ => {}
        }
    }
    if !has_subtree {
        // short form; '*' if the guess is not a candidate
        // (in the long form the last entry a40 = 0 already tells that)
        match &node.children[RESPONSES - 1] {
            Child::Impossible => out.push_str("*)"),
            _ => out.push(')'),
        }
        return;
    }

    out.push_str(": ");
    for i in 0..RESPONSES {
        if i == 5 || i == 9 || i == 12 || i == 13 {
            out.push_str("; "); // a new number of X
        } else if i > 0 {
            out.push_str(", ");
        }
        match &node.children[IRVING_ORDER[i]] {
            Child::Impossible => out.push('0'),
            Child::Leaf(_) => out.push('1'),
            Child::Subtree(subtree) => irving_node(subtree, first, out),
        }
    }
    out.push(')');
}

/// Number of codes that end in this subtree (= candidates at this node).
fn count_codes(node: &Node) -> usize {
    let mut count = 0;
    for response in 0..RESPONSES {
        match &node.children[response] {
            Child::Impossible => {}
            Child::Leaf(_) => count += 1,
            Child::Subtree(subtree) => count += count_codes(subtree),
        }
    }
    count
}

// Tests: run with `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;

    // A small tree built by hand (not a real strategy, only for the format):
    //   aaaa  ---- -> node bbbb (XX-- -> leaf ccbb; bbbb is not a candidate)
    //         X--- -> leaf abbb
    //         XXXX -> leaf aaaa
    fn small_tree() -> Node {
        let mut inner = Node::new(1, 259); // bbbb = 1*216 + 1*36 + 1*6 + 1
        inner.children[9] = Child::Leaf(511); // XX--: ccbb = 2*216 + 2*36 + 6 + 1
        inner.children[0] = Child::Leaf(0); // ----: aaaa
        let mut root = Node::new(0, 0); // aaaa
        root.children[0] = Child::Subtree(inner);
        root.children[5] = Child::Leaf(43); // X---: abbb = 0 + 36 + 6 + 1
        root.children[13] = Child::Leaf(0); // XXXX: aaaa
        root
    }

    #[test]
    fn code_as_text() {
        assert_eq!(code_text(51, 'a'), "abcd");
        assert_eq!(code_text(51, '1'), "1234");
    }

    #[test]
    fn table_format() {
        let expected = "           ---- O--- OO-- OOO- OOOO X--- XO-- XOO- XOOO XX-- XXO- XXOO XXX- XXXX\n\
                        000 1 aaaa >001 ---- ---- ---- ---- abbb ---- ---- ---- ---- ---- ---- ---- aaaa\n\
                        001 2 bbbb aaaa ---- ---- ---- ---- ---- ---- ---- ---- ccbb ---- ---- ---- ----\n";
        assert_eq!(table(&small_tree(), 'a'), expected);
    }

    #[test]
    fn yaml_format() {
        let expected = "---\n- aaaa\n- ----:\n    - bbbb\n    - ----: aaaa\n      XX--: ccbb\n  X---: abbb\n";
        assert_eq!(yaml(&small_tree(), 'a'), expected);
    }

    #[test]
    fn irving_format() {
        assert_eq!(irving(&small_tree(), '1'), "4(1111: 0, 0, 0, 0, 2(2222*); 0, 0, 0, 1; 0, 0, 0; 0; 1)\n");
    }
}

// The search for the optimal strategy tree.
// Port of solution.c.
//
// A strategy tree: every node is a guess. For each of the 14 possible
// responses the node has a child that tells how to go on.
//
// Optimization criteria, in this order (see `is_better`):
//   1. score:  sum over all codes of the 0-based depth at which the code
//              is guessed (the expected case; smaller is better)
//   2. max:    deepest level of the tree (the worst case)
//   3. convex: sum of the squared depths (prefers an even distribution)
//   4. rows:   number of nodes (fewer is better)

use crate::evaluation::Evaluation;
use crate::symmetry::{SYMMETRIES, Symmetries};
use crate::{CODES, RESPONSES};

/// Larger than every real score (C: SCORE_INF).
const SCORE_INF: usize = usize::MAX;

/// What happens after one response.
/// (In C all three cases are packed into one number of type Row:
/// SOLUTIONS, ROWSOL | code, or the index of a node.)
pub enum Child {
    /// This response is impossible.
    Impossible,
    /// Exactly one code is left: it is guessed next.
    Leaf(usize),
    /// Several codes are left: a subtree with the next guess.
    Subtree(Node),
}

/// One node of the strategy tree (C: struct Solution).
pub struct Node {
    pub depth: usize,  // 0 for the first guess
    pub guess: usize,  // the code guessed in this node (C: permutation)
    pub score: usize,  // criteria, see the top of the file
    pub max: usize,
    pub convex: usize,
    pub rows: usize,
    pub children: Vec<Child>, // RESPONSES entries, one per response
}

impl Node {
    /// A node with all children impossible.
    pub fn new(depth: usize, guess: usize) -> Node {
        let mut children = Vec::new();
        for _ in 0..RESPONSES {
            children.push(Child::Impossible);
        }
        Node { depth, guess, score: SCORE_INF, max: 0, convex: 0, rows: 0, children }
    }
}

/// Is `new` a better tree than `old`? Compares the criteria in order.
/// (Tuples are compared element by element, like words in a dictionary.)
fn is_better(new: &Node, old: &Option<Node>) -> bool {
    match old {
        None => true,
        Some(old) => (new.score, new.max, new.convex, new.rows) < (old.score, old.max, old.convex, old.rows),
    }
}

/// Everything the search needs: the lookup tables and the limit.
pub struct Solver {
    pub evaluation: Evaluation,
    symmetries: Symmetries,
    bound: Vec<usize>,
    pub depth_max: usize, // maximum number of guesses (C: DEPTH_MAX)
}

impl Solver {
    pub fn new(depth_max: usize) -> Solver {
        assert!(depth_max >= 5, "4x6 needs at least 5 guesses");
        Solver {
            evaluation: Evaluation::new(),
            symmetries: Symmetries::new(),
            bound: make_bound(),
            depth_max,
        }
    }

    /// Finds the best tree for the remaining `candidates` after `depth`
    /// guesses already played (see situation.rs). Returns None if no tree
    /// finds every candidate within depth_max guesses in total.
    /// With depth 0 and all codes this is the full search
    /// (C: enumerate(0, SCORE_INF, ...) in main).
    pub fn solve_from(&self, depth: usize, candidates: &Vec<usize>) -> Option<Node> {
        let n = candidates.len();
        assert!(n > 0, "no candidates");
        if n <= 2 {
            // Guess the first candidate; if it is wrong, the second one is
            // left. (Inside the search, enumcol handles this case.)
            if depth + n > self.depth_max {
                return None;
            }
            return self.enumperm(depth, SCORE_INF, candidates, candidates[0]);
        }
        // Too many candidates for the guesses left? enumerate expects
        // that this was checked before (its assert!).
        if depth >= self.depth_max - 1
            || (depth >= self.depth_max - 2 && n > RESPONSES)
            || (depth >= self.depth_max - 3 && n > RESPONSES * (RESPONSES - 1) + 1)
        {
            return None;
        }
        self.enumerate(depth, SCORE_INF, candidates)
    }

    /// Ranking of all possible next guesses after `depth` guesses played:
    /// for each guess the best tree that starts with it.
    /// Returns a list of (score, max, guess, codes), best first:
    ///   score  sum over the candidates of the 0-based depth at which
    ///          they are found (as in Node; smaller is better),
    ///   max    worst case (0-based depth of the deepest code),
    ///   guess  the guess (the smallest code of its class, see below),
    ///   codes  how many codes are equivalent to this guess by a symmetry
    ///          of the candidates: they are equally good and not listed.
    /// Guesses that give no information or cannot find all candidates
    /// within depth_max guesses are left out.
    /// (New in the Rust version.)
    pub fn rank(&self, depth: usize, candidates: &Vec<usize>) -> Vec<(usize, usize, usize, usize)> {
        let n = candidates.len();
        let mut ranking = Vec::new();
        if depth >= self.depth_max || (depth == self.depth_max - 1 && n > 1) {
            return ranking; // no guess left, or only one but more codes
        }

        let mut is_candidate = vec![false; CODES];
        for i in 0..n {
            is_candidate[candidates[i]] = true;
        }
        let keeping = self.keeping_symmetries(candidates, &is_candidate);

        let mut skip = vec![false; CODES]; // true: equivalent to a smaller guess
        for guess in 0..CODES {
            if skip[guess] {
                continue;
            }
            // The class of this guess: all codes a symmetry maps it to.
            let mut in_class = vec![false; CODES];
            in_class[guess] = true;
            let mut codes = 1;
            for k in 0..keeping.len() {
                let image = self.symmetries.apply(keeping[k], guess);
                if !in_class[image] {
                    in_class[image] = true;
                    codes += 1;
                    skip[image] = true;
                }
            }

            let max = largest(&self.group_sizes(guess, candidates));
            if (max == n && !is_candidate[guess]) || self.too_deep(depth, max) {
                continue; // no information, or cannot finish in time
            }
            match self.enumperm(depth, SCORE_INF, candidates, guess) {
                Some(node) => ranking.push((node.score, node.max, guess, codes)),
                None => {} // no tree within depth_max
            }
        }
        ranking.sort();
        ranking
    }

    /// The symmetries that map the set of candidates onto itself
    /// (symmetry 0, the identity, is left out). Guesses that such a
    /// symmetry maps onto each other give equally good trees.
    /// `is_candidate[code]` tells if `code` is one of the candidates.
    fn keeping_symmetries(&self, candidates: &Vec<usize>, is_candidate: &Vec<bool>) -> Vec<usize> {
        let mut keeping = Vec::new();
        for s in 1..SYMMETRIES {
            let mut keeps = true;
            for i in 0..candidates.len() {
                if !is_candidate[self.symmetries.apply(s, candidates[i])] {
                    keeps = false;
                    break;
                }
            }
            if keeps {
                keeping.push(s);
            }
        }
        keeping
    }

    /// Is a guess at `depth` whose largest group has `max` codes too late,
    /// i.e. can the codes of that group not all be found within depth_max
    /// guesses? (Best case: 1 code is found with the next guess, 13 more
    /// with the one after, 13*13 more with the one after that.)
    fn too_deep(&self, depth: usize, max: usize) -> bool {
        (depth >= self.depth_max - 2 && max > 1)
            || (depth >= self.depth_max - 3 && max > RESPONSES)
            || (depth >= self.depth_max - 4 && max > RESPONSES * (RESPONSES - 1) + 1)
    }

    /// Group sizes: how many candidates give each response to `guess`.
    fn group_sizes(&self, guess: usize, candidates: &Vec<usize>) -> [usize; RESPONSES] {
        let mut sizes = [0; RESPONSES];
        for i in 0..candidates.len() {
            sizes[self.evaluation.eval(guess, candidates[i])] += 1;
        }
        sizes
    }

    /// Chooses the best guess for the remaining `candidates`.
    /// Returns None if there is no tree with a score below `upper`
    /// (C: returns SOLUTIONS).
    fn enumerate(&self, depth: usize, upper: usize, candidates: &Vec<usize>) -> Option<Node> {
        let mut upper = upper;
        let n = candidates.len();
        assert!(
            depth < self.depth_max - 1
                && (depth < self.depth_max - 2 || n <= RESPONSES)
                && (depth < self.depth_max - 3 || n <= RESPONSES * (RESPONSES - 1) + 1)
        );

        // 1. Few candidates: if one of them splits all candidates into
        //    groups of size 1, it is the best guess.
        if n < RESPONSES * 3 / 4 {
            for i in 0..n {
                let guess = candidates[i];
                if largest(&self.group_sizes(guess, candidates)) == 1 {
                    return self.enumperm(depth, upper, candidates, guess);
                }
            }
        }

        // 2. Mark the candidates in a table, for quick lookup.
        let mut is_candidate = vec![false; CODES];
        for i in 0..n {
            is_candidate[candidates[i]] = true;
        }

        // 3. Find the symmetries that map the set of candidates onto itself.
        let keeping = self.keeping_symmetries(candidates, &is_candidate);

        // 4. Collect the guesses worth trying, with an estimated score.
        //    Candidates first, then all other codes (in ascending order).
        let mut order = candidates.clone();
        for code in 0..CODES {
            if !is_candidate[code] {
                order.push(code);
            }
        }

        let mut skip = vec![false; CODES]; // true: equivalent to an earlier guess
        let mut guesses: Vec<(usize, usize)> = Vec::new(); // (estimate, guess)
        for i in 0..order.len() {
            let guess = order[i];
            if skip[guess] {
                continue;
            }
            // Guesses equivalent to this one by a symmetry give the same
            // result: skip them later.
            for k in 0..keeping.len() {
                let image = self.symmetries.apply(keeping[k], guess);
                if image > guess {
                    skip[image] = true;
                }
            }

            let sizes = self.group_sizes(guess, candidates);
            let max = largest(&sizes);
            if max == n || self.too_deep(depth, max) {
                continue; // no information gain, or cannot finish in time
            }

            if max == 1 {
                // splits all candidates: the best guess, stop searching
                guesses.clear();
                guesses.push((1, guess));
                break;
            }

            let mut estimate = 0;
            for response in 0..RESPONSES - 1 {
                estimate += self.bound[sizes[response]];
            }
            if sizes[RESPONSES - 1] > 0 {
                estimate += 1;
            }
            guesses.push((estimate, guess));
        }

        if guesses.is_empty() {
            return None;
        }

        // 5. Try the promising guesses first: sort by estimate, then by code.
        guesses.sort();

        // 6. Build the tree for every guess and keep the best.
        let mut best: Option<Node> = None;
        for i in 0..guesses.len() {
            let guess = guesses[i].1;
            match self.enumperm(depth, upper, candidates, guess) {
                None => {} // no tree below upper
                Some(node) => {
                    if is_better(&node, &best) {
                        upper = node.score; // from now on we must beat this one
                        best = Some(node);
                    }
                }
            }
        }
        best
    }

    /// Builds the tree for one `guess`: one child for each response.
    /// Returns None if its score is not below `upper`.
    fn enumperm(&self, depth: usize, upper: usize, candidates: &Vec<usize>, guess: usize) -> Option<Node> {
        let sizes = self.group_sizes(guess, candidates);

        // Lower bound of the score for each response, and in total.
        let mut lowers = [0; RESPONSES];
        for response in 0..RESPONSES - 1 {
            lowers[response] = self.bound[sizes[response]] + sizes[response] * depth;
        }
        if sizes[RESPONSES - 1] > 0 {
            lowers[RESPONSES - 1] = depth; // the guess itself is the secret
        }
        let mut lower = 0;
        for response in 0..RESPONSES {
            lower += lowers[response];
        }
        if lower >= upper {
            return None; // cannot beat the best tree found so far
        }

        let mut node = Node::new(depth, guess);

        // Order of the responses: smallest lower bound first.
        let mut order = [0; RESPONSES];
        for response in 0..RESPONSES {
            order[response] = response;
        }
        for tail in 0..RESPONSES - 2 {
            for head in tail + 1..RESPONSES - 1 {
                if lowers[order[head]] < lowers[order[tail]] {
                    order.swap(tail, head);
                }
            }
        }

        for i in 0..RESPONSES - 1 {
            let response = order[i];
            if sizes[response] == 0 {
                continue;
            }
            // The child may use what is left of `upper`.
            let child_upper = upper - lower + lowers[response];
            let child = match self.enumcol(depth, child_upper, candidates, guess, response) {
                None => return None,
                Some(child) => child,
            };
            // Replace the lower bound of this response by the real score.
            match &child {
                Child::Subtree(subtree) => {
                    lower = lower + subtree.score - lowers[response];
                    if lower >= upper {
                        return None;
                    }
                }
                _ => {} // a leaf costs exactly its lower bound
            }
            node.children[response] = child;
        }

        if sizes[RESPONSES - 1] > 0 {
            node.children[RESPONSES - 1] = Child::Leaf(guess);
        }

        // Criteria of this node, from its children.
        let mut max = depth;
        let mut convex = 0;
        let mut rows = 1;
        for response in 0..RESPONSES - 1 {
            match &node.children[response] {
                Child::Subtree(subtree) => {
                    if subtree.max > max {
                        max = subtree.max;
                    }
                    convex += subtree.convex;
                    rows += subtree.rows;
                }
                Child::Leaf(_) => {
                    if depth + 1 > max {
                        max = depth + 1;
                    }
                    convex += (depth + 1) * (depth + 1);
                }
                Child::Impossible => {}
            }
        }
        if sizes[RESPONSES - 1] > 0 {
            convex += depth * depth;
        }
        node.score = lower;
        node.max = max;
        node.convex = convex;
        node.rows = rows;
        Some(node)
    }

    /// The child for one `response` to `guess`.
    fn enumcol(&self, depth: usize, upper: usize, candidates: &Vec<usize>, guess: usize, response: usize) -> Option<Child> {
        // the candidates that give this response
        let mut group = Vec::new();
        for i in 0..candidates.len() {
            if self.evaluation.eval(guess, candidates[i]) == response {
                group.push(candidates[i]);
            }
        }

        match group.len() {
            0 => panic!("empty group"),
            1 => Some(Child::Leaf(group[0])),
            2 => {
                // guess the first; if wrong, the response tells it was the second
                let mut node = Node::new(depth + 1, group[0]);
                node.score = (depth + 1) + (depth + 2);
                node.max = depth + 2;
                node.convex = (depth + 1) * (depth + 1) + (depth + 2) * (depth + 2);
                node.rows = 1;
                node.children[RESPONSES - 1] = Child::Leaf(group[0]);
                let second = self.evaluation.eval(group[0], group[1]);
                node.children[second] = Child::Leaf(group[1]);
                Some(Child::Subtree(node))
            }
            _ => match self.enumerate(depth + 1, upper, &group) {
                None => None,
                Some(node) => Some(Child::Subtree(node)),
            },
        }
    }
}

/// Largest group size.
fn largest(sizes: &[usize; RESPONSES]) -> usize {
    let mut max = 0;
    for response in 0..RESPONSES {
        if sizes[response] > max {
            max = sizes[response];
        }
    }
    max
}

/// Lower bound for the score of `size` codes (C: mkbound/bound).
/// Best possible case: 1 code is guessed with the next guess, up to 13
/// with the one after (one per response), up to 13*13 with the one
/// after that, and so on. bound[size] adds up these costs (1, 2, 3, ...).
fn make_bound() -> Vec<usize> {
    let mut bound = vec![0; CODES];
    let mut level_size = 1; // codes that fit on the current level
    let mut left = 1; // free places left on the current level
    let mut cost = 1; // cost of one code on the current level
    for size in 1..CODES {
        if left == 0 {
            level_size = (RESPONSES - 1) * level_size;
            left = level_size;
            cost += 1;
        }
        left -= 1;
        bound[size] = bound[size - 1] + cost;
    }
    bound
}

// Tests: run with `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bound_values() {
        let bound = make_bound();
        assert_eq!(bound[0], 0);
        assert_eq!(bound[1], 1); // 1 code, cost 1
        assert_eq!(bound[2], 3); // + 1 code with cost 2
        assert_eq!(bound[14], 1 + 13 * 2); // level 2 full
        assert_eq!(bound[15], 1 + 13 * 2 + 3); // first code on level 3
    }

    // The whole search must give the same result as the C version
    // (C: nmake /f Makefile.msvc test).
    #[test]
    fn same_result_as_c_version() {
        let expected = [
            (5, "codes=1296 errors=0 total=5626 max=5 avg=4.3410 dist=1:1,2:8,3:83,4:660,5:544"),
            (6, "codes=1296 errors=0 total=5625 max=6 avg=4.3403 dist=1:1,2:8,3:83,4:663,5:539,6:2"),
        ];
        let mut all = Vec::new();
        for code in 0..CODES {
            all.push(code);
        }
        for (depth_max, line) in expected {
            let solver = Solver::new(depth_max);
            let root = solver.solve_from(0, &all).expect("no solution");
            let (errors, summary) = crate::verify::verify(&solver.evaluation, &root, &all, depth_max);
            assert_eq!(errors, 0);
            assert_eq!(summary, line);
        }
    }

    // Starting from a situation must give the same subtree as the full
    // search: the subtrees of an optimal tree are optimal themselves.
    #[test]
    fn solve_from_situation_matches_subtree() {
        let mut all = Vec::new();
        for code in 0..CODES {
            all.push(code);
        }
        let solver = Solver::new(6);
        let root = solver.solve_from(0, &all).expect("no solution");
        for response in 0..RESPONSES - 1 {
            // the codes that give this response to the first guess
            let mut group = Vec::new();
            for code in 0..CODES {
                if solver.evaluation.eval(root.guess, code) == response {
                    group.push(code);
                }
            }
            let from_situation = solver.solve_from(1, &group);
            match &root.children[response] {
                Child::Impossible => assert!(group.is_empty()),
                Child::Leaf(code) => assert_eq!(group, vec![*code]),
                Child::Subtree(subtree) => {
                    let node = from_situation.expect("no tree from situation");
                    assert_eq!(node.guess, subtree.guess, "response {}", response);
                    assert_eq!(node.score, subtree.score, "response {}", response);
                }
            }
        }
    }

    // First guesses: 5 classes (aaaa, aaab, aabb, aabc, abcd),
    // the best is aabc with the optimal total 5625 (Koyama & Lai 1993).
    #[test]
    fn rank_first_guesses() {
        let mut all = Vec::new();
        for code in 0..CODES {
            all.push(code);
        }
        let solver = Solver::new(6);
        let ranking = solver.rank(0, &all);
        assert_eq!(ranking.len(), 5);
        let mut codes = 0;
        for i in 0..ranking.len() {
            codes += ranking[i].3;
        }
        assert_eq!(codes, CODES);
        let (score, _, guess, _) = ranking[0];
        assert_eq!(crate::output::code_text(guess, 'a'), "aabc");
        assert_eq!(score + CODES, 5625); // score counts from 0, guesses from 1
    }

    // The best entry of the ranking is the tree of solve_from.
    #[test]
    fn rank_agrees_with_solve_from() {
        let solver = Solver::new(8);
        let mut group = Vec::new(); // situation aabb:10
        let aabb = crate::evaluation::code_of([0, 0, 1, 1]);
        for code in 0..CODES {
            if solver.evaluation.eval(aabb, code) == 5 {
                group.push(code);
            }
        }
        let ranking = solver.rank(1, &group);
        let tree = solver.solve_from(1, &group).expect("no tree");
        assert_eq!(ranking[0].0, tree.score);
        assert_eq!(ranking[0].1, tree.max);
    }

    // Too few guesses left: no tree.
    #[test]
    fn solve_from_too_deep() {
        let solver = Solver::new(5);
        let evaluation = &solver.evaluation;
        // after aaaa:00 bbbb:00 cccc:00 dddd:00 only e and f are left (16 codes)
        let mut group = Vec::new();
        for code in 0..CODES {
            let colors = crate::evaluation::colors_of(code);
            let mut only_e_f = true;
            for position in 0..crate::POSITIONS {
                if colors[position] < 4 {
                    only_e_f = false;
                }
            }
            if only_e_f {
                group.push(code);
            }
        }
        assert_eq!(group.len(), 16);
        assert!(solver.solve_from(4, &group).is_none()); // 1 guess left
        let tree = solver.solve_from(2, &group).expect("3 guesses are enough");
        let (errors, _) = crate::verify::verify(evaluation, &tree, &group, 5);
        assert_eq!(errors, 0);
    }
}

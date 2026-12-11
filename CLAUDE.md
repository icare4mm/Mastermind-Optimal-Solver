# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

Rust port of an exact Mastermind solver (4 positions, 6 colors, repetitions allowed). It computes a strategy tree that is optimal in the expected case and proves it by branch-and-bound search. Ported (2026-12-03) from the C version in the sibling folder `../mms2` (private repo `icare4mm/mms2`, based on https://github.com/arfst23/Mastermind by Arfst Ludwig). The C version is the reference: its CLAUDE.md explains the algorithm in more detail, and `doc/` there has transcriptions of Knuth 1976, Neuwirth 1982 and Koyama & Lai 1993. This repo is public (`icare4mm/mastermind-optimal-solver`), GPL-3.0 like the original. Never copy `doc/` from the C repo here: the papers are copyrighted.

**Scope: 4 positions × 6 colors only** (user decision). Do not generalize to other sizes unless the user asks.

## Working with the user

- The user communicates in German; code, comments, README and commit messages are in English.
- Purpose is teaching: students (computer science) should be able to read the code. The user is also new to Rust, VS Code and GitHub, and learning these tools (and working with Claude) is an explicit goal.
- Work step by step and wait for the user before the next step. Explain commands, files and tools in German, with click-by-click instructions for VS Code / GitHub when the user has to act. The user is new to debugging: give step-by-step instructions for the debugger.
- Keep replies short and to the point ("stay focused!").
- Commit and push only when asked. The user works directly on `main`.

## Code style (didactics first)

Use simple constructs: plain structs, `Vec`, fixed arrays, `for` loops over indices, `enum` with `match`, `Option`. Avoid lifetimes, generics, traits, iterator chains/closures, macros (other than `println!`/`format!`/`assert!`) and `unsafe` unless clearly needed; explain any that are used. Keep the C function names (`enumerate`, `enumperm`, `enumcol`, …) so the versions can be compared, and mention the C name in the doc comment (`(C: mkeval)`).

## Build, run, test

- `cargo run --release` – table of the tree (default depth 8 = `DEPTH_MAX_DEFAULT`, situations included; for the full game 6, 7, 8 give the same tree). Always use `--release` for the search; the debug build is ~20× slower.
- `cargo run --release -- -v` – summary line; `-d 5` max 5 guesses; `-s aabb:10` situation (guess:pegs X,O; repeatable); `-I` interactive analysis (commands: situation, undo, list, tree, stats, rank [n|all], help, quit); `--serve [--port 8080]` REST server; `-y` YAML; `-i` bracket notation of Irving / Koyama & Lai; `-c <c>` first color letter (`1` gives digits); `-o <file>` output file.
- `cargo test --release` – all tests (~1 s; debug ~15 s). `solution::tests::same_result_as_c_version` is the regression test: it must give exactly
  - depth 5: `codes=1296 errors=0 total=5626 max=5 avg=4.3410 dist=1:1,2:8,3:83,4:660,5:544`
  - depth 6: `codes=1296 errors=0 total=5625 max=6 avg=4.3403 dist=1:1,2:8,3:83,4:663,5:539,6:2`
  Run it after any change to the search.
- Table and YAML output are byte-identical to the C program (except line endings and the C `cpu=` line). The YAML is used as input for further programs: do not change its format without asking.

## Architecture

- `main.rs`: constants (`POSITIONS`, `COLORS`, `CODES` = 1296, `RESPONSES` = 14), command line, `enum Format`.
- `evaluation.rs`: `Evaluation` – full 1296×1296 response table (C stores half); `colors_of`/`code_of` convert between code number and colors (base 6, first position most significant); `response_number`/`pegs_of` convert between response index and (X, O) pegs.
- `symmetry.rs`: `Symmetries` – 24 position × 720 color permutations, `apply(s, code)` with `s = position + 24 * color` (same numbering as C).
- `solution.rs`: `Node`, `enum Child { Impossible, Leaf(code), Subtree(Node) }` (replaces the C `Row` encoding and node pool), `Solver` with `solve_from(depth, candidates)` (entry point, also for the full game with depth 0; handles n ≤ 2 and the depth check that `enumerate` asserts) → `enumerate` → `enumperm` → `enumcol`, `make_bound`. `rank(depth, candidates)` gives (score, max, guess, class size) for every next guess, one per symmetry class (`keeping_symmetries`, `too_deep` are shared with `enumerate`). `None` replaces C's `SOLUTIONS`. Criteria compared as tuple `(score, max, convex, rows)`.
- `verify.rs`: plays the candidates through the tree (guesses counted from game start), returns `(errors, summary line)`.
- `situation.rs` (new, no C counterpart): `Situation { guess, response }`, `parse("aabb:10")`, `candidates()` filters codes and reports the first contradicting situation. Notation `10` = 1 X, 0 O (user prefers it over `X---`).
- `interactive.rs` (new): `run` reads commands from stdin; recomputes candidates after every command (server will be stateless the same way).
- `server.rs` (new): delivers the web page `web/` (index.html, style.css, app.js, board.js, favicon.svg; compiled in with `include_str!`, `/api` gives a text help) and the REST interface, with `tiny_http` (only dependency), bound to 127.0.0.1, stateless (`s=aabb:10,abcd:12` on every request), GET `/api/state`, `/api/tree`, `/api/rank`; JSON built by hand with `format!` (no serde, for didactics); `handle(solver, first, url, cache)` is testable without a network. Cache (`HashMap`, key = path + normalized situations (+ `n` for rank), max `CACHE_MAX` = 500 entries, emptied when full) for tree and rank; the start of the game is computed at server start. Requests longer than `URL_MAX` are refused. Target: Raspberry Pi 3B+ behind lighttpd (reverse proxy), see README.
- `web/app.js`: plain JS (functions, `async`/`await` fetch, DOM via `createElement`/`textContent`, no framework); situations kept in `location.hash`; tree as nested `<details>`, "follow" link sets the path as situations. Codes are shown as colored pegs (`codeSpan`/`pegSpan`, a=white b=yellow c=red d=green e=blue f=black, colors only in style.css `.color-a`..`.color-f`); letters stay in the API and the address.
- `web/board.js`: color wheel (6 pegs on a circle, positions in percent) and 4 slots; drag with pointer events (mouse and touch) or tap color then slot, drag out of a slot to empty it; X/O selects (impossible responses disabled); board + response are written as `code:XO` into the input field, Add submits that field (clears the board on success).
- `output.rs`: `table`, `yaml`, `irving`, each returns a `String`.

Response order (index of `children`): `---- O--- OO-- OOO- OOOO X--- XO-- XOO- XOOO XX-- XXO- XXOO XXX- XXXX`; `X` = right color and position, index 13 = the guess was the secret.

The search order matters for which tree wins among equal scores. Keep it identical to C: candidates before other codes, ascending code order, sort guesses by `(estimate, code)`, the column sort in `enumperm`, pruning with `lower >= upper`.

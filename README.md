# mastermind-optimal-solver – an optimal Mastermind solver in Rust

This program computes a strategy for Mastermind (4 positions, 6 colors, colors may repeat) that needs the **smallest possible average number of guesses**, and it proves that no better strategy exists.

| Max. guesses allowed | Total guesses over all 1296 codes | Average |
|---|---|---|
| 6 | 5625 | 4.3403 |
| 5 | 5626 | 4.3410 |

These are the optimal values found by Koyama & Lai (1993). The whole search takes about half a second on a 2023 Core i7 or 3 seconds on a Raspberry Pi 4.

The program is a port of a C program by Arfst Ludwig ([arfst23/Mastermind](https://github.com/arfst23/Mastermind)). It was written to be **read and learned from**: it uses only simple Rust (structs, `Vec`, `for` loops, `enum` with `match`) and keeps the function names of the C version, so both can be compared side by side.

## Getting started

1. Install Rust from [rustup.rs](https://rustup.rs). On Windows, Rust also needs the Microsoft C++ Build Tools; the installer offers to install them.
2. Optional: install [VS Code](https://code.visualstudio.com) with the extension **rust-analyzer**.
3. Clone the repository and run:

```
cargo run --release
```

Always use `--release` for the search. Without it Rust builds without optimization, and the search is about 20 times slower.

Options go after `--`, so that `cargo` passes them on to the program:

```
cargo run --release -- --verify
cargo run --release -- --depth 5 --yaml --out tree.yml
cargo run --release -- -s aabb:10 -s abcd:12
```

| Option | Meaning |
|---|---|
| `--situation`, `-s <code:response>` | a guess already played, e.g. `aabb:10`: the guess `aabb` got 1 peg for right color and position and 0 pegs for right color only. May be repeated. The program checks that the situations fit together and computes the optimal tree for the codes that are left. |
| `--depth`, `-d <n>` | maximum number of guesses, situations included, at least 5 (default 8; for the whole game 6, 7 and 8 give the same tree) |
| `--interactive`, `-I` | analyse a game step by step, see below |
| `--serve` | start the web server for the analysis (see below) |
| `--port <n>` | port of the web server (default 8080) |
| `--yaml`, `-y` | print the tree as YAML |
| `--irving`, `-i` | print the tree in the bracket notation of Irving / Koyama & Lai |
| `--verify`, `-v` | play all 1296 codes (or the codes left after the situations) through the tree and print only a summary |
| `--char`, `-c <c>` | letter for the first color (default `a`; `1` gives digits as in the papers) |
| `--out`, `-o <file>` | write the output to a file |

### Interactive analysis

`cargo run --release -- -I` starts a prompt that shows the situations so far and how many codes are left. Enter situations one by one and look at the game after each one:

```
[1296 codes] > aabb:10
[aabb:10 256 codes] > rank 3
rank guess  avg guesses  max  candidate  equivalent
   1 accd       4.5078    6  yes                95
   2 acdd       4.5273    5  yes                47
   3 acde       4.5312    6  yes                95
... 34 more (rank all)
```

| Command | Meaning |
|---|---|
| `aabb:10` | add a situation (rejected if it contradicts the ones before) |
| `undo` | take back the last situation |
| `list` | the codes that are still possible |
| `tree` | the optimal tree from here, as a table |
| `stats` | the best next guess and the summary of its tree |
| `rank [n]` | the `n` best next guesses (default 20, `rank all` for all): expected number of guesses for the whole game, worst case, whether the guess can be the secret, and how many other codes are just as good by symmetry |
| `help`, `quit` | list of commands, end |

### Web page and REST server

`cargo run --release -- --serve` starts a web server on `http://127.0.0.1:8080` (only this computer can connect). Open this address in the browser to get the analysis page: enter situations, then show the codes that are left, the ranking of the next guesses (click a guess to take it over) or the optimal tree (click a node to open it; "follow" takes the situations of a branch over). The situations are kept in the address, e.g. `http://127.0.0.1:8080/#s=aabb:10,abcd:12`, so a bookmark keeps them.

The page is plain HTML, CSS and JavaScript in the folder `web/`. The files are compiled into the program (`include_str!`), so after changing them the server must be built and started again.

The page uses the REST interface of the server, which offers the same analysis as `-I`. The server keeps no state: every request carries all situations in the parameter `s`, separated by commas. All answers are JSON; invalid or contradicting situations give status 400 and `{"error": "..."}`.

| Request | Answer |
|---|---|
| `GET /api/state?s=aabb:10,abcd:12` | the situations, the number and the list of the codes that are still possible |
| `GET /api/tree?s=aabb:10` | the optimal tree from here and its summary; every node has the guess, the guess number, the number of codes and one child per possible response (`"node"` or `"leaf"`) |
| `GET /api/rank?s=aabb:10&n=20` | the best next guesses (`n=all` for all), as with `rank` in `-I` |

Example: `/api/rank?s=aabb:10&n=1` gives
`{"count":256,"ranking":[{"guess":"accd","average":4.5078,"max":6,"candidate":true,"equivalent":95}],"more":36}`

The server keeps the answers of `/api/tree` and `/api/rank` in a cache (at most 500, emptied when full), so the same situations are computed only once. The answers for the start of the game are computed when the server starts (4 s on a PC, about 80 s on a Raspberry Pi 3B+); the server accepts requests after that. Each request is written as one line to the terminal, with its time and the size of the cache.

### Running on a Raspberry Pi behind lighttpd

The server itself only accepts connections from the same computer (127.0.0.1). To make the page reachable from other computers, a web server in front of it passes the requests on (reverse proxy). This is how it runs on a Raspberry Pi 3B+ (Debian 13, 64 bit) that already serves another web site with lighttpd: lighttpd listens on port 8080 and passes everything to the Mastermind server on port 8081.

```
browser ──► router (port forwarding) ──► ufw ──► lighttpd :8080 ──► mastermind-optimal-solver 127.0.0.1:8081
```

1. **Build** as a normal user (Rust from the Debian package `rustup`; the Pi needs 34 s to build and 51 s for the tests):
   ```
   sudo apt install build-essential git rustup
   rustup default stable
   git clone https://github.com/icare4mm/mastermind-optimal-solver.git
   cd mastermind-optimal-solver
   cargo build --release && cargo test --release
   ```
2. **Install as a systemd service** (as root): a system user without login, the program in `/usr/local/bin`, and the file `/etc/systemd/system/mastermind.service`:
   ```
   useradd --system --no-create-home --shell /usr/sbin/nologin mami
   install -m 755 target/release/mastermind-optimal-solver /usr/local/bin/
   ```
   ```
   [Unit]
   Description=Mastermind analysis server
   After=network.target

   [Service]
   ExecStart=/usr/local/bin/mastermind-optimal-solver --serve --port 8081
   User=mami
   Group=mami
   Restart=on-failure
   RestartSec=5
   NoNewPrivileges=true
   ProtectSystem=strict
   ProtectHome=true
   PrivateTmp=true

   [Install]
   WantedBy=multi-user.target
   ```
   Then `systemctl daemon-reload`, `systemctl enable --now mastermind`. The output of the server: `journalctl -u mastermind -f`.
3. **lighttpd** (as root): the file `/etc/lighttpd/conf-available/50-mastermind.conf`, switched on with `lighty-enable-mod mastermind`, checked with `lighttpd -tt -f /etc/lighttpd/lighttpd.conf`, then `systemctl restart lighttpd`:
   ```
   server.modules += ( "mod_proxy" )

   $SERVER["socket"] == ":8080" {
       server.document-root = "/var/www/empty"   # never the files of the other site
       auth.require = ( )
       proxy.server = ( "" => ( ( "host" => "127.0.0.1", "port" => 8081 ) ) )
   }
   ```
   `auth.require = ( )` switches off a password that the existing site requires for the whole server. The empty folder `/var/www/empty` (create it with `mkdir`) makes sure that port 8080 never delivers the files of the other site, even if the proxy line is wrong. Test: `curl http://127.0.0.1:8080/index.html` must give `{"error":"unknown path /index.html"}` from the Mastermind server.
4. **Firewall:** `ufw allow 8080/tcp comment 'Mastermind analysis'`; for access from the internet, the router forwards an outside port to port 8080 of the Pi.

**Update** after a change in the repository:
```
cd ~/mastermind-optimal-solver && git pull && cargo build --release
sudo install -m 755 target/release/mastermind-optimal-solver /usr/local/bin/
sudo systemctl restart mastermind
```

### Output formats

Responses are written with `X` for "right color at the right position" and `O` for "right color at a wrong position". For example, `XO--` means one `X` and one `O`. There are 14 possible responses.

**Summary** (`--verify`): `dist` shows how many codes are found with 1, 2, 3, … guesses.

```
codes=1296 errors=0 total=5625 max=6 avg=4.3403 dist=1:1,2:8,3:83,4:663,5:539,6:2
```

**Table** (default): one line per node of the strategy tree. Each line shows the node number, which guess this is (the first guess is 1) and the code to guess. After that, each response column shows what to do next:
- `>nnn` means continue at node `nnn`;
- a code means exactly one code is left, so guess it;
- `----` means this response is impossible.

```
           ---- O--- OO-- OOO- OOOO X--- XO-- XOO- XOOO XX-- XXO- XXOO XXX- XXXX
000 1 aabc >001 >002 >003 >004 >005 >006 >007 >008 >009 >010 >011 >012 >013 aabc
001 2 ddef ---- ---- >014 >015 >016 >017 >018 >019 >020 >021 >022 >023 >024 ddef
```

**YAML** (`--yaml`): the same tree, in a format for reading it into other programs. A node is a list with two items: the guess, then a map from each possible response to what follows. That is either a code or another node.

```yaml
---
- aabc
- ----:
    - ddef
    - OO--:
        - deee
        - O---: fffd
```

**Bracket notation** (`--irving`): the notation of Irving (1978), which Koyama & Lai used to publish their strategy. `n` is the number of codes still possible:
- `n(yyyy)`: guess `yyyy`, and the response tells the secret. A `*` means `yyyy` itself cannot be the secret.
- `n(yyyy: …)`: guess `yyyy`. The 14 entries say what follows each response, in the order `OOOO, OOO-, OO--, O---, ----; XOOO, XOO-, XO--, X---; XXOO, XXO-, XX--; XXX-; XXXX`.

```
1296(1123: 2(2311), 44(2345: 0, 6(3412), 10(3612: 1, 0, 0, 0, 0; 1, 1, 2(4211), 0; ...
```

## How it works

**Codes are numbers.** A code with 4 positions and 6 colors is a number from 0 to 1295, written in base 6. For example, `abcd` (colors 0, 1, 2, 3) is 0·216 + 1·36 + 2·6 + 3 = 51.

**Strategy tree.** Every node is a guess, with one child per response. A child is one of three things (`enum Child` in `solution.rs`):
- impossible;
- a single remaining code (a leaf);
- another node.

**Search.** The program builds the tree from the top. For the codes that are still possible, `enumerate` tries every useful guess. `enumperm` builds the subtrees for one guess, one per response. `enumcol` handles one response and either finishes it directly (1 or 2 codes left) or calls `enumerate` again (recursion). The program keeps the best tree, compared by these criteria in order:
1. total number of guesses (the expected case);
2. the worst case;
3. the sum of squared depths (prefers an even distribution);
4. the number of nodes.

**Branch and bound.** Trying every tree would take far too long. Three ideas make the search fast:
- **Lower bound** (`make_bound`): with one more guess, at most 1 code can be found. With two more, at most 13 more, one per response that is not `XXXX`. With three more, at most 13·13 more, and so on. This gives a lower bound on the cost of any set of codes. As soon as the bound for a guess is already worse than the best tree found so far, the guess is dropped without building its tree.
- **Symmetries** (`symmetry.rs`): renaming colors or reordering positions does not change the game. Two guesses that a symmetry maps onto each other give equally good trees, so only one of them is tried. Of the 1296 possible first guesses only 5 really differ: `aaaa aaab aabb aabc abcd`.
- **Good order**: guesses with the best estimate are tried first, so a good tree is found early and the bound can drop many others.

## Source files

The C original by Arfst Ludwig is a single file, `mastermind.c`. The right column lists its functions.

| File | Content | Functions in the original `mastermind.c` |
|---|---|---|
| `src/main.rs` | parameters, command line, program flow | `main` (without command-line options) |
| `src/evaluation.rs` | the response to a guess (`eval`), precomputed for all pairs | `mkeval`, `eval` |
| `src/symmetry.rs` | position and color symmetries (`apply`) | `mksymmetry`, `permutate` |
| `src/solution.rs` | tree, lower bound, search | `mksolution`, `allocsolution`, `freesolution`, `mkbound`, `bound`, `enumerate`, `enumperm`, `enumcol`, `cmpscore` |
| `src/verify.rs` | plays all codes through the tree | – (new) |
| `src/output.rs` | table, YAML and bracket notation | `printperm`, `printrow`, `printsolution` (table only; YAML and bracket notation are new) |

Some things are simpler than in C:
- In C, one integer encodes the three kinds of child through value ranges and a flag bit. Here this is an `enum` with `match`.
- C has its own memory pool for the nodes. Rust frees a tree automatically when it is no longer needed.
- "No solution" is `Option<Node>`, which is `None` or `Some(node)`, instead of a special number.

## Tests

```
cargo test --release
```

The tests check single responses, the symmetries, the lower bound and the output formats. They also run the whole search and compare the summary with the C version: total 5626 with at most 5 guesses and 5625 with at most 6. Each test sits at the end of its source file, in a block marked `#[cfg(test)]`.

## References

- D. E. Knuth: *The Computer as Master Mind.* Journal of Recreational Mathematics 9 (1), 1976–77.
- R. W. Irving: *Towards an Optimum Mastermind Strategy.* Journal of Recreational Mathematics 11 (2), 1978–79.
- E. Neuwirth: *Some Strategies for Mastermind.* Zeitschrift für Operations Research 26, 1982.
- K. Koyama, T. W. Lai: *An Optimal Mastermind Strategy.* Journal of Recreational Mathematics 25 (4), 1993.

## License

GNU General Public License v3.0, like the C original by Arfst Ludwig. See [LICENSE](LICENSE).

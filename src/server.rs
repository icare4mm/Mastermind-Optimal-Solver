// REST server (option --serve): the analysis of interactive.rs over HTTP,
// for the web page. New in the Rust version.
//
// The server delivers the web page (web/index.html, style.css, app.js,
// favicon.svg) at http://127.0.0.1:8080/ and answers the requests of the
// page:
//
// The server keeps no state: every request carries all situations in the
// parameter s, separated by commas, e.g.
//   GET /api/state?s=aabb:10,abcd:12   the codes that are still possible
//   GET /api/tree?s=aabb:10            the optimal tree from here
//   GET /api/rank?s=aabb:10&n=20       the best next guesses ("n=all": all)
// Every answer is JSON. If the situations are invalid or contradict each
// other, the answer has status 400 and the form {"error": "message"}.
//
// The JSON text is built by hand with format!, so you can see exactly
// what is sent. (Larger programs use the library serde_json for this.)
//
// Cache: the same situations always give the same tree and ranking. The
// server keeps the answers of /api/tree and /api/rank, so a second request
// for the same situations is answered at once. This matters on a slow
// computer (Raspberry Pi). The answers for the start of the game are
// computed when the server starts.

use crate::evaluation::pegs_of;
use crate::output::code_text;
use crate::situation;
use crate::situation::{Situation, situation_text};
use crate::solution::{Child, Node, Solver};
use crate::verify::verify;
use crate::RESPONSES;
use std::collections::HashMap;
use std::time::Instant;

// The web page (folder web/). include_str! copies the files into the
// program when it is compiled: the program needs no other files to run.
// After a change in web/ the server must be compiled and started again.
const INDEX_HTML: &str = include_str!("../web/index.html");
const STYLE_CSS: &str = include_str!("../web/style.css");
const APP_JS: &str = include_str!("../web/app.js");
const BOARD_JS: &str = include_str!("../web/board.js");
const FAVICON_SVG: &str = include_str!("../web/favicon.svg");

const HELP: &str = "Mastermind analysis server. Endpoints:
  /api/state?s=aabb:10,abcd:12   the codes that are still possible
  /api/tree?s=aabb:10            the optimal tree from here
  /api/rank?s=aabb:10&n=20       the best next guesses (n=all for all)
";

/// Most answers kept in the cache. When it is full, it is emptied (simple,
/// and limits the memory: a tree from the start of the game has 85 KB,
/// most answers are much smaller).
const CACHE_MAX: usize = 500;

/// Longest URL accepted (8 situations need about 100 characters).
const URL_MAX: usize = 1000;

/// An answer: HTTP status code (200 = OK, 400 = bad request,
/// 404 = not found), content type and text.
/// `#[derive(Clone)]` lets Rust write the function clone() that copies an
/// answer: the cache keeps one copy, the other one is sent.
#[derive(Clone)]
struct Answer {
    status: u16,
    content_type: String,
    body: String,
}

/// Runs the server on 127.0.0.1:`port` until the program is stopped
/// (Ctrl+C). 127.0.0.1 means: only this computer can connect.
pub fn run(solver: &Solver, first: char, port: u16) {
    let address = format!("127.0.0.1:{}", port);
    let server = match tiny_http::Server::http(&address) {
        Ok(server) => server,
        Err(error) => {
            eprintln!("cannot start the server on {}: {}", address, error);
            std::process::exit(1);
        }
    };

    // The cache: URL in a fixed notation (see cache_key) -> answer.
    // A HashMap finds the answer for a key quickly, without searching
    // all entries.
    let mut cache: HashMap<String, Answer> = HashMap::new();

    // Fill the cache with the answers for the start of the game, the
    // requests the page sends most often (rank: as the page asks for it).
    println!("Computing the answers for the start of the game ...");
    let start = Instant::now();
    handle(solver, first, "/api/tree?s=", &mut cache);
    handle(solver, first, "/api/rank?s=&n=20", &mut cache);
    handle(solver, first, "/api/rank?s=&n=all", &mut cache);
    println!("... done ({:.1}s)", start.elapsed().as_secs_f64());

    println!("Server running: open http://{} in the browser (stop with Ctrl+C)", address);

    // Wait for requests and answer them one after the other.
    // (incoming_requests() gives the requests as they arrive; the for loop
    // waits for the next one.)
    for request in server.incoming_requests() {
        let start = Instant::now();
        let url = request.url().to_string();
        let answer = if *request.method() == tiny_http::Method::Get {
            handle(solver, first, &url, &mut cache)
        } else {
            error_answer(405, "only GET is supported")
        };
        // One line per request in the terminal, to see what happens.
        // (A time of 0.0s for a tree or ranking means: from the cache.)
        println!(
            "GET {} -> {} ({:.1}s, cache {})",
            url,
            answer.status,
            start.elapsed().as_secs_f64(),
            cache.len()
        );

        let header = tiny_http::Header::from_bytes("Content-Type", answer.content_type).unwrap();
        let response = tiny_http::Response::from_string(answer.body)
            .with_status_code(answer.status)
            .with_header(header);
        if let Err(error) = request.respond(response) {
            eprintln!("cannot send the answer: {}", error);
        }
    }
}

/// Answers one request. `url` is the path with the parameters,
/// e.g. "/api/tree?s=aabb:10". Answers of /api/tree and /api/rank are
/// taken from `cache` or stored there.
fn handle(solver: &Solver, first: char, url: &str, cache: &mut HashMap<String, Answer>) -> Answer {
    if url.len() > URL_MAX {
        return error_answer(400, "the request is too long");
    }

    // Split the url into the path and the parameters.
    let mut path = url;
    let mut query = "";
    if let Some(position) = url.find('?') {
        path = &url[..position];
        query = &url[position + 1..];
    }
    let situations_text = parameter(query, "s");
    let count_text = parameter(query, "n");

    // The files of the web page, and a short help.
    match path {
        "/" => return file_answer("text/html; charset=utf-8", INDEX_HTML),
        "/style.css" => return file_answer("text/css; charset=utf-8", STYLE_CSS),
        "/app.js" => return file_answer("text/javascript; charset=utf-8", APP_JS),
        "/board.js" => return file_answer("text/javascript; charset=utf-8", BOARD_JS),
        "/favicon.svg" => return file_answer("image/svg+xml", FAVICON_SVG),
        "/api" => return file_answer("text/plain; charset=utf-8", HELP),
        _ => {}
    }
    if path != "/api/state" && path != "/api/tree" && path != "/api/rank" {
        return error_answer(404, &format!("unknown path {}", path));
    }

    // The situations and the codes that are still possible.
    let situations = match parse_situations(&situations_text, first) {
        Ok(situations) => situations,
        Err(message) => return error_answer(400, &message),
    };
    let candidates = match situation::candidates(&solver.evaluation, &situations, first) {
        Ok(candidates) => candidates,
        Err(message) => return error_answer(400, &message),
    };

    // The state is quick to compute: no cache.
    if path == "/api/state" {
        return json_answer(state_json(&situations, &candidates, first));
    }

    // Tree and ranking: from the cache if they were computed before.
    let key = cache_key(path, &situations, &count_text, first);
    if let Some(answer) = cache.get(&key) {
        return answer.clone();
    }
    let answer = compute(solver, first, path, &situations, &candidates, &count_text);
    if answer.status == 200 {
        if cache.len() >= CACHE_MAX {
            cache.clear();
        }
        cache.insert(key, answer.clone());
    }
    answer
}

/// The key of an answer in the cache: the path and the parameters in a
/// fixed notation, e.g. "/api/rank?s=aabb:10,abcd:12&n=20". So
/// "s=aabb:10, abcd:12" and "s=aabb%3A10,abcd:12" find the same answer.
fn cache_key(path: &str, situations: &Vec<Situation>, count_text: &str, first: char) -> String {
    let mut key = format!("{}?s=", path);
    for i in 0..situations.len() {
        if i > 0 {
            key.push(',');
        }
        key.push_str(&situation_text(&situations[i], first));
    }
    if path == "/api/rank" {
        key.push_str(&format!("&n={}", count_text));
    }
    key
}

/// Computes the tree (path "/api/tree") or the ranking ("/api/rank").
/// This is the part that takes time.
fn compute(
    solver: &Solver,
    first: char,
    path: &str,
    situations: &Vec<Situation>,
    candidates: &Vec<usize>,
    count_text: &str,
) -> Answer {
    if path == "/api/tree" {
        match solver.solve_from(situations.len(), candidates) {
            Some(root) => {
                let (_, summary) = verify(&solver.evaluation, &root, candidates, solver.depth_max);
                let mut tree = String::new();
                node_json(&root, first, &mut tree);
                json_answer(format!(
                    "{{\"count\":{},\"summary\":{},\"tree\":{}}}",
                    candidates.len(),
                    json_string(&summary),
                    tree
                ))
            }
            None => {
                let message = format!("no tree finds all codes within {} guesses", solver.depth_max);
                error_answer(400, &message)
            }
        }
    } else {
        // /api/rank
        let mut count = 20;
        if count_text == "all" {
            count = usize::MAX;
        } else if !count_text.is_empty() {
            match count_text.parse() {
                Ok(n) => count = n,
                Err(_) => return error_answer(400, "n must be a number or all"),
            }
        }
        json_answer(rank_json(solver, situations.len(), candidates, count, first))
    }
}

/// A JSON answer with status 200 (OK).
fn json_answer(body: String) -> Answer {
    Answer { status: 200, content_type: "application/json".to_string(), body }
}

/// A fixed text, e.g. a file of the web page.
fn file_answer(content_type: &str, text: &str) -> Answer {
    Answer { status: 200, content_type: content_type.to_string(), body: text.to_string() }
}

/// An error answer: {"error": "message"}.
fn error_answer(status: u16, message: &str) -> Answer {
    Answer {
        status,
        content_type: "application/json".to_string(),
        body: format!("{{\"error\":{}}}", json_string(message)),
    }
}

/// The value of parameter `name` in `query` ("s=aabb:10&n=5"),
/// empty if it is missing.
fn parameter(query: &str, name: &str) -> String {
    for pair in query.split('&') {
        if let Some(position) = pair.find('=') {
            if &pair[..position] == name {
                return percent_decode(&pair[position + 1..]);
            }
        }
    }
    String::new()
}

/// Undoes the encoding of special characters in a URL: the browser may
/// send "aabb%3A10" for "aabb:10" (%3A = the character with code 0x3A).
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            match (hex_value(bytes[i + 1]), hex_value(bytes[i + 2])) {
                (Some(high), Some(low)) => {
                    decoded.push(high * 16 + low);
                    i += 3;
                    continue;
                }
                _ => {} // not %XX: keep the '%'
            }
        }
        decoded.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&decoded).to_string()
}

/// Value of a hexadecimal digit ('0'-'9', 'a'-'f', 'A'-'F').
fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Reads "aabb:10,abcd:12" (empty: no situations).
fn parse_situations(text: &str, first: char) -> Result<Vec<Situation>, String> {
    let mut situations = Vec::new();
    for part in text.split(',') {
        if part.trim().is_empty() {
            continue;
        }
        situations.push(situation::parse(part, first)?); // ? : return the error
    }
    Ok(situations)
}

/// Text as a JSON string: in quotes, with \ and " and control characters
/// escaped.
fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Response as text in the notation "pegs X, pegs O", e.g. "10".
fn response_text(response: usize) -> String {
    let (exact, color_only) = pegs_of(response);
    format!("{}{}", exact, color_only)
}

/// {"situations":["aabb:10"],"count":256,"codes":["accc",...]}
fn state_json(situations: &Vec<Situation>, candidates: &Vec<usize>, first: char) -> String {
    let mut out = String::from("{\"situations\":[");
    for i in 0..situations.len() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&json_string(&situation_text(&situations[i], first)));
    }
    out.push_str(&format!("],\"count\":{},\"codes\":[", candidates.len()));
    for i in 0..candidates.len() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&json_string(&code_text(candidates[i], first)));
    }
    out.push_str("]}");
    out
}

/// Number of codes found in this subtree: every code ends in exactly
/// one leaf.
fn codes_in(node: &Node) -> usize {
    let mut count = 0;
    for response in 0..RESPONSES {
        match &node.children[response] {
            Child::Leaf(_) => count += 1,
            Child::Subtree(subtree) => count += codes_in(subtree),
            Child::Impossible => {}
        }
    }
    count
}

/// A node of the tree as JSON (recursive):
/// {"guess":"acde","number":3,"codes":28,"children":[
///    {"response":"02","codes":5,"node":{...}},
///    {"response":"10","codes":1,"leaf":"caed"}, ...]}
/// number: which guess of the game this is (1 = first guess).
/// Impossible responses are left out.
fn node_json(node: &Node, first: char, out: &mut String) {
    out.push_str(&format!(
        "{{\"guess\":\"{}\",\"number\":{},\"codes\":{},\"children\":[",
        code_text(node.guess, first),
        node.depth + 1,
        codes_in(node)
    ));
    let mut comma = false;
    for response in 0..RESPONSES {
        match &node.children[response] {
            Child::Impossible => continue,
            Child::Leaf(code) => {
                if comma {
                    out.push(',');
                }
                out.push_str(&format!(
                    "{{\"response\":\"{}\",\"codes\":1,\"leaf\":\"{}\"}}",
                    response_text(response),
                    code_text(*code, first)
                ));
            }
            Child::Subtree(subtree) => {
                if comma {
                    out.push(',');
                }
                out.push_str(&format!(
                    "{{\"response\":\"{}\",\"codes\":{},\"node\":",
                    response_text(response),
                    codes_in(subtree)
                ));
                node_json(subtree, first, out);
                out.push('}');
            }
        }
        comma = true;
    }
    out.push_str("]}");
}

/// {"count":256,"ranking":[{"guess":"accd","average":4.5078,"max":6,
///   "candidate":true,"equivalent":95}, ...],"more":17}
/// average: expected number of guesses for the whole game, max: worst case,
/// equivalent: other codes that are just as good (by symmetry),
/// more: entries not sent because of n.
fn rank_json(solver: &Solver, depth: usize, candidates: &Vec<usize>, count: usize, first: char) -> String {
    let ranking = solver.rank(depth, candidates);
    let n = candidates.len();
    let mut out = format!("{{\"count\":{},\"ranking\":[", n);
    let mut sent = 0;
    for i in 0..ranking.len() {
        if i >= count {
            break;
        }
        let (score, max, guess, codes) = ranking[i];
        let mut is_candidate = false;
        for k in 0..n {
            if candidates[k] == guess {
                is_candidate = true;
            }
        }
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"guess\":\"{}\",\"average\":{:.4},\"max\":{},\"candidate\":{},\"equivalent\":{}}}",
            code_text(guess, first),
            (score + n) as f64 / n as f64,
            max + 1,
            is_candidate,
            codes - 1
        ));
        sent += 1;
    }
    out.push_str(&format!("],\"more\":{}}}", ranking.len() - sent));
    out
}

// Tests: run with `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_and_decoding() {
        assert_eq!(parameter("s=aabb%3A10,abcd%3a12&n=5", "s"), "aabb:10,abcd:12");
        assert_eq!(parameter("s=aabb:10&n=5", "n"), "5");
        assert_eq!(parameter("s=aabb:10", "n"), "");
        assert_eq!(percent_decode("100%"), "100%"); // incomplete: kept
    }

    #[test]
    fn json_strings() {
        assert_eq!(json_string("a\"b\\c"), "\"a\\\"b\\\\c\"");
        assert_eq!(json_string("'abcd:31': x"), "\"'abcd:31': x\"");
    }

    #[test]
    fn answers() {
        let solver = Solver::new(8);
        let mut cache = HashMap::new();
        let state = handle(&solver, 'a', "/api/state?s=aabb:10,abcd:12", &mut cache);
        assert_eq!(state.status, 200);
        assert!(state.body.starts_with("{\"situations\":[\"aabb:10\",\"abcd:12\"],\"count\":28,"));
        let tree = handle(&solver, 'a', "/api/tree?s=aabb:10,abcd:12", &mut cache);
        assert!(tree.body.contains("\"tree\":{\"guess\":\"acde\",\"number\":3,\"codes\":28,"));
        let rank = handle(&solver, 'a', "/api/rank?s=aabb:10&n=1", &mut cache);
        assert!(rank.body.contains("\"guess\":\"accd\",\"average\":4.5078,\"max\":6"), "{}", rank.body);
        assert_eq!(handle(&solver, 'a', "/api/state?s=aabb:00,cdef:00", &mut cache).status, 400);
        assert_eq!(handle(&solver, 'a', "/api/state?s=abcd:31", &mut cache).status, 400);
        assert_eq!(handle(&solver, 'a', "/nothing", &mut cache).status, 404);
        let page = handle(&solver, 'a', "/", &mut cache);
        assert!(page.body.contains("<title>Mastermind analysis</title>"));
        assert!(handle(&solver, 'a', "/app.js", &mut cache).content_type.starts_with("text/javascript"));
        assert!(handle(&solver, 'a', "/board.js", &mut cache).body.contains("function buildWheel"));
        let icon = handle(&solver, 'a', "/favicon.svg", &mut cache);
        assert_eq!(icon.content_type, "image/svg+xml");
        assert!(icon.body.starts_with("<svg"));
        let long = format!("/api/state?s={}", "a".repeat(URL_MAX));
        assert_eq!(handle(&solver, 'a', &long, &mut cache).status, 400);
    }

    #[test]
    fn cache() {
        let solver = Solver::new(8);
        let mut cache = HashMap::new();
        // state and errors are not kept
        handle(&solver, 'a', "/api/state?s=aabb:10", &mut cache);
        handle(&solver, 'a', "/api/tree?s=abcd:31", &mut cache);
        assert_eq!(cache.len(), 0);
        // the same situations in another notation: one entry, same answer
        let first = handle(&solver, 'a', "/api/tree?s=aabb:10,abcd:12", &mut cache);
        let second = handle(&solver, 'a', "/api/tree?s=aabb%3A10,%20abcd:12", &mut cache);
        assert_eq!(cache.len(), 1);
        assert_eq!(first.body, second.body);
        assert!(cache.contains_key("/api/tree?s=aabb:10,abcd:12"));
        // the ranking: one entry for each n
        handle(&solver, 'a', "/api/rank?s=aabb:10,abcd:12&n=5", &mut cache);
        handle(&solver, 'a', "/api/rank?s=aabb:10,abcd:12&n=all", &mut cache);
        assert_eq!(cache.len(), 3);
        assert!(cache.contains_key("/api/rank?s=aabb:10,abcd:12&n=all"));
    }
}

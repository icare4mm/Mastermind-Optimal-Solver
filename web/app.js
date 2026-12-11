// Behavior of the Mastermind analysis page (index.html).
//
// The page keeps the list of situations, e.g. ["aabb:10", "abcd:12"].
// The server keeps nothing: every request sends all situations, e.g.
//   /api/state?s=aabb:10,abcd:12
// The situations are also kept in the address (#s=aabb:10,abcd:12),
// so reloading the page or a bookmark keeps them.

let situations = [];

// ---------------------------------------------------------------------------
// Talking to the server

// Asks the server: `path` is e.g. "/api/state", `list` the situations,
// `extra` more parameters (e.g. "&n=20"). Returns the answer as an object.
// If the server answers with an error (status 400), this throws an Error
// with the server's message.
//
// `async` and `await`: fetch() takes a while; `await` waits for the answer
// without blocking the page. A function that uses `await` must be `async`.
async function askServer(path, list, extra) {
  const url = path + "?s=" + encodeURIComponent(list.join(",")) + extra;
  const response = await fetch(url);
  const data = await response.json();
  if (!response.ok) {
    throw new Error(data.error);
  }
  return data;
}

// ---------------------------------------------------------------------------
// Situations

// Adds a situation after the server has checked it.
async function addSituation(text) {
  text = text.trim();
  if (text === "") {
    showMessage("Put a guess on the board first (or type a situation, e.g. aabb:10).");
    return;
  }
  const newList = situations.concat([text]);
  try {
    await askServer("/api/state", newList, "");
  } catch (error) {
    showMessage(error.message);   // invalid or contradicting: not added
    return;
  }
  setSituations(newList);
  clearBoard();   // empties the board and the input field (board.js)
}

// Replaces the situations and shows the new state.
async function setSituations(list) {
  situations = list;
  location.hash = "s=" + situations.join(",");
  showMessage("");
  document.getElementById("result").textContent = "";

  // list of situations
  const ol = document.getElementById("situation-list");
  ol.textContent = "";
  for (let i = 0; i < situations.length; i++) {
    // "aabb:10": the code in bold (see style.css), then the response
    const parts = situations[i].split(":");
    const li = document.createElement("li");
    li.className = "code";
    li.appendChild(codeSpan(parts[0]));
    if (parts.length > 1) {
      li.appendChild(document.createTextNode(":" + parts.slice(1).join(":")));
    }
    ol.appendChild(li);
  }

  // number of codes left
  const status = document.getElementById("status");
  try {
    const state = await askServer("/api/state", situations, "");
    status.textContent = state.count + " codes left";
  } catch (error) {
    status.textContent = "";
    showMessage(error.message);
  }
}

function showMessage(text) {
  document.getElementById("message").textContent = text;
}

// ---------------------------------------------------------------------------
// Analysis

// Shows "computing ..." while the server works, then the answer or an error.
async function showResult(path, extra, show) {
  const result = document.getElementById("result");
  result.textContent = "computing ...";
  try {
    const data = await askServer(path, situations, extra);
    result.textContent = "";
    show(data, result);
  } catch (error) {
    result.textContent = "";
    showMessage(error.message);
  }
}

// The codes that are still possible.
function showCodes(data, result) {
  const p = document.createElement("p");
  p.className = "codes";
  for (let i = 0; i < data.codes.length; i++) {
    p.appendChild(codeSpan(data.codes[i]));
  }
  result.appendChild(p);
}

// Table of the best next guesses. A click on a guess copies it into the
// input field, so only the response is missing.
function showRanking(data, result) {
  const table = document.createElement("table");
  addRow(table, "th", ["rank", "guess", "avg guesses", "max", "candidate", "equivalent"]);
  for (let i = 0; i < data.ranking.length; i++) {
    const entry = data.ranking[i];
    const row = addRow(table, "td", [
      i + 1,
      entry.guess,
      entry.average.toFixed(4),
      entry.max,
      entry.candidate ? "yes" : "no",
      entry.equivalent,
    ]);
    // make the guess clickable
    const cell = row.children[1];
    cell.className = "code";
    cell.textContent = "";
    const link = document.createElement("a");
    link.appendChild(codeSpan(entry.guess));
    link.title = "use this guess (" + entry.guess + ")";
    link.onclick = function () {
      setBoard(entry.guess);   // see board.js
      document.getElementById("board").scrollIntoView();
    };
    cell.appendChild(link);
  }
  result.appendChild(table);

  const note = document.createElement("p");
  note.className = "hint";
  note.textContent =
    "avg guesses: expected number of guesses for the whole game; max: worst case; " +
    "candidate: the guess can be the secret; equivalent: other codes that are just as good (by symmetry)." +
    (data.more > 0 ? " " + data.more + " more guesses not shown." : "");
  result.appendChild(note);
}

// Adds a table row with cells of type `tag` ("th" or "td"); returns the row.
function addRow(table, tag, values) {
  const row = document.createElement("tr");
  for (let i = 0; i < values.length; i++) {
    const cell = document.createElement(tag);
    cell.textContent = values[i];
    row.appendChild(cell);
  }
  table.appendChild(row);
  return row;
}

// The optimal tree, as nested <details> elements that open on a click.
function showTree(data, result) {
  const p = document.createElement("p");
  p.textContent = data.summary;
  p.className = "hint";
  result.appendChild(p);

  const div = document.createElement("div");
  div.className = "tree";
  div.appendChild(treeNode(data.tree, situations, "", true));
  result.appendChild(div);
}

// One node of the tree. `path`: the situations that lead to this node,
// `response`: the response that leads here ("" for the root).
function treeNode(node, path, response, open) {
  const details = document.createElement("details");
  details.open = open;

  const summary = document.createElement("summary");
  if (response !== "") {
    summary.appendChild(responseLabel(response));
  }
  summary.appendChild(document.createTextNode("guess " + node.number + ": "));
  summary.appendChild(codeSpan(node.guess));
  summary.appendChild(document.createTextNode("  (" + node.codes + " codes)"));
  if (response !== "") {
    summary.appendChild(followLink(path));
  }
  details.appendChild(summary);

  // one line per possible response
  const ul = document.createElement("ul");
  for (let i = 0; i < node.children.length; i++) {
    const child = node.children[i];
    const childPath = path.concat([node.guess + ":" + child.response]);
    const li = document.createElement("li");
    if (child.node !== undefined) {
      li.appendChild(treeNode(child.node, childPath, child.response, false));
    } else if (child.response === "40") {
      li.appendChild(responseLabel(child.response));
      const span = document.createElement("span");
      span.className = "found";
      span.textContent = "found";
      li.appendChild(span);
    } else {
      li.appendChild(responseLabel(child.response));
      li.appendChild(document.createTextNode("guess " + (node.number + 1) + ": "));
      li.appendChild(codeSpan(child.leaf));
      li.appendChild(document.createTextNode("  (the only code left)"));
      li.appendChild(followLink(childPath));
    }
    ul.appendChild(li);
  }
  details.appendChild(ul);
  return details;
}

// A code like "acde" as four colored pegs. The letters stay in the
// background: the server and the address use them, the page shows colors
// (a = white, b = yellow, c = red, d = green, e = blue, f = black; the
// colors themselves are in style.css, classes color-a to color-f).
// Moving the mouse over the pegs shows the letters (title = tooltip).
function codeSpan(code) {
  const span = document.createElement("span");
  span.className = "code";
  span.title = code;
  for (let i = 0; i < code.length; i++) {
    span.appendChild(pegSpan(code[i]));
  }
  return span;
}

// One peg of color `letter` ("a" to "f").
function pegSpan(letter) {
  const peg = document.createElement("span");
  peg.className = "peg color-" + letter;
  return peg;
}

function responseLabel(response) {
  const span = document.createElement("span");
  span.className = "response";
  span.textContent = response;
  return span;
}

// Link that takes the situations of this branch over.
function followLink(path) {
  const link = document.createElement("a");
  link.className = "follow";
  link.href = "#";
  link.textContent = "follow";
  link.title = "take " + path.join(" ") + " as situations";
  link.onclick = function (event) {
    event.preventDefault();   // do not open/close the <details>, do not jump
    setSituations(path);
    window.scrollTo(0, 0);
  };
  return link;
}

// ---------------------------------------------------------------------------
// Start: connect the buttons, read the situations from the address.

document.getElementById("add-form").onsubmit = function (event) {
  event.preventDefault();   // do not reload the page
  addSituation(document.getElementById("situation-input").value);
};
// Tab in the empty input field takes the example text (placeholder) over
// as real input. In a field that is not empty, Tab works as usual
// (it moves on to the next button).
document.getElementById("situation-input").onkeydown = function (event) {
  const input = event.target;
  if (event.key === "Tab" && !event.shiftKey && input.value === "") {
    event.preventDefault();   // stay in the field
    input.value = input.placeholder;
  }
};
document.getElementById("undo-button").onclick = function () {
  setSituations(situations.slice(0, situations.length - 1));
};
document.getElementById("reset-button").onclick = function () {
  setSituations([]);
};
document.getElementById("codes-button").onclick = function () {
  showResult("/api/state", "", showCodes);
};
document.getElementById("rank-button").onclick = function () {
  const count = document.getElementById("rank-count").value;
  showResult("/api/rank", "&n=" + count, showRanking);
};
document.getElementById("tree-button").onclick = function () {
  showResult("/api/tree", "", showTree);
};

let start = [];
if (location.hash.startsWith("#s=") && location.hash.length > 3) {
  start = decodeURIComponent(location.hash.substring(3)).split(",");
}
setSituations(start);

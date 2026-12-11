// The board of the page: the six colors in a circle (the "wheel") and the
// four slots of the guess. A color is put into a slot in two ways:
//   - drag it from the wheel onto a slot (mouse or finger), or
//   - tap (click) it in the wheel, then tap the slot.
// A color in a slot can be dragged onto another slot (it moves there) or
// out of the board (the slot is empty again). A tap on a filled slot with
// no color chosen empties the slot, too.
// Below the slots, a list gives the response (X and O). The board and the
// response are written into the input field as text ("acde:12").
//
// Dragging uses "pointer events": one kind of event for mouse, finger and
// pen (pointerdown, pointermove, pointerup). The older HTML5 drag and drop
// (draggable, dragstart, drop) does not work with fingers on phones.
// Taps are found with the same events: a press without moving is a tap.
//
// The colors are letters as everywhere else ("a" = white ... "f" = black);
// the slots keep their letter in slot.dataset.letter ("" = empty).

const LETTERS = ["a", "b", "c", "d", "e", "f"];
const COLOR_NAMES = ["white", "yellow", "red", "green", "blue", "black"];

// Distance in pixels the pointer must move before a press counts as dragging.
const DRAG_DISTANCE = 5;

let chosen = "";   // color chosen by a tap, "" = none

// While the pointer is pressed: what is going on. null = nothing.
//   source   the element pressed: a peg in the wheel or a slot
//   letter   its color ("" for an empty slot)
//   startX, startY   where the press started
//   peg      the peg that follows the pointer (null until it moves)
let press = null;

// ---------------------------------------------------------------------------
// Building the board

// Puts the six colors on a circle. Color i sits at the angle i * 60 degrees,
// starting at the top and going clockwise. With the angle w, a point on a
// circle with radius r around the center (cx, cy) is
//   x = cx + r * sin(w),  y = cy - r * cos(w)
// (y grows downward on the screen, hence the minus).
// All lengths are in percent of the size of the wheel (a square, see
// style.css), so the circle fits at every size.
function buildWheel() {
  const wheel = document.getElementById("wheel");
  const peg = 26;               // diameter of a peg: 26 % of the wheel
  const r = (100 - peg) / 2;    // radius of the circle of the centers
  for (let i = 0; i < LETTERS.length; i++) {
    const w = i * 60 * Math.PI / 180;   // degrees -> radians
    const x = 50 + r * Math.sin(w);
    const y = 50 - r * Math.cos(w);
    const span = pegSpan(LETTERS[i]);   // pegSpan: see app.js
    span.title = COLOR_NAMES[i] + " (" + LETTERS[i] + ")";
    span.dataset.letter = LETTERS[i];
    span.style.left = (x - peg / 2) + "%";
    span.style.top = (y - peg / 2) + "%";
    span.style.width = peg + "%";
    span.style.height = peg + "%";
    span.onpointerdown = pointerDown;
    wheel.appendChild(span);
  }
}

// The four empty slots.
function buildSlots() {
  const slots = document.getElementById("slots");
  for (let i = 0; i < 4; i++) {
    const slot = document.createElement("span");
    slot.className = "slot";
    slot.dataset.letter = "";
    slot.onpointerdown = pointerDown;
    slots.appendChild(slot);
  }
}

// ---------------------------------------------------------------------------
// Pressing, dragging, releasing (for the wheel and the slots)

// The pointer goes down on a peg of the wheel or on a slot.
function pointerDown(event) {
  event.preventDefault();   // no text selection, no scrolling
  const source = event.currentTarget;
  press = {
    source: source,
    letter: source.dataset.letter,
    startX: event.clientX,
    startY: event.clientY,
    peg: null,
  };
  // All further pointer events go to this element, even when the pointer
  // has left it ("capture").
  source.setPointerCapture(event.pointerId);
  source.onpointermove = pointerMove;
  source.onpointerup = pointerUp;
  source.onpointercancel = pointerUp;   // e.g. the browser took over
}

// The pointer moves. Once it has moved far enough, a peg of the pressed
// color follows it; a slot it was taken from is empty now.
function pointerMove(event) {
  if (press === null || press.letter === "") {
    return;   // nothing pressed, or an empty slot: nothing to drag
  }
  if (press.peg === null) {
    if (distance(event) < DRAG_DISTANCE) {
      return;
    }
    press.peg = pegSpan(press.letter);
    press.peg.classList.add("big", "dragged");
    document.body.appendChild(press.peg);
    if (press.source.classList.contains("slot")) {
      setSlot(press.source, "");   // the color is taken out of the slot
    }
  }
  // The center of the peg follows the pointer.
  const half = press.peg.offsetWidth / 2;
  press.peg.style.left = (event.clientX - half) + "px";
  press.peg.style.top = (event.clientY - half) + "px";
}

// The pointer goes up: the end of a drag or a tap.
function pointerUp(event) {
  if (press === null) {
    return;
  }
  const source = press.source;
  source.onpointermove = null;
  source.onpointerup = null;
  source.onpointercancel = null;

  if (press.peg !== null) {
    // A drag: on a slot, the slot gets the color. Elsewhere the color is
    // just gone (from a slot: dragged out of the board).
    press.peg.remove();
    // Which element is under the pointer? (The dragged peg is gone, so it
    // does not hide the slot.)
    const target = document.elementFromPoint(event.clientX, event.clientY);
    if (target !== null && target.classList.contains("slot")) {
      setSlot(target, press.letter);
    }
  } else if (distance(event) >= DRAG_DISTANCE) {
    // Pressed on an empty slot and moved away: neither a drag nor a tap.
  } else if (source.classList.contains("slot")) {
    // A tap on a slot: put the chosen color in, or, with no color chosen,
    // empty the slot.
    setSlot(source, chosen);
  } else {
    // A tap on the wheel: choose this color (a second tap: unchoose).
    choose(chosen === press.letter ? "" : press.letter);
  }
  press = null;
}

// How far the pointer is from where the press started (in pixels, along
// x plus along y: simpler than the straight line, and good enough here).
function distance(event) {
  return Math.abs(event.clientX - press.startX) + Math.abs(event.clientY - press.startY);
}

// Marks the color `letter` in the wheel as chosen ("" = none).
function choose(letter) {
  chosen = letter;
  const pegs = document.getElementById("wheel").children;
  for (let i = 0; i < pegs.length; i++) {
    pegs[i].classList.toggle("chosen", pegs[i].dataset.letter === letter);
  }
}

// ---------------------------------------------------------------------------
// The guess on the board

// Gives the slot the color `letter` ("" = empty).
function setSlot(slot, letter) {
  slot.dataset.letter = letter;
  slot.className = letter === "" ? "slot" : "slot peg big color-" + letter;
  boardChanged();
}

// Puts the code (e.g. "acde") on the board.
function setBoard(code) {
  const slots = document.getElementById("slots").children;
  for (let i = 0; i < slots.length; i++) {
    slots[i].dataset.letter = code[i];
    slots[i].className = "slot peg big color-" + code[i];
  }
  boardChanged();
}

// Empties the board, sets the response to 0 0, empties the input field.
function clearBoard() {
  const slots = document.getElementById("slots").children;
  for (let i = 0; i < slots.length; i++) {
    slots[i].dataset.letter = "";
    slots[i].className = "slot";
  }
  choose("");
  document.getElementById("response-select").value = "00";
  boardChanged();
}

// ---------------------------------------------------------------------------
// The response

// Fills the list with the possible responses "XO", e.g. "12" = 1 X, 2 O.
// X + O can be at most 4 (there are only 4 pegs), and X = 3 with O = 1 is
// impossible (if 3 pegs are right, the 4th cannot be right at another
// place). "40" is left out: the secret is found, nothing to analyze.
// That gives 13 responses: 00 01 02 03 04 10 11 12 13 20 21 22 30.
function buildResponses() {
  const select = document.getElementById("response-select");
  for (let x = 0; x <= 3; x++) {
    for (let o = 0; x + o <= 4; o++) {
      if (x === 3 && o === 1) {
        continue;
      }
      const option = document.createElement("option");
      option.value = "" + x + o;
      option.textContent = x + "" + o + "  " + responsePegs(x, o);
      select.appendChild(option);
    }
  }
}

// The code on the board, e.g. "acde"; "" if a slot is still empty.
function boardCode() {
  const slots = document.getElementById("slots").children;
  let code = "";
  for (let i = 0; i < slots.length; i++) {
    if (slots[i].dataset.letter === "") {
      return "";
    }
    code += slots[i].dataset.letter;
  }
  return code;
}

// The response as pegs of the game: x black and o white circles,
// e.g. "●○○" for 12; "–" for 00. (A list entry can only show text, no
// HTML; these circles are characters of Unicode: U+25CF and U+25CB.)
function responsePegs(x, o) {
  if (x + o === 0) {
    return "–";
  }
  return "●".repeat(x) + "○".repeat(o);
}

// The board and the response as text in the input field, e.g. "acde:12"
// (Add then sends the field, see app.js). If a slot is still empty, the
// field is empty, so it never shows a code that is not on the board.
function boardChanged() {
  const code = boardCode();
  const input = document.getElementById("situation-input");
  if (code !== "") {
    input.value = code + ":" + document.getElementById("response-select").value;
  } else {
    input.value = "";
  }
}

buildWheel();
buildSlots();
buildResponses();
// The button "Clear" is not on the page any more (see index.html); the
// board is still cleared after Add (clearBoard, called in app.js).
// document.getElementById("clear-button").onclick = clearBoard;
document.getElementById("response-select").onchange = boardChanged;

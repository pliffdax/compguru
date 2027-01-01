// The wheel. Its words come from the tool, and all here is only drawn.
"use strict";

const words = {
  code: ["Code", "Код"],
  gray: ["Gray", "Грея"],
  binary: ["Binary", "Двійковий"],
  digits: ["Digits", "Розрядів"],
  wheel: ["The wheel", "Диск"],
  turn: [
    "Turn the wheel with the mouse or with the arrow keys. What stands under the line is read.",
    "Крутіть диск мишею або стрілками. Датчики читають те, що під рискою.",
  ],
  number: ["Number", "Число"],
  border: ["Border", "Межа"],
  and: ["and", "і"],
  one: [
    "Only one digit changes here. The sensors show one neighbour or the other, and never anything else.",
    "Тут змінюється лише один розряд. Датчики покажуть одного сусіда або іншого, і нічого більше.",
  ],
  many: [
    "% digits change here at once. The sensors never switch in the same moment, so for a while they may show any of # numbers, even ~.",
    "Тут одразу змінюється кілька розрядів: %. Датчики ніколи не перемикаються водночас, тож якусь мить можуть показати будь-яке з # чисел, навіть ~.",
  ],
  add: ["Add the circuit", "Додати схему"],
  addFor: [
    "It makes a binary number of what the wheel shows.",
    "Вона робить двійкове число з того, що показує диск.",
  ],
  save: ["Save the picture", "Зберегти малюнок"],
};
const t = (name) => words[name][kit.language === "en" ? 0 : 1];

/** `turn` is a part of a whole one. What was kept may come from another version of
 * this page, so it is looked at first. */
const now = { digits: 4, code: "gray", turn: 7 / 16 };
{
  const { digits, code, turn } = kit.kept ?? {};
  if ([2, 3, 4, 5, 6].includes(digits)) now.digits = digits;
  if (["gray", "binary"].includes(code)) now.code = code;
  if (turn >= 0 && turn < 1) now.turn = turn;
}
/** The words of both codes. Until the tool has answered they are those of before. */
let table = null;
const count = () => table.gray.length;
/** The place under the line: 2.5 is the middle of sector 2. */
const place = () => now.turn * count();

const make = (tag, more = {}, ...inside) => {
  const element = Object.assign(document.createElement(tag), more);
  element.append(...inside);
  return element;
};

// What does not change ---------------------------------------------------------
const wheel = make("div", { id: "wheel", tabIndex: 0, role: "slider" });
const side = make("div", { id: "side" });
const main = make("main", {}, wheel, side);
document.body.append(main);

const choice = (name, all, field) => {
  const group = make("fieldset", { className: "field" });
  const label = make("legend", { textContent: t(name) });
  const row = make("div", { className: "choice" });
  for (const [value, text] of all) {
    const input = make("input", {
      type: "radio",
      name,
      checked: now[field] === value,
      onchange: () => change({ [field]: value }),
    });
    row.append(make("label", {}, input, make("span", { textContent: text })));
  }
  group.append(label, row);
  return group;
};
const read = make("p", { id: "read" });
const shown = make("p", { id: "word" });
const told = make("p", { id: "told" });
const trouble = make("p", { className: "warning", role: "alert" });
/** One after another, and the second click of a double one does nothing. */
let busy = false;
const press =
  (act) =>
  async ({ detail }) => {
    if (busy || detail > 1 || !table) return;
    busy = true;
    trouble.textContent = "";
    try {
      await act();
    } catch (e) {
      trouble.textContent = e.message;
    }
    busy = false;
  };

/** Anew for another language. */
function build() {
  wheel.ariaLabel = t("wheel");
  const codes = ["gray", "binary"].map((code) => [code, t(code)]);
  const digits = [2, 3, 4, 5, 6].map((n) => [n, String(n)]);
  const add = make("button", {
    className: "button",
    textContent: t("add"),
    onclick: press(async () =>
      kit.add(await kit.ask("circuit", { digits: now.digits })),
    ),
  });
  const save = make("button", {
    className: "button",
    textContent: t("save"),
    onclick: press(() => kit.save("wheel.svg", picture())),
  });
  side.replaceChildren(
    choice("code", codes, "code"),
    choice("digits", digits, "digits"),
    make("div", { id: "reading" }, read, shown, told),
    make(
      "div",
      { id: "acts" },
      make("div", { className: "row" }, add, save),
      make("p", { className: "hint", textContent: t("addFor") }),
      trouble,
    ),
    make("p", { className: "hint", textContent: t("turn") }),
  );
}

// The drawing ------------------------------------------------------------------
const size = 600;
const [inner, outer] = [70, 262];

const point = (radius, sector, count) => {
  const angle = (sector / count) * 2 * Math.PI;
  const x = radius * Math.sin(angle);
  return `${x.toFixed(2)} ${(-radius * Math.cos(angle)).toFixed(2)}`;
};
/** A part of a ring from one sector to before another one. */
const arc = (from, to, near, far, count) => {
  const large = to - from > count / 2 ? 1 : 0;
  const a = (radius, sector, sweep) =>
    `A${radius} ${radius} 0 ${large} ${sweep} ${point(radius, sector, count)}`;
  return `M${point(near, from, count)}L${point(far, from, count)}${a(far, to, 1)}L${point(near, to, count)}${a(near, from, 0)}Z`;
};
/** The rings with their numbers. The highest digit is the innermost. */
function rings() {
  const all = table[now.code];
  const count = all.length;
  const digits = all[0].length;
  const wide = (outer - inner) / digits;
  let dark = "";
  let lines = "";
  for (let digit = 0; digit < digits; digit++) {
    const near = inner + digit * wide;
    lines += `<circle r="${near.toFixed(2)}"/>`;
    for (let k = 0; k < count; k++) {
      const is = (i) => all[(i + count) % count][digit] === "1";
      if (!is(k) || is(k - 1)) continue;
      let end = k + 1;
      while (is(end)) end++;
      dark += arc(k, end, near, near + wide, count);
    }
  }
  lines += `<circle r="${outer}"/>`;
  const letter = count > 32 ? 11 : count > 16 ? 13 : 16;
  const numbers = all.map((_, k) => {
    const turn = (((k + 0.5) / count) * 360).toFixed(2);
    return `<text transform="rotate(${turn}) translate(0 ${-outer - 10})">${k}</text>`;
  });
  return `<path class="dark" d="${dark}"/><g class="lines">${lines}</g><g class="numbers" font-size="${letter}">${numbers.join("")}</g>`;
}
const line = `<path class="sensor" d="M0 ${-inner + 8}V${-outer - 30}"/>`;
const svg = (inside) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${-size / 2} ${-size / 2} ${size} ${size}">${inside}</svg>`;
const turned = () => `rotate(${(-now.turn * 360).toFixed(3)})`;
/** For a document: on white, and with colours of its own. */
const picture = () =>
  svg(
    `<style>.dark{fill:#222}.lines{fill:none;stroke:#222}.numbers{font-family:sans-serif;text-anchor:middle;fill:#222}.sensor{stroke:#a8562a;stroke-width:3}</style><rect x="${-size / 2}" y="${-size / 2}" width="${size}" height="${size}" fill="#fff"/><g transform="${turned()}">${rings()}</g>${line}`,
  );

// What is read -----------------------------------------------------------------
/** So near to a border that the sensors do not agree, in parts of a sector. */
const near = 0.07;

function look() {
  const all = table[now.code];
  const count = all.length;
  wheel.querySelector("#turning").setAttribute("transform", turned());
  const at = place();
  const edge = Math.round(at);
  const on = Math.abs(at - edge) < near;
  const [b, a] = on
    ? [edge % count, (edge - 1 + count) % count]
    : [Math.floor(at) % count, Math.floor(at) % count];
  read.textContent = on
    ? `${t("border")}: ${a} ${t("and")} ${b}`
    : `${t("number")}: ${b}`;
  const differ = [...all[b]].map((digit, i) => digit !== all[a][i]);
  shown.replaceChildren(
    ...[...all[b]].map((digit, i) =>
      differ[i] ? make("em", { textContent: "?" }) : digit,
    ),
  );
  const many = differ.filter(Boolean).length;
  told.textContent = !on
    ? ""
    : many === 1
      ? t("one")
      : t("many")
          .replace("%", many)
          .replace("#", 2 ** many)
          .replace("~", farthest(all, a, b));
  wheel.ariaValueMin = 0;
  wheel.ariaValueMax = count - 1;
  wheel.ariaValueNow = b;
  wheel.ariaValueText = `${read.textContent} ${shown.textContent}`;
}
/** Of the numbers that may be read on the border of two, the one that is most wrong. */
function farthest(all, a, b) {
  const may = (word) =>
    [...word].every((digit, i) => digit === all[a][i] || digit === all[b][i]);
  const wrong = (n) => Math.min(Math.abs(n - a), Math.abs(n - b));
  return all.reduce(
    (most, word, n) => (may(word) && wrong(n) > wrong(most) ? n : most),
    a,
  );
}

function draw() {
  wheel.innerHTML = svg(`<g id="turning">${rings()}</g>${line}`);
  look();
}
function turn(to) {
  now.turn = to - Math.floor(to);
  kit.keep(now);
  look();
}
let asked = null;
async function change(next) {
  // Whatever was asked before is for other digits.
  asked?.abort();
  Object.assign(now, next);
  kit.keep(now);
  if (table?.gray[0].length !== now.digits) {
    asked = new AbortController();
    const { signal } = asked;
    try {
      table = await kit.ask("words", { digits: now.digits }, { signal });
    } catch (e) {
      if (!signal.aborted) trouble.textContent = e.message;
      return;
    }
  }
  draw();
}

// The hand ---------------------------------------------------------------------
const angle = ({ clientX, clientY }) => {
  const box = wheel.firstElementChild.getBoundingClientRect();
  const x = clientX - box.left - box.width / 2;
  return Math.atan2(clientY - box.top - box.height / 2, x) / (2 * Math.PI);
};
wheel.onpointerdown = (e) => {
  if (e.button || !table) return;
  const [from, before] = [angle(e), now.turn];
  wheel.setPointerCapture(e.pointerId);
  wheel.onpointermove = (e) => turn(before - (angle(e) - from));
};
wheel.onlostpointercapture = () => (wheel.onpointermove = null);
wheel.onkeydown = (e) => {
  const step = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[
    e.key
  ];
  if (!step || !table) return;
  e.preventDefault();
  // From the middle of a sector to its border and on.
  turn((Math.round(place() * 2) + step) / 2 / count());
};

let language = kit.language;
kit.onlook = () => {
  if (language === kit.language) return;
  language = kit.language;
  build();
  if (table) look();
};
build();
void change({});

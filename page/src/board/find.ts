import { groups, whole } from "./families";

/** What is compared: no case, no apostrophe of any kind. */
const plain = (s: string) =>
  whole(s)
    .toLowerCase()
    .replace(/['’‘ʼ`´]/g, "")
    .split(/[\s.,]+/)
    .filter(Boolean);
/** `І-НЕ` is found by `і-не` and by `не`. */
const parts = (...texts: string[]) =>
  texts.flatMap(plain).flatMap((w) => [w, ...w.split("-").filter(Boolean)]);

/** The same word for one and for many: `лічильник` and `лічильники`. */
const ending = /(?<=.{3})(?:ів|їв|ей|[иі]й|[ая]|е|es|[иіїоуьюs]|(?<=[a-z])e)$/u;
const stem = (w: string) => w.replace(ending, "");
/** They join other words: `вхід або вихід`. Alone each is an element. */
const joining = new Set("і й та або чи and or a".split(" "));

const signal = parts(
  "вхід входи вихід виходи сигнал ім’я назва підпис",
  "input output signal name",
);
const meant = (...texts: string[]) =>
  parts(...texts).filter((w) => !joining.has(w));
const headings = groups.map((g) => ({
  names: g.name.map((n) => meant(n)),
  words: meant(...g.name, g.search ?? ""),
}));
const elements = new Map(
  groups
    .flatMap((g) => g.families)
    .map((f) => [f, parts(...f.name, f.sign, f.id, f.search ?? "")]),
);
const known = new Set([...signal, ...headings.flatMap((h) => h.words), ...elements.values()].flat().map(stem)); // prettier-ignore

/** Without the sizes in `2І-НЕ` and `CT8`. `D-тригер` is two words. */
function wantedOf(typed: string) {
  const words = plain(typed)
    .map((w) => w.replace(/^\d+(?=\p{L})|(?<=\p{L}{2})\d+$/gu, ""))
    .flatMap((w) => (known.has(stem(w)) ? [w] : w.split("-")))
    .filter(Boolean);
  return words.length > 1 ? words.filter((w) => !/^\d+$/.test(w)) : words;
}

/**
 * What the typed words mean in the list of elements. Each of them has to be or
 * to begin a word of a name, of a sign or of the heading above. A heading
 * brings all of its elements, unless some of them are named: `лічильник` is
 * not a register, although it stands under `Регістри й лічильник`. Words that
 * only join others count when all of them together mean something: `і-або`.
 */
export function find(typed: string) {
  const words = wantedOf(typed);
  const found = among(words);
  const named = words.filter((w) => !joining.has(w));
  const nothing = !found.signal && !found.groups.length;
  return nothing && named.length ? among(named) : found;
}

function among(wanted: string[]) {
  const has = (words: string[]) => (w: string) =>
    words.some((x) =>
      known.has(stem(w)) ? stem(x) === stem(w) : x.startsWith(w),
    );
  const all = (words: string[]) => wanted.every(has(words));
  const stems = new Set(wanted.map(stem));
  const found = groups.map((g, i) => {
    const { names, words } = headings[i];
    const near = g.families.filter((f) =>
      all([...(elements.get(f) ?? []), ...words]),
    );
    const named = near.filter((f) => wanted.some(has(elements.get(f) ?? [])));
    const whole =
      names.some((name) => name.every((w) => stems.has(stem(w)))) ||
      (wanted.length > 1 && all(words));
    return { ...g, families: named.length && !whole ? named : near };
  });
  return {
    /** Whether an input or an output of the circuit is looked for. */
    signal: all(signal),
    groups: found.filter((g) => g.families.length),
    /** The same for an element that the person has made. */
    own: (name: string) =>
      wanted.every((w) => parts(name).some((x) => x.startsWith(w))),
  };
}

import { known } from "./families";

/** A cell of the sheet, or how far from another one. */
export type Point = [x: number, y: number];
export type Wire = [x: number, y: number, x: number, y: number];

export interface Leg {
  label: string;
  /** Cells below the top of the element. */
  row: number;
  circle: number;
  slash: number;
}
/** How an element looks, as AFDK keeps it. */
export interface Shape {
  left_lines: [string, number][];
  right_lines: [string, number][];
  left: Leg[];
  right: Leg[];
  fields: number;
  column: number;
  size: Point;
  title: string;
}
/** What a person can change in an element besides its inverters. */
export interface Setting {
  delays?: string[];
  waves?: number;
  words?: number;
  width?: number;
  /** The words are ones until somebody writes them. */
  ones?: boolean;
  inputs?: number;
  outputs?: number;
}
export interface Part {
  shape: Shape;
  setting: Setting;
}
export type Parts = ReadonlyMap<string, Part>;

/** What one output of a clock does. */
export type Wave = [low: number, high: number, phase: number];

export interface Item {
  id?: string;
  part: string;
  at: Point;
  /** Legs with an inverter, from 1: the left side, then the right one. */
  inverted?: number[];
  delays?: number[];
  waves?: Wave[];
  words?: number[];
  products?: { rows: string[]; inverted: string };
}
export interface Name {
  name: string;
  at: Point;
  shift?: Point;
}
export interface Press {
  at: number;
  signal: string;
  value: boolean;
}
export interface Own {
  key: string;
  name: string;
  /** What its author says of it, and where it lies in the library. */
  note?: string;
  folder?: string[];
  shape: Shape;
  /** The legs of a circuit by their IDs, which stay when their names change. */
  legs?: string[];
  /** What it does. The core reads it, and the page only looks what it is. */
  body?: unknown;
}
/** Before the ID of a circuit of the project, in the key of an element. */
export const here = "here/";
/** Before the IDs of a library and of its circuit. */
export const shelved = "library/";
/** Whether a circuit stands behind the element, and not only a part. */
export const linked = (key: string) =>
  key.startsWith(here) || key.startsWith(shelved);
/** A circuit is asked for by its ID, and one of a library by the whole key. */
export const circuitBehind = (key: string) =>
  key.startsWith(here) ? key.slice(here.length) : key;
export const keyOfCircuit = (circuit: string) =>
  circuit.startsWith(shelved) ? circuit : `${here}${circuit}`;

/** Whether an element is an automaton of AFDK, whose graph is inside of it. */
export function folded({ library }: Pick<Board, "library">, key: string) {
  const own = library.find((o) => o.key === key);
  const { model } = (own?.body ?? {}) as { model?: [object, unknown] };
  return Boolean(model && "Automaton" in model[0]);
}

/** A library of the project, with those that lie in it. */
export interface Shelf {
  id: string;
  name: string;
  /** Nothing if its author has not given it one, or has gone on since. */
  version: string | null;
  author: string;
  licence: string;
  elements: { key: string; name: string; note: string; folder: string[] }[];
  libraries: Shelf[];
}
/** An element out of a library of AFDK, for the list. */
export interface Brought {
  key: string;
  name: string;
  /** What is written inside of it. */
  title: string;
  note?: string;
  folder?: string[];
}
export interface Board {
  elements: Item[];
  wires: Wire[];
  names: Name[];
  library: Own[];
  table: string[];
  diagram: string[];
  presses: Press[];
  time: number;
  /** By how many percent a delay may differ from what is written. */
  spread: number;
  /** Which of the possible deviations are taken. */
  chance: number;
  /** Elements answer at once, whatever their delays are. */
  instant: boolean;
  /** A gate lets a pulse through that is shorter than its delay. */
  pulses: boolean;
  /** How many inputs one output may feed. 0 is any number. */
  load: number;
}

export const empty: Board = {
  elements: [],
  wires: [],
  names: [],
  library: [],
  table: [],
  diagram: [],
  presses: [],
  time: 0,
  spread: 0,
  chance: 0,
  instant: false,
  pulses: false,
  load: 0,
};
/**
 * AFDK lets a programmable array invert an output inside, and its leg can have
 * an inverter as well. On the sheet there is one inversion, the circle.
 */
const insideOut = (item: Item) => item.products?.inverted.includes("1");
function circledOnce(item: Item): Item {
  const { products, inverted = [] } = item;
  if (!products || !insideOut(item)) return item;
  const [inputs, outputs] = known(item.part)?.sizes ?? [];
  if (!inputs || !outputs) return item;
  // The outputs come after the inputs and CS, the highest one first.
  const inside = [...products.inverted.padStart(outputs, "0")].flatMap(
    (c, k) => (c === "1" ? [inputs + 2 + k] : []),
  );
  const once = [
    ...inverted.filter((n) => !inside.includes(n)),
    ...inside.filter((n) => !inverted.includes(n)),
  ].sort((a, b) => a - b);
  return { ...item, inverted: once, products: { ...products, inverted: "" } };
}
/** What the core gives leaves out all that is empty. */
export function boardOf(input: Partial<Board>): Board {
  const board = { ...empty, ...input };
  // The list stays the same one when nothing changes in it.
  return board.elements.some(insideOut)
    ? { ...board, elements: board.elements.map(circledOnce) }
    : board;
}
/** The name of a leg to read. The core knows `-1` of a counter by its hyphen. */
export const legible = (label: string) => label.replace("-", "−");

/** Whether a leg has a circle. An inverter takes away the one of its element. */
export const circled = (leg: Leg, number: number, inverted?: number[]) =>
  Boolean(leg.circle) !== Boolean(inverted?.includes(number));

/** Numbers of the chosen elements, wires and names. */
export interface Choice {
  elements: ReadonlySet<number>;
  wires: ReadonlySet<number>;
  names: ReadonlySet<number>;
}
export const nothing: Choice = {
  elements: new Set(),
  wires: new Set(),
  names: new Set(),
};
export const count = (c: Choice) =>
  c.elements.size + c.wires.size + c.names.size;
export const choice = (c: Partial<Record<keyof Choice, Iterable<number>>>) => ({
  elements: new Set(c.elements),
  wires: new Set(c.wires),
  names: new Set(c.names),
});

/** What the keys with the arrows say. */
export const arrows: Partial<Record<string, Point>> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

export const id = ([x, y]: Point) => `${x} ${y}`;
export const same = (a: Point, b: Point) => a[0] === b[0] && a[1] === b[1];
export const plus = (a: Point, b: Point): Point => [a[0] + b[0], a[1] + b[1]];
export const from = (w: Wire): Point => [w[0], w[1]];
export const to = (w: Wire): Point => [w[2], w[3]];

/** Where the legs of an element end, in the order of their numbers. */
export const ends = ({ left, right, size }: Shape, [x, y]: Point): Point[] => [
  ...left.map((l): Point => [x - 1, y + l.row]),
  ...right.map((l): Point => [x + size[0] + 1, y + l.row]),
];
export const legsOf = (board: Board, parts: Parts): Point[][] =>
  board.elements.map((e) => {
    const part = parts.get(e.part);
    return part ? ends(part.shape, e.at) : [];
  });

/**
 * Where each leg of an element is when it gets another size or other legs, by
 * their numbers from 0. `W` stays `W`, and the digits keep their order.
 */
export function sameLegs(old: Shape, now: Shape): (number | undefined)[] {
  const named = (legs: Leg[]) => {
    const seen = new Map<string, number>();
    return legs.map(({ label }) => {
      const name = label.replace(/\d+$/, "");
      const n = seen.get(name) ?? 0;
      seen.set(name, n + 1);
      return `${name} ${n}`;
    });
  };
  const side = (was: Leg[], is: Leg[], first: number) => {
    const all = named(is);
    return named(was).map((name) => {
      const at = all.indexOf(name);
      return at < 0 ? undefined : first + at;
    });
  };
  return [
    ...side(old.left, now.left, 0),
    ...side(old.right, now.right, now.left.length),
  ];
}

/**
 * The part of the sheet that a name takes, with the digit beside it. The core
 * knows the same places (`names.rs`) when it opens a file of AFDK.
 */
export function labelOf({
  name,
  at,
  shift: [dx, dy] = [0, 0],
}: Name): [x0: number, y0: number, x1: number, y1: number] {
  const long = name.length * 0.55;
  const side = dy ? 0 : Math.sign(dx);
  const [x, y] = side ? at : plus(at, [dx, dy]);
  const [left, right] = side
    ? [0.3, 1.6 + long].map((n) => n * side).sort((a, b) => a - b)
    : [-long / 2, long / 2 + 1.3];
  return [x + left, y - 0.5, x + right, y + 0.5];
}

/** Where more than two ends of lines and legs meet. */
export function joints(board: Board, legs: Point[][]): Point[] {
  const times = new Map<string, [Point, number]>();
  for (const p of [
    ...board.wires.flatMap((w) => [from(w), to(w)]),
    ...legs.flat(),
  ]) {
    const now = times.get(id(p));
    if (now) now[1]++;
    else times.set(id(p), [p, 1]);
  }
  return [...times.values()].filter(([, n]) => n > 2).map(([p]) => p);
}

/** Whether a line goes through a cell, its ends included. */
export function through([a, b, c, d]: Wire, [x, y]: Point): boolean {
  const inside =
    x >= Math.min(a, c) &&
    x <= Math.max(a, c) &&
    y >= Math.min(b, d) &&
    y <= Math.max(b, d);
  return inside && (c - a) * (y - b) === (d - b) * (x - a);
}

/** The points without needless ones on a straight line. */
export function corners(points: Point[]): Point[] {
  const kept: Point[] = [];
  for (const p of points) {
    const [a, b] = [kept.at(-2), kept.at(-1)];
    if (b && same(b, p)) continue;
    const straight =
      a &&
      b &&
      (b[0] - a[0]) * (p[1] - b[1]) === (b[1] - a[1]) * (p[0] - b[0]) &&
      (b[0] - a[0]) * (p[0] - b[0]) + (b[1] - a[1]) * (p[1] - b[1]) > 0;
    if (straight) kept.pop();
    kept.push(p);
  }
  return kept;
}

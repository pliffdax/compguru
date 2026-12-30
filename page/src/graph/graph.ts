import type { Point } from "../board/sheet";

export type Kind = "begin" | "end" | "operation" | "condition";
export interface Block {
  id: string;
  is: Kind;
  /** The left top corner, in cells. */
  at: Point;
  text?: string;
  /** The block after it. Of a condition, that at 1. */
  next?: string;
  /** That of a condition at 0. */
  other?: string;
}
export interface Graph {
  type: "mealy" | "moore";
  /** The flip-flops of the formulas. D if nothing is said. */
  trigger?: "d" | "t" | "jk";
  /** From R to the outputs and from C to them. 1 and 1 if nothing is said. */
  delays?: [number, number];
  blocks: Block[];
}
/** What the core has found in a graph. */
export interface Machine {
  faults: { code: string; block?: string; name?: string; mild: boolean }[];
  inputs: string[];
  outputs: string[];
  /** For each state the block where it is. */
  states: string[];
  /** The code of each state, the highest digit first. */
  codes: string[];
  steps: Step[];
}
export interface Step {
  from: number;
  to: number;
  /** For each input `1`, `0` or `-`. */
  when: string;
  out: string[];
  /** The inputs of the flip-flops that must be 1 for it. */
  set: string[];
  /** The lines that it goes along, from the state to the next one. */
  way: Way;
}
/** Lines one after another, each by the block and the exit that it leaves. */
export type Way = [block: string, exit: Exit][];
export interface Paths {
  /** From the begin to an end. */
  whole: Way[];
  circles: Way[];
  /** There are more than anybody goes through. */
  more: boolean;
}
/** What the graph shows, and by which row of the panel. */
export interface Lit {
  row: string;
  way: Way;
}
/** A product: names of digits, each as it is or inverted. */
export type Term = [name: string, value: boolean][];
/** A sum of products. Without any it is 0, and an empty product is 1. */
export interface Formula {
  name: string;
  /** One product for each transition that needs it. Nothing if it is longer
   * than anybody reads. */
  full: Term[] | null;
  least: Term[] | null;
  /** Whether nobody can write it shorter. */
  exact: boolean;
}
export interface Functions {
  triggers: Formula[];
  outputs: Formula[];
}
export type Exit = "next" | "other";
/** A block, or the line that begins at one of its exits. */
export interface Picked {
  block: string;
  exit?: Exit;
}

/** Every block has the size that it has in AFDK. */
export const size: Point = [8, 4];
/** From one block to the next one under it. */
const row = size[1] + 2;
const column = size[0] + 2;

export const exitsOf = ({ is }: Block): Exit[] =>
  is === "end" ? [] : is === "condition" ? ["next", "other"] : ["next"];
export const door = ({ at: [x, y] }: Block): Point => [x + size[0] / 2, y];
/** Where a line begins, and to which side it goes. */
export const wayOut = (
  { is, at: [x, y] }: Block,
  exit: Exit,
): [Point, Point] =>
  is !== "condition"
    ? [
        [x + size[0] / 2, y + size[1]],
        [0, 1],
      ]
    : exit === "next"
      ? [
          [x + size[0], y + size[1] / 2],
          [1, 0],
        ]
      : [
          [x, y + size[1] / 2],
          [-1, 0],
        ];

const letters = "abcdefghijkmnpqrstuvwxyz23456789";
const newId = () =>
  Array.from(crypto.getRandomValues(new Uint8Array(8)), (n) => letters[n & 31]).join(""); // prettier-ignore

const covers = (a: Point, b: Point) =>
  Math.abs(a[0] - b[0]) < column && Math.abs(a[1] - b[1]) < row;
export const changed = (
  graph: Graph,
  id: string,
  part: Partial<Block>,
): Graph => ({
  ...graph,
  blocks: graph.blocks.map((b) => (b.id === id ? { ...b, ...part } : b)),
});

/** All blocks from a row on go down, but not the one that they make room for. */
const lowered = (graph: Graph, from: number, by: number, but: string[]) => ({
  ...graph,
  blocks: graph.blocks.map((b) =>
    b.at[1] >= from && !but.includes(b.id)
      ? { ...b, at: [b.at[0], b.at[1] + by] as Point }
      : b,
  ),
});

/**
 * A new block in the line that is picked, or after the block that is picked.
 * Without any it comes under all others and nothing leads to it.
 */
export function added(
  graph: Graph,
  is: Kind,
  picked: Picked | null,
): { graph: Graph; id: string } {
  const id = newId();
  const from = graph.blocks.find((b) => b.id === picked?.block);
  const exits = from ? exitsOf(from) : [];
  if (!from || !exits.length) {
    const low = Math.max(-row, ...graph.blocks.map((b) => b.at[1]));
    const x = graph.blocks.at(0)?.at[0] ?? 0;
    const block: Block = { id, is, at: [x, low + row] };
    return { graph: { ...graph, blocks: [...graph.blocks, block] }, id };
  }
  const exit = picked?.exit ?? exits.find((e) => !from[e]) ?? "next";
  const to = graph.blocks.find((b) => b.id === from[exit]);
  const [x, y] = from.at;
  const under: Point = [x, y + row];
  const beside: Point = [x + column, y + row - 2];
  const at =
    from.is === "condition" && exit === "next" && to?.at[0] !== x
      ? beside
      : under;
  let next = graph;
  if (graph.blocks.some((b) => covers(b.at, at)))
    next = lowered(graph, at[1] - 1, row, [from.id]);
  // The line still goes down after it.
  const then = next.blocks.find((b) => b.id === to?.id);
  if (then && then.at[1] > y && then.at[1] < at[1] + row)
    next = lowered(next, then.at[1], at[1] + row - then.at[1], [from.id]);
  // A branch of a condition comes together with the other one. A condition goes
  // on at 0, and what comes next is done at 1.
  const goes = to?.id ?? from[exit === "next" ? "other" : "next"];
  const block: Block = {
    ...{ id, is, at },
    ...(is === "operation" && { next: goes }),
    ...(is === "condition" && { other: goes }),
  };
  next = changed(next, from.id, { [exit]: id });
  return { graph: { ...next, blocks: [...next.blocks, block] }, id };
}

/** The lines to a block that goes lead to the one after it. */
export function removed(graph: Graph, { block, exit }: Picked): Graph {
  if (exit) return changed(graph, block, { [exit]: undefined });
  const gone = graph.blocks.find((b) => b.id === block);
  if (!gone || gone.is === "begin") return graph;
  const after = [gone.next, gone.other].find((id) => id && id !== block);
  const to = (id?: string) => (id === block ? after : id);
  return {
    ...graph,
    blocks: graph.blocks
      .filter((b) => b !== gone)
      .map((b) => ({ ...b, next: to(b.next), other: to(b.other) })),
  };
}

/** The block at a point, if a line can lead to it. */
export const blockAt = (graph: Graph, [x, y]: Point): Block | undefined =>
  graph.blocks.findLast(
    ({ at }) =>
      x >= at[0] && x <= at[0] + size[0] && y >= at[1] - 1 && y <= at[1] + size[1], // prettier-ignore
  );

const middle = ({ at: [x, y] }: Block): Point => [
  x + size[0] / 2,
  y + size[1] / 2,
];
/** The blocks that a line can lead to, as one reads the sheet. */
const targets = ({ blocks }: Graph): Block[] =>
  blocks
    .filter((b) => b.is !== "begin")
    .sort((a, b) => a.at[1] - b.at[1] || a.at[0] - b.at[0]);

/** Where the keyboard begins to look for the end of a line: where it leads now,
 * or at the block that is next to go to. */
export function firstAim(
  graph: Graph,
  from: Block,
  exit: Exit,
): Block | undefined {
  const all = targets(graph);
  const below = all.filter((b) => b.at[1] > from.at[1]);
  return (
    all.find((b) => b.id === from[exit]) ??
    nearest(below, middle(from)) ??
    all.at(0)
  );
}
const nearest = (all: Block[], [x, y]: Point) =>
  all
    .map((b) => {
      const [bx, by] = middle(b);
      return { b, far: Math.hypot(bx - x, by - y) };
    })
    .sort((a, b) => a.far - b.far)
    .at(0)?.b;

/** The next block in a direction, or the same one if there is none. */
export function aimBeside(graph: Graph, from: Block, [dx, dy]: Point): Block {
  const [x, y] = middle(from);
  const all = targets(graph).flatMap((b) => {
    const [bx, by] = middle(b);
    const ahead = (bx - x) * dx + (by - y) * dy;
    const aside = Math.abs((bx - x) * dy) + Math.abs((by - y) * dx);
    // What is more to the side than ahead lies in another direction.
    return b.id !== from.id && ahead > 0 && aside <= 2 * ahead
      ? [{ b, far: ahead + 2 * aside }]
      : [];
  });
  return all.sort((a, b) => a.far - b.far).at(0)?.b ?? from;
}
/** The next one of all, so that there is a way to every block. */
export function aimAfter(graph: Graph, from: Block, by: 1 | -1): Block {
  const all = targets(graph);
  const i = all.findIndex((b) => b.id === from.id);
  return all.at((i + by) % all.length) ?? from;
}

/** The text in one or two rows, cut where it is too long. */
export function rowsOf(text: string, long = 14): string[] {
  const cut = (s: string) => (s.length > long ? `${s.slice(0, long - 1)}…` : s); // prettier-ignore
  if (text.length <= long) return text ? [text] : [];
  const words = text.split(/(?<=[,\s])/);
  let first = "";
  while (words.length > 1 && (first + words[0]).trim().length <= long)
    first += words.shift();
  return first ? [first.trim(), cut(words.join("").trim())] : [cut(text)];
}

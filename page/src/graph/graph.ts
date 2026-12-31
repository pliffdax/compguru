import type { Point } from "../board/sheet";

export type Kind = "begin" | "end" | "operation" | "condition";
/** Where a line leaves a condition. The upper corner is its door. */
export type Corner = "right" | "left" | "down";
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
  /** Where the lines of a condition begin: that at 1 and that at 0. On the
   * right and on the left if nothing is said. */
  corners?: [Corner, Corner];
}
export interface Graph {
  type: "mealy" | "moore";
  /** The flip-flops of the formulas. D if nothing is said. */
  trigger?: "d" | "t" | "jk" | "rs";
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
/** The transition from one state to another with these values of the inputs. */
export const stepOf = (
  { steps }: Machine,
  from: number,
  to: number,
  on: (input: number) => string,
): Step | undefined =>
  steps.find(
    (s) =>
      s.from === from &&
      s.to === to &&
      [...s.when].every((w, i) => w === "-" || w === on(i)),
  );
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
  /** S and R may both be 1, for codes that no state has. */
  clash: boolean;
}
export type Exit = "next" | "other";
/** The way of a line over the sheet, from an exit to the block it leads to. */
export interface Line {
  block: string;
  exit: Exit;
  points: Point[];
}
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

export const hasText = ({ is }: Pick<Block, "is">) =>
  is === "operation" || is === "condition";
export const exitsOf = ({ is }: Block): Exit[] =>
  is === "end" ? [] : is === "condition" ? ["next", "other"] : ["next"];
export const door = ({ at: [x, y] }: Pick<Block, "at">): Point => [
  x + size[0] / 2,
  y,
];
const usual: [Corner, Corner] = ["right", "left"];
/** What is done at 1 stands beside, and it goes on under the condition. */
const fresh: [Corner, Corner] = ["right", "down"];
export const cornerOf = ({ is, corners = usual }: Block, exit: Exit): Corner =>
  is === "condition" ? corners[exit === "next" ? 0 : 1] : "down";
/** Where a line begins, and to which side it goes. */
export const wayOut = (block: Block, exit: Exit): [Point, Point] =>
  corner(block, cornerOf(block, exit));
export const corner = ({ at: [x, y] }: Block, at: Corner): [Point, Point] =>
  at === "down"
    ? [
        [x + size[0] / 2, y + size[1]],
        [0, 1],
      ]
    : at === "right"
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

const without = (graph: Graph, id: string): Graph => ({
  ...graph,
  blocks: graph.blocks.filter((b) => b.id !== id),
});
/** The one that stands lowest on the sheet. */
const lowest = (blocks: Block[]) =>
  blocks.reduce<Block | undefined>(
    (a, b) => (a && a.at[1] >= b.at[1] ? a : b),
    undefined,
  );
const leadsTo = (graph: Graph, id: string) =>
  graph.blocks.some((b) => b.id !== id && (b.next === id || b.other === id));
const openOf = (block: Block) => exitsOf(block).find((e) => !block[e]);

/** The exit of a condition through which it goes on: the lower one, or that at
 * 0. What comes next is done at the other one. */
const mainOf = (block: Block): Exit =>
  block.is === "condition" && cornerOf(block, "next") !== "down"
    ? "other"
    : "next";
/** An open exit of a block leads on. */
const goingOn = (block: Block, to?: string): Block => {
  const main = mainOf(block);
  const exit = block.is === "end" || block[main] ? openOf(block) : main;
  return exit && to ? { ...block, [exit]: to } : block;
};

/** Where a block stands that comes after an exit: under it, or beside it. */
const spotAt = ({ at: [x, y] }: Block, side: Corner): Point =>
  side === "down"
    ? [x, y + row]
    : [x + (side === "left" ? -column : column), y + row - 2];

/** Where the branch of an open exit comes together with the other one: at the
 * block under the condition, or after those that stand beside it. */
function meeting(graph: Graph, from: Block, exit: Exit): string | undefined {
  const find = (id?: string) => graph.blocks.find((b) => b.id === id);
  const first = find(from[exit === "next" ? "other" : "next"]);
  const inColumn = (a: Block, b: Block) => Math.abs(a.at[0] - b.at[0]) < size[0]; // prettier-ignore
  if (!first || first.is === "end" || inColumn(first, from)) return first?.id;
  const seen = new Set([from.id]);
  let then: Block | undefined = first;
  while (then && then.is !== "end" && inColumn(then, first)) {
    if (seen.has(then.id)) return undefined;
    seen.add(then.id);
    then = find(then[onward(then)]);
  }
  return then && !seen.has(then.id) ? then.id : undefined;
}
const leadsOn = (block: Block, to?: string) =>
  to !== undefined && (block.next === to || block.other === to);

/** What a block at a place leads to goes down, so that the line does too. */
function under(graph: Graph, from: Block, at: Point, to?: string): Graph {
  const then = graph.blocks.find((b) => b.id === to)?.at[1];
  const low = at[1] + row;
  return then !== undefined && then > from.at[1] && then < low
    ? lowered(graph, then, low - then, [from.id])
    : graph;
}

/**
 * A block in the line of an exit. It stays where it has been put, if there is
 * room for it, and comes under or beside the block before it otherwise. A
 * `place` is made for it.
 */
function joined(
  graph: Graph,
  block: Block,
  { from, exit }: { from: Block; exit: Exit },
  put?: Point,
  place = false,
): Graph {
  const rest = without(graph, block.id);
  const to = rest.blocks.find((b) => b.id === from[exit]);
  const goes = to?.id ?? meeting(rest, from, exit);
  const led = goingOn(block, goes);
  const isFree = (at: Point) => !rest.blocks.some((b) => covers(b.at, at));
  let next = rest;
  let at = put;
  if (!at || (!place && !isFree(at))) {
    at = spotAt(from, cornerOf(from, exit));
    if (!isFree(at)) next = lowered(rest, at[1] - 1, row, [from.id]);
    place = true;
  }
  // The line still goes down after it.
  if (place && leadsOn(led, goes)) next = under(next, from, at, goes);
  next = changed(next, from.id, { [exit]: block.id });
  const own = { ...led, at };
  return apart({ ...next, blocks: [...next.blocks, own] }, own);
}
/** A block that has come to lie on another one goes beside it. */
const apart = (graph: Graph, block: Block): Graph =>
  graph.blocks.some(
    ({ id, at: [x, y] }) =>
      id !== block.id &&
      Math.abs(x - block.at[0]) < size[0] &&
      Math.abs(y - block.at[1]) < size[1],
  )
    ? settled(graph, block)
    : graph;

/** A block between an end and all lines that lead there. */
function beforeEnd(graph: Graph, block: Block, end: Block): Graph {
  const above: Point = [end.at[0], end.at[1] - row];
  const isFree = !graph.blocks.some((b) => covers(b.at, above));
  const at = isFree ? above : end.at;
  const { blocks } = isFree ? graph : lowered(graph, end.at[1], row, []);
  const to = (id?: string) => (id === end.id ? block.id : id);
  const own = goingOn({ ...block, at }, end.id);
  const rest = blocks.map((b) => ({ ...b, next: to(b.next), other: to(b.other) })); // prettier-ignore
  return apart({ ...graph, blocks: [...rest, own] }, own);
}

/**
 * A new block in the line that is picked, or after the block that is picked.
 * Without any it comes before the end, and where nothing leads to an end it
 * goes on from an open exit.
 */
export function added(
  graph: Graph,
  is: Kind,
  picked: Picked | null,
  id = newId(),
): { graph: Graph; id: string } {
  const block: Block = { ...freshBlock(is), id };
  const from = graph.blocks.find((b) => b.id === picked?.block);
  if (from && exitsOf(from).length) {
    const exit = picked?.exit ?? openOf(from) ?? "next";
    return { graph: joined(graph, block, { from, exit }), id };
  }
  const end = from ?? lowest(graph.blocks.filter((b) => b.is === "end" && leadsTo(graph, b.id))); // prettier-ignore
  if (end && is !== "end") return { graph: beforeEnd(graph, block, end), id };
  const last = lowest(graph.blocks.filter(openOf));
  const exit = last && openOf(last);
  if (exit) return { graph: joined(graph, block, { from: last, exit }), id };
  const low = Math.max(-row, ...graph.blocks.map((b) => b.at[1]));
  const at: Point = [graph.blocks.at(0)?.at[0] ?? 0, low + row];
  return { graph: { ...graph, blocks: [...graph.blocks, { ...block, at }] }, id }; // prettier-ignore
}

export const freshBlock = (is: Kind): Block => ({
  id: newId(),
  is,
  at: [0, 0],
  ...(is === "condition" && { corners: fresh }),
});
/** Whether a line may take the block in: nothing leads to it yet. */
export const isLoose = (graph: Graph, block: Block): boolean =>
  block.is !== "begin" && !leadsTo(graph, block.id);

/** All blocks that come after a block. */
function after(graph: Graph, block: Block): Set<string> {
  const all = new Set<string>();
  const next = [block];
  for (let b = next.pop(); b; b = next.pop())
    for (const id of [b.next, b.other]) {
      const to = graph.blocks.find((o) => o.id === id);
      if (!to || all.has(to.id)) continue;
      all.add(to.id);
      next.push(to);
    }
  return all;
}

/** Whether a block leads to where a line goes, also when the line is gone. */
const leadsThere = (
  graph: Graph,
  block: Block,
  { block: of, exit }: Pick<Line, "block" | "exit">,
  to: string,
) => after(changed(graph, of, { [exit]: undefined }), block).has(to);

/** How near to a line a block must come that has its place already. */
const close = 1.5;

/**
 * The line that a block lies on: the one that comes closest to its middle. A
 * block that nothing leads to must lead on to where the line goes, or have an
 * exit that still can. One that has its place leaves it, so it must lie on the
 * line with its middle.
 */
export function lineUnder(
  graph: Graph,
  lines: Line[],
  block: Block,
): Line | undefined {
  const [x, y] = middle(block);
  const loose = isLoose(graph, block);
  if (!loose && !hasText(block)) return undefined;
  const behind = branchOf(graph, block);
  const takes = !loose || block.is === "end" || openOf(block) !== undefined;
  const all = lines.flatMap((line) => {
    const to = graph.blocks.find((b) => b.id === line.block)?.[line.exit];
    if (line.block === block.id || to === block.id) return [];
    if (behind.has(line.block)) return [];
    if (!(takes || (to && leadsThere(graph, block, line, to)))) return [];
    const far = line.points.slice(1).map(([bx, by], i) => {
      const [ax, ay] = line.points[i];
      const near = (n: number, a: number, b: number) =>
        Math.max(Math.min(a, b), Math.min(Math.max(a, b), n)) - n;
      const [dx, dy] = [near(x, ax, bx), near(y, ay, by)];
      const far = Math.hypot(dx, dy);
      const on = loose
        ? Math.abs(dx) < size[0] / 2 && Math.abs(dy) < size[1] / 2
        : far <= close;
      return on ? far : Infinity;
    });
    const least = Math.min(...far);
    return least < Infinity ? [{ line, least }] : [];
  });
  return all.sort((a, b) => a.least - b.least).at(0)?.line;
}

/** The exit through which it goes on now, and not back to itself. */
const onward = (block: Block): Exit => {
  const main = mainOf(block);
  const aside = main === "next" ? "other" : "next";
  const leads = (exit: Exit) => block[exit] && block[exit] !== block.id;
  return leads(main) || !leads(aside) ? main : aside;
};

/** The graph as if a block had never been in its line, and the block without
 * the line that led on from it. A branch of a condition goes along. */
function taken(graph: Graph, block: Block): { graph: Graph; block: Block } {
  const exit = onward(block);
  const then = block[exit] === block.id ? undefined : block[exit];
  const to = (id?: string) => (id === block.id ? then : id);
  return {
    graph: {
      ...graph,
      blocks: graph.blocks.map((b) =>
        b.id === block.id ? b : { ...b, next: to(b.next), other: to(b.other) },
      ),
    },
    block: { ...block, [exit]: undefined },
  };
}

/** What only the branch of a condition leads to. The condition cannot go
 * there, for nothing would lead to it any more. */
function branchOf(graph: Graph, block: Block): Set<string> {
  if (block.is !== "condition") return new Set();
  const led = ({ blocks }: Graph) => {
    const begin = blocks.find((b) => b.is === "begin");
    return begin ? after({ ...graph, blocks }, begin) : new Set<string>();
  };
  const left = led(taken(graph, block).graph);
  return new Set([...led(graph)].filter((id) => !left.has(id)));
}

/** A block has been put down on a line. */
export function dropped(graph: Graph, block: Block, line: Line): Graph {
  const own = isLoose(graph, block) ? { graph, block } : taken(graph, block);
  const from = own.graph.blocks.find((b) => b.id === line.block);
  return from
    ? joined(own.graph, own.block, { from, exit: line.exit }, block.at)
    : graph;
}

/** The block that another one lies on with its middle, if it can come after
 * it, or before it if that is an end. */
export function blockUnder(graph: Graph, block: Block): Block | undefined {
  if (!hasText(block) && !isLoose(graph, block)) return undefined;
  const on = blockAt(without(graph, block.id), middle(block));
  if (!on || branchOf(graph, block).has(on.id)) return undefined;
  // What came after it must still have a way to it.
  const exit = openOf(on) ?? "next";
  const to = on.is === "end" ? on.id : on[exit];
  const full = isLoose(graph, block) && block.is !== "end" && !openOf(block);
  return full && to && !leadsThere(graph, block, { block: on.id, exit }, to)
    ? undefined
    : on;
}

/** A block has been put down on another one. */
export function droppedOn(graph: Graph, block: Block, on: Block): Graph {
  const known = graph.blocks.some((b) => b.id === block.id);
  const own =
    known && !isLoose(graph, block) ? taken(graph, block) : { graph, block };
  const rest = without(own.graph, block.id);
  const from = rest.blocks.find((b) => b.id === on.id);
  if (!from) return graph;
  if (from.is === "end")
    return block.is === "end" ? graph : beforeEnd(rest, own.block, from);
  return joined(rest, own.block, { from, exit: openOf(from) ?? "next" });
}

/** The place nearest to where a block was put that no other block needs. */
export function settled(graph: Graph, block: Block): Graph {
  const others = without(graph, block.id).blocks;
  const isFree = (at: Point) => !others.some((b) => meets(b.at, at));
  const [x, y] = block.at;
  let best: Point | undefined;
  let least = isFree(block.at) ? 0 : Infinity;
  if (least)
    for (let dy = -reach; dy <= reach; dy++)
      for (let dx = -reach; dx <= reach; dx++) {
        const far = Math.hypot(dx, dy);
        if (far >= least || !isFree([x + dx, y + dy])) continue;
        least = far;
        best = [x + dx, y + dy];
      }
  return changed(graph, block.id, { at: best ?? block.at });
}
const reach = 24;
/** Whether no line has room between two blocks. */
const meets = (a: Point, b: Point) =>
  Math.abs(a[0] - b[0]) <= size[0] && Math.abs(a[1] - b[1]) <= size[1] + 1;

/** The beginning of a line has been put on a corner of its condition. A free
 * corner takes it, and from that of the other line it leads on at the other
 * digit. */
export function begun(
  graph: Graph,
  from: Block,
  exit: Exit,
  at: Corner,
): Graph {
  const both: [Corner, Corner] = [cornerOf(from, "next"), cornerOf(from, "other")]; // prettier-ignore
  if (both[exit === "next" ? 0 : 1] === at) return graph;
  if (both.includes(at))
    return changed(graph, from.id, { next: from.other, other: from.next });
  const corners: [Corner, Corner] =
    exit === "next" ? [at, both[1]] : [both[0], at];
  return changed(graph, from.id, {
    corners: corners.every((c, i) => c === usual[i]) ? undefined : corners,
  });
}
/** The corner of a block near a point, where a line can begin. */
export const cornerAt = (block: Block, [x, y]: Point): Corner | undefined =>
  block.is === "condition"
    ? (["right", "down", "left"] as const).find((c) => {
        const [[cx, cy]] = corner(block, c);
        return Math.hypot(cx - x, cy - y) <= 1.6;
      })
    : undefined;

/** A place beside or under a condition, where a block comes after an exit. */
export interface Place {
  block: string;
  exit: Exit;
  side: Corner;
  at: Point;
  /** The block is the first one at this exit already, and keeps its lines. */
  own: boolean;
}

/** What there is a way to without one line of a condition. */
function reached(graph: Graph, from: Block, exit: Exit): Set<string> {
  const rest = changed(graph, from.id, { [exit]: undefined });
  const starts = rest.blocks.filter((b) => b.is === "begin" || b.id === from.id); // prettier-ignore
  return new Set(starts.flatMap((b) => [b.id, ...after(rest, b)]));
}

/** The places of a condition for a block. A side without a line takes that of
 * the block, or one that has no block of its own yet. */
function placesOf(graph: Graph, block: Block, id: string): Place[] {
  const loose = isLoose(graph, block);
  const rest = loose ? graph : taken(graph, block).graph;
  const from = rest.blocks.find((b) => b.id === id);
  const now = graph.blocks.find((b) => b.id === id);
  if (!from || !now) return [];
  const others = without(rest, block.id).blocks;
  const both: Exit[] = ["other", "next"];
  const own = both.find(
    (e) => now[e] === block.id && !reached(graph, now, e).has(block.id),
  );
  const takes = !loose || block.is === "end" || openOf(block) !== undefined;
  const open = both.filter((e) => {
    const to = others.find((b) => b.id === from[e]);
    return (
      !to ||
      (((to.is === "end" && block.is !== "end") ||
        reached(rest, from, e).has(to.id)) &&
        (takes || leadsThere(rest, block, { block: id, exit: e }, to.id)))
    );
  });
  const free =
    open.find((e) => !from[e]) ??
    open.find((e) => cornerOf(from, e) === "down") ??
    open.at(0);
  return (["left", "right", "down"] as const).flatMap((side): Place[] => {
    const used = both.find((e) => cornerOf(from, e) === side);
    const exit =
      used && used !== own ? open.find((e) => e === used) : (own ?? free);
    if (!exit) return [];
    const isOwn = exit === own;
    const to = isOwn ? block[onward(block)] : (from[exit] ?? meeting(rest, from, exit)); // prettier-ignore
    const makes = isOwn || leadsOn(goingOn(loose ? block : taken(graph, block).block, to), to); // prettier-ignore
    const [x, y] = spotAt(from, side);
    // What it leads to makes room for it, and nothing else does.
    const isFree = (at: Point) =>
      !others.some((b) =>
        makes && b.id === to && b.at[1] > from.at[1]
          ? lies(b.at, at)
          : covers(b.at, at),
      );
    const rows = side === "down" ? [0] : [0, 1, 2, 3];
    const at = rows.map((n): Point => [x, y + n * row]).find(isFree);
    return at ? [{ block: id, exit, side, at, own: isOwn }] : [];
  });
}
const lies = (a: Point, b: Point) =>
  Math.abs(a[0] - b[0]) < size[0] && Math.abs(a[1] - b[1]) < size[1];

/**
 * The places of the condition that a block is near to, and the one that it goes
 * to when it is let go. `sure` if it lies there and not only close to it. One
 * that has its lines must lie there, for they change.
 */
export function placesUnder(
  graph: Graph,
  block: Block,
  was?: Point,
): { all: Place[]; to?: Place; sure: boolean } {
  const none = { all: [], sure: false };
  if (block.is === "begin") return none;
  const loose = isLoose(graph, block);
  if (!loose && !hasText(block)) return none;
  const behind = branchOf(graph, block);
  const far = (at: Point, from = block.at) =>
    Math.hypot(at[0] - from[0], at[1] - from[1]);
  const near = graph.blocks
    .filter(
      (b) => b.is === "condition" && b.id !== block.id && !behind.has(b.id),
    ) // prettier-ignore
    .map((b) => ({ id: b.id, least: far([b.at[0], b.at[1] + row / 2]) }))
    .filter(({ least }) => least <= 2 * column)
    .sort((a, b) => a.least - b.least)
    .slice(0, 4)
    .flatMap(({ id }) => placesOf(graph, block, id))
    // A block that was there already is only moved a little.
    .filter((p) => loose || !was || far(p.at, was) > sure)
    .sort((a, b) => far(a.at) - far(b.at));
  const first = near.at(0);
  if (!first || far(first.at) > column) return none;
  const isNear = ([x, y]: Point) =>
    Math.abs(first.at[0] - x) <= 5 && Math.abs(first.at[1] - y) <= 4;
  const isSure = far(first.at) <= sure;
  const comes = loose || (first.own && !(was && isNear(was)));
  return {
    all: near.filter((p) => p.block === first.block),
    to: isSure || (comes && isNear(block.at)) ? first : undefined,
    sure: isSure,
  };
}
const sure = 2;

/** A block has been put down on a place of a condition. */
export function placed(graph: Graph, block: Block, place: Place): Graph {
  const { exit, side, at } = place;
  const turned = (all: Graph) => {
    const from = all.blocks.find((b) => b.id === place.block);
    return from ? begun(all, from, exit, side) : all;
  };
  if (place.own) {
    const all = turned(graph);
    const from = all.blocks.find((b) => b.id === place.block) ?? block;
    const next = under(all, from, at, block[onward(block)]);
    return apart(changed(next, block.id, { at }), { ...block, at });
  }
  const own = isLoose(graph, block) ? { graph, block } : taken(graph, block);
  const all = turned(own.graph);
  const from = all.blocks.find((b) => b.id === place.block);
  return from ? joined(all, own.block, { from, exit }, at, true) : graph;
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

export const middle = ({ at: [x, y] }: Block): Point => [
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

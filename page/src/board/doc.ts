import { wordOf } from "./bus";
import { Field } from "./route";
import {
  choice,
  corners,
  empty,
  ends,
  from,
  id,
  labelOf,
  legsOf,
  plus,
  same,
  through,
  to,
  type Board,
  linked,
  type Choice,
  type Item,
  type Name,
  type Own,
  type Parts,
  type Point,
  type Wave,
  type Wire,
} from "./sheet";

// Lines -----------------------------------------------------------------------

/** Wires from one leg, branch or loose end to the next, corners inside. */
interface Chain {
  wires: number[];
  points: Point[];
}

function chains(board: Board, legs: Point[][]): Chain[] {
  const at = new Map<string, number[]>();
  board.wires.forEach((w, i) => {
    for (const end of [from(w), to(w)]) {
      const all = at.get(id(end));
      if (all) all.push(i);
      else at.set(id(end), [i]);
    }
  });
  const stops = new Set(legs.flat().map(id));
  for (const n of board.names) stops.add(id(n.at));
  const inside = (p: Point) => !stops.has(id(p)) && at.get(id(p))?.length === 2;
  const taken = new Set<number>();
  const found: Chain[] = [];
  const walk = (start: number, back: boolean) => {
    const w = board.wires[start];
    const points = back ? [to(w), from(w)] : [from(w), to(w)];
    const wires = [start];
    taken.add(start);
    for (;;) {
      const last = points[points.length - 1];
      if (!inside(last)) break;
      const next = at.get(id(last))?.find((i) => !taken.has(i));
      if (next === undefined) break;
      taken.add(next);
      const n = board.wires[next];
      wires.push(next);
      points.push(same(from(n), last) ? to(n) : from(n));
    }
    found.push({ wires, points });
  };
  board.wires.forEach((w, i) => {
    if (taken.has(i)) return;
    if (!inside(from(w))) walk(i, false);
    else if (!inside(to(w))) walk(i, true);
  });
  // What is left are rings without a single stop.
  board.wires.forEach((_, i) => {
    if (!taken.has(i)) walk(i, false);
  });
  return found;
}

/** The wires that a person means with a click on one of them. */
export const chainOf = (board: Board, parts: Parts, wire: number) =>
  chains(board, legsOf(board, parts)).find((c) => c.wires.includes(wire))
    ?.wires ?? [wire];

/** Groups of points that conduct, by the text of a point or of a name. */
export function nets(board: Board, legs: Point[][]) {
  const parent = new Map<string, string>();
  const root = (k: string): string => {
    let top = k;
    for (let up = parent.get(top); up !== undefined; up = parent.get(top)) {
      const next = parent.get(up);
      if (next !== undefined) parent.set(top, next);
      top = up;
    }
    return top;
  };
  const join = (a: string, b: string) => {
    const [x, y] = [root(a), root(b)];
    if (x !== y) parent.set(x, y);
  };
  for (const w of board.wires) join(id(from(w)), id(to(w)));
  for (const n of board.names) if (n.name) join(id(n.at), `=${n.name}`);
  const used = new Map<string, number>();
  for (const p of legs.flat()) used.set(id(p), (used.get(id(p)) ?? 0) + 1);
  return { of: (p: Point) => root(id(p)), used };
}

/** Removes what draws nothing and joins halves of one straight line. */
export function tidy(board: Board, parts: Parts): Board {
  const seen = new Set<string>();
  let wires = board.wires.filter((w) => {
    const ends = [id(from(w)), id(to(w))].sort();
    const key = ends.join("|");
    if (ends[0] === ends[1] || seen.has(key)) return false;
    seen.add(key);
    return true;
  });
  const next: Wire[] = [];
  for (const { points } of chains({ ...board, wires }, legsOf(board, parts))) {
    next.push(...wiresOf(points));
  }
  // The order of untouched lines stays, so that a saved file changes little.
  const kept = new Set(next.map(String));
  const flipped = ([a, b, c, d]: Wire): Wire => [c, d, a, b];
  wires = wires.filter((w) => {
    const has = kept.delete(String(w)) || kept.delete(String(flipped(w)));
    return has;
  });
  return {
    ...board,
    wires: [...wires, ...next.filter((w) => kept.has(String(w)))],
  };
}

const wiresOf = (points: Point[]): Wire[] => {
  const kept = corners(points);
  return kept.slice(1).map((p, i): Wire => [...kept[i], ...p]);
};

/** A branch may only begin where lines end, so it cuts the line in two. */
function cut(board: Board, at: Point): Board {
  const inner = (w: Wire) =>
    through(w, at) && !same(from(w), at) && !same(to(w), at);
  if (!board.wires.some(inner)) return board;
  return {
    ...board,
    wires: board.wires.flatMap((w): Wire[] =>
      inner(w)
        ? [
            [...from(w), ...at],
            [...at, ...to(w)],
          ]
        : [w],
    ),
  };
}

/** Cells of the lines that already end at a place or go through it. */
function cells(board: Board, parts: Parts, at: Point): Point[] {
  const wire = board.wires.find((w) => through(w, at));
  if (!wire) return [];
  const { of } = nets({ ...board, names: [] }, legsOf(board, parts));
  const line = of(from(wire));
  return board.wires.flatMap((w) => {
    const [dx, dy] = [w[2] - w[0], w[3] - w[1]];
    if ((dx && dy) || of(from(w)) !== line) return [];
    const steps = Math.abs(dx + dy);
    return Array.from({ length: steps + 1 }, (_, i): Point => [
      w[0] + Math.sign(dx) * i,
      w[1] + Math.sign(dy) * i,
    ]);
  });
}

/** Where a new line would go. */
export const path = (board: Board, parts: Parts, a: Point, b: Point) =>
  new Field(board, parts).route(a, b, [
    cells(board, parts, a),
    cells(board, parts, b),
  ]);

/** Draws a line between two places. */
export function connect(board: Board, parts: Parts, a: Point, b: Point): Board {
  if (same(a, b)) return board;
  const points = path(board, parts, a, b);
  const open = cut(cut(board, points[0]), points[points.length - 1]);
  const wires = [...open.wires, ...wiresOf(points)];
  return settle(board, tidy({ ...open, wires }, parts), parts);
}

// Moves -----------------------------------------------------------------------

/** Lines follow the legs and ends that have gone to other cells. */
function follow(
  old: Board,
  next: Board,
  parts: Parts,
  moved: ReadonlyMap<string, Point>,
  /** The parts as they are afterwards, if some of them look another way. */
  then: Parts = parts,
): Board {
  if (!moved.size) return next;
  const legs = legsOf(old, parts);
  const anchors = new Set(legs.flat().map(id));
  const all = chains(old, legs);
  // Lines that share a branch are one net on the sheet.
  const net = nets({ ...old, names: [] }, legs);
  const held = new Set<string>();
  const shifts = new Map<string, Point | null>();
  for (const { points } of all) {
    const key = net.of(points[0]);
    for (const p of [points[0], points[points.length - 1]]) {
      const now = moved.get(id(p));
      if (now) {
        const by: Point = [now[0] - p[0], now[1] - p[1]];
        const known = shifts.get(key);
        shifts.set(key, known === undefined || (known && same(known, by)) ? by : null); // prettier-ignore
      } else if (anchors.has(id(p))) held.add(key);
    }
  }
  const whole = (p: Point): Point | null =>
    held.has(net.of(p)) ? null : (shifts.get(net.of(p)) ?? null);

  // Lines give way to an element that has come to stand on them.
  const came = next.elements.filter((e, i) => {
    const before = old.elements.at(i);
    const other = parts.get(e.part) !== then.get(e.part);
    return !before || !same(before.at, e.at) || before.part !== e.part || other;
  });
  const under = new Field({ ...next, elements: came, wires: [], names: [] }, then); // prettier-ignore
  const wires: Wire[] = [];
  const bent: Point[][] = [];
  for (const { points, wires: own } of all) {
    const all = whole(points[0]);
    const [a, b] = [points[0], points[points.length - 1]];
    const [a2, b2] = [moved.get(id(a)), moved.get(id(b))];
    if (all) wires.push(...wiresOf(points.map((p) => plus(p, all))));
    else if (!a2 && !b2 && under.free(points, true))
      wires.push(...own.map((i) => old.wires[i]));
    else bent.push(stretch(points, a2 ?? a, b2 ?? b));
  }
  const field = new Field({ ...next, wires }, then);
  for (const points of bent) {
    const good = field.free(points)
      ? points
      : field.route(points[0], points[points.length - 1]);
    const more = wiresOf(good);
    wires.push(...more);
    field.add(more);
  }
  const names = next.names.map((n, i) => {
    const before = old.names[i];
    if (!before || !same(before.at, n.at)) return n;
    const by = whole(n.at);
    const at = moved.get(id(n.at)) ?? (by && plus(n.at, by));
    return at ? { ...n, at } : n;
  });
  return settle(old, tidy({ ...next, wires, names }, then), then);
}

/** The same corners with other ends. */
function stretch(points: Point[], a: Point, b: Point): Point[] {
  const next = points.map((p): Point => [...p]);
  const last = next.length - 1;
  const by = (p: Point, q: Point) => id([q[0] - p[0], q[1] - p[1]]);
  if (by(points[0], a) === by(points[last], b)) {
    const d: Point = [a[0] - points[0][0], a[1] - points[0][1]];
    return points.map((p) => plus(p, d));
  }
  const pull = (end: number, step: number, place: Point) => {
    const level = points[end][1] === points[end + step][1];
    next[end] = place;
    if (end + step === last - end) return;
    next[end + step][level ? 1 : 0] = place[level ? 1 : 0];
  };
  pull(0, 1, a);
  pull(last, -1, b);
  return next;
}

export function move(
  board: Board,
  parts: Parts,
  what: Choice,
  by: Point,
): Board {
  if (same(by, [0, 0])) return board;
  const only = !what.elements.size && !what.names.size && what.wires.size > 0;
  if (only) return shiftWires(board, parts, what.wires, by);
  const legs = legsOf(board, parts);
  const moved = new Map<string, Point>();
  const go = (p: Point) => moved.set(id(p), plus(p, by));
  for (const i of what.elements) legs[i].forEach(go);
  // A leg that stays where it is keeps the line that ends at it.
  for (const i of what.wires) [from, to].forEach((f) => go(f(board.wires[i])));
  legs.forEach((all, i) => {
    if (what.elements.size && !what.elements.has(i))
      for (const p of all) moved.delete(id(p));
  });
  for (const i of what.names) go(board.names[i].at);
  const next = {
    ...board,
    elements: board.elements.map((e, i) =>
      what.elements.has(i) ? { ...e, at: plus(e.at, by) } : e,
    ),
    names: board.names.map((n, i) =>
      what.names.has(i) ? { ...n, at: plus(n.at, by) } : n,
    ),
  };
  return follow(board, next, parts, moved);
}

/** A line goes sideways and takes its neighbours along. */
function shiftWires(
  board: Board,
  parts: Parts,
  chosen: ReadonlySet<number>,
  by: Point,
): Board {
  const fixed = new Set(legsOf(board, parts).flat().map(id));
  for (const n of board.names) fixed.add(id(n.at));
  const wires = [...board.wires];
  const more: Wire[] = [];
  for (const i of chosen) {
    const w = board.wires[i];
    const level = w[1] === w[3];
    const upright = w[0] === w[2];
    if (!level && !upright) continue;
    const d: Point = level ? [0, by[1]] : [by[0], 0];
    if (same(d, [0, 0])) continue;
    wires[i] = [...plus(from(w), d), ...plus(to(w), d)];
    for (const end of [from(w), to(w)]) {
      const others = board.wires.flatMap((o, k) =>
        k !== i && !chosen.has(k) && (same(from(o), end) || same(to(o), end))
          ? [k]
          : [],
      );
      const o = others.length === 1 ? wires[others[0]] : null;
      const across = o && (level ? o[0] === o[2] : o[1] === o[3]);
      if (o && across && !fixed.has(id(end))) {
        const place = plus(end, d);
        wires[others[0]] = same(from(o), end)
          ? [...place, ...to(o)]
          : [...from(o), ...place];
      } else if (others.length || fixed.has(id(end)))
        more.push([...end, ...plus(end, d)]);
    }
  }
  return tidy({ ...board, wires: [...wires, ...more] }, parts);
}

// Other changes -----------------------------------------------------------------

/** A clock is slower than the elements, which react in one step. */
export const clock = (outputs: number) =>
  Array.from({ length: outputs }, (_, i): Wave => [
    20,
    20,
    ((outputs - 1 - i) % 2) * 20,
  ]);

/** A new element. It is the chosen one then. */
export function add(
  board: Board,
  parts: Parts,
  key: string,
  at: Point,
): { board: Board; chosen: Choice } {
  const waves = clock(parts.get(key)?.setting.waves ?? 0);
  const item = { part: key, at, ...(waves.length > 0 && { waves }) };
  const next = { ...board, elements: [...board.elements, item] };
  return {
    board: settle(board, next, parts),
    chosen: choice({ elements: [board.elements.length] }),
  };
}

/**
 * The free place next to a cell, and best of all one that is in sight. There
 * are cells for lines around it.
 */
export function roomFor(
  board: Board,
  parts: Parts,
  [w, h]: Point,
  [x, y]: Point,
  seen: (at: Point) => boolean,
): Point {
  const middle: Point = [Math.round(x - w / 2), Math.round(y - h / 2)];
  let first: Point | null = null;
  for (let far = 0; !first || far < 60; far++)
    for (let down = 0; down <= far; down++)
      for (const dx of [far - down, down - far])
        for (const dy of [down, -down]) {
          const at = plus(middle, [dx, dy]);
          if (first && !seen(at)) continue;
          const [a, b] = at;
          if (busy(board, parts, [a - 4, b - 2, a + w + 4, b + h + 2]))
            continue;
          if (seen(at)) return at;
          first = at;
        }
  return first;
}

/** Where a line would go on from what is chosen: at its first output. */
export function endOf(
  board: Board,
  parts: Parts,
  { elements, names, wires }: Choice,
): Point | undefined {
  const legs = [...elements].map((i) => {
    const { part = "", at } = board.elements.at(i) ?? {};
    const shape = parts.get(part)?.shape;
    if (!shape || !at) return undefined;
    const all = ends(shape, at);
    return all.at(shape.left.length) ?? all.at(0);
  });
  const lines = [...wires].map((i) => {
    const wire = board.wires.at(i);
    return wire && from(wire);
  });
  return [...legs, ...[...names].map((i) => board.names.at(i)?.at), ...lines]
    .filter((p) => p !== undefined)
    .at(0);
}

/** Names that stand right at a leg go away with it. */
export function remove(board: Board, parts: Parts, what: Choice): Board {
  const legs = legsOf(board, parts);
  const gone = new Set([...what.elements].flatMap((i) => legs[i]).map(id));
  legs.forEach((all, i) => {
    if (!what.elements.has(i)) for (const p of all) gone.delete(id(p));
  });
  const wires = board.wires.filter((_, i) => !what.wires.has(i));
  for (const w of wires) for (const p of [from(w), to(w)]) gone.delete(id(p));
  const names = board.names.filter(
    (n, i) => !what.names.has(i) && !gone.has(id(n.at)),
  );
  return tidy(
    {
      ...unlisted(board, names),
      wires,
      elements: board.elements.filter((_, i) => !what.elements.has(i)),
    },
    parts,
  );
}

/** Another element in the same place. Its lines find the new legs. */
export function replace(
  board: Board,
  parts: Parts,
  i: number,
  item: Item,
): Board {
  const old = parts.get(board.elements[i].part);
  const now = parts.get(item.part);
  const next = {
    ...board,
    elements: board.elements.map((e, k) => (k === i ? item : e)),
  };
  if (!old || !now) return next;
  const [was, is] = [ends(old.shape, board.elements[i].at), ends(now.shape, item.at)]; // prettier-ignore
  const moved = new Map<string, Point>();
  was.forEach((p, k) => {
    const [a, b] = [old.shape.left.length, now.shape.left.length];
    const to = k < a ? (k < b ? is[k] : undefined) : is[b + k - a];
    if (to && !same(to, p)) moved.set(id(p), to);
  });
  return follow(board, next, parts, moved);
}

/**
 * Circuits that have other legs now than when the lines to them were drawn.
 * Each line follows its leg, and one whose leg is gone ends where it was.
 */
export function refreshed(board: Board, parts: Parts, fresh: Own[]): Board {
  const now = new Map(fresh.map((o) => [o.key, o]));
  const was = new Map(board.library.map((o) => [o.key, o]));
  const moved = new Map<string, Point>();
  const elements = board.elements.map((e) => {
    const [a, b] = [was.get(e.part), now.get(e.part)];
    if (!a || !b) return e;
    const [old, next] = [ends(a.shape, e.at), ends(b.shape, e.at)];
    const place = (n: number) => b.legs?.indexOf(a.legs?.[n] ?? "") ?? -1;
    old.forEach((p, n) => {
      const to = next.at(place(n));
      if (place(n) >= 0 && to && !same(to, p)) moved.set(id(p), to);
    });
    const inverted = e.inverted?.map((n) => place(n - 1) + 1).filter((n) => n);
    return { ...e, ...(inverted && { inverted }) };
  });
  // The lines are laid around the elements as they are now.
  const next = {
    ...board,
    elements,
    library: board.library.map((o) => now.get(o.key) ?? o),
  };
  const seen = new Map(parts);
  for (const o of fresh) seen.set(o.key, { shape: o.shape, setting: {} });
  return follow(board, next, parts, moved, seen);
}

/** A copy of the chosen part of a drawing. */
export const take = (board: Board, parts: Parts, what: Choice): Board => {
  const legs = legsOf(board, parts);
  const near = new Set([...what.elements].flatMap((i) => legs[i]).map(id));
  const elements = board.elements.filter((_, i) => what.elements.has(i));
  const used = new Set(elements.map((e) => e.part));
  return {
    ...empty,
    elements,
    wires: board.wires.filter((_, i) => what.wires.has(i)),
    names: board.names.filter(
      (n, i) => what.names.has(i) || near.has(id(n.at)),
    ),
    library: board.library.filter((o) => used.has(o.key)),
  };
};

/** All that an element is. Its key says something only in its own drawing. */
const content = (own: Own) =>
  JSON.stringify({ ...own, key: "" }, (_, value: unknown) =>
    // A stored drawing has the same fields in another order.
    value && typeof value === "object" && !Array.isArray(value)
      ? Object.fromEntries(
          Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1)),
        )
      : value,
  );

/**
 * The elements of a drawing with some more, and the keys that these get there.
 * One that is there already is not added again, and one with a key that means
 * another element gets a free key.
 */
export function adopt(
  library: Own[],
  more: Own[],
): { library: Own[]; keys: string[] } {
  const all = [...library];
  const known = new Map(all.map((o) => [content(o), o.key]));
  const used = new Set(all.map((o) => o.key));
  const keys = more.map((o) => {
    const is = content(o);
    const same = known.get(is);
    if (same) return same;
    let key = o.key;
    // A circuit of the project or a library is itself, however it looks here.
    if (linked(key) && used.has(key)) return key;
    for (let n = 1; used.has(key); n++) key = `own-${n}`;
    all.push({ ...o, key });
    known.set(is, key);
    used.add(key);
    return key;
  });
  return { library: all, keys };
}

/** Puts a copy into a drawing. The copy becomes the chosen part. */
export function put(
  board: Board,
  piece: Board,
  by: Point,
): { board: Board; chosen: Choice } {
  const { library, keys } = adopt(board.library, piece.library);
  const now = new Map(piece.library.map((o, i) => [o.key, keys[i]]));
  const numbers = (first: number, all: unknown[]) =>
    all.map((_, i) => first + i);
  const named = piece.names.map((n) => n.name);
  return {
    board: {
      ...board,
      elements: [
        ...board.elements,
        ...piece.elements.map((e) => ({
          ...e,
          part: now.get(e.part) ?? e.part,
          at: plus(e.at, by),
        })),
      ],
      wires: [
        ...board.wires,
        ...piece.wires.map((w): Wire => [...plus(from(w), by), ...plus(to(w), by)]), // prettier-ignore
      ],
      names: [
        ...board.names,
        ...piece.names.map((n) => ({ ...n, at: plus(n.at, by) })),
      ],
      table: shownWith(board, board.table, named),
      diagram: shownWith(board, board.diagram, named),
      library,
    },
    chosen: choice({
      elements: numbers(board.elements.length, piece.elements),
      wires: numbers(board.wires.length, piece.wires),
      names: numbers(board.names.length, piece.names),
    }),
  };
}

/** The cells a drawing takes, or nothing for an empty one. */
export function frame(
  board: Board,
  parts: Parts,
): [x: number, y: number, x: number, y: number] | null {
  const points: Point[] = board.elements.flatMap((e) => {
    const [w, h] = parts.get(e.part)?.shape.size ?? [4, 4];
    return [plus(e.at, [-1, 0]), plus(e.at, [w + 1, h])];
  });
  for (const w of board.wires) points.push(from(w), to(w));
  for (const n of board.names) points.push(n.at);
  if (!points.length) return null;
  const [x, y] = [points.map((p) => p[0]), points.map((p) => p[1])];
  const least = (all: number[]) => all.reduce((a, b) => Math.min(a, b));
  const most = (all: number[]) => all.reduce((a, b) => Math.max(a, b));
  return [least(x), least(y), most(x), most(y)];
}

/** The same with the digits and the names at the ends of the lines. */
export function outline(board: Board, parts: Parts) {
  const all = frame(board, parts);
  if (!all) return null;
  let [x0, y0, x1, y1] = all;
  for (const n of board.names) {
    const [a, b, c, d] = labelOf(n);
    x0 = Math.min(x0, a);
    y0 = Math.min(y0, b - 0.3);
    x1 = Math.max(x1, c);
    y1 = Math.max(y1, d + 0.3);
  }
  return [x0, y0, x1, y1];
}

/** `x1`, `x2` … for inputs and `y1` … for the rest, not taken yet. */
export function freeName(board: Board, letter: string): string {
  const used = new Set(board.names.map((n) => n.name));
  let n = 1;
  while (used.has(`${letter}${n}`)) n++;
  return `${letter}${n}`;
}

/** The names on the line that goes through a cell. */
export function namesAt(board: Board, parts: Parts, at: Point): number[] {
  const legs = legsOf(board, parts);
  const net = nets({ ...board, names: [] }, legs);
  const wire = board.wires.find((w) => through(w, at));
  const line = net.of(wire ? from(wire) : at);
  return board.names.flatMap((n, i) => (net.of(n.at) === line ? [i] : []));
}

/**
 * The signals of a table or of a diagram with those that a person has just
 * named. An empty list means all of them, and a name that the sheet has already
 * may be left out on purpose.
 */
function shownWith(board: Board, shown: string[], names: string[]): string[] {
  if (!shown.length) return shown;
  const known = new Set([...shown, ...board.names.map((n) => n.name)]);
  return [...shown, ...new Set(names.filter((n) => !known.has(n)))];
}

/**
 * The sheet with these names only. A name that has left it leaves the lists of
 * the table and of the diagram as well.
 */
function unlisted(board: Board, names: Name[]): Board {
  const left = new Set(names.map((n) => n.name));
  const kept = (shown: string[]) =>
    shown.filter((s) =>
      board.names.some((n) => n.name === s)
        ? left.has(s)
        : (wordOf(s)?.every((n) => left.has(n)) ?? true),
    );
  return {
    ...board,
    names,
    table: kept(board.table),
    diagram: kept(board.diagram),
  };
}

/** Calls the line at a cell so. An empty text takes the name away. */
export function rename(
  board: Board,
  parts: Parts,
  at: Point,
  name: string,
): Board {
  const now = new Set(namesAt(board, parts, at));
  if (!name)
    return tidy(
      unlisted(
        board,
        board.names.filter((_, i) => !now.has(i)),
      ),
      parts,
    );
  if (!now.size) {
    const shift = shiftOf(board, parts, { name, at });
    return {
      ...cut(board, at),
      names: [...board.names, { name, at, shift }],
      table: shownWith(board, board.table, [name]),
      diagram: shownWith(board, board.diagram, [name]),
    };
  }
  const old = board.names[[...now][0]].name;
  const again = (all: string[]) =>
    all.map((n) => {
      if (n === old) return name;
      const parts = wordOf(n);
      return parts?.includes(old)
        ? parts.map((p) => (p === old ? name : p)).join(", ")
        : n;
    });
  const shift = (n: Name): Point | undefined =>
    n.shift?.[1] === 0 && n.shift[0]
      ? [Math.sign(n.shift[0]) * beside(name), 0]
      : n.shift;
  const next = {
    ...board,
    names: board.names.map((n, i) =>
      now.has(i) ? { ...n, name, shift: shift(n) } : n,
    ),
    table: again(board.table),
    diagram: again(board.diagram),
    presses: board.presses.map((p) =>
      p.signal === old ? { ...p, signal: name } : p,
    ),
  };
  return settle(board, next, parts);
}

/** Whether an element would stand on another one. */
export function taken(
  board: Board,
  parts: Parts,
  size: Point,
  [x, y]: Point,
): boolean {
  return board.elements.some((e) => {
    const [w, h] = parts.get(e.part)?.shape.size ?? [4, 4];
    const [a, b] = e.at;
    return x < a + w && a < x + size[0] && y < b + h && b < y + size[1];
  });
}

/** The same lines after a move, wherever they are in the list now. */
export function again(
  old: Board,
  next: Board,
  what: Choice,
  by: Point,
): Choice {
  if (!what.wires.size) return what;
  const key = (w: Wire) => [id(from(w)), id(to(w))].sort().join("|");
  const places = new Set(
    [...what.wires].map((i) => {
      const w = old.wires[i];
      return key([...plus(from(w), by), ...plus(to(w), by)]);
    }),
  );
  const wires = next.wires.flatMap((w, i) => (places.has(key(w)) ? [i] : []));
  return { ...what, wires: new Set(wires) };
}

/** Signals of a copy get names of their own, or they would be the same ones. */
export function fresh(board: Board, piece: Board): Board {
  const used = new Set(board.names.map((n) => n.name));
  const now = new Map<string, string>();
  for (const { name } of piece.names) {
    if (now.has(name)) continue;
    let next = name;
    const [, letters = name, digits = ""] = /^(.*?)(\d*)$/.exec(name) ?? [];
    for (let n = Number(digits || 1); used.has(next); n++)
      next = `${letters}${n + 1}`;
    used.add(next);
    now.set(name, next);
  }
  return {
    ...piece,
    names: piece.names.map((n) => ({ ...n, name: now.get(n.name) ?? n.name })),
  };
}

/** How far from the end of a leg the middle of a name is. */
const beside = (name: string) => Math.ceil(name.length * 0.27 + 0.4) + 1;

/** Whether something of the drawing is in a part of the sheet. */
function busy(
  board: Board,
  parts: Parts,
  [x0, y0, x1, y1]: number[],
  /** A name that does not count. */
  but?: Name,
): boolean {
  const meets = ([a, b, c, d]: readonly number[]) =>
    Math.min(a, c) < x1 &&
    Math.max(a, c) > x0 &&
    Math.min(b, d) < y1 &&
    Math.max(b, d) > y0;
  return (
    board.wires.some(meets) ||
    board.elements.some(({ part, at: [x, y] }) => {
      const shape = parts.get(part)?.shape;
      if (!shape) return false;
      const [w, h] = shape.size;
      return (
        meets([x, y, x + w, y + h]) ||
        ends(shape, [x, y]).some(([a, b]) => meets([a, b, a < x ? x : x + w, b])) // prettier-ignore
      );
    }) ||
    board.names.some((n) => !(but && same(n.at, but.at)) && meets(labelOf(n)))
  );
}
const covered = (board: Board, parts: Parts, name: Name) =>
  busy(board, parts, labelOf(name), name);

/** How far down a copy goes to stand clear of the drawing. */
export function below(board: Board, parts: Parts, piece: Board): Point {
  // Its elements may have keys that mean others in this drawing.
  const its = new Map(parts);
  for (const { key, shape } of piece.library)
    its.set(key, { shape, setting: {} });
  const own = outline(piece, its);
  if (!own) return [0, 0];
  const [x0, y0, x1, y1] = own;
  let dy = 0;
  while (busy(board, parts, [x0 - 1, y0 + dy - 2, x1 + 1, y1 + dy + 2])) dy++;
  return [0, dy];
}

/** To which side of a place nothing goes on: it ends a leg or a line. */
function outward(board: Board, parts: Parts, at: Point): number {
  for (const e of board.elements) {
    const shape = parts.get(e.part)?.shape;
    const i = shape ? ends(shape, e.at).findIndex((p) => same(p, at)) : -1;
    if (shape && i >= 0) return i < shape.left.length ? -1 : 1;
  }
  const lines = board.wires.filter((w) => through(w, at));
  if (lines.length !== 1) return 0;
  const [w] = lines;
  const far = same(from(w), at) ? to(w) : same(to(w), at) ? from(w) : at;
  return Math.sign(at[0] - far[0]);
}

/**
 * Where a name goes: beside the end of a leg or of a line, above any other
 * place. If something is there, to the nearest free place around.
 */
function shiftOf(board: Board, parts: Parts, { name, at }: Name): Point {
  const side = outward(board, parts, at);
  const around = Array.from({ length: beside(name) + 2 }, (_, k) =>
    [-1, 1].flatMap((y): Point[] => [
      [k * (side || 1), y],
      [-k * (side || 1), y],
    ]),
  ).flat();
  const places: Point[] = [
    ...(side ? [[side * beside(name), 0] as Point] : []),
    ...around,
  ];
  return (
    places.find((shift) => !covered(board, parts, { name, at, shift })) ??
    places[0]
  );
}

/** Names that a change has covered find another place. */
export function settle(old: Board, next: Board, parts: Parts): Board {
  return next.names.reduce((board, n, i) => {
    const before = old.names.at(i);
    if (!covered(board, parts, n)) return board;
    if (before && covered(old, parts, before)) return board;
    const shift = shiftOf(board, parts, n);
    const names = board.names.map((m, k) => (k === i ? { ...m, shift } : m));
    return { ...board, names };
  }, next);
}

/** What a click makes chosen at the place of a signal, named or not. */
export function nameHere(
  board: Board,
  parts: Parts,
  at: Point,
): { board: Board; name: number } {
  const [known] = namesAt(board, parts, at);
  if (known !== undefined) return { board, name: known };
  const legs = legsOf(board, parts);
  const net = nets({ ...board, names: [] }, legs);
  const wire = board.wires.find((w) => through(w, at));
  const line = net.of(wire ? from(wire) : at);
  // Outputs are on the right side of the elements.
  const output = board.elements.some((e, i) => {
    const left = parts.get(e.part)?.shape.left.length ?? 0;
    return legs[i].slice(left).some((p) => net.of(p) === line);
  });
  const name = freeName(board, output ? "y" : "x");
  const next = rename(board, parts, at, name);
  return { board: next, name: next.names.length - 1 };
}

/** An inverter at a leg appears or goes away. */
export function flip(board: Board, element: number, leg: number): Board {
  return {
    ...board,
    elements: board.elements.map((e, i) => {
      if (i !== element) return e;
      const now = e.inverted ?? [];
      const next = now.includes(leg)
        ? now.filter((n) => n !== leg)
        : [...now, leg].sort((a, b) => a - b);
      return { ...e, inverted: next };
    }),
  };
}

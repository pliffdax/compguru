import {
  corners,
  ends,
  id,
  labelOf,
  type Board,
  type Parts,
  type Point,
  type Wire,
} from "./sheet";

const bend = 6;
const crossing = 3;
const besideLeg = 2;
/** The cells in front of a leg without a line: the nearest one, then the next. */
const inFront = [2, 1.75, 1.5, 1.25, 1, 0.75, 0.5, 0.25];
/** How far around the two ends a line may go. */
const rooms = [8, 40];
const directions: Point[] = [
  [1, 0],
  [0, 1],
  [-1, 0],
  [0, -1],
];

interface Kept {
  /** The place of the name or of the leg. Its own line may go there. */
  of: string;
  cost: number;
  /** A leg that has a line is not shut in any more. */
  leg?: boolean;
}

/** What is in the way of a new line. Lines may cross and never run along. */
export class Field {
  private bodies = new Set<string>();
  /** Where legs, lines and names end: another end there would join them. */
  private stops = new Set<string>();
  private level = new Set<string>();
  private upright = new Set<string>();
  /** What a line costs where it covers a name or shuts a leg in. */
  private kept = new Map<string, Kept[]>();
  /** Where lines end. */
  private joined = new Set<string>();

  constructor(board: Board, parts: Parts) {
    for (const e of board.elements) {
      const [w, h] = parts.get(e.part)?.shape.size ?? [0, 0];
      for (let x = 0; x <= w; x++)
        for (let y = 0; y <= h; y++)
          this.bodies.add(id([e.at[0] + x, e.at[1] + y]));
    }
    for (const { part, at } of board.elements) {
      const shape = parts.get(part)?.shape;
      if (!shape) continue;
      ends(shape, at).forEach((p, i) => {
        const leg = id(p);
        const out = i < shape.left.length ? -1 : 1;
        this.stops.add(leg);
        inFront.forEach((cost, k) =>
          this.keep([p[0] + out * (k + 1), p[1]], { of: leg, cost, leg: true }),
        );
      });
    }
    for (const n of board.names) {
      this.stops.add(id(n.at));
      const [x0, y0, x1] = labelOf(n);
      for (let x = Math.ceil(x0); x <= x1; x++)
        this.keep([x, Math.ceil(y0)], { of: id(n.at), cost: crossing });
    }
    this.add(board.wires);
  }

  private keep(at: Point, what: Kept) {
    const all = this.kept.get(id(at));
    if (all) all.push(what);
    else this.kept.set(id(at), [what]);
  }

  add(wires: Wire[]) {
    for (const [a, b, c, d] of wires) {
      for (const end of [id([a, b]), id([c, d])]) {
        this.stops.add(end);
        this.joined.add(end);
      }
      const along = b === d ? this.level : this.upright;
      const steps = Math.max(Math.abs(c - a), Math.abs(d - b));
      // A slanted line is in the way of both kinds.
      const slanted = a !== c && b !== d;
      for (let i = 0; i <= steps; i++) {
        const p = id([
          Math.round(a + ((c - a) * i) / steps),
          Math.round(b + ((d - b) * i) / steps),
        ]);
        along.add(p);
        if (slanted) this.level.add(p);
      }
    }
  }

  /** Whether a line may stay as it is, or as `slanted` as it is. */
  free(points: Point[], slanted = false): boolean {
    const last = points.length - 1;
    return points.slice(1).every((q, i) => {
      const p = points[i];
      if (p[0] !== q[0] && p[1] !== q[1]) return slanted;
      const along = p[1] === q[1] ? this.level : this.upright;
      const steps = Math.abs(q[0] - p[0]) + Math.abs(q[1] - p[1]);
      const d = [Math.sign(q[0] - p[0]), Math.sign(q[1] - p[1])];
      for (let k = 0; k <= steps; k++) {
        const at = id([p[0] + d[0] * k, p[1] + d[1] * k]);
        const end = (i === 0 && k === 0) || (i + 1 === last && k === steps);
        if (this.bodies.has(at)) return false;
        if (!end && (this.stops.has(at) || along.has(at))) return false;
      }
      return true;
    });
  }

  /**
   * The line with the fewest corners. A leg may be shut in by its neighbours,
   * so it may also begin and end on the lines that the two places already have.
   * Without any room it is slanted, which joins nothing by mistake.
   */
  route(a: Point, b: Point, near: [Point[], Point[]] = [[], []]): Point[] {
    if (this.free([a, b])) return [a, b];
    const wide = near.some((all) => all.length);
    for (const room of rooms) {
      const found =
        this.search([a], [b], room) ??
        (wide && this.search([a, ...near[0]], [b, ...near[1]], room));
      if (found) return found;
    }
    return [a, b];
  }

  private search(
    starts: Point[],
    goals: Point[],
    room: number,
  ): Point[] | null {
    const [a, b] = [starts[0], goals[0]];
    const x0 = Math.min(a[0], b[0]) - room;
    const y0 = Math.min(a[1], b[1]) - room;
    const width = Math.abs(a[0] - b[0]) + 2 * room + 1;
    const height = Math.abs(a[1] - b[1]) + 2 * room + 1;
    // A state is a cell and the direction in which the line came there.
    const size = width * height * 4;
    if (size > 2e6) return null;
    const cost = new Float64Array(size).fill(Infinity);
    const before = new Int32Array(size).fill(-1);
    const heap = new Heap();
    const single = goals.length === 1;
    const guess = (x: number, y: number) =>
      single
        ? Math.abs(x - b[0]) +
          Math.abs(y - b[1]) +
          (x !== b[0] && y !== b[1] ? bend : 0)
        : 0;
    const inside = (x: number, y: number) =>
      x >= x0 && y >= y0 && x < x0 + width && y < y0 + height;
    const state = (x: number, y: number, d: number) =>
      ((y - y0) * width + (x - x0)) * 4 + d;
    const goal = new Set(goals.map(id));
    const own = new Set([...starts, ...goals].map(id));
    const spoilt = (there: string) =>
      (this.kept.get(there) ?? []).reduce(
        (sum, { of, cost, leg }) =>
          own.has(of) || (leg && this.joined.has(of)) ? sum : sum + cost,
        0,
      );
    for (const [x, y] of starts)
      if (inside(x, y))
        directions.forEach((_, d) => {
          cost[state(x, y, d)] = 0;
          heap.push(guess(x, y), state(x, y, d));
        });
    for (let s = heap.pop(); s !== undefined; s = heap.pop()) {
      const d = s % 4;
      const x = ((s >> 2) % width) + x0;
      const y = Math.floor((s >> 2) / width) + y0;
      const here = id([x, y]);
      if (goal.has(here)) return this.back(before, s, width, x0, y0);
      const start = before[s] < 0;
      directions.forEach(([dx, dy], next) => {
        if ((next + 2) % 4 === d && !start) return;
        const turns = next !== d && !start;
        // A corner on another line would look like a branch.
        if (turns && (this.level.has(here) || this.upright.has(here))) return;
        const [u, v] = [x + dx, y + dy];
        if (!inside(u, v)) return;
        const there = id([u, v]);
        const done = goal.has(there);
        if (this.bodies.has(there)) return;
        const [along, across] = dx
          ? [this.level, this.upright]
          : [this.upright, this.level];
        if (!done && (this.stops.has(there) || along.has(there))) return;
        if (along.has(there) && along.has(here)) return;
        const step =
          1 +
          (turns ? bend : 0) +
          (across.has(there) && !done ? crossing : 0) +
          spoilt(there) +
          (start && dy ? besideLeg : 0);
        const to = state(u, v, next);
        const total = cost[s] + step;
        if (total >= cost[to]) return;
        cost[to] = total;
        before[to] = s;
        heap.push(total + guess(u, v), to);
      });
    }
    return null;
  }

  private back(
    before: Int32Array,
    end: number,
    width: number,
    x0: number,
    y0: number,
  ): Point[] {
    const points: Point[] = [];
    for (let s = end; s >= 0; s = before[s])
      points.push([((s >> 2) % width) + x0, Math.floor((s >> 2) / width) + y0]);
    return corners(points.reverse());
  }
}

class Heap {
  private keys: number[] = [];
  private values: number[] = [];

  push(key: number, value: number) {
    let i = this.keys.length;
    this.keys.push(key);
    this.values.push(value);
    while (i > 0) {
      const up = (i - 1) >> 1;
      if (this.keys[up] <= this.keys[i]) break;
      this.swap(i, up);
      i = up;
    }
  }

  pop(): number | undefined {
    const top = this.values[0];
    const key = this.keys.pop();
    const value = this.values.pop();
    if (this.keys.length && key !== undefined && value !== undefined) {
      this.keys[0] = key;
      this.values[0] = value;
      let i = 0;
      for (;;) {
        const [l, r] = [2 * i + 1, 2 * i + 2];
        let least = i;
        if (this.keys[l] < this.keys[least]) least = l;
        if (this.keys[r] < this.keys[least]) least = r;
        if (least === i) break;
        this.swap(i, least);
        i = least;
      }
    }
    return top;
  }

  private swap(i: number, j: number) {
    [this.keys[i], this.keys[j]] = [this.keys[j], this.keys[i]];
    [this.values[i], this.values[j]] = [this.values[j], this.values[i]];
  }
}

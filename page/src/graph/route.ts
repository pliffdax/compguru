import { corners, type Point } from "../board/sheet";
import { door, exitsOf, size, wayOut, type Graph, type Line } from "./graph";

const ways: Point[] = [
  [1, 0],
  [0, 1],
  [-1, 0],
  [0, -1],
];
/** What a corner costs, and a cell where another line goes the same way. */
const bend = 3;
const along = 8;
const around = 6;
/** A cell of a block. Only a line that has no other way goes over it. */
const over = 60;
/** The first cells of a line, where no other one joins it. */
const alone = 2;
const nobody = 0xffff;
/** Cells of the sheet and steps of the search. Beyond them a line is straight. */
const cells = 5e5;
const steps = 1e6;

/** A heap of numbers with what they stand for. */
class Heap {
  private all: [cost: number, at: number][] = [];
  push(cost: number, at: number) {
    const { all } = this;
    let i = all.push([cost, at]) - 1;
    while (i && all[(i - 1) >> 1][0] > cost) {
      all[i] = all[(i - 1) >> 1];
      i = (i - 1) >> 1;
    }
    all[i] = [cost, at];
  }
  pop() {
    const { all } = this;
    const first = all.at(0);
    const last = all.pop();
    if (!first || !last || !all.length) return first;
    let i = 0;
    for (;;) {
      let k = 2 * i + 1;
      if (k >= all.length) break;
      if (k + 1 < all.length && all[k + 1][0] < all[k][0]) k++;
      if (all[k][0] >= last[0]) break;
      all[i] = all[k];
      i = k;
    }
    all[i] = last;
    return first;
  }
}

/**
 * The lines from block to block. They go round the blocks, and those that lead
 * to one block run together before it. They do not go round a block that is
 * `loose`: it may be put down on one of them.
 */
export function routes({ blocks }: Graph, loose?: string): Line[] {
  const xs = blocks.map((b) => b.at[0]);
  const ys = blocks.map((b) => b.at[1]);
  const [x0, y0] = [Math.min(...xs) - around, Math.min(...ys) - around];
  const wide = Math.max(...xs) + size[0] + around - x0 + 1;
  const high = Math.max(...ys) + size[1] + around - y0 + 1;
  const lines: Line[] = [];
  const jobs = blocks.flatMap((from) =>
    exitsOf(from).flatMap((exit) => {
      const to = blocks.findIndex((b) => b.id === from[exit]);
      if (to < 0) return [];
      const [start, way] = wayOut(from, exit);
      const end = door(blocks[to]);
      const far = Math.abs(start[0] - end[0]) + Math.abs(start[1] - end[1]);
      return [{ from, exit, to, start, way, end, far }];
    }),
  );
  const straight = (): Line[] =>
    jobs.map(({ from, exit, start, end }) => ({
      ...{ block: from.id, exit, points: [start, end] },
    }));
  if (!(wide * high <= cells)) return straight();
  const place = ([x, y]: Point) => (y - y0) * wide + (x - x0);
  const body = new Uint8Array(wide * high);
  for (const { id, at } of blocks)
    for (let x = 0; x <= size[0] && id !== loose; x++)
      for (let y = 0; y <= size[1]; y++)
        body[place([at[0] + x, at[1] + y])] = 1;
  /** Which block the line of a cell leads to, from 1, level and upright. */
  const taken = [new Uint16Array(wide * high), new Uint16Array(wide * high)];
  // Short lines are straight, and the long ones go round them.
  jobs.sort((a, b) => a.far - b.far);
  const cost = new Float32Array(wide * high * 4).fill(Infinity);
  const back = new Int32Array(wide * high * 4).fill(-1);
  /** The places that the line before has written to. */
  let used: number[] = [];
  let left = steps;
  for (const { from, exit, to, start, way, end } of jobs) {
    for (const k of used) [cost[k], back[k]] = [Infinity, -1];
    used = [];
    // The first cell is before the exit and the last one above the door.
    const first = place([start[0] + way[0], start[1] + way[1]]);
    const last = place([end[0], end[1] - 1]);
    const heap = new Heap();
    const guess = (at: number) =>
      Math.abs((at % wide) - (last % wide)) +
      Math.abs(Math.floor(at / wide) - Math.floor(last / wide));
    const begin = first * 4 + ways.findIndex((w) => w[0] === way[0] && w[1] === way[1]); // prettier-ignore
    cost[begin] = 0;
    used.push(begin);
    heap.push(guess(first), begin);
    let found = -1;
    for (let next = heap.pop(); next; next = heap.pop()) {
      if (--left < 0) break;
      const now = next[1];
      const [at, dir] = [now >> 2, now & 3];
      if (at === last && (dir === 1 || at === first)) {
        found = now;
        break;
      }
      if (next[0] > cost[now] + guess(at) + 0.01) continue;
      ways.forEach(([dx, dy], d) => {
        if (d === (dir ^ 2)) return;
        const [x, y] = [(at % wide) + dx, Math.floor(at / wide) + dy];
        if (x < 0 || y < 0 || x >= wide || y >= high) return;
        const cell = y * wide + x;
        const same = taken[d & 1][cell];
        const price =
          (same === to + 1 ? 0.6 : same ? along : 1) +
          (d === dir ? 0 : bend) +
          (body[cell] ? over : 0);
        // Into the door from above.
        const turn = cell === last && d !== 1 ? bend : 0;
        const k = cell * 4 + d;
        const sum = cost[now] + price + turn;
        if (sum >= cost[k]) return;
        used.push(k);
        cost[k] = sum;
        back[k] = now;
        heap.push(sum + guess(cell), k);
      });
      // Above the door it turns down.
      if (at === last && dir !== 1) {
        const k = at * 4 + 1;
        if (cost[now] < cost[k]) {
          used.push(k);
          cost[k] = cost[now];
          back[k] = now;
          heap.push(cost[k], k);
        }
      }
    }
    const points: Point[] = [];
    let nth = -1;
    for (let k = found; k >= 0; k = back[k]) nth++;
    for (let k = found; k >= 0; k = back[k], nth--) {
      const at = k >> 2;
      // By its exit a line stays alone, so that one sees whose it is.
      taken[k & 1][at] ||= nth < alone && points.length ? nobody : to + 1;
      points.unshift([(at % wide) + x0, Math.floor(at / wide) + y0]);
    }
    // No time is left: a straight line is better than none.
    lines.push({
      block: from.id,
      exit,
      points: corners([start, ...points, end]),
    });
  }
  return lines;
}

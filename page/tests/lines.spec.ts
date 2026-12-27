import { expect, test } from "@playwright/test";
import { connect, move, nets, remove } from "../src/board/doc";
import {
  choice,
  empty,
  id,
  legsOf,
  type Board,
  type Part,
  type Point,
  type Shape,
} from "../src/board/sheet";

const leg = (row: number) => ({ label: "", row, circle: 0, slash: 0 });
const shape = (inputs: number): Shape => ({
  left_lines: [],
  right_lines: [],
  left: Array.from({ length: inputs }, (_, i) => leg(i + 1)),
  right: [leg(1)],
  fields: 0,
  column: 3,
  size: [5, inputs + 1],
  title: "&",
});
const parts = new Map<string, Part>(
  [2, 3, 4].map((n) => [`and${n}`, { shape: shape(n), setting: {} }]),
);

/**
 * The same numbers every time, in whole numbers: a product of fractions loses
 * its last digits, and the numbers repeat too soon.
 */
function random(seed: number) {
  let s = seed;
  return (n: number) => {
    s = (Math.imul(s, 1103515245) + 12345) & 0x7fffffff;
    return (s >>> 16) % n;
  };
}

/** Which legs conduct to each other, as text. */
const joined = (board: Board) => {
  const legs = legsOf(board, parts);
  const { of } = nets(board, legs);
  const groups = new Map<string, string[]>();
  legs.forEach((all, i) =>
    all.forEach((p, k) => {
      const key = of(p);
      groups.set(key, [...(groups.get(key) ?? []), `${i}.${k}`]);
    }),
  );
  return [...groups.values()].map((g) => g.join(" ")).sort();
};
/** Legs or bodies of two elements in one place join by themselves. */
const apart = (board: Board) =>
  board.elements.every((a, i) =>
    board.elements.every(
      (b, k) =>
        k <= i || Math.abs(a.at[0] - b.at[0]) > 9 || Math.abs(a.at[1] - b.at[1]) > 6, // prettier-ignore
    ),
  );

test("lines keep their ends together however elements move", () => {
  let moves = 0;
  let slanted = 0;
  let drawn = 0;
  for (let seed = 1; seed <= 60; seed++) {
    const r = random(seed);
    let board: Board = {
      ...empty,
      elements: Array.from({ length: 8 }, (_, i) => ({
        part: `and${2 + r(3)}`,
        at: [(i % 4) * 16, Math.floor(i / 4) * 14] as Point,
      })),
    };
    for (let k = 0; k < 9; k++) {
      const legs = legsOf(board, parts);
      const [a, b] = [r(8), r(8)];
      const out = legs[a][legs[a].length - 1];
      const before = joined(board);
      const next = connect(board, parts, out, legs[b][r(legs[b].length - 1)]);
      // One more connection joins two groups and leaves the others alone.
      const lost = before.filter((g) => !joined(next).includes(g));
      expect(lost.length, `seed ${seed}, line ${k}`).toBeLessThanOrEqual(2);
      board = next;
    }
    for (let k = 0; k < 12; k++) {
      const chosen = new Set([r(8), ...(r(3) ? [] : [r(8), r(8)])]);
      const by: Point = [r(13) - 6, r(13) - 6];
      const next = move(board, parts, choice({ elements: chosen }), by);
      if (!apart(next)) continue;
      moves++;
      expect(joined(next), `seed ${seed}, move ${k}`).toEqual(joined(board));
      drawn += next.wires.length;
      slanted += next.wires.filter(
        (w) => w[0] !== w[2] && w[1] !== w[3],
      ).length;
      board = next;
    }
  }
  expect(moves).toBeGreaterThan(200);
  // Only where there is no room at all.
  expect(slanted).toBeLessThan(drawn / 100);
});

test("a branch cuts a line, and without it the line is whole again", () => {
  const at = (x: number, y: number) => ({ part: "and2", at: [x, y] as Point });
  let board: Board = { ...empty, elements: [at(0, 0), at(20, 0), at(20, 10)] };
  const [[, , out], [near], [far]] = legsOf(board, parts);
  board = connect(board, parts, out, near);
  expect(board.wires).toEqual([[6, 1, 19, 1]]);
  board = connect(board, parts, [12, 1], far);
  expect(board.wires).toHaveLength(4);
  expect(joined(board)).toContain("0.2 1.0 2.0");
  const branch = board.wires.flatMap((w, i) => (w[1] + w[3] > 2 ? [i] : []));
  board = remove(board, parts, choice({ wires: branch }));
  expect(board.wires).toEqual([[6, 1, 19, 1]]);
  expect(id(near)).toBe("19 1");
});

test("a bundle of lines goes without crossings and without slanted ones", () => {
  const of = (rows: number) => ({
    ...shape(rows),
    right: shape(rows).left,
  });
  for (let rows = 2; rows <= 8; rows++) {
    const parts = new Map([["bus", { shape: of(rows), setting: {} }]]);
    for (const down of [-5, -2, 0, 1, 4])
      for (const gap of [rows + 2, rows + 5]) {
        const label = `${rows} lines, ${down} down, ${gap} apart`;
        const far: Point = [7 + gap, down];
        let board: Board = {
          ...empty,
          elements: [
            { part: "bus", at: [0, 0] },
            { part: "bus", at: far },
          ],
        };
        const [a, b] = legsOf(board, parts);
        for (let i = 0; i < rows; i++)
          board = connect(board, parts, a[rows + i], b[i]);
        const level = board.wires.filter((w) => w[1] === w[3]);
        const upright = board.wires.filter((w) => w[0] === w[2]);
        expect(level.length + upright.length, label).toBe(board.wires.length);
        const between = (v: number, p: number, q: number) =>
          v > Math.min(p, q) && v < Math.max(p, q);
        const crossed = level.filter((l) =>
          upright.some(
            (u) => between(u[0], l[0], l[2]) && between(l[1], u[1], u[3]),
          ),
        );
        expect(crossed, label).toEqual([]);
      }
  }
});

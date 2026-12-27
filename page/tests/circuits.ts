import { expect, type Page } from "@playwright/test";
import { empty, type Board, type Name, type Point } from "../src/board/sheet";

const name = (name: string, at: Point, side: 1 | -1): Name => ({
  ...{ name, at },
  shift: [2 * side, 0],
});

/** `f = a·b ∨ ¬a·c`, which has a wrong pulse when `a` falls. */
export const example: Partial<Board> = {
  elements: [
    { part: "and2", at: [6, 3] },
    { part: "inverter", at: [6, 8] },
    { part: "and2", at: [16, 8] },
    { part: "or2", at: [26, 3] },
  ],
  wires: [
    [12, 4, 25, 4],
    [11, 9, 15, 9],
    [22, 9, 23, 9],
    [23, 5, 23, 9],
    [23, 5, 25, 5],
  ],
  names: [
    name("a", [5, 4], -1),
    name("b", [5, 5], -1),
    name("a", [5, 9], -1),
    name("c", [15, 10], -1),
    name("f", [32, 4], 1),
  ],
  presses: ["a", "b", "c"].map((signal) => ({ at: 0, signal, value: false })),
};

/** Elements with three inputs side by side, all their legs named. */
export const line = (part: string, count: number): Partial<Board> => {
  const all = Array.from({ length: count }, (_, i) => i);
  return {
    elements: all.map((i) => ({ part, at: [i * 16, (i % 3) * 7] })),
    names: all.flatMap((i) => [
      ...[1, 2, 3].map((k) =>
        name(`x${i * 3 + k}`, [i * 16 - 1, (i % 3) * 7 + k], -1),
      ),
      name(`f${i + 1}`, [i * 16 + 6, (i % 3) * 7 + 1], 1),
    ]),
  };
};

const work = (page: Page) =>
  page.evaluate(() => JSON.parse(localStorage.getItem("compguru.work") ?? ""));
export const circuits = async (page: Page) =>
  (await work(page)).circuits.length as number;
/** The circuit that is open, as the program keeps it. */
export const stored = async (page: Page) => {
  const { circuits, open } = await work(page);
  return circuits.find((c: { id: string }) => c.id === open).board;
};
/** Opens circuits that were not drawn in the page. */
export const opened = async (page: Page, ...boards: Partial<Board>[]) => {
  // The page has written its own beginning by then.
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await page.evaluate(
    (boards) =>
      localStorage.setItem(
        "compguru.work",
        JSON.stringify({
          circuits: boards.map((board, i) => ({ id: `${i}`, name: "", board })),
          open: "0",
          views: { diagram: true, table: false, pulses: true },
        }),
      ),
    boards.map((b) => ({ ...empty, ...b })),
  );
  await page.reload();
  await expect(page.locator(".sheet [data-element]").first()).toBeVisible();
  await still(page);
};
/**
 * Waits until the sheet has its place. The diagram comes with the first answer
 * of the core and makes the sheet lower, and the drawing is fitted anew.
 */
const still = (page: Page) =>
  page.locator(".sheet").evaluate(async (sheet) => {
    const place = () => {
      const { width, height } = sheet.getBoundingClientRect();
      const view = sheet.querySelector("[data-view]");
      return `${width} ${height} ${view?.getAttribute("transform")}`;
    };
    const wait = () => new Promise((done) => setTimeout(done, 50));
    for (let last = "", same = 0; same < 4; await wait()) {
      const now = place();
      same = now === last ? same + 1 : 0;
      last = now;
    }
  });
export const ask = async (page: Page, command: string, data: object) =>
  (await page.request.post(`/api/${command}`, { data })).json();

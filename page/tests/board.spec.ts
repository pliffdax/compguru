import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { groups, known, keyOf } from "../src/board/families";
import { find } from "../src/board/find";
import type { Board, Name, Press, Wire } from "../src/board/sheet";
import {
  ask,
  circuits,
  example,
  line,
  opened,
  still,
  stored,
} from "./circuits";

const cell = 13;

test.beforeEach(async ({ page }) => {
  page.on("pageerror", (e) => {
    throw e;
  });
  await page.goto("./");
  await opened(page, example);
  await expect(page.locator(".sheet .title").getByText("&")).toHaveCount(2);
});

/** Where a cell of the drawing is on the screen. */
const spot = (page: Page, x: number, y: number) =>
  page.locator(".sheet svg > g").evaluate(
    (g, [x, y]) => {
      const m = (g as SVGGElement).getScreenCTM() as DOMMatrix;
      return { x: m.a * x + m.e, y: m.d * y + m.f };
    },
    [x * cell, y * cell],
  );
const click = async (page: Page, x: number, y: number) => {
  const p = await spot(page, x, y);
  await page.mouse.click(p.x, p.y);
};
type Place = [x: number, y: number];
type Named = { name: string };
const pull = async (page: Page, from: Place, to: Place) => {
  const [a, b] = [await spot(page, ...from), await spot(page, ...to)];
  await page.mouse.move(a.x, a.y);
  await page.mouse.down();
  await page.mouse.move((a.x + b.x) / 2, (a.y + b.y) / 2);
  await page.mouse.move(b.x, b.y);
  await page.mouse.up();
};
const pick = (page: Page, name: string) =>
  page.locator(".library").getByRole("button", { name, exact: true }).click();
/** Takes an element from the list and puts it on the sheet. */
const place = async (page: Page, name: string, x: number, y: number) => {
  await pick(page, name);
  await put(page, x, y);
};
const put = async (page: Page, x: number, y: number) => {
  const p = await spot(page, x, y);
  await page.mouse.move(p.x, p.y);
  await expect(page.locator(".sheet [data-ghost] .title")).not.toHaveText("…");
  await page.mouse.click(p.x, p.y);
  // The hand goes on with it until the person has enough.
  await page.keyboard.press("Escape");
  await expect(page.locator(".sheet [data-ghost]")).toHaveCount(0);
};
const live = (page: Page, name: string) =>
  page.getByRole("switch", { name, exact: true }).first();
const digit = (page: Page, name: string) =>
  page
    .locator(".sheet .signal")
    // A sign without width stands behind a lower index.
    .filter({ has: page.locator(`text=/^${name}\\u200b?$/`) })
    .locator(".digit text")
    .first();
const menu = async (page: Page, name: string) => {
  await page.getByRole("button", { name: "Ще", exact: true }).click();
  await page.locator(".board-menu").getByRole("button", { name }).click();
};
const moment = (page: Page) => page.getByLabel("Момент часу");
const wipe = async (page: Page) => {
  await click(page, 3, 13);
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.press("Delete");
  await expect(page.locator(".sheet [data-element]")).toHaveCount(0);
};

test("an element is put, joined and named, and it works", async ({ page }) => {
  await wipe(page);
  await pick(page, "І-НЕ");
  await page.locator(".placing").getByLabel("входів", { exact: true }).fill("5"); // prettier-ignore
  await expect(page.locator(".placing")).toContainText("немає в AFDK");
  await put(page, 12, 9);
  await place(page, "НЕ", 24, 9);
  let now = await stored(page);
  await expect
    .poll(async () => (now = await stored(page)).elements)
    .toHaveLength(2);
  const [a, b] = now.elements;
  expect([a.part, b.part]).toEqual(["nand5", "inverter"]);
  await pull(page, [a.at[0] + 6, a.at[1] + 1], [b.at[0] - 1, b.at[1] + 1]);
  await expect(page.locator(".sheet .line")).not.toHaveCount(0);

  // One choice is enough for all the names.
  await pick(page, "Вхід або вихід");
  for (const [i, name] of ["x1", "x2", "x3", "x4", "x5"].entries()) {
    await click(page, a.at[0] - 1, a.at[1] + i + 1);
    await expect(page.getByLabel("Сигнал", { exact: true })).toHaveValue(name);
  }
  await click(page, b.at[0] + 5, b.at[1] + 1);
  await expect(page.getByLabel("Сигнал", { exact: true })).toBeFocused();
  await page.keyboard.type("f");
  await page.keyboard.press("Enter");
  await expect(digit(page, "f")).toHaveText("1");
  await live(page, "x3").click();
  await expect(digit(page, "f")).toHaveText("0");

  await page.getByRole("button", { name: "Таблиця", exact: true }).click();
  const rows = page.getByRole("grid").locator("tbody tr");
  await expect(rows).toHaveCount(32);
  await expect(rows.last()).toHaveText("111111");
  await expect(rows.nth(30)).toHaveText("111100");
});

test("the truth table and the inputs go together", async ({ page }) => {
  const open = page.getByRole("button", { name: "Таблиця", exact: true }); // prettier-ignore
  await open.click();
  const rows = page.getByRole("grid").locator("tbody tr");
  const now = page.locator('.board-truth tr[aria-selected="true"]');
  await expect(rows).toHaveCount(8);
  await expect(now).toHaveText("0000");
  await live(page, "c").click();
  await expect(now).toHaveText("0011");

  // The row that is clicked goes to all inputs at once.
  await rows.nth(6).click();
  for (const [name, value] of [
    ["a", "1"],
    ["b", "1"],
    ["c", "0"],
    ["f", "1"],
  ])
    // prettier-ignore
    await expect(digit(page, name)).toHaveText(value);
  await expect(now).toHaveText("1101");
  // With the arrows a person goes through the whole table.
  await page.keyboard.press("ArrowUp");
  await expect(now).toHaveText("1010");
  await expect(digit(page, "f")).toHaveText("0");
  await page.keyboard.press("Home");
  await expect(now).toHaveText("0000");
  await expect(rows.first()).toBeFocused();
  // The window of the signals is named like the button, not like the panel.
  await page.locator(".board-truth").getByRole("button", { name: "Сигнали…" }).click(); // prettier-ignore
  const dialog = page.getByRole("dialog", { name: "Сигнали в таблиці" });
  const columns = await dialog.locator("li").evaluateAll(
    (all) =>
    all.map((li) => [...li.querySelectorAll("input, button")].map((e) => e.getBoundingClientRect().left).join()), // prettier-ignore
  );
  expect(columns).toHaveLength(4);
  expect(new Set(columns).size).toBe(1);
  await dialog.getByRole("button", { name: "Скасувати" }).click();
  await expect(dialog).toHaveCount(0);

  // Later the same values are a step of the timing diagram.
  await page.getByRole("button", { name: "Крок +10", exact: true }).click();
  await page.keyboard.press("Escape");
  await rows.nth(7).click();
  const pressed = async () =>
    (await stored(page)).presses
      .map((p: Press) => `${p.at} ${p.signal} ${p.value}`)
      .sort();
  await expect
    .poll(pressed)
    .toEqual([
      ...["0 a false", "0 b false", "0 c false"],
      ...["10 a true", "10 b true", "10 c true"],
    ]);

  // The panel opens the same way in the next drawing.
  await page.reload();
  await expect(rows).toHaveCount(8);
  await page.getByRole("button", { name: "Таблиця істинності: закрити" }).click(); // prettier-ignore
  await expect(page.locator(".board-truth")).toHaveCount(0);
  await expect(open).toHaveAttribute("aria-expanded", "false");
});

test("a name given by hand gets a column and a line beside the listed ones", async ({
  page,
}) => {
  const listed = { table: ["c", "b", "a", "f"], diagram: ["a", "", "f"] };
  await opened(page, { ...(await stored(page)), ...listed });
  const table = page.getByRole("button", { name: "Таблиця", exact: true }); // prettier-ignore
  await table.click();
  const heads = page.locator(".board-truth thead th");
  await expect(heads).toHaveText(["c", "b", "a", "f"]);
  // The first element gives a·b, and nobody has named its output.
  const [{ at }] = (await stored(page)).elements;
  await pick(page, "Вхід або вихід");
  await click(page, at[0] + 6, at[1] + 1);
  await expect(page.getByLabel("Сигнал", { exact: true })).toBeFocused();
  await page.keyboard.type("g");
  await page.keyboard.press("Enter");
  await expect(heads).toHaveText(["c", "b", "a", "f", "g"]);
  await expect(page.locator(".board-truth tbody tr").last()).toHaveText("11111"); // prettier-ignore
  await expect.poll(async () => (await stored(page)).diagram).toEqual(["a", "", "f", "g"]); // prettier-ignore
  // A copy has signals of its own, and they are new as well.
  await page.locator(".sheet").click({ position: { x: 5, y: 5 } });
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.press("ControlOrMeta+c");
  await page.keyboard.press("ControlOrMeta+v");
  await expect(page.locator(".sheet [data-element]")).toHaveCount(8);
  await expect(heads).toHaveCount(10);
  const { names, table: all } = await stored(page);
  expect(new Set(all)).toEqual(new Set(names.map((n: Named) => n.name)));
  // A copy that is deleted and a name that is taken away leave both lists.
  await page.keyboard.press("Delete");
  await expect(page.locator(".sheet [data-element]")).toHaveCount(4);
  await expect.poll(async () => (await stored(page)).table).toEqual([...listed.table, "g"]); // prettier-ignore
  await page.locator(".sheet .name").filter({ hasText: "g" }).dblclick();
  await page.getByLabel("Сигнал", { exact: true }).fill("");
  await page.keyboard.press("Enter");
  await expect(heads).toHaveText(listed.table);
  const lists = async () => {
    const { table, diagram } = await stored(page);
    return { table, diagram };
  };
  await expect.poll(lists).toEqual(listed);
});

test("the truth table of a circuit that remembers says so", async ({
  page,
}) => {
  const name = (name: string, at: Place, side: number): Name => ({
    ...{ name, at },
    shift: [2 * side, 0],
  });
  await opened(page, {
    elements: [
      { part: "nand2", at: [10, 4] },
      { part: "nand2", at: [10, 10] },
    ],
    wires: [
      ...[[16, 5, 18, 5], [18, 5, 18, 8], [18, 8, 7, 8], [7, 8, 7, 11], [7, 11, 9, 11]],
      ...[[16, 11, 17, 11], [17, 11, 17, 7], [17, 7, 8, 7], [8, 7, 8, 6], [8, 6, 9, 6]],
    ] as Wire[],
    names: [
      ...[name("S", [9, 5], -1), name("R", [9, 12], -1)],
      ...[name("Q", [18, 5], 1), name("P", [17, 11], 1)],
    ],
  }); // prettier-ignore
  await page.getByRole("button", { name: "Таблиця", exact: true }).click(); // prettier-ignore
  const now = page.locator('.board-truth tr[aria-selected="true"]');
  const keeps = page.getByText("Схема має пам’ять");
  await expect(now).toHaveText("1110");
  await page.getByRole("button", { name: "Крок +1", exact: true }).click();
  await live(page, "R").click();
  await expect(now).toHaveText("1001");
  await expect(digit(page, "Q")).toHaveText("0");
  await expect(keeps).toHaveCount(0);
  // The row begins anew, and the drawing goes on from the state before.
  await live(page, "R").click();
  await expect(now).toHaveText("1110");
  await expect(keeps).toBeVisible();
  await expect(digit(page, "Q")).toHaveText("0");
});

test("a table that is too large says it in its own place", async ({ page }) => {
  await opened(page, {
    elements: [{ part: "and12", at: [10, 4] }],
    names: Array.from({ length: 12 }, (_, i) => ({
      ...{ name: `x${i + 1}`, at: [9, 5 + i] },
      shift: [-2, 0],
    })),
  });
  await page.getByRole("button", { name: "Таблиця", exact: true }).click(); // prettier-ignore
  await expect(page.locator(".board-truth .hint")).toHaveText(
    "Таблиця вміщує до 10 входів, а тут їх 12. Виберіть менше сигналів.",
  );
  await expect(page.locator(".troubles")).toHaveCount(0);
});

test("an output of a ПЛМ has one inversion, the circle", async ({ page }) => {
  // So AFDK keeps it: inside the array and not at its leg.
  await opened(page, {
    elements: [
      {
        ...{ part: "pla4", at: [14, 5] },
        products: { rows: ["1--- 1000"], inverted: "1000" },
      },
    ],
    names: [
      { name: "x", at: [13, 6], shift: [-2, 0] },
      { name: "c", at: [13, 11], shift: [-2, 0] },
      { name: "y", at: [23, 6], shift: [2, 0] },
    ],
  });
  await page.getByRole("button", { name: "Таблиця", exact: true }).click(); // prettier-ignore
  const rows = page.getByRole("grid").locator("tbody tr");
  await expect(rows).toHaveText(["00z", "011", "10z", "110"]);
  await expect(page.locator(".board-truth")).toContainText(
    "усі виходи на лінії вимкнено",
  );
  const circles = page.locator(".sheet .part circle");
  await expect(circles).toHaveCount(1);

  await click(page, 18, 8);
  await expect(page.locator(".about")).toBeVisible();
  await expect(page.locator(".about")).not.toContainText("нверсні");
  await page.locator(".placing").getByRole("button", { name: "інверсія" }).click(); // prettier-ignore
  const leg = page.locator(".placing").getByRole("button", { name: "Y3" });
  await expect(leg).toHaveAttribute("aria-pressed", "true");
  await leg.click();
  await expect(circles).toHaveCount(0);
  await expect(rows).toHaveText(["00z", "010", "10z", "111"]);
  await expect
    .poll(async () => (await stored(page)).elements[0])
    .toMatchObject({ products: { rows: ["1--- 1000"], inverted: "" } });
});

/** Whether the chosen element is out of the sheet or under its bar or card. */
const covered = (page: Page) =>
  page.locator(".desk").evaluate((desk) => {
    const box = (e: Element) => e.getBoundingClientRect();
    const [part] = [...desk.querySelectorAll(".part[data-chosen] .body")];
    const own = box(part);
    const sheet = box(desk.querySelector(".sheet") as Element);
    const over = [...desk.querySelectorAll(".placing, .about")].map(box);
    return (
      own.left < sheet.left ||
      own.right > sheet.right ||
      own.top < sheet.top ||
      own.bottom > sheet.bottom ||
      over.some(
        (b) =>
          Math.min(b.right, own.right) > Math.max(b.left, own.left) &&
          Math.min(b.bottom, own.bottom) > Math.max(b.top, own.top),
      )
    );
  });

test("an element that the keyboard brings is in sight", async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 600 });
  const search = page.getByRole("searchbox", { name: "Знайти елемент" });
  for (const typed of ["і", "генератор", "озп на шині", "плм", "лічильник"]) {
    await search.fill(typed);
    await search.press("Enter");
    await expect(page.locator(".sheet .part[data-chosen]")).toHaveCount(1);
    await expect.poll(() => covered(page), typed).toBe(false);
  }
});

test("an element stays clear of its card in a full sheet", async ({ page }) => {
  const parts = page.locator(".sheet .part");
  const title = page.locator(".sheet .part[data-chosen] .title");
  const search = page.getByRole("searchbox", { name: "Знайти елемент" });
  const bring = async (typed: string) => {
    await search.fill(typed);
    await search.press("Enter");
  };
  await expect(parts).toHaveCount(4);
  // The first element comes in the very moment when the sheet becomes small.
  await search.fill("і");
  await search.evaluate((field) => {
    const enter = { key: "Enter", bubbles: true };
    const press = () => field.dispatchEvent(new KeyboardEvent("keydown", enter)); // prettier-ignore
    addEventListener("resize", press, { once: true });
  });
  await page.setViewportSize({ width: 900, height: 600 });
  await expect(parts).toHaveCount(5);

  // The core tells the shape of the generator only when the memory is there.
  let answer: () => void = () => undefined;
  const late = new Promise<void>((done) => (answer = done));
  await page.route("**/api/board_parts", async (route) => {
    await late;
    await route.continue();
  });
  await bring("генератор");
  await bring("озп на шині");
  await expect(title).toHaveText("RAM");
  await expect(page.locator(".sheet .title")).toHaveText(["&", "1", "&", "1", "&", "RAM"]); // prettier-ignore
  await expect.poll(() => covered(page), "RAM").toBe(false);
  answer();
  await expect(parts).toHaveCount(7);

  // Then no free place is left beside the card.
  await bring("плм");
  await expect(title).toHaveText("PLM");
  await expect.poll(() => covered(page), "PLM").toBe(false);

  // A panel makes the sheet narrower, and the card comes along with its edge.
  const table = page
    .locator(".board-views")
    .getByRole("button", { name: "Таблиця", exact: true });
  for (const open of [1, 0]) {
    await table.click();
    await expect(page.locator(".board-truth")).toHaveCount(open);
    await expect.poll(() => covered(page), `table ${open}`).toBe(false);
  }
});

test("what is chosen last stays chosen when the core answers late", async ({
  page,
}) => {
  const search = page.getByRole("searchbox", { name: "Знайти елемент" });
  const chosen = page.locator(".sheet .part[data-chosen] .title");
  let answer: () => void = () => undefined;
  const late = new Promise<void>((done) => (answer = done));
  await page.route("**/api/board_parts", async (route) => {
    await late;
    await route.continue();
  });
  // The shape of this one is asked for, that of the memory is known.
  await search.fill("генератор");
  await search.press("Enter");
  await search.fill("озп на шині");
  await search.press("Enter");
  await expect(chosen).toHaveText("RAM");
  answer();
  await expect(page.locator(".sheet .part")).toHaveCount(6);
  await expect(chosen).toHaveText("RAM");
});

test("an element that the arrows move stays clear of its card", async ({
  page,
}) => {
  await page.setViewportSize({ width: 900, height: 600 });
  const search = page.getByRole("searchbox", { name: "Знайти елемент" });
  await search.fill("озп на шині");
  await search.press("Enter");
  await expect(page.locator(".about")).toBeVisible();
  await expect.poll(() => covered(page)).toBe(false);
  for (const key of ["ArrowRight", "ArrowDown", "ArrowLeft", "ArrowUp"])
    for (let i = 0; i < 6; i++) {
      await page.keyboard.press(`Shift+${key}`);
      await expect.poll(() => covered(page), `${key} ${i}`).toBe(false);
    }
});

test("a card leaves the bar of its element free", async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 600 });
  await page.getByRole("button", { name: "Таблиця", exact: true }).click(); // prettier-ignore
  const search = page.getByRole("searchbox", { name: "Знайти елемент" });
  for (const typed of ["плм", "озп"]) {
    await search.fill(typed);
    await search.press("Enter");
    await expect(page.locator(".about")).toBeVisible();
    await expect
      .poll(() =>
        page.locator(".desk").evaluate((desk) => {
          const [bar, card] = [".placing", ".about"].map((n) =>
            (desk.querySelector(n) as Element).getBoundingClientRect(),
          );
          return (
            bar.left < card.right &&
            bar.right > card.left &&
            bar.top < card.bottom
          );
        }),
      )
      .toBe(false);
  }
});

test("a new name that is taken back keeps what was pressed", async ({
  page,
}) => {
  await live(page, "b").click();
  await page.getByRole("button", { name: "Крок +10", exact: true }).click();
  await live(page, "b").click();
  const pressed = async () =>
    (await stored(page)).presses
      .map((p: Press) => `${p.at} ${p.signal} ${p.value}`)
      .sort();
  const before = await pressed();
  await page.locator(".sheet .name").filter({ hasText: "b" }).dblclick();
  await page.getByLabel("Сигнал", { exact: true }).fill("load");
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await pressed()).join()).toContain("load");
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(pressed).toEqual(before);
  await page.keyboard.press("ControlOrMeta+Shift+z");
  await expect.poll(async () => (await pressed()).join()).toContain("load");
});

test("names go on from leg to leg", async ({ page }) => {
  await wipe(page);
  await pick(page, "І");
  await page.locator(".placing").getByLabel("входів", { exact: true }).fill("4"); // prettier-ignore
  await put(page, 14, 9);
  let now = await stored(page);
  await expect
    .poll(async () => (now = await stored(page)).elements)
    .toHaveLength(1);
  const [x, y] = now.elements[0].at;
  const names = async () =>
    (await stored(page)).names.map((n: Named) => n.name);
  const field = page.getByLabel("Сигнал", { exact: true });

  // A click beside a leg is meant for the leg.
  await pick(page, "Вхід або вихід");
  await click(page, x - 2.2, y + 1);
  await expect(field).toBeFocused();
  await page.keyboard.type("a");
  await click(page, x - 1, y + 2);
  await expect(field).toHaveValue("x1");
  await expect(field).toBeFocused();
  await page.keyboard.type("b");
  await page.keyboard.press("Enter");
  await expect(field).toHaveCount(0);
  await click(page, x - 1, y + 3);
  await expect(field).toHaveValue("x1");
  await expect.poll(names).toEqual(["a", "b", "x1"]);
  expect((await stored(page)).names[0].at).toEqual([x - 1, y + 1]);

  // A pull is still a line, and any other click ends the names.
  await pull(page, [x - 1, y + 4], [x - 5, y + 7]);
  await expect.poll(async () => (await stored(page)).wires.length).toBeGreaterThan(0); // prettier-ignore
  await expect.poll(names).toEqual(["a", "b", "x1"]);
  await click(page, x + 2, y + 1);
  await expect(page.locator(".sheet .part[data-chosen]")).toHaveCount(1);
  await click(page, x + 7, y + 6);
  await expect(page.locator(".placing")).toHaveCount(0);
  await expect.poll(names).toEqual(["a", "b", "x1"]);
  await expect(page.getByRole("button", { name: "Вхід або вихід" })).toHaveAttribute("aria-pressed", "false"); // prettier-ignore
});

test("the sheet stays while the legs are named one after another", async ({
  page,
}) => {
  const elements = [0, 5, 10].map((y): Board["elements"][number] => ({
    ...{ part: "and3", at: [0, y] },
  }));
  await page.setViewportSize({ width: 1280, height: 1000 });
  await opened(page, { elements });
  await pick(page, "Вхід або вихід");
  const view = page.locator(".sheet [data-view]");
  // The first name opens the diagram, which may need room. The rows that come
  // after it only make the sheet a little lower.
  let place: string | null = null;
  for (const y of [1, 2, 3, 6, 7, 8]) {
    await click(page, -1, y);
    await expect(page.locator(".sheet .name")).toHaveCount(y > 3 ? y - 2 : y);
    await still(page);
    place ??= await view.getAttribute("transform");
    expect(await view.getAttribute("transform")).toBe(place);
  }
});

test("a typed name is taken wherever the person goes next", async ({
  page,
}) => {
  const field = page.getByLabel("Сигнал", { exact: true });
  const last = async () => (await stored(page)).names.slice(-1)[0].name;
  const type = async (old: string, name: string) => {
    await page.locator(".sheet .name").filter({ hasText: old }).dblclick();
    await expect(field).toBeFocused();
    await page.keyboard.type(name);
  };
  const sheet = page.locator(".sheet .drawn");
  await type("f", "no");
  await page.keyboard.press("Escape");
  await expect(field).toHaveCount(0);
  await expect(sheet).toBeFocused();
  // The digit gets the click, and the name is not lost.
  await type("f", "g");
  await live(page, "b").click();
  await expect(digit(page, "b")).toHaveText("1");
  await expect.poll(last).toBe("g");
  await type("g", "h");
  await click(page, 8, 6);
  await expect(page.locator(".sheet .part[data-chosen]")).toHaveCount(1);
  await expect.poll(last).toBe("h");
  await type("h", "y");
  await page.keyboard.press("Enter");
  await expect(sheet).toBeFocused();
  await expect.poll(last).toBe("y");
  // Every name was one step.
  await page.keyboard.press("ControlOrMeta+z");
  await page.keyboard.press("ControlOrMeta+z");
  await expect.poll(last).toBe("g");
});

test("a circuit can be drawn without a mouse", async ({ page }) => {
  await wipe(page);
  const key = async (name: string, times = 1) => {
    for (let i = 0; i < times; i++) await page.keyboard.press(name);
  };
  const find = async (what: string) => {
    const field = page.getByRole("searchbox", { name: "Знайти елемент" });
    await field.fill(what);
    await field.press("Enter");
  };
  const sheet = page.locator(".sheet .drawn");
  const all = page.locator(".sheet .part");
  const hint = page.locator(".sheet > .hint");
  const size = page.locator(".placing").getByLabel("входів", { exact: true });
  const name = page.getByLabel("Сигнал", { exact: true });
  const last = async () => {
    const { elements, wires, names } = await stored(page);
    return { elements, wires, names };
  };

  // An element comes to a free place, and the arrows move it.
  await find("і-не");
  await expect(all).toHaveCount(1);
  await expect(sheet).toBeFocused();
  await key("Shift+ArrowLeft", 2);
  // Enter goes to the settings, and Esc comes back to the element.
  await key("Enter");
  await expect(size).toBeFocused();
  await page.keyboard.type("3");
  await expect(all.locator("circle")).toHaveCount(1);
  await expect.poll(async () => (await last()).elements).toHaveLength(1);
  await expect.poll(async () => (await last()).elements[0].part).toBe("nand3");
  await key("Escape");
  await expect(all).toBeFocused();
  await find("");
  await page
    .locator(".library")
    .getByRole("button", { name: "НЕ", exact: true })
    .press("Enter");
  await expect(all).toHaveCount(2);
  await expect.poll(async () => (await last()).elements).toHaveLength(2);
  const [[ax, ay], [bx, by]] = (await last()).elements.map(
    (e: { at: Place }) => e.at,
  );
  expect(bx).toBeGreaterThan(ax + 8);

  // Names go from leg to leg, and a line from the output to the next input.
  await find("вхід");
  for (const typed of ["a", "b", "c"]) {
    await expect(hint).toHaveText("Enter – назвати сигнал");
    await key("Enter");
    await expect(name).toBeFocused();
    await page.keyboard.type(typed);
    await key("Enter");
    await expect(sheet).toBeFocused();
  }
  await key("Escape");
  await expect(hint).toHaveText("Enter – почати лінію");
  await key("Enter");
  await key("ArrowRight", bx - 1 - (ax + 6));
  await key(by > ay ? "ArrowDown" : "ArrowUp", Math.abs(by - ay));
  await expect(hint).toHaveText("Enter – закінчити лінію, Esc – скасувати");
  await key("Enter");
  await expect.poll(async () => (await last()).wires.length).toBeGreaterThan(0);
  await find("вхід");
  await key("Enter");
  await expect(name).toBeFocused();
  await page.keyboard.type("f");
  await key("Enter");
  await key("Escape");
  await expect(digit(page, "f")).toHaveText("0");
  for (const input of ["a", "b", "c"]) await live(page, input).press("Space");
  await expect(digit(page, "f")).toHaveText("1");

  // A name is reached like an element.
  const tag = page.locator(".sheet .tag").last();
  await tag.focus();
  await key("Enter");
  await expect(name).toBeFocused();
  await page.keyboard.type("y");
  await key("Enter");
  await expect(tag).toBeFocused();
  await expect
    .poll(async () => (await last()).names.map((n: Named) => n.name))
    .toEqual(["a", "b", "c", "y"]);
  await key("Delete");
  await expect(page.locator(".sheet .tag")).toHaveCount(3);
  await expect(sheet).toBeFocused();
  // The mouse takes over, and the cursor of the keyboard is gone.
  await key("ArrowUp");
  await expect(page.locator(".sheet .cursor")).toHaveCount(1);
  await sheet.hover();
  await expect(page.locator(".sheet .cursor")).toHaveCount(0);
});

/** Texts that a line of the drawing goes through. */
const struck = (page: Page) =>
  page.locator(".sheet .drawn").evaluate((svg) => {
    const points = [...svg.querySelectorAll<SVGPathElement>(".line")].flatMap(
      (path) => {
        const m = path.getScreenCTM() as DOMMatrix;
        const count = Math.floor(path.getTotalLength() / 3);
        return Array.from({ length: count + 1 }, (_, i) =>
          path.getPointAtLength(i * 3).matrixTransform(m),
        );
      },
    );
    return [...svg.querySelectorAll(".signal text")].flatMap((text) => {
      const { left, right, top, bottom } = text.getBoundingClientRect();
      const [middle, high] = [(top + bottom) / 2, (bottom - top) / 4];
      return points.some(
        (p) => p.x > left && p.x < right && Math.abs(p.y - middle) < high,
      )
        ? [text.textContent]
        : [];
    });
  });

test("names stand clear of the lines, and a copy of the drawing", async ({
  page,
}) => {
  await wipe(page);
  // An RS flip-flop: each output goes back to the other element.
  await place(page, "І-НЕ", 12, 6);
  await place(page, "І-НЕ", 12, 12);
  let now = await stored(page);
  await expect
    .poll(async () => (now = await stored(page)).elements)
    .toHaveLength(2);
  const [[x, y], [, low]] = now.elements.map((e: { at: Place }) => e.at);
  for (const [name, leg, row] of [
    ["S", x - 1, y + 1],
    ["R", x - 1, low + 2],
    ["Q", x + 6, y + 1],
    ["¬Q", x + 6, low + 1],
  ] as const) {
    await pick(page, "Вхід або вихід");
    await click(page, leg, row);
    await page.keyboard.type(name);
    await page.keyboard.press("Enter");
    await page.keyboard.press("Escape");
  }
  // The lines come after the names, so the names have to make way.
  await pull(page, [x + 6, y + 1], [x - 1, low + 1]);
  await pull(page, [x + 6, low + 1], [x - 1, y + 2]);
  await expect(page.locator(".sheet .dot")).not.toHaveCount(0);
  await expect(page.locator(".sheet .digit")).toHaveCount(4);
  expect(await struck(page)).toEqual([]);

  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.press("ControlOrMeta+d");
  await expect(page.locator(".sheet .digit")).toHaveCount(8);
  expect(await struck(page)).toEqual([]);
  // The copy stands under the first one and in sight.
  await expect(async () => {
    const [old, copy, sheet] = await page
      .locator(".sheet")
      .evaluate((sheet) => {
        const reach = (chosen: string) => {
          const all = sheet.querySelectorAll(`:is(.part, .signal)${chosen}`);
          const boxes = [...all].map((e) => e.getBoundingClientRect());
          return {
            count: boxes.length,
            top: Math.min(...boxes.map((b) => b.top)),
            bottom: Math.max(...boxes.map((b) => b.bottom)),
          };
        };
        const { bottom } = sheet.getBoundingClientRect();
        return [reach(":not([data-chosen])"), reach("[data-chosen]"), { bottom }] as const; // prettier-ignore
      });
    expect([old.count, copy.count]).toEqual([6, 6]);
    expect(copy.top).toBeGreaterThan(old.bottom);
    expect(copy.bottom).toBeLessThan(sheet.bottom);
  }).toPass({ timeout: 5000 });
});

test("the sheet goes along with a typed name and with the arrows", async ({
  page,
}) => {
  await wipe(page);
  const sheet = page.locator(".sheet");
  /** How far the right and the lower edge of something are from the sheet's. */
  const room = async (what: string) => {
    const [of, own] = [await sheet.boundingBox(), await sheet.locator(what).first().boundingBox()]; // prettier-ignore
    if (!of || !own) throw new Error(what);
    return [
      of.x + of.width - own.x - own.width,
      of.y + of.height - own.y - own.height,
    ];
  };
  // An inverter so near to the right edge that its name has no place there.
  const right = await sheet.locator("svg > g").evaluate((g) => {
    const m = (g as SVGGElement).getScreenCTM() as DOMMatrix;
    const edge = (g.closest(".sheet") as Element).getBoundingClientRect().right;
    return (edge - m.e) / m.a;
  });
  const [x, y] = [Math.floor(right / cell) - 4, 9];
  await place(page, "НЕ", x, y);
  await expect.poll(async () => (await stored(page)).elements).toHaveLength(1);
  const { at } = (await stored(page)).elements[0];
  await pick(page, "Вхід або вихід");
  await click(page, at[0] + 5, at[1] + 1);
  await page.keyboard.type("Carry");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await room(".tag"))[0]).toBeGreaterThan(8);

  await click(page, at[0] + 2, at[1] + 1);
  await expect(sheet.locator(".part[data-chosen]")).toHaveCount(1);
  for (let i = 0; i < 9; i++) await page.keyboard.press("Shift+ArrowDown");
  await expect.poll(async () => (await room(".part"))[1]).toBeGreaterThan(50);
  await expect.poll(async () => (await room(".tag"))[0]).toBeGreaterThan(8);
});

test("a large element opens its legs and delays over the bar", async ({
  page,
}) => {
  await wipe(page);
  await place(page, "Дешифратор", 14, 7);
  const bar = page.getByRole("group", { name: "Дешифратор 3" });
  const legs = bar.getByRole("button", { name: "інверсія" });
  await expect(bar.locator(".chips")).toHaveCount(0);
  const line = async () => (await legs.boundingBox())?.y ?? 0;
  const before = await line();
  await legs.click();
  await expect(bar.locator(".chips button")).toHaveCount(12);
  // The row of the legs opens above it.
  expect(await line()).toBeCloseTo(before, 0);
  await bar.locator(".chips button").last().click();
  await expect
    .poll(async () => (await stored(page)).elements[0].inverted)
    .toContain(12);
  // The element grows, and the row of its legs stays open.
  await bar.getByLabel("розрядів", { exact: true }).fill("4");
  const larger = page.getByRole("group", { name: "Дешифратор 4" });
  await expect(larger.locator(".chips button")).toHaveCount(21);
  await larger.getByRole("button", { name: "Видалити" }).click();
  await expect(page.locator(".sheet [data-element]")).toHaveCount(0);
});

test("a pressed button of a leg means a circle on the drawing", async ({
  page,
}) => {
  await wipe(page);
  // Where an element has circles from the beginning.
  const start: Record<string, string> = {
    JK: "R C S ¬Q",
    "D за рівнем": "R S",
    Регістр: "R S",
    "Дешифратор з НЕ": "0 1 2 3 4 5 6 7",
    "І-НЕ": "вихід",
  };
  const legs = page.locator(".placing .chips button");
  const circles = page.locator(".sheet .part circle");
  const pressed = page.locator('.placing .chips [aria-pressed="true"]');
  const names = () =>
    pressed.evaluateAll((all) =>
      all.map((b) => b.getAttribute("aria-label")).join(" "),
    );
  for (const [name, inverted] of Object.entries(start)) {
    await place(page, name, 14, 9);
    const more = page.locator(".placing .bar-more", { hasText: "інверсія" });
    await expect(legs.or(more).first()).toBeVisible();
    if (await more.count()) await more.click();
    expect(await names(), name).toBe(inverted);
    await expect(circles, name).toHaveCount(inverted.split(" ").length);
    const count = await circles.count();
    await pressed.first().click();
    await expect(circles, name).toHaveCount(count - 1);
    await expect(pressed, name).toHaveCount(count - 1);
    await page.locator(".placing").getByRole("button", { name: "Видалити" }).click(); // prettier-ignore
  }
});

test("an element is found by each of its names", async ({ page }) => {
  const names = (typed: string) =>
    find(typed).groups.flatMap((g) => g.families.map((f) => f.id));
  const memory = ["rom", "ram", "ram-shared", "pla", "buffer"];
  for (const typed of ["пам’ять", "пам'ять", "Memory"])
    expect(names(typed), typed).toEqual(memory);
  const triggers = ["d", "t", "rs", "jk", "d-latch", "rs-latch"];
  expect(names("тригер")).toEqual(triggers);
  expect(names("D-тригер")).toEqual(["d", "d-latch"]);
  expect(names("виключне або")).toEqual(["parity"]);
  expect(names("шина")).toEqual(["mux2x", "ram-shared", "buffer"]);
  expect(names("лічильник")).toEqual(["counter"]);
  expect(names("2І-НЕ")).toEqual(["nand"]);
  expect(names("і")).toEqual(["and", "nand", "and-or"]);
  const signs = { "=1": "parity", CT: "counter", RG: "store", MUX: "mux" };
  for (const [sign, id] of Object.entries(signs))
    expect(names(sign)[0], sign).toBe(id);
  for (const typed of [
    ...["вхід", "вихід", "сигнал", "output", "входи", "виходів"],
    ...["Вхід або вихід", "вхід і вихід", "Input or output"],
  ]) {
    expect(find(typed).signal, typed).toBe(true);
    expect(names(typed), typed).toEqual([]);
  }
  // One and many, and signs in the letters of either alphabet.
  const registers = ["store", "register"];
  const decoders = ["decoder", "decoder-inv"];
  const same = {
    ...{ лічильники: ["counter"], CT2: ["counter"] },
    ...{ регістр: registers, регістри: registers, Registers: registers },
    ...{ дешифратори: decoders, decoders },
    ...{ мультиплексори: ["mux", "mux2x"], mx: ["mux"] },
    ...{ "д-тригер": ["d", "d-latch"], "рс-тригер": ["rs", "rs-latch"] },
    ...{ шини: ["mux2x", "ram-shared", "buffer"], "пам’яті": memory },
    ...{ and: ["and", "and-or"], "і або": ["and-or"] },
  };
  for (const [typed, ids] of Object.entries(same))
    expect(names(typed), typed).toEqual(ids);
  // A heading as a whole brings all that is under it.
  for (const { name, families } of groups)
    for (const typed of name)
      expect(names(typed), typed).toEqual(
        expect.arrayContaining(families.map((f) => f.id)),
      );

  const field = page.getByRole("searchbox", { name: "Знайти елемент" });
  await field.fill("пам'ять");
  await expect(page.locator(".library .tile")).toHaveCount(memory.length);
  await field.fill("вхід");
  await field.press("Enter");
  await expect(
    page.getByRole("button", { name: "Вхід або вихід" }),
  ).toHaveAttribute("aria-pressed", "true");
  await field.fill("ьь");
  await expect(page.locator(".library")).toContainText("Такого елемента немає");
});

test("undo and redo, copy and delete", async ({ page }) => {
  await click(page, 8, 6);
  await expect(page.locator(".sheet .part[data-chosen]")).toHaveCount(1);
  await page.keyboard.press("Delete");
  await expect(page.locator(".sheet [data-element]")).toHaveCount(3);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(page.locator(".sheet [data-element]")).toHaveCount(4);
  await page.keyboard.press("ControlOrMeta+Shift+z");
  await expect(page.locator(".sheet [data-element]")).toHaveCount(3);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(page.locator(".sheet [data-element]")).toHaveCount(4);

  await page.keyboard.press("ControlOrMeta+a");
  await expect(page.locator(".placing")).toContainText("Вибрано елементів: 4");
  await page.keyboard.press("ControlOrMeta+d");
  await expect(page.locator(".sheet [data-element]")).toHaveCount(8);
  // The signals of the copy are other signals.
  await expect(page.locator(".sheet .name").filter({ hasText: "f" })).toHaveCount(2); // prettier-ignore
  await expect(live(page, "a2")).toBeVisible();
  await expect.poll(async () => (await stored(page)).elements.length).toBe(8);

  // Esc closes the menu first, and what is chosen stays chosen.
  await page.getByRole("button", { name: "Ще", exact: true }).click();
  await expect(page.locator(".board-menu")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator(".board-menu")).toBeHidden();
  await expect(page.locator(".sheet .part[data-chosen]")).toHaveCount(4);
});

test("an element that moves takes its lines along", async ({ page }) => {
  const lines = async () => (await stored(page)).wires;
  await pull(page, [28.5, 5.5], [30.5, 11.5]);
  await expect
    .poll(async () => (await stored(page)).elements[3].at)
    .toEqual([28, 9]);
  const ends = new Set(
    (await lines()).flatMap(([a, b, c, d]: number[]) => [`${a} ${b}`, `${c} ${d}`]), // prettier-ignore
  );
  expect(ends).toContain("27 10");
  expect(ends).toContain("27 11");
  await live(page, "c").click();
  await expect(digit(page, "f")).toHaveText("1");
});

test("time goes on, and the diagram shows the wrong pulse", async ({
  page,
}) => {
  await live(page, "b").click();
  await live(page, "c").click();
  await live(page, "a").click();
  await expect(digit(page, "f")).toHaveText("1");
  await page.getByRole("button", { name: "Крок +10", exact: true }).click();
  await expect(moment(page)).toHaveValue("10");
  // f falls for a moment while the inverter still works.
  await live(page, "a").click();
  await expect(moment(page)).toHaveValue("14");
  const path = page.locator('.timing [data-row="f"] .signal');
  await expect(path).toHaveAttribute("d", /H.*H.*H/);

  // The scale moves the time back, and the drawing shows that moment.
  const box = await page.locator(".timing svg").boundingBox();
  if (!box) throw new Error("no diagram");
  const last = await page
    .locator(".timing .now")
    .evaluate((p) => Number(p.getAttribute("d")?.match(/M([\d.]+)/)?.[1]));
  const zero = await page
    .locator(".timing .guide")
    .first()
    .evaluate((p) => Number(p.getAttribute("d")?.match(/M([\d.]+)/)?.[1]));
  const at = (t: number) => box.x + zero + ((last - zero) * t) / 14;
  await page.mouse.click(at(5), box.y + 8);
  await expect(moment(page)).toHaveValue("5");
  await expect(digit(page, "a")).toHaveText("1");

  // A click on the line of an input changes it from there on.
  const row = await page.locator('.timing [data-row="c"]').boundingBox();
  if (!row) throw new Error("no row");
  await page.mouse.click(at(7), row.y + row.height / 2);
  await expect
    .poll(async () => (await stored(page)).presses.at(-2))
    .toEqual({ at: 7, signal: "c", value: false });
  await page.getByRole("button", { name: "Очистити" }).click();
  await expect(moment(page)).toHaveValue("0");
});

test("a picture of an enlarged diagram has the part in sight", async ({
  page,
}) => {
  await live(page, "a").click();
  for (let i = 0; i < 4; i++)
    await page.getByRole("button", { name: "Крок +10", exact: true }).click();
  await expect(moment(page)).toHaveValue("40");
  // What is drawn into the picture, before it becomes points.
  await page.evaluate(() => {
    const write = XMLSerializer.prototype.serializeToString;
    XMLSerializer.prototype.serializeToString = function (node) {
      const svg = write.call(this, node);
      Object.assign(window, { svg });
      return svg;
    };
  });
  const picture = async () => {
    const saved = page.waitForEvent("download");
    await menu(page, "Зберегти діаграму як PNG…");
    expect((await saved).suggestedFilename()).toMatch(/\.png$/);
    return page.evaluate(() => {
      const { svg } = window as unknown as { svg: string };
      const all = new DOMParser().parseFromString(svg, "image/svg+xml");
      const texts = [...all.querySelectorAll("text")].map((n) => n.textContent);
      return {
        wide: Number(all.documentElement.getAttribute("width")),
        times: texts.filter((n) => /^\d/.test(n)).map(Number),
        names: texts.filter((n) => !/^\d/.test(n)),
      };
    });
  };
  const whole = await picture();
  expect(whole.times).toContain(0);
  expect(Math.max(...whole.times)).toBeGreaterThanOrEqual(40);

  const timing = page.locator(".timing");
  await timing.dispatchEvent("wheel", { ctrlKey: true, deltaY: -145 });
  await expect
    .poll(() => timing.evaluate((n) => n.scrollWidth / n.clientWidth))
    .toBeGreaterThan(4);
  await timing.evaluate((n) => (n.scrollLeft = n.scrollWidth * 0.4));
  const part = await picture();
  expect(part.names).toEqual(whole.names);
  expect(Math.min(...part.times)).toBeGreaterThan(10);
  expect(Math.max(...part.times)).toBeLessThan(35);
  expect(part.wide).toBeLessThan(
    (await timing.evaluate((n) => n.clientWidth)) + 200,
  );
  // Nothing of it stays in the window.
  await expect(timing.locator("svg")).toHaveCount(1);
});

test("the circuit runs by itself with a generator", async ({ page }) => {
  await wipe(page);
  await place(page, "Генератор", 8, 8);
  await place(page, "T", 22, 9);
  let now = await stored(page);
  await expect
    .poll(async () => (now = await stored(page)).elements)
    .toHaveLength(2);
  const [g, t] = now.elements;
  // The leg C is the fourth row, and Q the first one on the right.
  await pull(page, [g.at[0] + 5, g.at[1] + 1], [t.at[0] - 1, t.at[1] + 4]);
  await pick(page, "Вхід або вихід");
  await click(page, t.at[0] + 7, t.at[1] + 1);
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: "Пуск" }).click();
  // It takes four seconds, and longer on a computer that is busy.
  await expect
    .poll(async () => Number(await moment(page).inputValue()), {
      timeout: 20_000,
    })
    .toBeGreaterThan(45);
  await page.getByRole("button", { name: "Стоп" }).click();
  const path = page.locator('.timing [data-row="y1"] .signal').first();
  expect((await path.getAttribute("d"))?.match(/H/g)?.length).toBeGreaterThan(
    1,
  );
  expect(Number(await moment(page).inputValue())).toBeGreaterThan(45);
});

test("a circuit becomes an element of another one", async ({ page }) => {
  await page.getByRole("button", { name: "Нова схема", exact: true }).click();
  await expect.poll(() => circuits(page)).toBe(2);
  await expect(page.locator(".sheet [data-element]")).toHaveCount(0);
  await still(page);
  await page.getByRole("button", { name: "Поставити у відкриту схему: Схема 1" }).click(); // prettier-ignore
  await expect(page.locator(".placing")).toContainText("Схема 1");
  await put(page, 14, 8);
  await expect(page.locator(".sheet .title")).toHaveText("Схема 1");
  let now = await stored(page);
  await expect
    .poll(async () => (now = await stored(page)).elements)
    .toHaveLength(1);
  const { at } = now.elements[0];
  const [width] = now.library[0].shape.size;
  await pick(page, "Вхід або вихід");
  for (let i = 1; i < 4; i++) {
    await click(page, at[0] - 1, at[1] + i);
    await page.keyboard.press("Enter");
  }
  await click(page, at[0] + width + 1, at[1] + 1);
  await page.keyboard.press("Enter");
  await expect(digit(page, "y1")).toHaveText("1");
  // a, b and c from the top: without b nothing is left of a·b.
  await live(page, "x2").click();
  await expect(digit(page, "y1")).toHaveText("0");

  // It cannot be put into itself, however deep.
  await click(page, at[0] + 2, at[1] + 2);
  await page.keyboard.press("Escape");
  const p = await spot(page, at[0] + 2, at[1] + 2);
  await page.mouse.dblclick(p.x, p.y);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(/^Схема.1$/); // prettier-ignore
  await expect(page.locator(".rail .put")).toHaveCount(1);
  await expect(page.locator(".rail .put")).toBeDisabled();
  await page.locator(".tabs button", { hasText: "Схема 2" }).click();

  // AFDK has no such element, so the person says how to give it.
  await menu(page, "Зберегти для AFDK…");
  const saved = page.waitForEvent("download");
  await page.getByRole("button", { name: /Скласти зі стандартних/ }).click();
  const file = await saved;
  expect(file.suggestedFilename()).toBe("Схема 2.afp");
  // The same file opens again as a circuit of its own.
  await page.locator('.board-menu input[type="file"]').setInputFiles({
    name: "back.afp",
    mimeType: "application/octet-stream",
    buffer: readFileSync(await file.path()),
  });
  await expect.poll(() => circuits(page)).toBe(3);
  await expect(page.locator(".sheet [data-element]")).toHaveCount(4);
});

test("a circuit as an element comes with the keyboard as well", async ({
  page,
}) => {
  await page.getByRole("button", { name: "Нова схема", exact: true }).click();
  await expect(page.locator(".sheet [data-element]")).toHaveCount(0);
  await page.locator(".rail .put").press("Enter");
  await expect(page.locator(".sheet .title")).toHaveText("Схема 1");
  await expect(page.locator(".placing")).toContainText("Схема 1");
  await expect(page.locator(".sheet svg.drawn")).toBeFocused();
});

test("a memory and a clock have their own settings", async ({ page }) => {
  await wipe(page);
  await place(page, "ПЗП", 14, 9);
  const words = page.getByRole("grid", { name: "Вміст" });
  const kept = () => stored(page).then((b) => b.elements[0]?.words);
  await expect(words.getByRole("row")).toHaveCount(17);
  // Bits go one after another into the next word, as in a text.
  await words.focus();
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.type("10100110");
  await expect.poll(kept).toEqual([10, 6]);
  // Column 0 takes the word as a number, and a click turns a bit.
  await page.keyboard.press("Home");
  await page.keyboard.type("c");
  await expect.poll(kept).toEqual([10, 6, 12]);
  const row = words.getByRole("row", { name: /^2 / });
  await row.getByRole("gridcell").nth(1).click();
  await expect.poll(kept).toEqual([10, 6, 4]);
  // The keys of the sheet do not reach the element behind it.
  await page.keyboard.press("Delete");
  await expect.poll(kept).toEqual([10, 6]);
  // Words out of a report, as text or out of the cells of a table.
  const paste = (text: string) =>
    words.evaluate((grid, text) => {
      const clipboardData = new DataTransfer();
      clipboardData.setData("text/plain", text);
      grid.dispatchEvent(new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true })); // prettier-ignore
    }, text);
  await words.getByRole("row", { name: /^0 / }).getByRole("gridcell").first().click(); // prettier-ignore
  await paste("1\t0\t1\t0\n0\t1\t1\t0\n");
  await expect.poll(kept).toEqual([10, 6]);
  await paste("F\n3");
  await expect.poll(kept).toEqual([15, 3]);
  await paste("words\n3");
  await paste("1010\n0110");
  await expect.poll(kept).toEqual([10, 6]);
  await page.locator(".placing").getByLabel("слів", { exact: true }).fill("64"); // prettier-ignore
  await expect
    .poll(async () => (await stored(page)).elements[0])
    .toMatchObject({ part: "rom64x4", words: [10, 6] });

  // Neighbour outputs of a new clock follow each other, whatever its size.
  await wipe(page);
  await place(page, "Генератор", 14, 9);
  const clock = async () => (await stored(page)).elements[0]?.waves;
  const outputs = page.locator(".placing").getByLabel("виходів", { exact: true }); // prettier-ignore
  await outputs.fill("3");
  const usual = [0, 20, 0].map((phase) => [20, 20, phase]);
  await expect.poll(clock).toEqual(usual);
  await page.getByLabel("Вихід 1: тривалість 1", { exact: true }).fill("4");
  // A key and not `fill`: WebKit loses the second of two such texts in a row.
  await outputs.press("ArrowDown");
  await expect.poll(clock).toEqual([[20, 4, 0], usual[1]]);
});

test("the control legs of a register are chosen", async ({ page }) => {
  await wipe(page);
  await place(page, "Регістр", 14, 9);
  const part = async () => (await stored(page)).elements.at(0)?.part;
  await expect.poll(part).toBe("store4");
  const [{ at }] = (await stored(page)).elements;
  // A line at W, which must stay at W.
  await pull(page, [at[0] - 1, at[1] + 9], [at[0] - 5, at[1] + 9]);
  await expect.poll(async () => (await stored(page)).wires.length).toBe(1);
  await click(page, at[0] + 2, at[1] + 4);
  const bar = page.locator(".placing");
  await bar.getByRole("button", { name: "виводи" }).click();
  const leg = (name: string) =>
    page.locator(".extras").getByRole("button", { name, exact: true });
  await leg("S: установити одиниці").click();
  await expect.poll(part).toBe("rg4-z");
  await leg("+1: додати 1").click();
  await expect.poll(part).toBe("rg4-uz");
  await expect(page.locator(".sheet .leg", { hasText: "+1" })).toBeVisible();
  await leg("−1: відняти 1").click();
  // Those that AFDK has too keep their names.
  await expect.poll(part).toBe("counter4");
  const { shape } = (await ask(page, "board_parts", { keys: ["counter4"] })).counter4; // prettier-ignore
  const row = shape.left.find((l: { label: string }) => l.label === "W").row;
  await expect
    .poll(async () =>
      (await stored(page)).wires.flatMap(([a, b, c, d]) => [
        `${a} ${b}`,
        `${c} ${d}`,
      ]),
    ) // prettier-ignore
    .toContain(`${at[0] - 1} ${at[1] + row}`);
  await bar.getByRole("button", { name: "розрядів +" }).click();
  await expect.poll(part).toBe("counter5");
});

test("a gate gets a third state", async ({ page }) => {
  await wipe(page);
  await place(page, "Викл. АБО", 14, 9);
  const part = async () => (await stored(page)).elements.at(0)?.part;
  await expect.poll(part).toBe("xor2");
  const cs = page.locator(".extras").getByRole("button");
  await cs.click();
  await expect.poll(part).toBe("parity2-cs");
  await expect(page.locator(".sheet .leg", { hasText: "CS" })).toBeVisible();
  await cs.click();
  await expect.poll(part).toBe("xor2");
});

test("a new RAM holds ones, and zeros are written there", async ({ page }) => {
  await wipe(page);
  await place(page, "ОЗП", 14, 9);
  const words = page.getByRole("grid", { name: "Вміст" });
  const first = words.getByRole("gridcell").first();
  await expect(first).toHaveText("F");
  const held = async () => (await stored(page)).elements.at(0)?.words;
  expect(await held()).toBeUndefined();
  await words.focus();
  await page.keyboard.press("Delete");
  await expect(first).toHaveText("0");
  await expect.poll(held).toEqual([0, ...Array.from({ length: 15 }, () => 15)]);
});

test("the list has every element of AFDK", async ({ page }) => {
  for (const { key } of await ask(page, "board_library", {})) {
    const found = known(key);
    expect(found && keyOf(found.family, found.sizes, found.legs), key).toBe(
      key,
    );
  }
  const keys = groups
    .flatMap((g) => g.families)
    .flatMap((f) => [
      keyOf(f, f.sizes.map((s) => s.start)),
      keyOf(f, f.sizes.map((s) => s.min)),
      keyOf(f, f.sizes.map((s) => s.max)),
    ]); // prettier-ignore
  // So does one with other legs than usual.
  for (const key of [
    "and4-cs",
    "parity2-cs",
    "pla4x4-always",
    "pla2x3-always",
    "rg8",
    "rg4-lz",
    "rg32-lrudzs",
  ]) {
    const found = known(key);
    expect(found && keyOf(found.family, found.sizes, found.legs), key).toBe(
      key,
    );
    keys.push(key);
  }
  const parts = await ask(page, "board_parts", { keys });
  for (const [key, part] of Object.entries(parts))
    expect(part, key).not.toBeNull();
  // The mark in the list is the one on the sheet. A flip-flop says its kind
  // there, and І-АБО has two marks.
  const kinds = ["d", "t", "rs", "jk", "d-latch", "rs-latch", "and-or"];
  for (const f of groups.flatMap((g) => g.families))
    if (!kinds.includes(f.id)) {
      const { shape } = parts[keyOf(f, f.sizes.map((s) => s.start))]; // prettier-ignore
      expect(f.sign, f.id).toBe(shape.title);
    }
});

test("a drawing opens whole and beside the buttons in the corner", async ({
  page,
}) => {
  await opened(page, line("and3", 9));
  for (const [width, height] of [
    [1280, 800],
    [900, 600],
    [1600, 700],
  ]) {
    await page.setViewportSize({ width, height });
    await expect(async () => {
      const [least, most, covered] = await page
        .locator(".sheet")
        .evaluate((sheet) => {
          const box = (e: Element) => e.getBoundingClientRect();
          const all = [...sheet.querySelectorAll(".part, .signal text")];
          const boxes = all.map(box);
          const s = box(sheet);
          const zoom = box(sheet.querySelector(".zoom") as Element);
          return [
            Math.min(...boxes.flatMap((b) => [b.left - s.left, b.top - s.top])),
            Math.min(...boxes.flatMap((b) => [s.right - b.right, s.bottom - b.bottom])), // prettier-ignore
            boxes.filter((b) => b.right > zoom.left && b.top < zoom.bottom).length, // prettier-ignore
          ];
        });
      expect(least).toBeGreaterThan(8);
      expect(most).toBeGreaterThan(8);
      expect(covered).toBe(0);
    }).toPass({ timeout: 5000 });
  }
});

test("a panel does not cover the drawing", async ({ page }) => {
  const covered = () =>
    page.locator(".sheet").evaluate((sheet) => {
      const { left, right } = sheet.getBoundingClientRect();
      return [...sheet.querySelectorAll(".part, .signal text")]
        .map((e) => e.getBoundingClientRect())
        .filter((b) => b.left < left || b.right > right).length;
    });
  const table = page
    .locator(".board-views")
    .getByRole("button", { name: "Таблиця", exact: true });
  await page.locator(".sheet .part").first().click();
  await table.click();
  await expect(page.locator(".board-truth")).toBeVisible();
  await expect.poll(covered).toBe(0);
  // Also when the person has drawn something in between.
  await table.click();
  await expect(page.locator(".board-truth")).toHaveCount(0);
  const [x, y] = (await stored(page)).elements.slice(-1)[0].at;
  await pull(page, [x + 2, y + 2], [x + 2, y + 4]);
  await table.click();
  await expect.poll(covered).toBe(0);
  // Who has enlarged the drawing keeps the place that they look at.
  const view = page.locator(".sheet [data-view]");
  const zoom = page.getByRole("button", { name: "Збільшити" });
  await zoom.click();
  await zoom.click();
  const chosen = (await view.getAttribute("transform")) ?? "";
  await table.click();
  await expect(page.locator(".board-truth")).toHaveCount(0);
  await expect(view).toHaveAttribute("transform", chosen);
  // And who has made it smaller keeps its size.
  const size = async () =>
    /scale\((.+)\)/.exec((await view.getAttribute("transform")) ?? "")?.[1];
  await page.getByRole("button", { name: "Показати все" }).click();
  for (let i = 0; i < 3; i++) await page.getByRole("button", { name: "Зменшити" }).click(); // prettier-ignore
  const small = await size();
  for (const open of [1, 0]) {
    await table.click();
    await expect(page.locator(".board-truth")).toHaveCount(open);
    await expect.poll(covered).toBe(0);
    expect(await size()).toBe(small);
  }
});

test("many signals do not push the first hint out of sight", async ({
  page,
}) => {
  await page.setViewportSize({ width: 900, height: 600 });
  await opened(page, line("and3", 3));
  await expect(page.locator(".timing [data-row]")).toHaveCount(12);
  const [hint, panel] = await Promise.all([
    page.getByText("Задайте входи й натисніть «Пуск»").boundingBox(),
    page.locator(".below-body").boundingBox(),
  ]);
  if (!hint || !panel) throw new Error("no hint");
  expect(hint.y).toBeGreaterThan(panel.y);
  expect(hint.y + hint.height).toBeLessThan(panel.y + panel.height);
});

test("a circuit is tried with other delays and a limit", async ({ page }) => {
  await moment(page).fill("25");
  await page.keyboard.press("Enter");
  await expect(moment(page)).toHaveValue("25");

  await menu(page, "Моделювання…");
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Розкид затримок, ± %", { exact: true }).fill("20");
  await dialog.getByRole("button", { name: "Інші відхилення" }).click();
  await dialog.getByLabel("Входів на один вихід, не більше", { exact: true }).fill("1"); // prettier-ignore
  await dialog.getByRole("button", { name: "Готово" }).click();
  await expect
    .poll(() => stored(page))
    .toMatchObject({ spread: 20, chance: 1, load: 1 });
  await expect(page.getByRole("button", { name: "±20 %" })).toBeVisible();
  await expect(page.locator(".troubles")).toHaveCount(0);
});

test("one element is put again and again until Esc", async ({ page }) => {
  await wipe(page);
  await pick(page, "І");
  const all = page.locator(".sheet [data-element]");
  for (const [i, [x, y]] of [
    [6, 3],
    [6, 9],
    [18, 6],
  ].entries()) {
    // prettier-ignore
    await click(page, x, y);
    await expect(all).toHaveCount(i + 1);
  }
  await expect(page.getByRole("button", { name: "І", exact: true })).toHaveAttribute("aria-pressed", "true"); // prettier-ignore
  // Enter ends it too. The last one stays chosen, and a click puts no more.
  await page.keyboard.press("Enter");
  await expect(page.locator(".sheet .part[data-chosen]")).toHaveCount(1);
  await expect(page.locator(".placing .chips button")).toHaveCount(3);
  await click(page, 18, 13);
  await expect(all).toHaveCount(3);

  // A pull from a leg is a line, although the hand still has the element.
  await pick(page, "НЕ");
  await click(page, 26, 12);
  await expect(all).toHaveCount(4);
  const [a, , c] = (await stored(page)).elements;
  await pull(page, [a.at[0] + 6, a.at[1] + 1], [c.at[0] - 1, c.at[1] + 1]);
  await expect(all).toHaveCount(4);
  await expect.poll(async () => (await stored(page)).wires.length).toBeGreaterThan(0); // prettier-ignore
});

test("the bin of a signal is never over its name", async ({ page }) => {
  // At both sides of a drawing and in the middle over a line.
  const [{ at }] = (await stored(page)).elements;
  await pick(page, "Вхід або вихід");
  await click(page, at[0] + 6, at[1] + 1);
  await expect(page.getByLabel("Сигнал", { exact: true })).toBeFocused();
  await page.keyboard.type("g");
  await page.keyboard.press("Enter");
  for (const name of ["a", "f", "g"]) {
    await page.keyboard.press("Escape");
    const tag = page.locator(".sheet .name").filter({ hasText: name }).first();
    await tag.click();
    const bin = page.locator(".placing").getByRole("button", { name: "Видалити" }); // prettier-ignore
    const [t, b] = [await tag.boundingBox(), await bin.boundingBox()];
    if (!t || !b) throw new Error("not there");
    expect(b.x >= t.x + t.width || b.x + b.width <= t.x, name).toBe(true);
  }
});

test("what the frame has caught is seen before it is let go", async ({
  page,
}) => {
  const chosen = page.locator(".sheet .part[data-chosen]");
  const boxes = await page.locator(".sheet [data-element]").evaluateAll((all) =>
    all.map((e) => {
      const { left, top, right, bottom } = e.getBoundingClientRect();
      return [left, top, right, bottom];
    }),
  );
  const edge = (k: number, of: (...n: number[]) => number) => of(...boxes.map((b) => b[k])); // prettier-ignore
  await page.mouse.move(edge(2, Math.max) + 8, edge(3, Math.max) + 8);
  await page.mouse.down();
  await expect(chosen).toHaveCount(0);
  await page.mouse.move(edge(0, Math.min) - 4, edge(1, Math.min) - 4, { steps: 3 }); // prettier-ignore
  await expect(chosen).toHaveCount(boxes.length);
  await page.mouse.up();
  await expect(page.locator(".placing")).toContainText(`Вибрано елементів: ${boxes.length}`); // prettier-ignore
});

test("the diagram and the table are pulled to another size", async ({
  page,
}) => {
  await page.getByRole("button", { name: "Таблиця", exact: true }).click();
  for (const [edge, of, side, by] of [
    [
      "Потягніть, щоб змінити висоту діаграми",
      ".below-body",
      "height",
      [0, -90],
    ],
    [
      "Потягніть, щоб змінити ширину таблиці",
      ".board-truth",
      "width",
      [-90, 0],
    ],
  ] as const) {
    const panel = page.locator(of);
    const size = async () => Math.round((await panel.boundingBox())?.[side] ?? 0); // prettier-ignore
    await still(page);
    const before = await size();
    const box = await page.getByRole("separator", { name: edge }).boundingBox();
    if (!box) throw new Error("no edge");
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + by[0], y + by[1], { steps: 3 });
    await page.mouse.up();
    await expect.poll(size).toBe(before + 90);
    await page.reload();
    await expect.poll(size).toBe(before + 90);
    await page.getByRole("separator", { name: edge }).dblclick();
    await expect.poll(size).toBe(before);
  }
});

test("the same element again frees the hand", async ({ page }) => {
  const tile = page.locator(".library").getByRole("button", { name: "І", exact: true }); // prettier-ignore
  await tile.click();
  await expect(tile).toHaveAttribute("aria-pressed", "true");
  await page.waitForTimeout(600);
  await tile.click();
  await expect(tile).toHaveAttribute("aria-pressed", "false");
  const count = await page.locator(".sheet [data-element]").count();
  await click(page, 8, 14);
  await expect(page.locator(".sheet [data-element]")).toHaveCount(count);
});

test("two clicks on a leg invert it while names are given as well", async ({
  page,
}) => {
  const [first] = (await stored(page)).elements;
  const inverted = async () => (await stored(page)).elements[0].inverted ?? [];
  const leg = await spot(page, first.at[0] - 0.5, first.at[1] + 1);
  await page.mouse.move(leg.x, leg.y);
  await expect(page.locator(".sheet > .hint")).toContainText("інверсію");
  await pick(page, "Вхід або вихід");
  await click(page, first.at[0] - 1, first.at[1] + 1);
  await page.keyboard.press("Enter");
  await page.mouse.dblclick(leg.x, leg.y);
  await expect.poll(inverted).toEqual([1]);
  await page.mouse.dblclick(leg.x, leg.y);
  await expect.poll(inverted).toEqual([]);
});

test("a window does not ask for its first button", async ({ page }) => {
  await page.locator(".below-tools").getByRole("button", { name: "Сигнали…" }).click(); // prettier-ignore
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeFocused();
  await dialog.getByRole("checkbox").first().uncheck();
  await dialog.focus();
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect.poll(async () => (await stored(page)).diagram).toEqual(["b", "c", "f"]); // prettier-ignore
});

test("a memory shows the word it gives and where the bits go", async ({
  page,
}) => {
  await wipe(page);
  await place(page, "ПЗП", 14, 9);
  await expect.poll(async () => (await stored(page)).elements).toHaveLength(1);
  const { at } = (await stored(page)).elements[0];
  const words = page.getByRole("grid", { name: "Вміст" });
  // Its highest output gets a name on the sheet.
  await pick(page, "Вхід або вихід");
  await click(page, at[0] + 9, at[1] + 1);
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
  await click(page, at[0] + 4, at[1] + 2);
  await expect(words.getByRole("columnheader").nth(2)).toHaveText("y1D4");
  // Every heading stands over its column.
  const left = async (role: "columnheader" | "gridcell", n: number) =>
    (await words.getByRole(role).nth(n).boundingBox())?.x;
  for (const k of [1, 2, 5])
    expect(await left("columnheader", k)).toBe(await left("gridcell", k - 1));
  // Free legs are 1: the memory is off, and no word is at its outputs.
  await expect(words.locator("[data-reads]")).toHaveCount(0);
  const bar = page.locator(".placing");
  await bar.getByRole("button", { name: "інверсія" }).click();
  await bar.getByRole("button", { name: "CS", exact: true }).click();
  await expect(words.locator("[data-reads]")).toHaveAttribute("aria-rowindex", "16"); // prettier-ignore
});

test("the digit of an input beside an element covers no pin", async ({
  page,
}) => {
  await opened(page, {
    elements: [{ part: "and2", at: [10, 10] }],
    names: [{ name: "a", at: [9, 11] }, { name: "f", at: [16, 11] }], // prettier-ignore
  });
  const body = await page.locator(".part .body").boundingBox();
  const boxes = await page.locator(".digit").evaluateAll((all) => all.map((d) => d.getBoundingClientRect().toJSON() as DOMRect)); // prettier-ignore
  expect(boxes).toHaveLength(2);
  const [a, f] = boxes;
  expect(a.right).toBeLessThan(body?.x ?? 0);
  expect(f.left).toBeGreaterThan((body?.x ?? 0) + (body?.width ?? 0));
});

test("the words of a memory come to rest on whole rows", async ({ page }) => {
  await opened(page, { elements: [{ part: "rom256x8", at: [4, 4] }] });
  await page.locator('[data-element="0"] .body').click();
  const grid = page.locator('.contents [role="grid"]');
  await grid.hover();
  await page.mouse.wheel(0, 205);
  await expect.poll(() => grid.evaluate((g) => g.scrollTop)).toBeGreaterThan(100); // prettier-ignore
  await expect.poll(() => grid.evaluate((g) => g.scrollTop % 24)).toBe(0);
  // The keys go far at once, and the table goes along.
  await grid.locator('[aria-rowindex="12"] [role="gridcell"]').nth(1).click();
  for (let i = 0; i < 18; i++) await page.keyboard.press("PageDown");
  const chosen = grid.locator('[role="gridcell"][aria-selected="true"]');
  await expect(chosen).toBeInViewport();
  await page.keyboard.press("1");
  await page.waitForTimeout(300);
  await expect(chosen).toBeInViewport();
  await expect(grid.locator('[aria-rowindex="228"] [data-on]')).toHaveCount(1);
});

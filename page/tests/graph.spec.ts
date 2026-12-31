import { expect, test, type Locator, type Page } from "@playwright/test";
import type { Functions, Graph } from "../src/graph";
import { ask, opened, project, shown, still, stored } from "./circuits";

test.beforeEach(async ({ page }) => {
  page.on("pageerror", (e) => {
    throw e;
  });
  await page.goto("./");
});

const block = (page: Page, name: string) =>
  page.locator(".graph").getByRole("button", { name, exact: true });
const exitOf = (page: Page, of: string, exit: string) =>
  page.locator("[data-block]").filter({ has: page.getByRole("button", { name: of, exact: true }) }).locator(`[data-exit="${exit}"]`); // prettier-ignore
const tile = (page: Page, name: string) =>
  page.locator(".tiles").getByRole("button", { name });
/** The graph is tried, and one side of the panel is shown. */
const tries = async (page: Page, side = "Переходи") => {
  await page.getByRole("button", { name: "Перевіряю" }).click();
  await page.locator(".graph-steps").getByRole("button", { name: side, exact: true }).click(); // prettier-ignore
};
const draws = async (page: Page) => {
  await page.getByRole("button", { name: "Малюю" }).click();
  await still(page);
};

/** Puts a block after the one that is chosen, and writes its text. */
const put = async (page: Page, kind: string, text: string) => {
  await tile(page, kind).click();
  // The new block asks for its text by itself.
  const field = page.locator(".sheet .written");
  await expect(field).toBeFocused();
  await page.keyboard.type(text);
  await page.keyboard.press("Enter");
  await expect(block(page, text)).toBeVisible();
};
/** Begin, Y1, and X1 that leads to Y2 at 1 and to the end at 0. */
const drawn = async (page: Page) => {
  const { id } = await opened(page, {
    elements: [{ part: "and2", at: [10, 10] }],
  });
  await page.getByRole("button", { name: "Новий автомат" }).click();
  await block(page, "Початок").click();
  await put(page, "Операція", "Y1");
  await put(page, "Умова", "X1");
  await put(page, "Операція", "Y2");
  return id;
};
/** From the dot of an exit to the middle of a block. */
const pull = async (page: Page, from: string, exit: string, to: string) => {
  // The panel that has just opened may still move the sheet.
  await still(page);
  const dot = await exitOf(page, from, exit).locator(".grip").boundingBox();
  const end = await block(page, to).locator(".body").boundingBox();
  if (!dot || !end) throw new Error("out of sight");
  await page.mouse.move(dot.x + dot.width / 2, dot.y + dot.height / 2);
  await page.mouse.down();
  await page.mouse.move(end.x + end.width / 2, end.y + end.height / 2, { steps: 5 }); // prettier-ignore
  await page.mouse.up();
};
const steps = (page: Page) => page.locator(".graph-steps tbody tr");
/** Clicks the line itself, near its beginning: further on others may join it. */
const chooseLine = async (page: Page, exit: string) => {
  await still(page);
  const at = await page
    .locator(`[data-line$=" ${exit}"] .reach`)
    .evaluate((line: SVGPathElement) => {
      const { x, y } = line.getPointAtLength(line.getTotalLength() / 4);
      const { a, d, e, f } = line.getScreenCTM() ?? new DOMMatrix();
      return { x: x * a + e, y: y * d + f };
    });
  await page.mouse.click(at.x, at.y);
};
/** The cells of each row as they are heard and copied. */
const table = (page: Page) =>
  expect.poll(() =>
    steps(page).evaluateAll((rows) =>
      rows.map((row) =>
        Array.from(row.children, (cell) => cell.textContent).join("|"),
      ),
    ),
  );
const panel = (page: Page, name: string) =>
  page.locator(".graph-steps").getByRole("button", { name, exact: true });
/** The graph of the open circuit, as the core has it. */
const kept = async (page: Page): Promise<Graph> => {
  const { project, halves, at } = await shown(page);
  return (await ask(page, "circuit", { project, circuit: halves[at].open })).graph; // prettier-ignore
};

test("an automaton is drawn block by block and works", async ({ page }) => {
  await drawn(page);
  await tries(page);
  const three = ["S0 0||S1 1|Y1|D1", "S1 1|X1|S0 0|Y2|", "S1 1|¬X1|S0 0||"];
  await table(page).toEqual(three);
  // At 0 it waits and comes back to Y1.
  await draws(page);
  await pull(page, "X1", "other", "Y1");
  await tries(page);
  await table(page).toEqual(three);
  await draws(page);
  await page.getByRole("button", { name: "Мура" }).click();
  await tries(page);
  await table(page).toEqual([
    "S0 00||S1 01|Y1|D1",
    "S1 01|X1|S2 10|Y2|D2",
    "S1 01|¬X1|S1 01|Y1|D1",
    "S2 10||S0 00||",
  ]);
  // A condition at 0 has a line above it, and one at 1 has none.
  const line = (row: number) => steps(page).nth(row).locator("td").nth(1).locator(".not"); // prettier-ignore
  await expect(line(1)).toHaveCount(0);
  await expect(line(2)).toHaveCSS("text-decoration-line", "overline");

  // Its state is seen on the graph, tact by tact.
  const now = page.locator(".graph [data-now]");
  await expect(now).toHaveAttribute("aria-label", "Початок");
  const tact = page.getByRole("button", { name: "Такт", exact: true });
  await tact.click();
  await expect(now).toHaveAttribute("aria-label", "Y1");
  await tact.click();
  await expect(now).toHaveAttribute("aria-label", "Y2");
  await expect(page.locator('tr[aria-current="true"]')).toHaveText(
    "S2 10S0 00",
  );
});

test("undo goes back over the blocks, and a block that goes joins the rest", async ({
  page,
}) => {
  await drawn(page);
  await tries(page);
  await expect(steps(page)).toHaveCount(3);
  await draws(page);
  await block(page, "Y1").click();
  await page.keyboard.press("Delete");
  await expect(block(page, "Y1")).toHaveCount(0);
  await tries(page);
  await expect(steps(page)).toHaveCount(2);
  await table(page).toEqual(["S0 0|X1|S0 0|Y2|", "S0 0|¬X1|S0 0||"]);
  // What is tried is not changed, and there is nothing to undo.
  await page.keyboard.press("ControlOrMeta+z");
  await expect(block(page, "Y1")).toHaveCount(0);
  await draws(page);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(block(page, "Y1")).toBeVisible();
  await tries(page);
  await expect(steps(page)).toHaveCount(3);
  await draws(page);
  // A line that goes leaves an open exit, and the page says so.
  await chooseLine(page, "other");
  await page.keyboard.press("Delete");
  await tries(page);
  await expect(steps(page)).toHaveCount(0);
  await expect(page.locator(".graph-steps li")).toHaveText(["Вихід 0 умови «X1» нікуди не веде."]); // prettier-ignore
  // The message leads to the block, and to the drawing.
  await page.locator(".graph-steps li button").click();
  await expect(page.locator(".graph-steps")).toHaveCount(0);
  await expect(block(page, "X1")).toHaveAttribute("aria-pressed", "true");
});

test("an automaton is an element of another circuit", async ({ page }) => {
  const id = await drawn(page);
  const { circuits } = await ask(page, "project", { project: id });
  await page
    .locator(".circuits li")
    .first()
    .getByRole("button")
    .first()
    .click();
  await page.getByRole("button", { name: "Поставити у відкриту схему: Автомат" }).press("Enter"); // prettier-ignore
  const part = page.locator(".sheet .part").last();
  await expect(part.locator(".leg")).toHaveText(["X1", "C", "R", "Y1", "Y2"]);
  await expect(part.locator("circle")).toHaveCount(1);
  // The graph stays after the page is loaded anew.
  // A question that the reload cuts off would be an error of the page.
  await still(page);
  await page.reload();
  await page.locator(".circuits li").nth(1).getByRole("button").first().click();
  await expect(page.locator(".graph .block")).toHaveCount(5);
  expect(circuits).toHaveLength(2);
  const { halves } = await shown(page);
  expect(halves[0].open).toBe(circuits[1].id);
});

test("the flip-flops and the delays are kept with the graph", async ({
  page,
}) => {
  await drawn(page);
  await tries(page, "Функції");
  const kind = page.getByRole("group", { name: "Тригери" });
  await expect(kind.getByRole("button", { pressed: true })).toHaveText("D");
  await kind.getByRole("button", { name: "JK" }).click();
  await tries(page);
  await table(page).toEqual([
    "S0 0||S1 1|Y1|J1",
    "S1 1|X1|S0 0|Y2|K1",
    "S1 1|¬X1|S0 0||K1",
  ]);
  await expect(page.locator(".graph-steps th").last()).toHaveText("JK");
  expect((await kept(page)).trigger).toBe("jk");
  await tries(page, "Функції");
  await kind.getByRole("button", { name: "D", exact: true }).click();
  await expect.poll(async () => (await kept(page)).trigger).toBeUndefined();

  await page.locator(".tabs .bar .icon").click();
  await page.getByRole("button", { name: "Моделювання…" }).click();
  const delays = page.getByRole("group", { name: "Затримки" });
  await delays.getByLabel("Затримка після C").fill("2.5");
  await expect.poll(async () => (await kept(page)).delays).toEqual([1, 2.5]);
  await delays.getByLabel("Затримка після R").fill("3");
  await expect.poll(async () => (await kept(page)).delays).toEqual([3, 2.5]);
  await delays.getByLabel("Затримка після R").fill("-1");
  await expect(delays.getByLabel("Затримка після R")).toHaveAttribute(
    "aria-invalid",
  );
  await delays.getByLabel("Затримка після R").fill("1");
  await expect.poll(async () => (await kept(page)).delays).toEqual([1, 2.5]);
  await delays.getByLabel("Затримка після C").fill("1");
  await expect.poll(async () => (await kept(page)).delays).toBeUndefined();
});

test("a transition shows its way on the graph", async ({ page }) => {
  await drawn(page);
  await tries(page);
  const row = steps(page).nth(1);
  const lines = page.locator(".graph [data-line][data-way]");
  const blocks = page.locator(".graph .block[data-way]");
  await row.click();
  await expect(row).toHaveAttribute("aria-selected", "true");
  await expect(lines).toHaveCount(2);
  await expect(blocks).toHaveText([/X1/, /Y2/]);
  // The same row again.
  await row.click();
  await expect(lines).toHaveCount(0);
  // With the keys.
  await row.press("Enter");
  await expect(lines).toHaveCount(2);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(lines).toHaveCount(1);
  await expect(steps(page).nth(2)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Escape");
  await expect(lines).toHaveCount(0);
  // The inputs and the time leave it, a change of the graph does not.
  await row.click();
  await page.getByRole("button", { name: "Такт", exact: true }).click();
  await expect(page.locator(".graph [data-now]")).toHaveAttribute("aria-label", "X1"); // prettier-ignore
  await expect(lines).toHaveCount(2);
  await draws(page);
  await page.getByRole("button", { name: "Мура" }).click();
  await tries(page);
  await expect(steps(page)).toHaveCount(4);
  await expect(lines).toHaveCount(0);
  await draws(page);
  await page.keyboard.press("ControlOrMeta+z");
  await tries(page);
  await expect(steps(page)).toHaveCount(3);
  await expect(lines).toHaveCount(0);
});

const answer = (name: string): Functions => ({
  triggers: [
    {
      name: "D2",
      full: [[["Q1", true], ["x1", false]], [["Q2", true]]], // prettier-ignore
      least: [[["Q2", true]]],
      exact: true,
    },
    { name: "D1", full: [], least: [], exact: true },
  ],
  outputs: [
    { name, full: [[["Q1", false]]], least: [[]], exact: false }, // prettier-ignore
  ],
  clash: true,
});

test("the functions are asked for when they are looked at", async ({
  page,
}) => {
  const asked: Graph[] = [];
  let go = () => {};
  const wait = new Promise<void>((done) => (go = done));
  await page.route("**/api/graph_functions", async (route) => {
    const { graph } = route.request().postDataJSON() as { graph: Graph };
    asked.push(graph);
    const name = `y${asked.length}`;
    // The first change is answered after the second one.
    if (asked.length === 2) await wait;
    await route.fulfill({ json: answer(name) }).catch(() => undefined);
  });
  await drawn(page);
  await tries(page);
  await expect(steps(page)).toHaveCount(3);
  expect(asked).toHaveLength(0);
  await panel(page, "Функції").click();
  const sums = page.locator(".formulas li");
  await expect(sums).toHaveText(["D2 = Q2", "D1 = 0", "y1 = 1"]);
  await expect(page.locator(".formulas")).toContainText("не до найкоротших");
  await expect(page.locator(".formulas")).toContainText("за фронтом");
  await expect(page.locator(".formulas")).toContainText(
    "S і R можуть разом бути 1",
  );
  await panel(page, "повні").click();
  await expect(sums).toHaveText([
    "D2 = Q1\u2009¬x1 ∨ Q2",
    "D1 = 0",
    "y1 = ¬Q1",
  ]);
  await expect(page.locator(".formulas")).not.toContainText("не до найкоротших"); // prettier-ignore

  await page.evaluate(() => {
    navigator.clipboard.writeText = (text) => {
      document.title = JSON.stringify(text);
      return Promise.resolve();
    };
  });
  await page.getByRole("button", { name: "Скопіювати функції" }).click();
  expect(JSON.parse(await page.title())).toBe("D2 = Q1 ¬x1 ∨ Q2\nD1 = 0\n\ny1 = ¬Q1"); // prettier-ignore

  const kind = page.getByRole("group", { name: "Тригери" });
  await kind.getByRole("button", { name: "T", exact: true }).click();
  await expect.poll(() => asked.length).toBe(2);
  await draws(page);
  await page.getByRole("button", { name: "Мура" }).click();
  await tries(page, "Функції");
  await expect.poll(() => asked.length).toBeGreaterThan(2);
  const last = sums.last();
  await expect(last).toHaveText(/^y[3-9] =/);
  go();
  await page.waitForTimeout(200);
  await expect(last).toHaveText(/^y[3-9] =/);
  await expect(page.locator(".formulas")).not.toContainText("за фронтом");

  // With a fault there is nothing to calculate.
  await draws(page);
  await chooseLine(page, "other");
  await page.keyboard.press("Delete");
  await tries(page, "Функції");
  await expect(page.locator(".formulas")).toHaveCount(0);
  await expect(page.locator(".graph-steps li")).toHaveText(["Вихід 0 умови «X1» нікуди не веде."]); // prettier-ignore
});

/** An automaton as a library of AFDK brings it: R acts by 1 there. */
const brought = () => {
  const leg = (label: string, i: number) => ({ label, row: i + 2, spare: 0, circle: 0, slash: 0 }); // prettier-ignore
  const pin = (name: string, kind: number, width: number, leg: number) => ({ name, kind, width, leg, shown: 1, inverted: 0 }); // prettier-ignore
  const block = (kind: number, y: number, text: string, next: number, other = 0) => ({ at: [10, y], kind, text, links: [next, other] }); // prettier-ignore
  const bits = { size: [0, 0], bytes: [] };
  const machine = {
    flags: [1, 3, 2, 2],
    nodes: [
      block(1, 2, "", 2),
      block(3, 9, "Y2", 3),
      block(4, 16, "X1", 4, 2),
      block(3, 23, "Y1,Y2", 5),
      block(2, 30, "", 1),
    ],
    wires: [],
    tables: [bits, bits, bits, bits, bits],
    size: [0, 0],
    depth: 0,
    cube: [],
    pins: [pin("X", 2, 2, 1), pin("Y", 4, 2, 5), pin("C", 2, 1, 3), pin("R", 2, 1, 4)], // prettier-ignore
  };
  const shape = {
    ...{ notes: [], left_lines: [], right_lines: [], captions: ["", ""] },
    left: ["go", "stop", "CLK", "RES"].map(leg),
    right: ["load", "shift"].map(leg),
    ...{ fields: 2, column: 3, size: [10, 7] as [number, number] },
    ...{ title: "FSM", at: [1, 1] },
  };
  const body = { model: [{ Automaton: machine }, { Automaton: [1, 2] }] };
  return {
    elements: [
      { part: "afdk-1", at: [20, 10] as [number, number] },
      { part: "and2", at: [40, 10] as [number, number] },
    ],
    library: [{ key: "afdk-1", name: "Control", shape, body }],
  };
};

test("an automaton of AFDK gives its graph", async ({ page }) => {
  await opened(page, brought());
  const change = page.getByRole("button", { name: "Змінити граф" });
  const body = page.locator('[data-element="0"] .body');
  await page.locator('[data-element="1"] .body').click();
  await expect(page.locator(".placing")).toBeVisible();
  await expect(change).toHaveCount(0);
  await body.click();
  await change.click();
  await expect(page.locator(".graph .block")).toHaveCount(5);
  await expect(page.locator(".said")).toHaveText("Граф став схемою проєкту. R тепер скидає автомат у S0."); // prettier-ignore
  const names = page.locator(".circuits li");
  await expect(names).toHaveCount(2);
  await expect(names.last()).toHaveText("Control");
  // Undo in the first circuit brings the element back, and two clicks on it do
  // the same as the button.
  await names.first().getByRole("button").first().click();
  await expect(body).toBeVisible();
  await body.click();
  await expect(change).toHaveCount(0);
  await page.locator(".desk .steps button").first().click();
  await body.click();
  await expect(change).toBeVisible();
  await body.dblclick();
  await expect(page.locator(".graph .block")).toHaveCount(5);
  await expect(names).toHaveCount(3);
});

test("an automaton of AFDK in a library stays as it is", async ({ page }) => {
  const names = [{ name: "go", at: [19, 12] as [number, number] }];
  const { id } = await project(page, { ...brought(), names });
  const data = await ask(page, "project_bytes", { project: id });
  const own = await opened(page, { elements: [{ part: "or2", at: [0, 0] }] });
  await ask(page, "library_take", { project: own.id, data, force: false });
  const { libraries } = await ask(page, "project", { project: own.id });
  const circuit = libraries[0].elements[0].key;
  const element = await ask(page, "circuit_element", { project: own.id, circuit }); // prettier-ignore
  const { revision } = await ask(page, "circuit", { project: own.id, circuit: own.ids[0] }); // prettier-ignore
  await ask(page, "circuit_change", {
    ...{ project: own.id, circuit: own.ids[0], base: revision },
    board: { elements: [{ part: circuit, at: [10, 10] }], library: [element] },
  });
  // A question that the reload cuts off would be an error of the page.
  await still(page);
  await page.reload();
  await page.locator('[data-element="0"] .body').dblclick();
  const body = page.locator('[data-element="1"] .body');
  await expect(body).toBeVisible();
  await still(page);
  await page.locator('[data-element="0"] .body').click();
  await expect(page.locator(".placing")).toContainText("Control");
  await expect(page.getByRole("button", { name: "Змінити граф" })).toHaveCount(0); // prettier-ignore
  await page.locator('[data-element="0"] .body').dblclick();
  await page.waitForTimeout(200);
  await expect(page.locator(".graph")).toHaveCount(0);
  await expect(page.locator(".circuits li")).toHaveCount(1);
});

test("the ways through the graph are seen one by one", async ({ page }) => {
  await drawn(page);
  await pull(page, "X1", "other", "Y1");
  await tries(page);
  await page.locator(".graph-steps").getByRole("button", { name: "Шляхи" }).click(); // prettier-ignore
  const paths = page.locator(".paths button");
  await expect(paths).toHaveText(["Y1 X1 Y2 ", "Y1 ¬X1 "]);
  await paths.nth(1).click();
  // The circle: from Y1 to the condition and back.
  await expect(page.locator(".graph [data-line][data-way]")).toHaveCount(2);
  await expect(paths.nth(1)).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("Escape");
  await expect(page.locator(".graph [data-line][data-way]")).toHaveCount(0);
});

test("the core gives the formulas that are shown", async ({ page }) => {
  await drawn(page);
  await tries(page);
  await page.locator(".graph-steps").getByRole("button", { name: "Функції" }).click(); // prettier-ignore
  const sums = page.locator(".formulas li");
  await expect(sums).toHaveText([/D1.*=.*¬Q1/, /Y1.*=.*¬Q1/, /Y2.*=.*Q1.*X1/]);
  await page.getByRole("button", { name: "JK", exact: true }).click();
  await expect(sums).toHaveText([/J1.*=.*1/, /K1.*=.*1/, /Y1.*=.*¬Q1/, /Y2.*=.*Q1.*X1/]); // prettier-ignore
  await page.getByRole("button", { name: "RS", exact: true }).click();
  await expect(sums).toHaveText([/S1.*=.*¬Q1/, /R1.*=.*Q1/, /Y1.*=.*¬Q1/, /Y2.*=.*Q1.*X1/]); // prettier-ignore
  // Both codes are states, so S and R never meet.
  await expect(page.locator(".formulas .hint")).toHaveCount(1);
  expect((await kept(page)).trigger).toBe("rs");
});

test("the text of a block counts when the person goes on elsewhere", async ({
  page,
}) => {
  await drawn(page);
  const field = page.locator(".sheet .written");
  // Two presses on a block, and its text is written where it stands.
  await block(page, "Y1").dblclick();
  await expect(field).toHaveValue("Y1");
  await field.fill("Y7");
  await page.locator(".graph").click({ position: { x: 20, y: 200 } });
  await expect(block(page, "Y7")).toBeVisible();
  // Enter goes from the block to its text, and Escape leaves it as it was.
  await block(page, "Y7").click();
  await block(page, "Y7").press("Enter");
  await expect(field).toBeFocused();
  await field.fill("Y8");
  await page.keyboard.press("Escape");
  await expect(block(page, "Y7")).toBeVisible();
  await expect(block(page, "Y8")).toHaveCount(0);
});

test("a tact goes on after a step back in time", async ({ page }) => {
  await drawn(page);
  await tries(page);
  const tact = page.getByRole("button", { name: "Такт", exact: true });
  const now = page.locator(".graph [data-now]");
  await tact.click();
  await expect(now).toHaveAttribute("aria-label", "X1");
  await tact.click();
  await expect(now).toHaveAttribute("aria-label", "Y1");
  await page.getByRole("button", { name: "Спочатку" }).click();
  await tact.click();
  await expect(now).toHaveAttribute("aria-label", "X1");
});

test("a condition that goes again leaves the line as it was", async ({
  page,
}) => {
  await opened(page, { elements: [{ part: "and2", at: [10, 10] }] });
  await page.getByRole("button", { name: "Новий автомат" }).click();
  await block(page, "Початок").click();
  await put(page, "Операція", "Y1");
  await put(page, "Умова", "X1");
  await block(page, "X1").click();
  await page.keyboard.press("Delete");
  await tries(page);
  await expect(steps(page)).toHaveCount(1);
});

test("blocks far apart do not stop the window", async ({ page }) => {
  const { id } = await opened(page, { elements: [{ part: "and2", at: [10, 10] }] }); // prettier-ignore
  const far = (i: number) => [(i * 7919) % 700, (i * 104729) % 700];
  const blocks = Array.from({ length: 300 }, (_, i) => ({
    ...{ id: `c${i}`, is: "condition", at: far(i), text: `x${i % 9}` },
    ...{ next: `c${(i * 13 + 1) % 300}`, other: `c${(i * 7 + 2) % 300}` },
  }));
  const graph = { type: "mealy", blocks: [{ id: "b", is: "begin", at: [0, -8], next: "c0" }, ...blocks] }; // prettier-ignore
  await ask(page, "graph_add", { project: id, name: "Далеко", graph });
  await page.locator(".circuits li").nth(1).getByRole("button").first().click();
  await expect(page.locator(".graph [data-line]")).toHaveCount(601, { timeout: 8000 }); // prettier-ignore
});

test("lines are drawn and taken away with the keyboard", async ({ page }) => {
  await drawn(page);
  await page.getByRole("button", { name: "Мура" }).click();
  // Tab goes from a block to its exits, and from the last of them on.
  await block(page, "Кінець").focus();
  await page.keyboard.press("Tab");
  await expect(block(page, "Y1")).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(exitOf(page, "Y1", "next")).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(block(page, "X1")).toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  const other = exitOf(page, "X1", "other");
  await expect(other).toBeFocused();
  await expect(other).toHaveAttribute("aria-label", "Лінія при 0: Кінець");
  // It begins where the line leads now, and the arrows go from block to block.
  await page.keyboard.press("Enter");
  const aim = page.locator(".graph [data-aim]");
  const hint = page.locator(".sheet > .hint");
  await expect(aim).toHaveAttribute("aria-label", "Кінець");
  await expect(hint).toHaveText(/^До «Кінець»/);
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("ArrowUp");
  await expect(aim).toHaveAttribute("aria-label", "Y1");
  await page.keyboard.press("Enter");
  await expect(aim).toHaveCount(0);
  await expect(other).toBeFocused();
  await expect(other).toHaveAttribute("aria-label", "Лінія при 0: Y1");
  await tries(page);
  await expect(steps(page)).toHaveText(["S0 00S1 01Y1D1", "S1 01X1S2 10Y2D2", "S1 01¬X1S1 01Y1D1", "S2 10S0 00"]); // prettier-ignore
  await draws(page);
  await other.focus();
  // Escape leaves the line where it was, and Delete takes it away.
  await page.keyboard.press("Enter");
  await page.keyboard.press("Tab");
  await expect(aim).toHaveAttribute("aria-label", "X1");
  await page.keyboard.press("Escape");
  await expect(aim).toHaveCount(0);
  await expect(other).toHaveAttribute("aria-label", "Лінія при 0: Y1");
  await page.keyboard.press("Delete");
  await expect(other).toHaveAttribute("aria-label", "Лінія при 0");
  // A line that is not there yet begins with the block that is next.
  await page.keyboard.press("Enter");
  await expect(aim).toHaveCount(1);
  await page.keyboard.press("Enter");
  await tries(page);
  await expect(steps(page)).not.toHaveCount(0);
});

/** Where each exit leads, by the texts of the blocks. */
const leads = (page: Page) =>
  expect.poll(async () => {
    const { blocks } = await kept(page);
    const name = (id?: string) => {
      const b = blocks.find((b) => b.id === id);
      return b ? (b.text ?? b.is) : "-";
    };
    return blocks
      .filter((b) => b.is !== "end")
      .sort((a, b) => a.at[1] - b.at[1] || a.at[0] - b.at[0])
      .map((b) =>
        b.is === "condition"
          ? `${name(b.id)}: ${name(b.next)}, ${name(b.other)}`
          : `${name(b.id)}: ${name(b.next)}`,
      );
  });
const started = async (page: Page) => {
  await opened(page, { elements: [{ part: "and2", at: [10, 10] }] });
  await page.getByRole("button", { name: "Новий автомат" }).click();
  await expect(block(page, "Кінець")).toBeVisible();
  await still(page);
};
/** Presses at a point, goes to another one, and does something before it lets go. */
const drag = async (
  page: Page,
  [x, y]: [number, number],
  [tx, ty]: [number, number],
  before?: () => Promise<void>,
) => {
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(tx, ty, { steps: 6 });
  await before?.();
  await page.mouse.up();
};
const middleOf = async (at: Locator): Promise<[number, number]> => {
  const box = await at.boundingBox();
  if (!box) throw new Error("out of sight");
  return [box.x + box.width / 2, box.y + box.height / 2];
};
const lit = (page: Page) => page.locator(".graph [data-line][data-aim]");
const emptySheet = { position: { x: 24, y: 220 } };

test("a block without a place comes before the end", async ({ page }) => {
  await started(page);
  await put(page, "Операція", "Y1");
  await leads(page).toEqual(["begin: Y1", "Y1: end"]);
  await page.locator(".graph").click(emptySheet);
  await put(page, "Умова", "X1");
  await leads(page).toEqual(["begin: Y1", "Y1: X1", "X1: -, end"]);
  await put(page, "Операція", "Y2");
  // Both branches lead to the end, and the next block takes both.
  await page.locator(".graph").click(emptySheet);
  await put(page, "Операція", "Y3");
  await leads(page).toEqual(["begin: Y1", "Y1: X1", "X1: Y2, Y3", "Y2: Y3", "Y3: end"]); // prettier-ignore
  // The same with the end chosen, and one step back takes it away.
  await block(page, "Кінець").click();
  await put(page, "Операція", "Y4");
  await leads(page).toEqual(["begin: Y1", "Y1: X1", "X1: Y2, Y3", "Y2: Y3", "Y3: Y4", "Y4: end"]); // prettier-ignore
  await expect(page.locator(".graph [data-faulty]")).toHaveCount(0);
  // No block lies on another one.
  const { blocks } = await kept(page);
  for (const a of blocks)
    for (const b of blocks)
      if (a !== b)
        expect(Math.abs(a.at[0] - b.at[0]) >= 8 || Math.abs(a.at[1] - b.at[1]) >= 4).toBe(true); // prettier-ignore
});

test("a block is dragged from the list onto a line", async ({ page }) => {
  await started(page);
  await put(page, "Операція", "Y1");
  await still(page);
  // Onto the line that leads to the end.
  const line = await middleOf(page.locator('[data-line$=" next"] .line').last()); // prettier-ignore
  const from = await middleOf(tile(page, "Умова"));
  await drag(page, from, line, () => expect(lit(page)).toHaveCount(1));
  await expect(page.locator(".sheet .written")).toBeFocused();
  await page.keyboard.type("X1");
  await page.keyboard.press("Enter");
  await leads(page).toEqual(["begin: Y1", "Y1: X1", "X1: -, end"]);
  await still(page);
  // Onto a block it comes after it.
  const y1 = await middleOf(block(page, "Y1").locator(".body"));
  await drag(page, await middleOf(tile(page, "Операція")), y1, () =>
    expect(page.locator(".graph .block[data-aim]")).toHaveCount(1),
  );
  await page.keyboard.type("Y2");
  await page.keyboard.press("Enter");
  await leads(page).toEqual(["begin: Y1", "Y1: Y2", "Y2: X1", "X1: -, end"]);
  // Escape, or the place where it came from, leave the graph as it was.
  await still(page);
  await drag(page, from, y1, () => page.keyboard.press("Escape"));
  await expect(page.locator(".graph .block")).toHaveCount(5);
  await drag(page, from, [from[0], from[1] + 300]);
  await still(page);
  await expect(page.locator(".graph .block")).toHaveCount(5);
  // Beside everything it stands alone, and then it is dragged onto a line.
  const sheet = await page.locator(".graph").boundingBox();
  await drag(page, await middleOf(tile(page, "Операція")), [(sheet?.x ?? 0) + 90, y1[1]]); // prettier-ignore
  await page.keyboard.type("Y3");
  await page.keyboard.press("Enter");
  await expect(page.locator(".graph .block[data-faulty]")).not.toHaveCount(0);
  await still(page);
  const last = await middleOf(page.locator('[data-line$=" other"] .line'));
  await drag(page, await middleOf(block(page, "Y3").locator(".body")), last, () => expect(lit(page)).toHaveCount(1)); // prettier-ignore
  await leads(page).toEqual(["begin: Y1", "Y1: Y2", "Y2: X1", "X1: -, Y3", "Y3: end"]); // prettier-ignore
  // It was one step.
  await page.keyboard.press("ControlOrMeta+z");
  await leads(page).toContain("X1: -, end");
  await expect(block(page, "Y3")).toBeVisible();
});

test("a block that has its lines keeps them, or changes its place", async ({
  page,
}) => {
  await drawn(page);
  await still(page);
  const all = ["begin: Y1", "Y1: X1", "X1: Y2, end", "Y2: end"];
  await leads(page).toEqual(all);
  // Beside everything it only stands elsewhere.
  const y2 = await middleOf(block(page, "Y2").locator(".body"));
  await drag(page, y2, [y2[0] + 40, y2[1] + 20], () => expect(lit(page)).toHaveCount(0)); // prettier-ignore
  await still(page);
  await leads(page).toEqual(all);
  // On a line it leaves its place, and the lines there join.
  const line = await middleOf(page.locator('[data-line$=" next"] .line').first()); // prettier-ignore
  await drag(page, await middleOf(block(page, "Y2").locator(".body")), line, () => expect(lit(page)).toHaveCount(1)); // prettier-ignore
  await leads(page).toEqual(["begin: Y2", "Y2: Y1", "Y1: X1", "X1: end, end"]);
  await still(page);
  // On a block it comes after it, and one step brings it back.
  await drag(page, await middleOf(block(page, "Y2").locator(".body")), await middleOf(block(page, "Y1").locator(".body"))); // prettier-ignore
  await leads(page).toEqual(["begin: Y1", "Y1: Y2", "Y2: X1", "X1: end, end"]);
  await page.keyboard.press("ControlOrMeta+z");
  await leads(page).toEqual(["begin: Y2", "Y2: Y1", "Y1: X1", "X1: end, end"]);
  // Nothing lies on anything, and no line goes aslant.
  const { blocks } = await kept(page);
  for (const a of blocks)
    for (const b of blocks)
      if (a !== b)
        expect(Math.abs(a.at[0] - b.at[0]) >= 8 || Math.abs(a.at[1] - b.at[1]) >= 4).toBe(true); // prettier-ignore
});

test("the blocks of a condition stand where they are put", async ({ page }) => {
  await started(page);
  await put(page, "Умова", "X1");
  await pull(page, "X1", "next", "Кінець");
  await page.locator(".graph").click(emptySheet);
  /** The middle of a place, by its corner and by cells from the condition. */
  const spot = async (side: "left" | "right" | "down") => {
    await still(page);
    const box = await block(page, "X1").locator(".body").boundingBox();
    if (!box) throw new Error("out of sight");
    const one = box.width / 8;
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    const at: Record<string, [number, number]> = { left: [x - 10 * one, y + 4 * one], right: [x + 10 * one, y + 4 * one], down: [x, y + 6 * one] }; // prettier-ignore
    return at[side];
  };
  const places = page.locator(".graph .place");
  const goal = page.locator(".graph .place[data-aim]");
  const corners = async () =>
    (await kept(page)).blocks.find((b) => b.is === "condition")?.corners;
  const bring = async (
    side: "left" | "right" | "down",
    digit: string,
    text: string,
  ) => {
    // prettier-ignore
    const from = await middleOf(tile(page, "Операція"));
    await drag(page, from, await spot(side), async () => {
      await expect(goal).toHaveAttribute("data-side", side);
      await expect(goal).toHaveText(digit);
    });
    await expect(places).toHaveCount(0);
    await page.keyboard.type(text);
    await page.keyboard.press("Enter");
    await expect(block(page, text)).toBeVisible();
  };
  // One on each side.
  await bring("left", "0", "Y1");
  await leads(page).toEqual(["begin: X1", "X1: end, Y1", "Y1: end"]);
  await bring("right", "1", "Y2");
  await leads(page).toEqual(["begin: X1", "X1: Y2, Y1", "Y1: end", "Y2: end"]);
  expect(await corners()).toBeUndefined();
  await still(page);
  const at = async (name: string) => middleOf(block(page, name).locator(".body")); // prettier-ignore
  const [[ax, ay], [bx, by], [cx, cy]] = [await at("Y1"), await at("Y2"), await at("X1")]; // prettier-ignore
  expect(ay).toBeCloseTo(by, 0);
  expect(ay).toBeGreaterThan(cy);
  expect((ax + bx) / 2).toBeCloseTo(cx, 0);
  // The one at 0 goes below, with its line and its digit.
  await drag(page, [ax, ay], await spot("down"), () => expect(goal).toHaveText("0")); // prettier-ignore
  await expect.poll(corners).toEqual(["right", "down"]);
  await leads(page).toEqual(["begin: X1", "X1: Y2, Y1", "Y2: end", "Y1: end"]);
  // Both exits have their blocks: a third one finds no place there.
  await drag(page, await middleOf(tile(page, "Операція")), await spot("left"), () => expect(places).toHaveCount(0)); // prettier-ignore
  await page.keyboard.press("Escape");
  await page.locator(".take-away").click();
  await leads(page).toEqual(["begin: X1", "X1: Y2, Y1", "Y2: end", "Y1: end"]);
  // Nothing goes up to the end.
  const { blocks } = await kept(page);
  const end = blocks.find((b) => b.is === "end")?.at[1] ?? 0;
  expect(Math.max(...blocks.filter((b) => b.is !== "end").map((b) => b.at[1] + 6))).toBeLessThanOrEqual(end); // prettier-ignore
});

test("a new condition takes a block on each side", async ({ page }) => {
  await started(page);
  await put(page, "Умова", "X1");
  for (const [side, text] of [
    [-10, "Y1"],
    [10, "Y2"],
  ] as const) {
    // prettier-ignore
    await still(page);
    const box = await block(page, "X1").locator(".body").boundingBox();
    if (!box) throw new Error("out of sight");
    const one = box.width / 8;
    const to: [number, number] = [box.x + (4 + side) * one, box.y + 5 * one];
    await drag(page, await middleOf(tile(page, "Операція")), to);
    await page.keyboard.type(text);
    await page.keyboard.press("Enter");
  }
  // Neither leads to the other one, and they stand in one row.
  await leads(page).toEqual(["begin: X1", "X1: Y1, Y2", "Y1: end", "Y2: end"]);
  const { blocks } = await kept(page);
  const [y1, y2] = ["Y1", "Y2"].map((t) => blocks.find((b) => b.text === t)?.at ?? []); // prettier-ignore
  expect(y1[1]).toBe(y2[1]);
  expect(y2[0] - y1[0]).toBe(20);
  // A small move takes no line away, and brought back it stands in its place.
  await still(page);
  const [x, y] = await middleOf(block(page, "Y2").locator(".body"));
  await drag(page, [x, y], [x + 60, y - 50]);
  await still(page);
  await drag(page, await middleOf(block(page, "Y2").locator(".body")), [x + 9, y]); // prettier-ignore
  await expect.poll(async () => (await kept(page)).blocks.find((b) => b.text === "Y2")?.at).toEqual(y2); // prettier-ignore
  await leads(page).toEqual(["begin: X1", "X1: Y1, Y2", "Y1: end", "Y2: end"]);
});

test("a block after both branches becomes one of them", async ({ page }) => {
  await started(page);
  await put(page, "Умова", "X1");
  await pull(page, "X1", "next", "Кінець");
  await still(page);
  await chooseLine(page, "other");
  await put(page, "Операція", "Y1");
  await page.locator(".graph").click(emptySheet);
  await put(page, "Операція", "Y2");
  await leads(page).toEqual(["begin: X1", "X1: Y2, Y1", "Y1: Y2", "Y2: end"]);
  await still(page);
  const box = await block(page, "X1").locator(".body").boundingBox();
  if (!box) throw new Error("out of sight");
  const y2 = await middleOf(block(page, "Y2").locator(".body"));
  const y = box.y + box.height * 1.5;
  // Near to the place its lines stay, and on it they change.
  const goal = page.locator(".graph .place[data-aim]");
  await drag(page, y2, [box.x + box.width * 2.2, y], () => expect(goal).toHaveCount(0)); // prettier-ignore
  await leads(page).toEqual(["begin: X1", "X1: Y2, Y1", "Y2: end", "Y1: Y2"]);
  await still(page);
  await drag(page, await middleOf(block(page, "Y2").locator(".body")), [box.x - box.width * 0.75, y], () => expect(goal).toHaveText("1")); // prettier-ignore
  await leads(page).toEqual(["begin: X1", "X1: Y2, Y1", "Y2: end", "Y1: end"]);
  const { blocks } = await kept(page);
  expect(blocks.find((b) => b.is === "condition")?.corners).toEqual(["left", "down"]); // prettier-ignore
});

test("a line begins at the corner where it is put", async ({ page }) => {
  await drawn(page);
  const dot = async (exit: string) => {
    await still(page);
    return middleOf(exitOf(page, "X1", exit).locator(".exit"));
  };
  const corners = async () =>
    (await kept(page)).blocks.find((b) => b.is === "condition")?.corners;
  const all = ["begin: Y1", "Y1: X1", "X1: Y2, end", "Y2: end"];
  // At 0 it goes on below, and at 1 to the right.
  expect(await corners()).toEqual(["right", "down"]);
  const [[rx, ry], [dx, dy]] = [await dot("next"), await dot("other")];
  expect([dx < rx, dy > ry]).toEqual([true, true]);
  // A free corner takes it.
  const left: [number, number] = [2 * dx - rx, ry];
  await drag(page, [dx, dy], left);
  await expect.poll(corners).toBeUndefined();
  await leads(page).toEqual(all);
  await expect.poll(async () => (await dot("other"))[0]).toBeCloseTo(left[0], 0); // prettier-ignore
  // That of the other line: they lead on the other way round.
  await drag(page, await dot("other"), await dot("next"));
  await leads(page).toEqual(["begin: Y1", "Y1: X1", "X1: end, Y2", "Y2: end"]);
  await page.keyboard.press("ControlOrMeta+z");
  await leads(page).toEqual(all);
  // On the block itself it is let go, and nothing happens.
  const [x, y] = await middleOf(block(page, "X1").locator(".body"));
  await drag(page, await dot("other"), [x, y + 3]);
  await still(page);
  await leads(page).toEqual(all);
  // With the keys.
  await exitOf(page, "X1", "other").press("ArrowDown");
  await expect.poll(corners).toEqual(["right", "down"]);
});

test("a running automaton goes through its graph by itself", async ({
  page,
}) => {
  await drawn(page);
  await tries(page);
  const now = page.locator(".graph [data-now]");
  await expect(now).toHaveAttribute("aria-label", "Y1");
  await page.getByRole("button", { name: "Пуск" }).click();
  await expect(now).toHaveAttribute("aria-label", "X1");
  await expect(page.locator(".graph [data-trail]")).not.toHaveCount(0);
  await expect(now).toHaveAttribute("aria-label", "Y1");
  await page.getByRole("button", { name: "Стоп" }).click();
  // What C has done by itself is not a part of the project.
  await expect(page.locator(".below-body svg")).toBeVisible();
  expect((await stored(page)).presses).toEqual([]);
  // With an input that the person has pressed it is.
  await page.getByRole("button", { name: "Такт", exact: true }).click();
  await expect.poll(async () => (await stored(page)).presses.length).toBeGreaterThan(2); // prettier-ignore
});

test("a block that is moved a little stays in its line", async ({ page }) => {
  await started(page);
  await put(page, "Умова", "X1");
  await pull(page, "X1", "next", "Кінець");
  await still(page);
  await chooseLine(page, "other");
  await put(page, "Операція", "Y1");
  const all = ["begin: X1", "X1: end, Y1", "Y1: end"];
  await leads(page).toEqual(all);
  await still(page);
  const [x, y] = await middleOf(block(page, "Y1").locator(".body"));
  await drag(page, [x, y], [x, y + 16], () => expect(lit(page)).toHaveCount(0));
  await still(page);
  await leads(page).toEqual(all);
});

test("a line is pulled by its arrow", async ({ page }) => {
  await drawn(page);
  const arrow = async (exit: string) => {
    await chooseLine(page, exit);
    await still(page);
    return middleOf(page.locator(`[data-line$=" ${exit}"][data-chosen] [data-tail] .grip`)); // prettier-ignore
  };
  const all = ["begin: Y1", "Y1: X1", "X1: Y2, end", "Y2: end"];
  await leads(page).toEqual(all);
  // A click only chooses it.
  const at = await arrow("other");
  await page.mouse.click(...at);
  await expect(page.locator(".graph [data-line][data-chosen]")).toHaveCount(1);
  // Escape puts it back.
  await drag(page, at, [at[0] - 200, at[1]], () => page.keyboard.press("Escape")); // prettier-ignore
  await still(page);
  await leads(page).toEqual(all);
  // To another block, and then to nowhere.
  await drag(page, await arrow("other"), await middleOf(block(page, "Y1").locator(".body"))); // prettier-ignore
  await leads(page).toEqual(["begin: Y1", "Y1: X1", "X1: Y2, Y1", "Y2: end"]);
  const [x, y] = await arrow("other");
  await drag(page, [x, y], [x - 180, y + 10]);
  await leads(page).toEqual(["begin: Y1", "Y1: X1", "X1: Y2, -", "Y2: end"]);
  await page.keyboard.press("ControlOrMeta+z");
  await leads(page).toEqual(["begin: Y1", "Y1: X1", "X1: Y2, Y1", "Y2: end"]);
});

test("a graph with a fault says why it does not run", async ({ page }) => {
  await started(page);
  await put(page, "Умова", "X1");
  await page.locator(".graph").click(emptySheet);
  await page.getByRole("button", { name: "Перевіряю" }).click();
  await page.getByRole("button", { name: "Пуск" }).click();
  await expect(page.locator(".said")).toHaveText("Автомат не піде. Вихід 1 умови «X1» нікуди не веде."); // prettier-ignore
  await expect(page.getByRole("button", { name: "Пуск" })).toBeVisible();
});

test("a block is taken away with the mouse", async ({ page }) => {
  await drawn(page);
  await block(page, "Y2").click();
  await page.locator(".take-away").click();
  await leads(page).toEqual(["begin: Y1", "Y1: X1", "X1: end, end"]);
  await chooseLine(page, "other");
  await page.locator(".take-away").click();
  await leads(page).toEqual(["begin: Y1", "Y1: X1", "X1: end, -"]);
  await expect(page.locator(".take-away")).toHaveCount(0);
  // With Enter on the button, and an empty block that came by mistake.
  await block(page, "Y1").click();
  await page.locator(".take-away").press("Enter");
  await leads(page).toEqual(["begin: X1", "X1: end, -"]);
  await tile(page, "Операція").click();
  await expect(page.locator(".sheet .written")).toBeFocused();
  await page.locator(".take-away").click();
  await leads(page).toEqual(["begin: X1", "X1: end, -"]);
});

test("an automaton is tried with its inputs, and the tacts are listed", async ({
  page,
}) => {
  await drawn(page);
  // While it is drawn there is only the graph.
  await expect(page.locator(".below, .graph-steps")).toHaveCount(0);
  await tries(page, "Такти");
  await table(page).toEqual(["1|S0|1||"]);
  const tact = page.getByRole("button", { name: "Такт", exact: true });
  await tact.click();
  await table(page).toEqual(["1|S0|1|1|0", "2|S1|1||"]);
  // An input is one thing in three places.
  const value = page
    .locator(".graph-inputs")
    .getByRole("switch", { name: "X1" });
  await expect(value).toHaveAttribute("aria-checked", "true");
  await page.locator(".graph [data-press=X1]").click();
  await expect(value).toHaveAttribute("aria-checked", "false");
  await table(page).toEqual(["1|S0|1|1|0", "2|S1|0||"]);
  // The space bar is a tact, also right after a click on a digit.
  await page.keyboard.press("Space");
  await table(page).toEqual(["1|S0|1|1|0", "2|S1|0|0|0", "3|S0|0||"]);
  // A row shows its way, and the graph is not changed here.
  await steps(page).first().click();
  await expect(page.locator(".graph [data-line][data-way]")).toHaveCount(1);
  const before = (await kept(page)).blocks;
  const [x, y] = await middleOf(
    page.locator(".graph [data-block] .body").nth(1),
  );
  await drag(page, [x, y], [x + 90, y + 30]);
  await page.keyboard.press("Delete");
  expect((await kept(page)).blocks).toEqual(before);
  // R takes the outputs away, and the tact that was before it keeps them.
  await page
    .locator(".graph-inputs")
    .getByRole("switch", { name: "R" })
    .click();
  await table(page).toEqual(["1|S0|1|1|0", "2|S1|0|0|0", "3|S0|0||"]);
  await page.getByRole("button", { name: "Спочатку" }).click();
  await table(page).toEqual(["1|S0|1||"]);
  await expect(page.locator(".graph [data-line][data-way]")).toHaveCount(0);
  // Two quick clicks on a digit are two clicks, and it is still tried.
  await page.locator(".graph [data-press=X1]").dblclick();
  await expect(value).toHaveAttribute("aria-checked", "true");
  await expect(page.locator(".graph-steps")).toBeVisible();
  // Two clicks on a block lead back to the drawing, and to its text.
  await still(page);
  const at = await middleOf(page.locator(".graph [data-block]").nth(2).locator(".body")); // prettier-ignore
  await page.mouse.dblclick(...at);
  await expect(page.locator(".sheet .written")).toBeFocused();
  await expect(page.locator(".graph-steps")).toHaveCount(0);
});

test("a graph that is drawn does not run", async ({ page }) => {
  await drawn(page);
  await tries(page, "Такти");
  await page.getByRole("button", { name: "Пуск" }).click();
  await expect(steps(page)).not.toHaveCount(1);
  await page
    .locator(".graph [data-block] .body")
    .nth(2)
    .dblclick({ force: true });
  await expect(page.locator(".sheet .written")).toBeFocused();
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Перевіряю" }).click();
  await expect(page.getByRole("button", { name: "Пуск" })).toBeVisible();
});

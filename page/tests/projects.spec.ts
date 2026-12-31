import { expect, test, type Page } from "@playwright/test";
import type { Board } from "../src/board/sheet";
import { ask, example, opened, shown, still } from "./circuits";

test.beforeEach(async ({ page }) => {
  page.on("pageerror", (e) => {
    throw e;
  });
  await page.goto("./");
});

const half = (page: Page, i: number) => page.locator(".half").nth(i);
const menu = async (page: Page, i: number, name: string) => {
  await half(page, i).getByRole("button", { name: "Ще", exact: true }).click();
  await page.locator(".board-menu:popover-open").getByRole("button", { name }).click(); // prettier-ignore
};
const digit = (page: Page, i: number, name: string) =>
  half(page, i).locator(".sheet .signal").filter({ has: page.locator(`text=/^${name}\\u200b?$/`) }).locator(".digit text").first(); // prettier-ignore

/** One gate with its legs named. */
const gate = (part: string): Partial<Board> => ({
  elements: [{ part, at: [10, 10] }],
  names: [
    { name: "a", at: [9, 11], shift: [-2, 0] },
    { name: "b", at: [9, 12], shift: [-2, 0] },
    { name: "y", at: [16, 11], shift: [2, 0] },
  ],
});
/** The first circuit with a gate, and the second one with it as an element. */
const nested = async (page: Page) => {
  const { id, ids } = await opened(page, gate("and2"), {});
  const own = await ask(page, "circuit_element", { project: id, circuit: ids[0] }); // prettier-ignore
  const right = 11 + own.shape.size[0];
  const board = {
    elements: [{ part: own.key, at: [10, 10] }],
    names: [
      { name: "p", at: [9, 11], shift: [-2, 0] },
      { name: "q", at: [9, 12], shift: [-2, 0] },
      { name: "r", at: [right, 11], shift: [2, 0] },
    ],
    library: [own],
  };
  await ask(page, "circuit_change", { project: id, circuit: ids[1], base: 0, board }); // prettier-ignore
  return { id, ids };
};

/** Unsaved ones of other tests may have the same name on the start screen. */
const begin = (page: Page, name: string) =>
  page.locator(".row-of").getByRole("button", { name, exact: true }).click();

test("a new project begins on the start screen", async ({ page }) => {
  const leg = page.getByRole("switch", { name: "b", exact: true });
  await leg.click();
  await expect(leg).toHaveAttribute("aria-checked", "true");
  // Others may be there from the tests before.
  await page.getByRole("button", { name: "Новий проєкт" }).first().click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(/^Схема.1$/);
  await page.getByRole("button", { name: "Нова схема", exact: true }).click();
  await expect(page.locator(".circuits li")).toHaveText(["Схема 1", "Схема 2"]);
  await expect(page.locator(".tabs > span")).toHaveCount(2);
  // What was open comes back.
  await page.reload();
  await expect(page.locator(".tabs > [data-open]")).toContainText("Схема 2");
});

test("two circuits stand side by side and run at once", async ({ page }) => {
  await opened(page, example, gate("or2"));
  await page.locator(".circuits li").nth(1).getByRole("button").first().click();
  await expect(page.locator(".tabs > span")).toHaveCount(2);
  await menu(page, 0, "Відкрити поруч");
  await expect(page.locator(".half")).toHaveCount(2);
  await expect(half(page, 0).locator(".sheet .part")).toHaveCount(4);
  await expect(half(page, 1).locator(".sheet .part")).toHaveCount(1);
  for (const i of [0, 1])
    await half(page, i).getByRole("button", { name: "Пуск" }).click();
  const time = async (i: number) =>
    Number(await half(page, i).getByLabel("Момент часу").inputValue());
  await expect.poll(() => time(0)).toBeGreaterThan(8);
  await expect.poll(() => time(1)).toBeGreaterThan(8);
  for (const i of [0, 1])
    await half(page, i).getByRole("button", { name: "Стоп" }).click();

  // The keys go to the half that was touched last.
  await half(page, 1).locator(".sheet .part .body").click();
  await page.keyboard.press("Delete");
  await expect(half(page, 1).locator(".sheet .part")).toHaveCount(0);
  await expect(half(page, 0).locator(".sheet .part")).toHaveCount(4);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(half(page, 1).locator(".sheet .part")).toHaveCount(1);
  // A copy goes from one circuit to the other.
  await half(page, 1).locator(".sheet .part .body").click();
  await page.keyboard.press("ControlOrMeta+c");
  await half(page, 0).locator(".sheet .part .body").first().click();
  await page.keyboard.press("ControlOrMeta+v");
  await expect(half(page, 0).locator(".sheet .part")).toHaveCount(5);
  // A half without tabs goes.
  await half(page, 1)
    .getByRole("button", { name: /закрити вкладку/ })
    .click();
  await expect(page.locator(".half")).toHaveCount(1);
});

test("a repaired element is repaired in the circuit beside it", async ({
  page,
}) => {
  await nested(page);
  await page.locator(".circuits li").nth(1).getByRole("button").first().click();
  await menu(page, 0, "Відкрити поруч");
  await expect(digit(page, 1, "r")).toHaveText("1");
  await half(page, 1).getByRole("switch", { name: "p", exact: true }).click();
  await expect(digit(page, 1, "r")).toHaveText("0");
  // AND becomes NAND.
  await half(page, 0).locator(".sheet .part .body").click();
  await half(page, 0).locator(".placing .chips button").last().click();
  await expect(digit(page, 1, "r")).toHaveText("1");
  await half(page, 0).getByRole("button", { name: "Скасувати" }).click();
  await expect(digit(page, 1, "r")).toHaveText("0");
});

test("lines stay on their legs when the legs change", async ({ page }) => {
  await nested(page);
  await menu(page, 0, "Вигляд елемента…");
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "a: ліворуч, 1" }).press("ArrowDown"); // prettier-ignore
  await expect(dialog.locator(".leg")).toHaveText(["b", "a", "y"]);
  await dialog.getByRole("button", { name: "Готово" }).click();
  await page.locator(".circuits li").nth(1).getByRole("button").first().click();
  const labels = page.locator(".sheet .part .leg");
  await expect(labels).toHaveText(["b", "a", "y"]);
  // The name of a line has gone along with its leg.
  const { project, halves } = await shown(page);
  const names = async () => {
    const circuit = halves[0].tabs.at(-1);
    const { board, fresh } = await ask(page, "circuit", { project, circuit });
    return [fresh.length, ...board.names.map((n: { name: string; at: number[] }) => `${n.name} ${n.at[1]}`)]; // prettier-ignore
  };
  await expect.poll(names).toEqual([0, "p 12", "q 11", "r 11"]);
});

test("an element gets a look of its own", async ({ page }) => {
  await nested(page);
  await menu(page, 0, "Вигляд елемента…");
  const dialog = page.getByRole("dialog");
  const leg = (name: string) => dialog.getByRole("button", { name });
  await dialog.getByRole("textbox", { name: "Напис" }).fill("&&");
  await expect(dialog.locator(".title")).toHaveText("&&");
  // `b` is pulled to the other side.
  const from = await leg("b: ліворуч, 2").boundingBox();
  const to = await leg("y: праворуч, 1").boundingBox();
  if (!from || !to) throw new Error("no legs");
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(to.x + to.width / 2, to.y + to.height * 1.5, { steps: 6 }); // prettier-ignore
  await page.mouse.up();
  await expect(leg("b: праворуч, 2")).toBeVisible();
  await expect(leg("a: ліворуч, 1")).toBeVisible();
  // It gets a line above with a name, and a circle.
  await dialog.getByRole("checkbox", { name: "Кружок" }).check();
  await dialog.getByRole("checkbox", { name: "Лінія над ним" }).check();
  await dialog.getByRole("textbox", { name: "Назва групи" }).fill("S");
  await expect(leg("b: праворуч, 3")).toBeVisible();
  await expect(dialog.locator(".group")).toHaveText("S");
  await expect(dialog.locator("circle")).toHaveCount(1);
  await dialog.getByRole("button", { name: "Готово" }).click();
  // The circuit around it works as before.
  await page.locator(".circuits li").nth(1).getByRole("button").first().click();
  await expect(page.locator(".sheet .part .leg")).toHaveText(["a", "y", "b"]);
  await expect(page.locator(".sheet .part .title")).toHaveText("&&");
  await expect(digit(page, 0, "r")).toHaveText("1");
  await half(page, 0).getByRole("switch", { name: "p", exact: true }).click();
  await expect(digit(page, 0, "r")).toHaveText("0");
});

test("a leg is hidden and comes back", async ({ page }) => {
  await nested(page);
  await menu(page, 0, "Вигляд елемента…");
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "a: ліворуч, 1" }).press("Delete");
  await expect(dialog.locator(".leg")).toHaveText(["b", "y"]);
  await dialog.locator(".hidden").getByRole("button", { name: "a" }).click();
  await expect(dialog.locator(".leg")).toHaveText(["b", "a", "y"]);
});

test("a circuit is renamed, and one that is in use stays", async ({ page }) => {
  await nested(page);
  await menu(page, 0, "Перейменувати схему…");
  await page.getByRole("textbox", { name: "Назва" }).fill("Вентиль");
  await page.keyboard.press("Enter");
  await expect(page.locator(".circuits li").first()).toHaveText("Вентиль");
  page.on("dialog", (d) => void d.accept());
  await menu(page, 0, "Видалити схему…");
  await expect(half(page, 0).locator(".said")).toHaveText(
    "Схема лишається, бо її містять: Схема 2",
  );
  await page.locator(".circuits li").nth(1).getByRole("button").first().click();
  await expect(page.locator(".sheet .title")).toHaveText("Вентиль");
  await menu(page, 0, "Видалити схему…");
  await expect(page.locator(".circuits li")).toHaveCount(1);
  await expect(page.locator(".tabs > span")).toHaveCount(1);
  // The only one has to stay.
  await expect(page.locator(".circuits .drop")).toHaveCount(0);
});

test("a circuit goes from the list, whichever is open", async ({ page }) => {
  await opened(page, example);
  await page.getByRole("button", { name: "Нова схема", exact: true }).click();
  const rows = page.locator(".circuits li");
  await expect(rows).toHaveCount(2);
  const said: string[] = [];
  page.on("dialog", (d) => {
    said.push(d.message());
    void (said.length === 1 ? d.dismiss() : d.accept());
  });
  const last = await rows.last().getByRole("button").first().textContent();
  await rows.first().getByRole("button").first().click();
  await rows.last().hover();
  const drop = rows.last().getByRole("button", { name: /^Видалити схему/ });
  await expect(drop).toHaveCSS("opacity", "0.55");
  await drop.click();
  await expect.poll(() => said.length).toBe(1);
  expect(said[0]).toContain(`«${last}»`);
  await expect(rows).toHaveCount(2);
  await drop.click();
  await expect(rows).toHaveCount(1);
  await expect(page.locator(".sheet .part")).toHaveCount(4);
});

test("two windows show one project", async ({ page, context }) => {
  await opened(page, example);
  const { project, halves } = await shown(page);
  const other = await context.newPage();
  await other.goto(`./?project=${project}&circuit=${halves[0].open}`);
  await expect(other.locator(".sheet .part")).toHaveCount(4);
  await still(other);
  await other.locator(".sheet .part .body").first().click();
  await other.keyboard.press("Delete");
  await expect(page.locator(".sheet .part")).toHaveCount(3);
  await page.getByRole("button", { name: "Скасувати" }).click();
  await expect(other.locator(".sheet .part")).toHaveCount(4);
  await page.getByRole("button", { name: "Нова схема", exact: true }).click();
  await expect(page.locator(".circuits li")).toHaveCount(2);
});

test("a project goes to a file and comes back", async ({ page }) => {
  await nested(page);
  const save = page.locator(".rail").getByRole("button", { name: "Зберегти", exact: true }); // prettier-ignore
  await expect(save).toHaveAttribute("data-unsaved");
  const saved = page.waitForEvent("download");
  await page.keyboard.press("ControlOrMeta+s");
  const file = await saved;
  expect(file.suggestedFilename()).toBe("Проба.cg");
  await expect(save).not.toHaveAttribute("data-unsaved");
  await page.locator("[popovertarget=project-menu]").click();
  await page.getByRole("button", { name: "Закрити проєкт" }).click();
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Відкрити…" }).click();
  await (await chooser).setFiles(await file.path());
  await expect(page.locator(".circuits li")).toHaveCount(2);
  await expect(page.locator(".sheet .part")).toHaveCount(1);
});

test("the diagram and the table have windows of their own", async ({
  page,
  context,
}) => {
  await opened(page, example);
  await page.getByRole("switch", { name: "b", exact: true }).click();
  await page.getByRole("button", { name: "Крок +10", exact: true }).click();
  await page.getByRole("switch", { name: "a", exact: true }).first().click();
  await page.getByRole("button", { name: "Таблиця", exact: true }).click();
  const apart = async (name: string) => {
    const opening = context.waitForEvent("page");
    await page.getByRole("button", { name }).click();
    return opening;
  };
  const table = await apart("Таблиця істинності: окремим вікном");
  await expect(table.getByRole("grid").locator("tbody tr")).toHaveCount(8);
  await expect(table.locator(".sheet, .below, .rail")).toHaveCount(0);
  const diagram = await apart("Діаграма: окремим вікном");
  await expect(diagram.locator(".timing [data-row]")).toHaveCount(4);
  await expect(diagram.locator(".sheet, .board-truth, .rail")).toHaveCount(0);
  // It shows what has been pressed, and goes on with the circuit.
  const moment = page.getByLabel("Момент часу");
  await expect(diagram.getByLabel("Момент часу")).toHaveValue(await moment.inputValue()); // prettier-ignore
  const rows = () => table.locator("tbody tr").last().textContent();
  expect(await rows()).toBe("1111");
  await page.locator(".sheet .part .body").last().click();
  await page.locator(".placing .chips button").last().click();
  await expect.poll(rows).toBe("1110");
});

test("an example goes tact by tact", async ({ page }) => {
  await page.goto("./");
  await begin(page, "Автомат");
  await still(page);
  // It has not been changed by looking at it.
  await expect(page.locator(".save")).not.toHaveAttribute("data-unsaved");
  const tacts = page.getByRole("complementary", { name: "Такти" });
  const rows = tacts.locator("tbody tr");
  const row = (i: number) => rows.nth(i).locator("td");
  await page.getByRole("button", { name: "Такт", exact: true }).click();
  await expect(row(1)).toHaveText(["1", "1", "0", "1", "0"]);
  await page.locator(".sheet .drawn").focus();
  await page.keyboard.press("Space");
  await expect(row(2)).toHaveText(["1", "0", "1", "0", "0"]);
  await tacts.getByRole("button", { name: "Наступний такт" }).click();
  await expect(row(3)).toHaveText(["1", "1", "1", "1", "1"]);

  // Another digit instead of the one that was drawn for the next tact.
  const x = tacts.getByRole("switch", { name: "x", exact: true });
  await expect(x).toHaveText("1");
  await x.click();
  await expect(x).toHaveText("0");
  // The rows before it stay.
  await expect(row(3)).toHaveText(["1", "1", "1", "1", "1"]);
  await page.locator(".sheet .drawn").focus();
  await page.keyboard.press("Space");
  await expect(row(4)).toHaveText(["1", "0", "1", "0", "0"]);
  // The table takes its place, and a circuit without a clock has no tacts.
  await page.getByRole("button", { name: "Таблиця", exact: true }).click();
  await expect(tacts).toHaveCount(0);
});

test("several signals are shown as one number", async ({ page }) => {
  await page.goto("./");
  await begin(page, "Лічильник");
  await still(page);
  const tools = page.locator(".below-tools");
  const dialog = page.getByRole("dialog");
  await tools.getByRole("button", { name: "Сигнали…" }).click();
  await dialog.getByRole("button", { name: "інші…" }).click();
  const field = dialog.getByLabel("Кілька сигналів одним числом");
  await field.fill("q[9..0]");
  await field.press("Enter");
  await expect(dialog).toContainText("Не всі ці сигнали є у схемі");
  await field.fill("");
  await dialog.getByRole("button", { name: "q[2..0]" }).click();
  await dialog.getByRole("button", { name: "Готово" }).click();
  await expect(dialog).toHaveCount(0);
  await page.getByLabel("Момент часу").fill("400");
  await page.keyboard.press("Enter");
  const word = page.locator('.timing [data-row="q[2..0]"] .word');
  await expect(word).toHaveText(["7", "0", "1", "2", "3", "4", "5"]);
  await expect(page.locator('.timing [data-row="q0"]')).toHaveCount(0);

  // A signal of it that gets another name goes on in it.
  await page.locator(".sheet .name").filter({ hasText: "q" }).first().dblclick(); // prettier-ignore
  await expect(page.getByLabel("Сигнал", { exact: true })).toBeFocused();
  await page.keyboard.type("low");
  await page.keyboard.press("Enter");
  await expect(page.locator('.timing [data-row="q2, q1, low"]')).toHaveCount(1);
});

test("a table counts in numbers", async ({ page }) => {
  await page.goto("./");
  await begin(page, "Суматор");
  await still(page);
  await page.getByRole("button", { name: "Таблиця", exact: true }).click();
  const table = page.getByRole("grid");
  await expect(table.locator("thead th")).toHaveText(["c0", "a[3..0]", "b[3..0]", "s[3..0]", "c4"]); // prettier-ignore
  // 9 + 8 with a carry before them is 18.
  const row = table.locator("tbody tr").nth(256 + 16 * 9 + 8);
  await expect(row.locator("td")).toHaveText(["1", "9", "8", "2", "1"]);
  await row.click();
  await expect(page.locator(".sheet").getByRole("switch", { name: "a3" })).toHaveText(/^1/); // prettier-ignore
  await expect(page.locator(".board-truth")).not.toContainText("має пам’ять");
});

test("a circuit has several sets of inputs", async ({ page }) => {
  await page.goto("./");
  await begin(page, "Помилковий сигнал");
  await still(page);
  const tools = page.locator(".below-tools");
  const set = tools.locator(".set");
  const input = page.locator(".sheet").getByRole("switch", { name: "b" });
  await expect(input).toHaveText(/^1/);
  // One set is no choice, so nothing is shown of it.
  await expect(set).toHaveCount(0);
  await menu(page, 0, "Ще один набір входів");
  await expect(set).toHaveText("Набір 2");
  await input.click();
  await expect(input).toHaveText(/^0/);
  await set.click();
  await tools.getByRole("button", { name: "Перейменувати набір…" }).click();
  await page.getByRole("dialog").getByLabel("Назва").fill("b = 0");
  await page.keyboard.press("Enter");
  await expect(set).toHaveText("b = 0");
  await set.click();
  await tools.getByRole("button", { name: "Набір 1" }).click();
  await expect(set).toHaveText("Набір 1");
  await expect(input).toHaveText(/^1/);
  await expect(page.getByLabel("Момент часу")).toHaveValue("0");
  await set.click();
  await tools.getByRole("button", { name: "b = 0" }).click();
  await expect(input).toHaveText(/^0/);
  await set.click();
  await tools.getByRole("button", { name: "Видалити набір" }).click();
  await expect(set).toHaveCount(0);
  await expect(input).toHaveText(/^1/);
});

test("without delays there is no false signal", async ({ page }) => {
  await page.goto("./");
  await begin(page, "Помилковий сигнал");
  await still(page);
  await page.getByLabel("Момент часу").fill("30");
  await page.keyboard.press("Enter");
  const f = page.locator('.timing [data-row="f"] .signal');
  await expect(f).toHaveAttribute("d", /H.*H.*H/);
  await menu(page, 0, "Моделювання…");
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Без затримок").check();
  await dialog.getByRole("button", { name: "Готово" }).click();
  await expect(f).toHaveAttribute("d", /^M[^V]*H[^HV]*$/);
  await page.getByRole("button", { name: "без затримок" }).click();
  await expect(dialog.getByLabel("Без затримок")).toBeChecked();
});

test("a circuit is found again as the person has left it", async ({ page }) => {
  await opened(page, example);
  const view = page.locator(".sheet [data-view]");
  const now = () => view.getAttribute("transform");
  const first = page.locator(".circuits li").first().getByRole("button").first(); // prettier-ignore
  const away = async () => {
    await page.locator(".circuits li").last().getByRole("button").first().click(); // prettier-ignore
    await expect(page.locator(".sheet .part")).toHaveCount(0);
    await first.click();
    await expect(page.locator(".sheet .part")).toHaveCount(4);
    await still(page);
  };
  const whole = await now();
  await page.getByRole("button", { name: "Нова схема", exact: true }).click();
  await expect(page.locator(".sheet .part")).toHaveCount(0);
  await first.click();
  await expect(page.locator(".sheet .part")).toHaveCount(4);
  await still(page);
  // Enlarged with a button, and moved with the wheel.
  await page.getByRole("button", { name: "Збільшити" }).click();
  await page.locator(".sheet svg.drawn").hover();
  await page.mouse.wheel(40, 60);
  await expect.poll(now).not.toBe(whole);
  await still(page);
  const own = await now();
  await away();
  expect(await now()).toBe(own);
  // The whole drawing is asked for, and so it opens as a whole.
  await page.getByRole("button", { name: "Показати все" }).click();
  await still(page);
  expect(await now()).toBe(whole);
  await away();
  expect(await now()).toBe(whole);
});

test("either half closes, and the other gets the window", async ({ page }) => {
  await opened(page, example);
  const shut = page.getByRole("button", { name: "Закрити цю половину" });
  await expect(shut).toHaveCount(0);
  await page.getByRole("button", { name: "Нова схема", exact: true }).click();
  await expect(page.locator(".tabs > span")).toHaveCount(2);
  for (const gone of [0, 1]) {
    await menu(page, 0, "Відкрити поруч");
    await expect(half(page, 1).locator(".sheet")).toBeVisible();
    const stays = await half(page, 1 - gone)
      .locator("[aria-current]")
      .innerText();
    await half(page, gone).getByRole("button", { name: "Закрити цю половину" }).click(); // prettier-ignore
    await expect(page.locator(".half")).toHaveCount(1);
    await expect(page.locator(".tabs [aria-current]")).toHaveText(stays);
    await expect(shut).toHaveCount(0);
    // Nothing but the view has gone.
    await expect(page.locator(".circuits li")).toHaveCount(2);
    const other = page.locator(".circuits li").filter({ hasNotText: stays });
    await other.getByRole("button").first().click();
    await expect(page.locator(".tabs > span")).toHaveCount(2);
  }
});

test("a newer version is looked for only when asked", async ({
  page,
  context,
}) => {
  const answers = [
    { status: 500, body: "" },
    { json: [{ tag_name: "v0.0.1" }, { tag_name: "a <b>word</b>" }] },
    { json: [{ tag_name: "v0.0.1" }, { tag_name: "v99.1.0" }] },
  ];
  let asked = 0;
  await context.route("https://api.github.com/**", (route) =>
    route.fulfill(answers[asked++]),
  );
  await page.goto("./");
  const line = page.locator(".version");
  await expect(line).toHaveText(/^Версія \d+\.\d+\.\d+: чи є новіша\?$/);
  expect(asked).toBe(0);
  await line.getByRole("button").click();
  await expect(line).toHaveText(/: GitHub не відповідає, чи є новіша\?$/);
  await line.getByRole("button").click();
  await expect(line).toHaveText(/: найновіша$/);
  await expect(line.getByRole("button")).toHaveCount(0);
  // The same line stands in the menu of a project.
  await begin(page, "Лічильник");
  await page.locator("[popovertarget=project-menu]").click();
  await line.getByRole("button").click();
  const get = line.getByRole("button", { name: "завантажити 99.1.0" });
  await expect(get).toBeVisible();
  await context.route("https://github.com/**", (route) =>
    route.fulfill({ body: "files" }),
  );
  const opening = context.waitForEvent("page");
  await get.click();
  await expect(await opening).toHaveURL("https://github.com/pliffdax/compguru/releases"); // prettier-ignore
  expect(asked).toBe(3);
});

test("the hand is free again in the next circuit", async ({ page }) => {
  await opened(page, example);
  const add = page.getByRole("button", { name: "Нова схема", exact: true });
  await add.click();
  await expect(page.locator(".circuits li")).toHaveCount(2);
  await still(page);
  const hand = page.locator(".placing");
  await page.getByRole("button", { name: /^Поставити у відкриту схему/ }).click(); // prettier-ignore
  await expect(hand).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(hand).toHaveCount(0);
  // What was taken there is not taken once more here.
  await add.click();
  await expect(page.locator(".circuits li")).toHaveCount(3);
  await expect(page.locator(".tabs > span")).toHaveCount(3);
  await still(page);
  await expect(hand).toHaveCount(0);
});

test("the name of the project leads to all projects, and work waits there", async ({
  page,
}) => {
  const { id } = await opened(page, { elements: [{ part: "and2", at: [10, 10] }] }); // prettier-ignore
  await ask(page, "project_rename", { project: id, name: "Чекає" });
  await page.locator('[data-element="0"] .body').click();
  await page.keyboard.press("ArrowRight");
  await expect(page.locator(".save[data-unsaved]")).toBeVisible();
  await page.getByRole("button", { name: "До всіх проєктів: Чекає" }).click();
  await expect(page.locator(".begin h1")).toBeVisible();
  await page.locator(".begin").getByRole("button", { name: "Чекає" }).click(); // prettier-ignore
  await expect(page.locator(".sheet .part")).toHaveCount(1);
  await expect(page.locator(".save[data-unsaved]")).toBeVisible();
  // Its name is changed in the menu.
  await page.locator("[popovertarget=project-menu]").click();
  await page.getByRole("button", { name: "Перейменувати проєкт…" }).click();
  await page.locator("dialog input").fill("Інша"); // prettier-ignore
  await page.keyboard.press("Enter");
  await expect(page.locator(".rail .project")).toHaveText("Інша");
});

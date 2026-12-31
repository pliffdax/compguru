import { expect, test, type Page } from "@playwright/test";
import type { Board } from "../src/board/sheet";
import { ask, opened, project, shown, still, stored } from "./circuits";

test.beforeEach(async ({ page }) => {
  page.on("pageerror", (e) => {
    throw e;
  });
  await page.goto("./");
});

const gate = (part: string, legs = ["a", "b", "y"]): Partial<Board> => ({
  elements: [{ part, at: [10, 10] }],
  names: [
    { name: legs[0], at: [9, 11], shift: [-2, 0] },
    { name: legs[1], at: [9, 12], shift: [-2, 0] },
    { name: legs[2], at: [16, 11], shift: [2, 0] },
  ],
});

/** Another project, as a file that somebody has sent. */
const workshop = async (page: Page, name: string, ...names: string[]) => {
  const { id, ids } = await project(page, ...names.map(() => gate("and2")));
  await ask(page, "project_rename", { project: id, name });
  for (const [i, name] of names.entries())
    await ask(page, "circuit_rename", { project: id, circuit: ids[i], name });
  return {
    id,
    ids,
    file: async (called = "library.cg") => ({
      name: called,
      mimeType: "application/zip",
      buffer: Buffer.from(await ask(page, "project_bytes", { project: id }), "base64"), // prettier-ignore
    }),
    change: async (circuit: string, board: Partial<Board>) => {
      const { revision } = await ask(page, "circuit", { project: id, circuit });
      await ask(page, "circuit_change", { project: id, circuit, base: revision, board }); // prettier-ignore
    },
  };
};
type Sent = Awaited<ReturnType<Awaited<ReturnType<typeof workshop>>["file"]>>;

const entry = async (page: Page, name: string) => {
  await page.locator("[popovertarget=project-menu]").click();
  await page.locator(".project-menu").getByText(name).click();
};
const add = async (page: Page, file: Sent) => {
  const chooser = page.waitForEvent("filechooser");
  await entry(page, "Додати бібліотеку…");
  await (await chooser).setFiles(file);
};
const shelf = (page: Page) => page.locator(".shelf");
const said = (page: Page) => page.locator(".said");
/** Takes an element from the list and puts it where the sheet is free. */
const put = async (page: Page, name: string) => {
  await shelf(page).getByRole("button", { name, exact: true }).click();
  await page.locator(".sheet svg.drawn").click({ position: { x: 500, y: 90 } });
  await page.keyboard.press("Escape");
  await page.keyboard.press("Escape");
};

test("a library is added, and its elements are put as any other", async ({
  page,
}) => {
  const library = await workshop(page, "Вентилі", "Мій вентиль", "Другий");
  await opened(page, gate("or2"));
  await add(page, await library.file());
  await expect(said(page)).toContainText("Бібліотеку «Вентилі» додано");
  await expect(shelf(page).getByRole("heading")).toHaveText("Вентилі");
  await expect(shelf(page).locator("li")).toHaveText(["Мій вентиль", "Другий"]);
  await put(page, "Мій вентиль");
  await expect(page.locator(".sheet .title").last()).toHaveText("Мій вентиль");
  const board = await stored(page);
  expect(board.elements[1].part).toMatch(/^library\/\w+\/\w+$/);
  // By the search, and with the keyboard.
  const search = page.getByRole("searchbox", { name: "Знайти елемент" });
  await search.fill("друг");
  await expect(shelf(page).locator("li")).toHaveText(["Другий"]);
  await search.press("Enter");
  await expect(page.locator(".sheet .part")).toHaveCount(3);
  // The same file once more changes nothing.
  await add(page, await library.file());
  await expect(said(page)).toContainText("уже є в проєкті");
  // The project opens where the library has never been.
  const { project: id } = await shown(page);
  const data = await ask(page, "project_bytes", { project: id });
  const copy = await ask(page, "project_take", { data });
  await page.goto(`./?project=${copy}`);
  await expect(page.locator(".sheet .part")).toHaveCount(3);
  // There it is folded, and its elements are one click away.
  const elements = shelf(page).locator("li").first();
  await expect(elements).toBeHidden();
  await shelf(page).getByRole("heading").click();
  await expect(elements).toBeVisible();
});

test("the inside of a library is tried and not changed", async ({ page }) => {
  const library = await workshop(page, "Вентилі", "Мій вентиль");
  await opened(page, gate("or2"));
  await add(page, await library.file());
  await put(page, "Мій вентиль");
  await page.locator(".sheet .part .body").last().dblclick();
  await expect(page.locator(".tabs > [data-open]")).toContainText("Мій вентиль"); // prettier-ignore
  await expect(page.locator(".rail .aside")).toContainText("лише в бібліотеці");
  await still(page);
  const output = page.locator(".sheet .signal").filter({ hasText: "y" }).locator(".digit text"); // prettier-ignore
  await expect(output).toHaveText("1");
  await page.getByRole("switch", { name: "a", exact: true }).click();
  await expect(output).toHaveText("0");
  await page.locator(".sheet .part .body").click();
  await page.keyboard.press("Delete");
  await expect(said(page)).toContainText("Це схема з бібліотеки");
  await expect(page.locator(".sheet .part")).toHaveCount(1);
  // It comes back after the page is loaded anew.
  await page.reload();
  await expect(page.locator(".tabs > [data-open]")).toContainText("Мій вентиль"); // prettier-ignore
  await expect(page.locator(".sheet .part")).toHaveCount(1);
});

test("an update says what it changes, and undo brings the old one back", async ({
  page,
}) => {
  const library = await workshop(page, "Вентилі", "Мій вентиль");
  await opened(page, gate("or2"));
  await add(page, await library.file());
  await put(page, "Мій вентиль");
  const labels = page.locator(".sheet .part").last().locator(".leg");
  await expect(labels).toHaveText(["a", "b", "y"]);
  const [circuit] = library.ids;
  await library.change(circuit, gate("and2", ["a", "c", "y"]));
  await ask(page, "circuit_look", { project: library.id, circuit, face: { legs: ["c", "a", "y"].map((n) => [n, {}]) } }); // prettier-ignore
  await ask(page, "circuit_add", { project: library.id, name: "Новий", board: gate("or2") }); // prettier-ignore
  await add(page, await library.file());
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("heading")).toHaveText("Оновити бібліотеку «Вентилі»?"); // prettier-ignore
  await expect(dialog).toContainText("Нові елементи: Новий");
  await expect(dialog.locator("li")).toContainText("Мій вентиль");
  await dialog.getByRole("button", { name: "Скасувати" }).click();
  await expect(shelf(page).locator("li")).toHaveCount(1);
  await add(page, await library.file());
  await dialog.getByRole("button", { name: "Оновити" }).click();
  await expect(labels).toHaveText(["c", "a", "y"]);
  await expect(shelf(page).locator("li")).toHaveCount(2);
  await page.getByRole("button", { name: "Скасувати" }).click();
  await expect(labels).toHaveText(["a", "b", "y"]);
  await expect(shelf(page).locator("li")).toHaveCount(1);
  await page.getByRole("button", { name: "Повторити" }).click();
  await expect(labels).toHaveText(["c", "a", "y"]);
  // Before the update there was one step more: the element itself.
  for (let i = 0; i < 2; i++)
    await page.getByRole("button", { name: "Скасувати" }).click();
  await expect(page.locator(".sheet .part")).toHaveCount(1);
});

test("a library in use stays, and one that is not goes", async ({ page }) => {
  const library = await workshop(page, "Вентилі", "Мій вентиль");
  await opened(page, gate("or2"));
  await add(page, await library.file());
  await put(page, "Мій вентиль");
  page.on("dialog", (d) => void d.accept());
  await shelf(page).hover();
  const drop = shelf(page).getByRole("button", {
    name: /^Прибрати бібліотеку/,
  });
  await drop.click();
  await expect(said(page)).toHaveText(
    "Бібліотека лишається, бо її елементи є у схемах: Схема 1",
  );
  await page.getByRole("button", { name: "Скасувати" }).click();
  await expect(page.locator(".sheet .part")).toHaveCount(1);
  await drop.click();
  await expect(shelf(page)).toHaveCount(0);
  // The element comes back, and its library with it.
  await page.getByRole("button", { name: "Повторити" }).click();
  await expect(shelf(page)).toHaveCount(1);
  await expect(page.locator(".sheet .title").last()).toHaveText("Мій вентиль");
});

test("a project is given to others with a version", async ({ page }) => {
  await opened(page, gate("and2"));
  await entry(page, "Зберегти як бібліотеку…");
  const dialog = page.getByRole("dialog");
  const version = dialog.getByLabel("Версія");
  await expect(version).toHaveValue("1.0.0");
  await version.fill("1.0");
  await dialog.getByRole("button", { name: "Зберегти…" }).click();
  await expect(dialog.getByRole("alert")).toContainText("три числа");
  await version.fill("1.0.0");
  await dialog.getByRole("textbox", { name: "Автор" }).fill("Автор");
  const saved = page.waitForEvent("download");
  await dialog.getByRole("button", { name: "Зберегти…" }).click();
  expect((await saved).suggestedFilename()).toBe("Проба 1.0.0.cg");
  await expect(dialog).toHaveCount(0);
  // Nothing has changed, so it is the same version still.
  await entry(page, "Зберегти як бібліотеку…");
  await expect(version).toHaveValue("1.0.0");
  await expect(dialog.getByRole("textbox", { name: "Автор" })).toHaveValue(
    "Автор",
  );
  await dialog.getByRole("button", { name: "Скасувати" }).click();
  await page.locator(".sheet .part .body").click();
  await page.keyboard.press("Delete");
  await expect(page.locator(".sheet .part")).toHaveCount(0);
  await entry(page, "Зберегти як бібліотеку…");
  await expect(version).toHaveValue("1.0.1");
});

test("a strange file is refused with a message", async ({ page }) => {
  await opened(page, gate("and2"));
  const strange = { name: "a.cg", mimeType: "", buffer: Buffer.from("PK no") };
  await add(page, strange);
  await expect(said(page)).toHaveText("Це не проєкт Comp Guru.");
  await add(page, { ...strange, name: "a.AFL" });
  await expect(said(page)).toContainText("AFDK 2.0");
  await expect(shelf(page)).toHaveCount(0);
});

test("elements of AFDK are for all circuits of the project", async ({
  page,
}) => {
  const library = await workshop(page, "Вентилі", "Мій вентиль");
  const own = await ask(page, "circuit_element", { project: library.id, circuit: library.ids[0] }); // prettier-ignore
  const board = { elements: [{ part: own.key, at: [0, 0] }], library: [own] };
  const files = await ask(page, "board_export", { project: library.id, board, whole: true }); // prettier-ignore
  await opened(page, gate("or2"), gate("and2"));
  await add(page, {
    name: "their.AFL",
    mimeType: "",
    buffer: Buffer.from(files.library, "base64"),
  });
  await expect(said(page)).toContainText("додано в проєкт");
  const brought = page.locator(".library").getByText("З бібліотек AFDK");
  await expect(brought).toBeVisible();
  await expect.poll(async () => (await stored(page)).library.length).toBe(1);
  // Another circuit offers it as well, and has it once it is put there.
  await page.locator(".circuits li").nth(1).getByRole("button").first().click();
  await expect(page.locator(".sheet .title")).toHaveText("&");
  await still(page);
  await expect(brought).toBeVisible();
  expect((await stored(page)).library).toHaveLength(0);
  await page.locator(".library").getByRole("button", { name: "Мій вентиль" }).click(); // prettier-ignore
  await page.locator(".sheet svg.drawn").click({ position: { x: 500, y: 90 } });
  await expect.poll(async () => (await stored(page)).library.length).toBe(1);
  const { elements, library: has } = await stored(page);
  expect(elements.at(-1)?.part).toBe(has[0].key);
});

test("inside of an element one sees where it is, and goes back", async ({
  page,
}) => {
  const library = await workshop(page, "Вентилі", "Мій вентиль");
  await opened(page, gate("or2"));
  await add(page, await library.file());
  await put(page, "Мій вентиль");
  const path = page.locator(".path");
  await expect(path).toHaveCount(0);
  await page.locator('[data-element="1"] .body').dblclick();
  await expect(path).toHaveText("Схема 1Мій вентиль");
  await expect(page.locator(".aside")).toContainText("всередині елемента зі схеми «Схема 1»"); // prettier-ignore
  // It stays when the person goes from tab to tab.
  const tab = (name: string) => page.locator(".tabs").getByRole("button", { name, exact: true }); // prettier-ignore
  await tab("Схема 1").click();
  await expect(path).toHaveCount(0);
  await tab("Мій вентиль").click();
  await expect(path).toHaveText("Схема 1Мій вентиль");
  await path.getByRole("button", { name: "Схема 1" }).click();
  await expect(page.locator(".sheet .part")).toHaveCount(2);
  await expect(path).toHaveCount(0);
});

import { expect, test, type Page } from "@playwright/test";
import { ask, example, opened } from "./circuits";

test.beforeEach(async ({ page }) => {
  page.on("pageerror", (e) => {
    throw e;
  });
  await page.goto("./");
});

const look = async (page: Page) => {
  await page.locator(".half").getByRole("button", { name: "Ще", exact: true }).click(); // prettier-ignore
  await page.locator(".board-menu:popover-open").getByRole("button", { name: "Вигляд елемента…" }).click(); // prettier-ignore
  return page.getByRole("dialog");
};

test("a circuit gets a folder and a description", async ({ page }) => {
  const { id, ids } = await opened(page, example);
  const dialog = await look(page);
  await dialog.getByLabel("Папка").fill("Мої / Логіка");
  await dialog.getByLabel("Опис").fill("Вибирає b або c.");
  await dialog.getByRole("button", { name: "Готово" }).click();
  await expect(page.locator(".circuits h3")).toHaveText("Мої / Логіка");
  await expect(
    page.locator(".circuits li").getByRole("button").first(),
  ).toHaveAttribute("title", "Вибирає b або c.");
  const { circuits } = await ask(page, "project", { project: id });
  expect(circuits[0].folder).toEqual(["Мої", "Логіка"]);
  // It is there when the window opens once more.
  const again = await look(page);
  await expect(again.getByLabel("Папка")).toHaveValue("Мої / Логіка"); // prettier-ignore
  await expect(again.getByLabel("Опис")).toHaveValue("Вибирає b або c.");
  await page.keyboard.press("Escape");
  // Undo takes both away in one step.
  await ask(page, "circuit_undo", { project: id, circuit: ids[0] });
  await expect(page.locator(".circuits h3")).toHaveCount(0);
});

test("a library shows its elements by folders", async ({ page }) => {
  const other = await ask(page, "project_new", { name: "Блоки", names: ["Вентиль"] }); // prettier-ignore
  const { main } = await ask(page, "project", { project: other });
  const names = { names: example.names, elements: example.elements, wires: example.wires }; // prettier-ignore
  await ask(page, "circuit_change", { project: other, circuit: main, base: 0, board: names }); // prettier-ignore
  const legs = [["a", {}], ["b", {}], ["c", {}], ["f", {}]]; // prettier-ignore
  const face = { legs, note: "Вибирає b або c.", folder: ["Логіка"] };
  await ask(page, "circuit_look", { project: other, circuit: main, face });
  const data = await ask(page, "library_give", {
    project: other,
    label: { version: "1.0.0", author: "", licence: "MIT" },
  });
  const { id } = await opened(page, { elements: [{ part: "and2", at: [10, 10] }] }); // prettier-ignore
  await ask(page, "library_take", { project: id, data });
  const shelf = page.locator(".shelf");
  await expect(shelf.locator("h3")).toHaveText("Логіка");
  const element = shelf.locator("li").getByRole("button", { name: "Вентиль" });
  await expect(element).toHaveAttribute("title", "Вентиль\nВибирає b або c.");
  // A folder is found by its name.
  await page.getByRole("searchbox").fill("логіка");
  await expect(element).toBeVisible();
  // The description stands in the bar of the element on the sheet.
  await element.press("Enter");
  await expect(page.locator(".placing .bar-note")).toHaveText("Вибирає b або c."); // prettier-ignore
});

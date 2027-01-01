import { expect, test, type Page } from "@playwright/test";
import { ask, example, opened } from "./circuits";

const file = "tests/gray.cglib";
test.beforeEach(async ({ page }) => {
  page.on("pageerror", (e) => {
    throw e;
  });
  await page.goto("./");
  // The core is the same for all tests.
  const { libraries } = await ask(page, "plugins", {});
  for (const { id } of libraries) await ask(page, "plugins_drop", { library: id }); // prettier-ignore
});

const desk = (page: Page) => page.getByRole("dialog", { name: "Плагіни" });
const install = async (page: Page) => {
  await desk(page).locator("input[type=file]").setInputFiles(file);
  await desk(page).getByRole("button", { name: "Установити" }).click();
};
const fromMenu = async (page: Page) => {
  await page.getByRole("button", { name: "Проєкт", exact: true }).click();
  await page.getByRole("button", { name: /^Плагіни/ }).click();
};
const lines = (page: Page) => desk(page).locator(".lines").first();

test("a library is looked at, installed, used and removed", async ({
  page,
}) => {
  await page.getByRole("button", { name: "Плагіни" }).click();
  await expect(desk(page)).toContainText("Плагін щось обчислює");
  await desk(page).locator("input[type=file]").setInputFiles(file);
  await expect(desk(page)).toContainText("Як записати число кодом Грея");
  await expect(desk(page)).toContainText("не має доступу до ваших файлів");
  // Nothing has happened yet.
  await desk(page).getByRole("button", { name: "Скасувати" }).click();
  expect((await ask(page, "plugins", {})).libraries).toEqual([]);
  await install(page);

  await expect(lines(page)).toHaveText(/Число = 10.*1010.*1111/);
  await expect(desk(page).locator("tr[aria-current]")).toHaveText("1010101111");
  await desk(page).getByRole("button", { name: "Код Грея" }).last().click();
  await desk(page).getByLabel("Значення").fill("1000");
  await expect(lines(page)).toHaveText(/Число = 15/);
  // What is wrong is said beside its field, and the plugin says it.
  const value = desk(page).getByLabel("Значення");
  await value.fill("12");
  await expect(desk(page).getByRole("alert")).toHaveText("Напишіть слово з 0 та 1."); // prettier-ignore
  await expect(value).toHaveAttribute("aria-invalid", "true");
  await value.fill("1");
  await expect(lines(page)).toHaveText(/Число = 1/);
  const digits = desk(page).getByLabel("Розрядів");
  await digits.fill("9");
  await expect(desk(page)).toContainText("Від 2 до 8");
  await digits.fill("8");
  await expect(desk(page).locator("tbody tr")).toHaveCount(256);

  // It is there again with what was in the fields.
  await page.keyboard.press("Escape");
  await expect(desk(page)).toBeHidden();
  await page.reload();
  await page.getByRole("button", { name: "Плагіни" }).click();
  await expect(digits).toHaveValue("8");
  await desk(page).locator("input[type=file]").setInputFiles(file);
  await expect(desk(page)).toContainText("такий самий, як у файлі");
  await desk(page).getByRole("button", { name: "Скасувати" }).click();

  await desk(page).getByText("Про бібліотеку").click();
  await expect(desk(page)).toContainText("MIT");
  page.once("dialog", (d) => void d.accept());
  await desk(page).getByRole("button", { name: "Видалити" }).click();
  await expect(desk(page)).toContainText("Плагін щось обчислює");
});

test("the circuit of a plugin goes into the project", async ({ page }) => {
  await opened(page, example);
  await fromMenu(page);
  await install(page);
  await expect(desk(page)).toContainText("У код Грея, елементів: 4");
  await desk(page).getByRole("button", { name: "Додати схему" }).click();
  await expect(desk(page)).toBeHidden();
  await expect(page.locator(".circuits li").last()).toHaveText("У код Грея");
  await expect(page.locator(".sheet [data-element]")).toHaveCount(4);
});

test("the circuit of a plugin begins a project", async ({ page }) => {
  await page.getByRole("button", { name: "Плагіни" }).click();
  await install(page);
  await desk(page).getByRole("button", { name: "Додати схему" }).click();
  await expect(page.locator(".circuits li")).toHaveText(["У код Грея"]);
  await expect(page.locator(".sheet [data-element]")).toHaveCount(4);
});

test("a file that is no library is refused", async ({ page }) => {
  await page.getByRole("button", { name: "Плагіни" }).click();
  const input = desk(page).locator("input[type=file]");
  await input.setInputFiles({
    name: "x.cglib",
    mimeType: "application/octet-stream",
    buffer: Buffer.from("not a library"),
  });
  await expect(desk(page).getByRole("alert")).toHaveText(/Це не бібліотека/);
});

test("an answer to other fields cannot be used", async ({ page }) => {
  await opened(page, example);
  await fromMenu(page);
  await install(page);
  const add = desk(page).getByRole("button", { name: "Додати схему" });
  await expect(add).toBeVisible();
  const answer = desk(page).locator(".answer");
  await expect(answer).not.toHaveAttribute("inert");
  // Out of range: the plugin is not asked, and the old circuit is not for 9.
  await desk(page).getByLabel("Розрядів").fill("9");
  await expect(answer).toHaveAttribute("inert");
  await desk(page).getByLabel("Розрядів").fill("8");
  await expect(desk(page)).toContainText("елементів: 8");
  await add.click();
  await expect(page.locator(".sheet [data-element]")).toHaveCount(8);
});

test("another window sees what was removed", async ({ page, context }) => {
  await page.getByRole("button", { name: "Плагіни" }).click();
  await install(page);
  const other = await context.newPage();
  await other.goto("./");
  await other.getByRole("button", { name: "Плагіни" }).click();
  await expect(lines(other)).toHaveText(/Число = 10/);
  await ask(page, "plugins_drop", { library: "gray-code" });
  await expect(desk(other)).toContainText("Плагін щось обчислює");
});

test("a fault goes when the next thing is done", async ({ page }) => {
  await page.getByRole("button", { name: "Плагіни" }).click();
  await install(page);
  await desk(page)
    .locator("input[type=file]")
    .setInputFiles({
      name: "x.cglib",
      mimeType: "application/octet-stream",
      buffer: Buffer.from("not a library"),
    });
  await expect(desk(page).getByRole("alert")).toBeVisible();
  await desk(page).getByLabel("Розрядів").fill("5");
  await expect(desk(page).getByRole("alert")).toHaveCount(0);
});

test("a library with nothing to open can be removed", async ({ page }) => {
  const words = { en: "Helper", uk: "Помічник" };
  const library = { id: "helper", name: words, version: "1.0.0", author: "", licence: "", about: { en: "", uk: "" }, blocks: [], plugins: [], inside: [] }; // prettier-ignore
  let there = [library];
  await page.route("**/api/plugins", (route) =>
    route.fulfill({ json: { libraries: there, broken: [] } }),
  );
  await page.route("**/api/plugins_drop", (route) => {
    there = [];
    return route.fulfill({ json: null });
  });
  await page.getByRole("button", { name: "Плагіни" }).click();
  await expect(desk(page)).toContainText("нема чого відкрити");
  await desk(page).getByText("Про бібліотеку").click();
  page.once("dialog", (d) => void d.accept());
  await desk(page).getByRole("button", { name: "Видалити" }).click();
  await expect(desk(page)).toContainText("Плагін щось обчислює");
});

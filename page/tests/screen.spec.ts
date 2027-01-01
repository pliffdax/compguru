import { expect, test, type Page } from "@playwright/test";
import { createHash } from "node:crypto";
import { ask, example, opened } from "./circuits";

// The page of a plugin: its window, its frame, and what goes through between them.
test.beforeEach(async ({ page }) => {
  await page.goto("./");
  const { libraries } = await ask(page, "plugins", {});
  for (const { id } of libraries) await ask(page, "plugins_drop", { library: id }); // prettier-ignore
});

const desk = (page: Page) => page.getByRole("dialog", { name: "Плагіни" });
/** Installs the library, and opens the window of the wheel from it. */
async function wheel(page: Page) {
  const faults: string[] = [];
  await desk(page).locator("input[type=file]").setInputFiles("tests/gray.cglib"); // prettier-ignore
  await desk(page).getByRole("button", { name: "Установити" }).click();
  await desk(page).getByRole("button", { name: "Кодовий диск" }).click();
  const [screen] = await Promise.all([
    page.context().waitForEvent("page"),
    desk(page).getByRole("button", { name: "Відкрити" }).click(),
  ]);
  screen.on("pageerror", (e) => faults.push(e.message));
  screen.on("console", (m) => {
    // WebKit does not know it, and says so.
    if (m.type() === "error" && !m.text().includes("'webrtc'"))
      faults.push(m.text());
  });
  return { screen, frame: screen.frameLocator("iframe"), faults };
}

test("a plugin with a page of its own opens in a window", async ({ page }) => {
  await opened(page, example);
  await page.getByRole("button", { name: "Проєкт", exact: true }).click();
  await page.getByRole("button", { name: /^Плагіни/ }).click();
  const { screen, frame, faults } = await wheel(page);
  await expect(desk(page)).toBeHidden();
  await expect(screen).toHaveTitle("Кодовий диск");
  const slider = frame.getByRole("slider", { name: "Диск" });
  await expect(frame.locator("#read")).toHaveText("Межа: 6 і 7");
  await expect(frame.locator("#word")).toHaveText("010?");
  await expect(frame.locator("#told")).toContainText("лише один розряд");
  await frame.getByRole("radio", { name: "Двійковий" }).check();
  await slider.press("ArrowRight");
  await expect(frame.locator("#word")).toHaveText("0111");
  await slider.press("ArrowRight");
  await expect(frame.locator("#word")).toHaveText("????");
  await expect(frame.locator("#told")).toContainText("кілька розрядів: 4");
  await expect(frame.locator("#told")).toContainText("будь-яке з 16 чисел");

  if (process.env.SHOT) await screen.screenshot({ path: `${process.env.SHOT}-light.png` }); // prettier-ignore
  // What it makes comes into the project that it was opened from.
  await frame
    .getByRole("button", { name: "Додати схему" })
    .dblclick({ delay: 60 });
  await expect(screen.getByRole("status")).toContainText("Схему «З диска» додано до проєкту"); // prettier-ignore
  await expect(page.locator(".circuits li")).toHaveText(["Схема 1", "З диска"]);
  await expect(page.locator(".sheet [data-element]")).toHaveCount(4);

  const [saved] = await Promise.all([
    screen.waitForEvent("download"),
    frame.getByRole("button", { name: "Зберегти малюнок" }).click(),
  ]);
  expect(saved.suggestedFilename()).toBe("wheel.svg");

  // It finds again what it has kept.
  await screen.reload();
  await expect(frame.locator("#word")).toHaveText("????");
  // Another language and another theme come from the window of the project.
  await page.evaluate(() => {
    const line = new BroadcastChannel("compguru.look");
    line.postMessage({ language: "en", theme: "dark" });
  });
  await expect(frame.locator("#read")).toHaveText("Border: 7 and 8");
  await expect(frame.locator("html")).toHaveCSS("color-scheme", "dark");

  if (process.env.SHOT) await screen.screenshot({ path: `${process.env.SHOT}-dark.png` }); // prettier-ignore
  await ask(page, "plugins_drop", { library: "gray-code" });
  await expect(screen.locator("main")).toContainText("not in the program any more"); // prettier-ignore
  expect(faults).toEqual([]);
});

test("without the window that it came from a circuit has no place", async ({
  page,
}) => {
  await page.getByRole("button", { name: "Плагіни" }).click();
  const { screen, frame } = await wheel(page);
  await frame.getByRole("button", { name: "Додати схему" }).click();
  // It begins a project there.
  await expect(page.locator(".circuits li")).toHaveText(["З диска"]);
  await page.close();
  await frame.getByRole("button", { name: "Додати схему" }).click();
  await expect(screen.getByRole("status")).toContainText("закрито");
  await expect(frame.getByRole("alert")).toContainText("закрито");
});

test("the frame can reach nothing", async ({ page }) => {
  await page.getByRole("button", { name: "Плагіни" }).click();
  const { screen, frame } = await wheel(page);
  await expect(frame.locator("#word")).not.toBeEmpty();
  const inside = screen.frames().find((f) => f.url().includes("/plugin/"));
  const came = await inside?.evaluate(async () => {
    const fails = async (act: () => unknown) => {
      try {
        await act();
        return "done";
      } catch {
        return "refused";
      }
    };
    type Kit = Record<string, (...all: unknown[]) => Promise<unknown>>;
    const { kit } = window as unknown as { kit: Kit };
    return {
      origin: self.origin,
      storage: await fails(() => localStorage.length),
      parent: await fails(() => parent.document.title),
      core: await fails(() => fetch("/api/projects", { method: "POST" })),
      // Not even itself once more.
      again: await fails(
        () =>
          new Promise((done, fail) =>
            document.head.append(
              Object.assign(document.createElement("script"), {
                src: location.href,
                onload: done,
                onerror: fail,
              }),
            ),
          ),
      ),
      net: await fails(() => fetch("https://example.com")),
      top: await fails(() => {
        (top ?? self).location.href = "https://example.com";
      }),
      popup: String(window.open("https://example.com")),
      calls: typeof RTCPeerConnection,
      program: await fails(() => kit.save("a.exe", "MZ")),
      unknown: await fails(() => kit.ask("no such thing", { digits: 4 })),
    };
  });
  expect(came).toEqual({
    origin: "null",
    storage: "refused",
    parent: "refused",
    core: "refused",
    again: "refused",
    net: "refused",
    top: "refused",
    popup: "null",
    calls: "undefined",
    program: "refused",
    unknown: "refused",
  });
  await expect(screen).toHaveURL(/plugin=gray-code/);
});

test("only a click lets a plugin save and add something", async ({ page }) => {
  await page.getByRole("button", { name: "Плагіни" }).click();
  const { screen, frame } = await wheel(page);
  await expect(frame.locator("#word")).not.toBeEmpty();
  const inside = screen.frames().find((f) => f.url().includes("/plugin/"));
  // The test itself counts as a click, for some seconds.
  const came = await inside?.evaluate(async () => {
    await new Promise((done) => setTimeout(done, 6000));
    type Kit = Record<string, (...all: unknown[]) => Promise<unknown>>;
    const { kit } = window as unknown as { kit: Kit };
    const code = (e: { code: string }) => e.code;
    return [
      await kit.save("a.svg", "<svg/>").catch(code),
      await kit.add({}).catch(code),
    ];
  });
  expect(came).toEqual(["plugin_press", "plugin_press"]);
});

/** The same window with another `page.js`. The tool behind it stays. */
async function paged(page: Page, script: string) {
  await page.context().route("**/plugin/gray-code/wheel/", async (route) => {
    const response = await route.fetch();
    const text = await response.text();
    const own = /(<script type="application\/json" id="page">)(.*?)(?=<\/script>)/s; // prettier-ignore
    const { script: old } = JSON.parse(own.exec(text)?.[2] ?? "{}") as { script: string }; // prettier-ignore
    const sum = (of: string) => createHash("sha256").update(of).digest("base64"); // prettier-ignore
    const now = JSON.stringify({ script, style: "" }).replaceAll("<", "\\u003c"); // prettier-ignore
    const name = "content-security-policy";
    const headers = { ...response.headers() };
    headers[name] = headers[name].replace(sum(old), () => sum(script));
    const body = text.replace(own, (_, begin: string) => begin + now);
    await route.fulfill({ status: 200, headers, body });
  });
  await page.getByRole("button", { name: "Плагіни" }).click();
  return wheel(page);
}
/** A button that does this, and under it what came of it. */
const button = (act: string) => `
  const out = document.createElement("output");
  const go = document.createElement("button");
  go.textContent = "go";
  go.onclick = async () => {
    try { out.textContent = "done " + JSON.stringify(await (${act})()); }
    catch (e) { out.textContent = e.code + ": " + e.message; }
  };
  document.body.append(go, out);`;

for (const [name, script] of [
  ["at once", "throw new Error('x')"],
  ["later", "void (async () => { await null; throw new Error('x'); })()"],
])
  test(`a fault of a page is told: ${name}`, async ({ page }) => {
    const { screen } = await paged(page, script);
    await expect(screen.getByRole("status")).toContainText("сталася помилка");
  });

test("a notice of the browser is no fault, and a form hears Enter", async ({
  page,
}) => {
  const { screen, frame } = await paged(
    page,
    `document.body.innerHTML = "<form><input><p></p></form>";
    const [form, p] = ["form", "p"].map((name) => document.querySelector(name));
    form.onsubmit = () => { p.textContent = "sent"; };
    let n = 0;
    new ResizeObserver(() => { if (n++ < 5) p.style.height = 20 + n + "px"; }).observe(p);`,
  );
  await frame.locator("input").press("Enter");
  await expect(frame.locator("p")).toHaveText("sent");
  await expect(screen.getByRole("status")).toHaveCount(0);
});

test("a slow tool does not lose the press that it was asked by", async ({
  page,
}) => {
  const { screen, frame } = await paged(
    page,
    button(`async () => kit.add(await kit.ask("circuit", { digits: 3 }))`),
  );
  await page.context().route("**/api/plugin_ask", async (route) => {
    await new Promise((done) => setTimeout(done, 6500));
    await route.continue();
  });
  await frame.getByText("go").click();
  await expect(screen.getByRole("status")).toContainText("додано", {
    timeout: 12_000,
  });
});

test("a page hears what was wrong with its question", async ({ page }) => {
  const { screen, frame } = await paged(
    page,
    button(`async () => {
      const code = (e) => e.code;
      const made = await kit.ask("circuit", { digits: 3 });
      const two = await Promise.all([kit.add(made), kit.add(made).catch(code)]);
      const stop = new AbortController();
      const all = (n, signal) => Array.from({ length: n }, () =>
        kit.ask("words", { digits: 3 }, { signal }).then(() => "", code));
      const first = all(104, stop.signal);
      stop.abort();
      const after = await kit.ask("words", { digits: 3 }).then(() => "answered", code);
      const many = (await Promise.all(all(110))).filter(Boolean);
      return { two, after, many: [...new Set(many)] };
    }`),
  );
  await frame.getByText("go").click();
  await expect(frame.locator("output")).toHaveText(
    'done {"two":[null,"plugin_busy"],"after":"answered","many":["plugin_many"]}',
  );
  await expect(screen.getByRole("status")).toContainText("додано");
  await expect(page.locator(".circuits li")).toHaveCount(1);
});

test("a circuit that is none is no fault of the program", async ({ page }) => {
  const act = `() => kit.add({ name: "x", gates: [] }).catch((e) => e.field)`;
  const { screen, frame } = await paged(page, button(act));
  await frame.getByText("go").click();
  await expect(frame.locator("output")).toContainText("unknown field");
  await expect(screen.getByRole("status")).toContainText("якої програма не розуміє"); // prettier-ignore
});

test("the wheel is of the size that was chosen last", async ({ page }) => {
  await page.getByRole("button", { name: "Плагіни" }).click();
  const { screen, frame } = await wheel(page);
  await expect(frame.locator("#word")).toHaveText("010?");
  await screen.route("**/api/plugin_ask", async (route) => {
    await new Promise((done) => setTimeout(done, 400));
    await route.continue().catch(() => undefined);
  });
  const digits = (n: number) => frame.getByRole("radio", { name: `${n}`, exact: true }); // prettier-ignore
  await digits(5).check();
  await digits(4).check();
  await screen.waitForTimeout(700);
  await expect(frame.locator(".numbers text")).toHaveCount(16);
  await digits(6).check();
  await frame.getByRole("slider").press("ArrowRight");
  await expect(frame.locator(".numbers text")).toHaveCount(64);
  await expect(frame.locator("#read")).toHaveText("Межа: 29 і 30");
});

test("the window waits without a white page, and takes back what it has said", async ({
  page,
}) => {
  await page.context().route("**/plugin/gray-code/wheel/", async (route) => {
    // prettier-ignore
    await new Promise((done) => setTimeout(done, 9000));
    await route.continue();
  });
  await page.getByRole("button", { name: "Плагіни" }).click();
  const { screen, frame } = await wheel(page);
  await expect(screen.locator("iframe")).toBeHidden();
  await expect(screen.getByRole("status")).toContainText("не запускається", { timeout: 9000 }); // prettier-ignore
  await expect(frame.locator("#word")).toHaveText("010?");
  await expect(screen.getByRole("status")).toHaveCount(0);
});

test("a press is good for three circuits, and a question has an end", async ({
  page,
}) => {
  const { frame } = await paged(
    page,
    button(`async () => {
      const made = await kit.ask("circuit", { digits: 2 });
      const all = [];
      for (let i = 0; i < 6; i++) all.push(await kit.add(made).then(() => "added", (e) => e.code));
      const long = await kit.ask("words", { a: "x".repeat(9e6) }).catch((e) => e.code);
      const deep = await kit.add("x".repeat(9e6)).catch((e) => e.code);
      return [...all, long, deep];
    }`),
  );
  await frame.getByText("go").click();
  const [yes, no, long] = ["added", "plugin_busy", "plugin_question"];
  const came = JSON.stringify([yes, yes, yes, no, no, no, long, long]);
  await expect(frame.locator("output")).toHaveText(`done ${came}`);
  await expect(page.locator(".circuits li")).toHaveCount(3);
});

test("a page that begins again and again asks the core once", async ({
  page,
}) => {
  let asked = 0;
  await page.context().route("**/api/plugin_kept", (route) => {
    asked++;
    return route.continue();
  });
  const script = `for (let i = 0; i < 500; i++) parent.postMessage("compguru", "*");
    const p = document.createElement("p"); p.textContent = "here"; document.body.append(p);`;
  const { screen, frame } = await paged(page, script);
  await expect(frame.locator("p")).toHaveText("here");
  await screen.waitForTimeout(500);
  expect(asked).toBe(1);
});

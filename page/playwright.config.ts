import { defineConfig } from "@playwright/test";

// The core, and the page on the next port. Two runs at once need others.
const core = Number(process.env.COMPGURU_CORE ?? 34216);
process.env.COMPGURU_CORE = String(core);

export default defineConfig({
  testDir: "tests",
  workers: 1,
  timeout: 30_000,
  use: {
    baseURL: `http://127.0.0.1:${core + 1}`,
    viewport: { width: 1280, height: 800 },
    locale: "uk-UA",
  },
  // WebKit shows the page on macOS and Linux, Chromium on Windows.
  projects: [
    { name: "chromium", use: { browserName: "chromium" } },
    { name: "webkit", use: { browserName: "webkit" } },
  ],
  webServer: [
    {
      // The plugin that the tests install is built first.
      command: `cargo run --release --quiet --locked --package compguru-plugins --example pack -- plugins/gray page/tests/gray.cglib && cargo run --release --quiet --locked --example serve -- ${core}`,
      cwd: "..",
      port: core,
      timeout: 300_000,
    },
    {
      command: `npm run dev -- --port ${core + 1}`,
      port: core + 1,
    },
  ],
});

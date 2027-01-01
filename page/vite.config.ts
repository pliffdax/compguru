import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// The page of `./run browser` asks the core that runs beside it.
const core = `http://127.0.0.1:${process.env.COMPGURU_CORE ?? 34116}`;

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 5180,
    strictPort: true,
    host: "127.0.0.1",
    proxy: { "/api": core, "/plugin/": core },
  },
  // The program shows the page in WebKit on macOS and Linux and in WebView2 on Windows.
  build: { target: "safari17" },
});

import "@fontsource-variable/golos-text";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { connect } from "./board";
import { browser } from "./browser";
import { desktop, here } from "./desktop";
import "./style/base.css";
import "./style/board.css";
import "./style/app.css";

connect(here() ? desktop : browser);
const root = document.getElementById("root");
if (root)
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );

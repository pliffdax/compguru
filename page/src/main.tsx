import "@fontsource-variable/golos-text";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { connect } from "./board";
import { App } from "./program/App";
import { browser } from "./program/browser";
import { desktop, here } from "./program/desktop";
import "./style/base.css";
import "./style/board.css";
import "./style/graph.css";
import "./style/app.css";
import "./style/plugins.css";

const shell = here() ? desktop : browser;
connect(shell);
const root = document.getElementById("root");
if (root)
  createRoot(root).render(
    <StrictMode>
      <App shell={shell} />
    </StrictMode>,
  );

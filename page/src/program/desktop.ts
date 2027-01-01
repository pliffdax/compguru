import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
import { listen, type EventCallback } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { base64, Problem } from "../board";
import type { Look, Made } from "../plugins";
import type { Recent, Shell } from "./shell";

/** The page in the window of the program. */
export const here = isTauri;

const refused = (cause: unknown) => {
  const { code, field } = (cause ?? {}) as { code?: string; field?: string };
  return new Problem(code ?? "fault", field);
};
const tell = <T>(command: string, args?: Record<string, unknown>) =>
  invoke<T>(command, args).catch((e: unknown) => {
    throw refused(e);
  });

/** `listen` answers later than its caller may want to stop it. */
function heard(ready: Promise<() => void>) {
  let gone = false;
  let stop: (() => void) | undefined;
  void ready.then((s) => (gone ? s() : (stop = s)));
  return () => {
    gone = true;
    stop?.();
  };
}
const own = <T>(name: string, act: EventCallback<T>) =>
  heard(getCurrentWebviewWindow().listen<T>(name, act));

/** What has become of a circuit that another window was given. */
type Done = { to: string } | { code: string; field: string };

let last = 0;

export const desktop: Shell = {
  async call<T>(command: string, body: unknown, signal?: AbortSignal) {
    const id = ++last;
    const forget = () => void invoke("forget", { id });
    signal?.addEventListener("abort", forget, { once: true });
    try {
      const text = { id, command, body: JSON.stringify(body) };
      return JSON.parse(await tell<string>("ask", text)) as T;
    } finally {
      signal?.removeEventListener("abort", forget);
    }
  },
  save: async (name, data) => tell("save", { name, data: await base64(data) }),
  open: (path) => tell("open_project", { path: path ?? null }),
  store: (project, name, to, force = false) =>
    tell("save_project", { project, name, to, force }),
  recent: () => tell<Recent[]>("recent"),
  window: (project, circuit, panel) =>
    tell("open_window", {
      project,
      circuit,
      panel: panel?.is ?? null,
      time: panel?.time ?? 0,
    }),
  plugin: (library, plugin, look) =>
    tell("open_plugin", { library, plugin, look }),
  // The program knows which plugin belongs to which window.
  frame: () => convertFileSrc("", "plugin"),
  async give(made) {
    const done = await tell<Done | null>("give", { made });
    if (done && "code" in done) throw refused(done);
    return done && done.to;
  },
  taking: (take) =>
    own<{ n: number; made: Made }>("made", ({ payload: { n, made } }) => {
      const say = (done: Done) => void tell("taken", { n, done });
      take(made).then(
        (to) => say({ to }),
        (e: unknown) => {
          const { code, field } = refused(e);
          say({ code, field });
        },
      );
    }),
  look: (look) => void tell("look", { look }),
  looking: (act) => own<Look>("look", (e) => act(e.payload)),
  listen: (news) => heard(listen("changed", news)),
  menu: (act) => own<string>("menu", (e) => act(e.payload)),
  show: (project, title, language) =>
    tell("showing", { project, title, language }),
  leave: () => tell("leave"),
  downloads: () => tell("downloads"),
  ask: (question, yes, no) => tell("question", { question, yes, no }),
};

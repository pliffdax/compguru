import { base64, Problem } from "../board";
import type { Look, Made } from "../plugins";
import type { Shell } from "./shell";

async function call<T>(
  command: string,
  body: unknown,
  signal?: AbortSignal,
): Promise<T> {
  let response: Response;
  try {
    response = await fetch(`/api/${command}`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body),
      signal,
    });
  } catch {
    throw new Problem(signal?.aborted ? "stopped" : "transport");
  }
  // An answer that is cut off is none, and `null` is one.
  const answer: unknown = await response.json().catch(() => {
    throw new Problem(signal?.aborted ? "stopped" : "transport");
  });
  if (response.ok) return answer as T;
  if (answer && typeof answer === "object" && "code" in answer) {
    const { code, field } = answer as { code: string; field?: string };
    throw new Problem(code, field);
  }
  throw new Problem("transport");
}

function save(name: string, data: Blob) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(data);
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
  return Promise.resolve(true);
}

const choose = (accept: string) =>
  new Promise<File | null>((done) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = accept;
    input.onchange = () => done(input.files?.[0] ?? null);
    input.oncancel = () => done(null);
    input.click();
  });

/** What other windows call this one. Loaded anew it is another one. */
const self = Math.random().toString(36).slice(2);
/** Between the window of a plugin and the one that it was opened from. */
type Letter =
  | { made: Made }
  | { got: true }
  | { to: string }
  | { code: string; field: string };
const channel = (name: string) => new BroadcastChannel(`compguru.${name}`);
const looks = channel("look");

/** The page in a browser. `./run browser` starts the core beside it. */
export const browser: Shell = {
  call,
  save,
  async open() {
    const file = await choose(".cg,.zip");
    return file && call("project_take", { data: await base64(file) });
  },
  async store(project, name) {
    const data = await call<string>("project_bytes", { project });
    const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
    await save(`${name}.cg`, new Blob([bytes]));
    await call("project_saved", { project });
    return true;
  },
  recent: () => Promise.resolve([]),
  window(project, circuit, panel) {
    const more = panel ? `&panel=${panel.is}&time=${panel.time}` : "";
    open(`?project=${project}&circuit=${circuit}${more}`, "_blank");
    return Promise.resolve();
  },
  plugin(library, plugin, { language, theme }) {
    const more = `&language=${language}&theme=${theme}&from=${self}`;
    open(`?plugin=${library}/${plugin}${more}`, "_blank");
    return Promise.resolve();
  },
  frame: (library, plugin) => `/plugin/${library}/${plugin}/`,
  give(made) {
    const line = channel(
      new URLSearchParams(location.search).get("from") ?? "",
    );
    const done = new Promise<string | null>((done, fail) => {
      const nobody = setTimeout(() => done(null), 1500);
      line.onmessage = ({ data }: MessageEvent<Letter>) => {
        clearTimeout(nobody);
        if ("to" in data) done(data.to);
        else if ("code" in data) fail(new Problem(data.code, data.field));
      };
    });
    line.postMessage({ made } satisfies Letter);
    return done.finally(() => line.close());
  },
  taking(take) {
    const line = channel(self);
    const say = (letter: Letter) => line.postMessage(letter);
    line.onmessage = ({ data }: MessageEvent<Letter>) => {
      if (!("made" in data)) return;
      say({ got: true });
      take(data.made).then(
        (to) => say({ to }),
        ({ code, field }: Problem) => say({ code, field }),
      );
    };
    return () => line.close();
  },
  look: (look) => looks.postMessage(look),
  looking(act) {
    const hear = ({ data }: MessageEvent<Look>) => act(data);
    looks.addEventListener("message", hear);
    return () => looks.removeEventListener("message", hear);
  },
  listen(news) {
    const stop = new AbortController();
    const go = async () => {
      for (let version = 0; !stop.signal.aborted;) {
        const now = await call<number>("wait", { version }, stop.signal).catch(
          () => null,
        );
        if (now === null) await new Promise((done) => setTimeout(done, 1000));
        else if (now !== version) {
          version = now;
          news();
        }
      }
    };
    void go();
    return () => stop.abort();
  },
  menu: () => () => undefined,
  show(_, title) {
    document.title = title;
    return Promise.resolve();
  },
  leave: () => Promise.resolve(close()),
  downloads() {
    open("https://github.com/pliffdax/compguru/releases", "_blank", "noopener");
    return Promise.resolve();
  },
  ask: (question) => Promise.resolve(confirm(question)),
};

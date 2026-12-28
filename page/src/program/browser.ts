import { base64, Problem } from "../board";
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

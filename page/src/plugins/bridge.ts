import cyrillic from "@fontsource-variable/golos-text/files/golos-text-cyrillic-wght-normal.woff2?inline";
import latin from "@fontsource-variable/golos-text/files/golos-text-latin-wght-normal.woff2?inline";
import style from "../style/base.css?inline";
import type { Language } from "../board";

/** What the page of a plugin may ask of the program. */
export interface Acts {
  ask(command: string, body: unknown, signal: AbortSignal): Promise<unknown>;
  add(circuit: unknown, signal: AbortSignal): Promise<unknown>;
  save(name: string, data: Blob): Promise<boolean>;
  keep(text: string): unknown;
  /** Something in the page is broken. */
  wrong(): void;
  /** What is told to the page when one of the others fails. */
  fault(e: unknown): { text: string; code?: string; field?: string };
}
export interface Look {
  language: Language;
  theme: "system" | "light" | "dark";
}
/** As the page of a plugin gets it. */
export type Seen = Look & { theme: "light" | "dark" };

/** Questions that are answered at the same time, and those that wait for them. */
const running = 4;
const most = 100;
/** So many dialogs and circuits there may be while the browser remembers a press, which
 * is for some seconds. */
const each = 3;
const lasts = 6000;
/** Letters of one question or one circuit, written as JSON. */
const asked = 8 << 20;
const fits = (value: unknown) => (JSON.stringify(value) ?? "").length <= asked;
/** Bytes that are kept for one plugin. The core has the same number. */
const long = 1 << 20;
const weight = (text: string) => new TextEncoder().encode(text).length;
const large = 32 << 20;
/** What a person may put on the disk out of a plugin: nothing that runs. */
const kinds = /^[^/\\:*?"<>|\p{Cc}]{1,100}\.(svg|png|txt|csv|json)$/iu;

const family = "Golos Text Variable";
const bytes = (url: string) =>
  Uint8Array.from(atob(url.slice(url.indexOf(",") + 1)), (c) => c.charCodeAt(0))
    .buffer;
const thick = "400 900";
const fonts = () => [
  { bytes: bytes(cyrillic), weight: thick, unicodeRange: "U+0301,U+0400-045F,U+0490-0491,U+04B0-04B1,U+2116" }, // prettier-ignore
  { bytes: bytes(latin), weight: thick, unicodeRange: "U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+2000-206F,U+2122,U+2190-2193,U+2212,U+2215" }, // prettier-ignore
];

/** A click or a key a moment ago, in the frame as well: a page does not open dialogs
 * and fill the project by itself. */
const pressed = () => navigator.userActivation?.isActive ?? true;

type Ask = { id: number; is: string; value?: unknown };
const refusal = (code: string) => Object.assign(new Error(code), { code });

/** Answers one page. Gives the way to tell it about a new look, and the one to end. */
export function bridge(
  frame: Window,
  begin: Seen & { kept: string | null },
  acts: Acts,
) {
  const { port1: port, port2 } = new MessageChannel();
  const stops = new Map<number, AbortController>();
  const queue = new Set<() => void>();
  let busy = 0;
  let alone = false;
  /** Until when an answer carries the press on that its question came after. */
  let carried = 0;
  /** A dialog, or a circuit on its way: one at a time and only after a press. */
  let done = 0;
  let last = -Infinity;
  const once = async <T>(act: () => Promise<T>) => {
    if (alone) throw refusal("plugin_busy");
    const now = performance.now();
    if (!pressed() && now > carried) throw refusal("plugin_press");
    // The browser does not say whether it is the same press or another one.
    if (now - last > lasts) done = 0;
    if (done >= each) throw refusal("plugin_busy");
    alone = true;
    carried = 0;
    try {
      return await act();
    } finally {
      alone = false;
      done++;
      last = performance.now();
    }
  };
  const turn = async <T>(signal: AbortSignal, act: () => Promise<T>) => {
    const press = pressed();
    if (queue.size >= most) throw refusal("plugin_many");
    if (busy >= running)
      await new Promise<void>((go, leave) => {
        queue.add(go);
        // Nobody waits for it any more, and it takes no place.
        signal.addEventListener("abort", () => {
          if (queue.delete(go)) leave(signal.reason as Error);
        });
      });
    else busy++;
    try {
      return await act();
    } finally {
      // The browser forgets a press after some seconds, and the tool may take longer.
      if (press) carried = performance.now() + 2000;
      // Whoever waits takes the place over.
      const [next] = queue;
      if (next) {
        queue.delete(next);
        next();
      } else busy--;
    }
  };
  const act = ({ is, value }: Ask, signal: AbortSignal): Promise<unknown> => {
    const all = (value ?? {}) as Record<string, unknown>;
    switch (is) {
      case "ask":
        if (!fits(all.body)) return Promise.reject(refusal("plugin_question"));
        return turn(signal, () =>
          acts.ask(String(all.command), all.body, signal),
        );
      case "add":
        if (!fits(value)) return Promise.reject(refusal("plugin_question"));
        return once(() => acts.add(value, signal));
      case "save": {
        const name = String(all.name);
        const data = all.bytes;
        if (
          !kinds.test(name) ||
          !(data instanceof ArrayBuffer) ||
          data.byteLength > large
        )
          // prettier-ignore
          return Promise.reject(refusal("plugin_file"));
        return once(() => acts.save(name, new Blob([data])));
      }
      case "keep":
        if (typeof value !== "string" || weight(value) > long)
          return Promise.reject(refusal("plugin_question"));
        acts.keep(value);
        return Promise.resolve();
      default:
        return Promise.reject(refusal("fault"));
    }
  };
  port.onmessage = ({ data }: MessageEvent<Ask>) => {
    if (data?.is === "wrong") return acts.wrong();
    if (typeof data?.id !== "number") return;
    const { id } = data;
    if (data.is === "stop") return stops.get(id)?.abort();
    const stop = new AbortController();
    stops.set(id, stop);
    act(data, stop.signal)
      .then(
        (value) => ({ id, value }),
        (e: unknown) => ({ id, fault: acts.fault(e) }),
      )
      .then((answer) => {
        stops.delete(id);
        if (!stop.signal.aborted) port.postMessage(answer);
      });
  };
  const all = fonts();
  const hello = { is: "begin", ...begin, style, family, fonts: all };
  // The frame has no origin that could be named here, and only it has the other end.
  frame.postMessage(hello, "*", [port2, ...all.map((f) => f.bytes)]);
  return {
    look: (look: Seen) => port.postMessage({ is: "look", ...look }),
    end: () => {
      for (const stop of stops.values()) stop.abort();
      port.close();
    },
  };
}

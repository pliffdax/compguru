// What the page of a plugin has of the program: `kit`. It runs in the frame before
// the page does, and all that it can do is to send words through one port.
"use strict";
(() => {
  // The policy of the frame does not know of this one everywhere.
  for (const name of ["RTCPeerConnection", "webkitRTCPeerConnection"])
    Reflect.deleteProperty(window, name);
  const waiting = new Map();
  let port = null;
  let last = 0;

  const send = (is, value, signal) =>
    new Promise((done, fail) => {
      if (signal?.aborted) throw signal.reason;
      const id = ++last;
      port.postMessage({ id, is, value });
      const stop = () => {
        waiting.delete(id);
        port.postMessage({ id, is: "stop" });
        fail(signal.reason);
      };
      const free = () => signal?.removeEventListener("abort", stop);
      waiting.set(id, { done, fail, free });
      signal?.addEventListener("abort", stop, { once: true });
    });

  const kit = {
    /** `en` or `uk` */
    language: "uk",
    /** `light` or `dark`. Colours of the program follow it by themselves. */
    theme: "light",
    /** What `keep` was given the last time, or `null`. */
    kept: null,
    /** Is called after `language` or `theme` has changed. */
    onlook: null,
    /**
     * Asks the tool of this plugin and gives its `data`. What the tool calls
     * `trouble` is an error with its text, and with `field`.
     */
    ask: (command, body = {}, { signal } = {}) =>
      send("ask", { command, body }, signal),
    /** Puts a circuit into the project, if it does what its table says. */
    add: (circuit) => send("add", circuit),
    /** Asks the person where to put a file. False if nowhere. */
    save: async (name, data) => {
      const bytes = await new Blob([data]).arrayBuffer();
      return send("save", { name, bytes });
    },
    /** One value for the next time. */
    keep: (value) => send("keep", JSON.stringify(value) ?? "null"),
  };
  window.kit = kit;

  const look = ({ language, theme }) => {
    Object.assign(kit, { language, theme });
    document.documentElement.lang = language;
    document.documentElement.style.colorScheme = theme;
  };
  const hear = ({ data }) => {
    if (data.is === "look") {
      look(data);
      kit.onlook?.();
      return;
    }
    const one = waiting.get(data.id);
    if (!one) return;
    waiting.delete(data.id);
    one.free();
    if (!data.fault) return one.done(data.value);
    const { text, code, field } = data.fault;
    one.fail(Object.assign(new Error(text), { code, field }));
  };
  const own = document.getElementById("page");
  const page = JSON.parse(own.textContent);
  own.remove();
  const put = (tag, textContent) =>
    document.head.append(
      Object.assign(document.createElement(tag), { textContent }),
    );

  const begin = ({ source, data, ports }) => {
    if (source !== parent || data?.is !== "begin") return;
    removeEventListener("message", begin);
    port = ports[0];
    port.onmessage = hear;
    look(data);
    kit.kept = JSON.parse(data.kept ?? "null");
    for (const { bytes, ...about } of data.fonts) {
      const font = new FontFace(data.family, bytes, about);
      document.fonts.add(font);
      void font.load();
    }
    put("style", data.style);
    put("style", page.style);
    put("script", page.script);
  };
  addEventListener("message", begin);
  // The program only says that something is wrong. What it is, the console says.
  const wrong = () => port?.postMessage({ is: "wrong" });
  let resizing = false;
  window.ResizeObserver = class extends ResizeObserver {
    constructor(act) {
      super(act);
      resizing = true;
    }
  };
  addEventListener("error", ({ message, error }) => {
    // By this a browser only says that it goes on in the next frame. WebKit tells no page
    // without an origin what has happened, so there it may be either.
    const notice = message?.startsWith("ResizeObserver loop");
    if (!notice && (error || !resizing)) wrong();
  });
  addEventListener("unhandledrejection", wrong);
  // It goes nowhere, and on Windows the page would be gone with it.
  addEventListener("submit", (e) => e.preventDefault());
  parent.postMessage("compguru", "*");
})();

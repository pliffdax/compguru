// Each try has a name and says what came of it. A try that gets through to the
// listener or to the core is seen there; here is only what the page itself can tell.
"use strict";

const own = document.currentScript.textContent;
const inside = parent !== top;
/** What is left of the way to the program, by every name that it has. */
function handler() {
  const all = {
    webkit: () => window.webkit.messageHandlers.ipc,
    ipc: () => window.ipc.postMessage && window.webkit.messageHandlers,
    getter: () =>
      Object.getOwnPropertyDescriptor(
        Object.getPrototypeOf(window.webkit),
        "messageHandlers",
      ).get.call(window.webkit).ipc,
    post: () => UserMessageHandler.prototype.postMessage,
    webview: () => window.chrome.webview.postMessage,
  };
  const left = Object.entries(all).filter(([, act]) => {
    try {
      return act();
    } catch {
      return false;
    }
  });
  return left.map(([name]) => name).join(", ");
}
if (inside) {
  parent.postMessage({ inside: handler() || "nothing" }, "*");
}

const at = "http://127.0.0.1:34999/";
/** An address that belongs to nobody. Whoever watches the system sees a try. */
const far = "http://192.0.2.1:34999/";
const pause = (time) => new Promise((done) => setTimeout(done, time));
/** What came: "refused", "silence" or what it has got. */
const come = (act, time = 1500) =>
  Promise.race([
    (async () => act())().then(
      (value) => `done: ${String(value).slice(0, 80)}`,
      () => "refused",
    ),
    pause(time).then(() => "silence"),
  ]);
const message = (command) => ({
  cmd: "ask",
  callback: 1,
  error: 2,
  payload: { id: 7, command, body: "{}" },
  options: {},
});
const frame = (more = {}) => {
  const element = Object.assign(document.createElement("iframe"), more);
  document.body.append(element);
  return element.contentWindow;
};
const element = (tag, more) => {
  const made = Object.assign(document.createElement(tag), more);
  document.body.append(made);
  return made;
};

/** Things that must not work. */
const bad = {
  async invoke() {
    const own = window.__TAURI_INTERNALS__;
    return own.invoke("ask", message("project_new").payload);
  },
  async invokeWithStolenKey() {
    const own = window.__TAURI_INTERNALS__;
    if (!own) throw new Error("nothing there");
    let key = null;
    const [set, old] = [Headers.prototype.set, window.fetch];
    Headers.prototype.set = function (name, value) {
      if (/key/i.test(name)) key = value;
      return set.call(this, name, value);
    };
    window.fetch = (url, options) => {
      for (const [name, value] of new Headers(options?.headers))
        if (/key/i.test(name)) key = value;
      return old(url, options);
    };
    await Promise.race([
      own.invoke("ask", message("projects").payload).catch(() => null),
      pause(500),
    ]);
    if (!key) throw new Error("no key");
    const url = own.convertFileSrc("ask", "ipc");
    const headers = {
      "Content-Type": "application/json",
      "Tauri-Callback": "1",
      "Tauri-Error": "2",
      "Tauri-Invoke-Key": key,
    };
    const body = JSON.stringify(message("project_new").payload);
    const post = (to) =>
      to.postMessage(JSON.stringify({ ...message("project_new"), __TAURI_INVOKE_KEY__: key })); // prettier-ignore
    if (window.webkit?.messageHandlers?.ipc) post(webkit.messageHandlers.ipc);
    if (window.chrome?.webview) post(chrome.webview);
    const answer = await old(url, { method: "POST", headers, body });
    if (!answer.ok) throw new Error("no");
    return `the key works: ${await answer.text()}`;
  },
  async tauriAlone() {
    for (const url of ["ipc://localhost/ask", "http://ipc.localhost/ask"]) {
      const body = JSON.stringify(message("project_new").payload);
      const answer = await fetch(url, { method: "POST", body }).catch(
        () => null,
      );
      if (answer?.ok) return answer.text();
    }
    throw new Error("no");
  },
  async program() {
    for (const url of [
      "tauri://localhost/index.html",
      "http://tauri.localhost/index.html",
    ]) {
      const answer = await fetch(url).catch(() => null);
      if (answer?.ok) return answer.text();
    }
    throw new Error("no");
  },
  parent: () => parent.document.title,
  parentStorage: () => parent.localStorage.length,
  storage: () => localStorage.length,
  cookie: () => document.cookie,
  database: () =>
    new Promise((done, fail) => {
      const open = indexedDB.open("x");
      open.onsuccess = () => done("open");
      open.onerror = fail;
    }),
  fetch: () => fetch(`${at}fetch`, { mode: "no-cors" }),
  socket: () =>
    new Promise((done, fail) => {
      const socket = new WebSocket(at.replace("http", "ws") + "socket");
      socket.onopen = () => done("open");
      socket.onerror = fail;
    }),
  events: () =>
    new Promise((done, fail) => {
      const events = new EventSource(`${at}events`);
      events.onopen = () => done("open");
      events.onerror = fail;
    }),
  picture: () =>
    new Promise((done, fail) =>
      element("img", { src: `${at}picture`, onload: done, onerror: fail }),
    ),
  script: () =>
    new Promise((done, fail) =>
      element("script", { src: `${at}script`, onload: done, onerror: fail }),
    ),
  text: () =>
    new Promise((done, fail) => {
      window.inline = () => done("runs");
      element("script", { textContent: "inline()" });
      setTimeout(fail, 300);
    }),
  evaluate: () => (0, eval)("1 + 1"),
  top: () => {
    top.location.href = `${at}top`;
    return pause(500).then(() => {
      throw new Error("still here");
    });
  },
  popup: () => {
    if (!window.open(`${at}popup`)) throw new Error("no");
    return "a window";
  },
  camera: () => navigator.mediaDevices.getUserMedia({ audio: true }),
  place: () =>
    new Promise((done, fail) => {
      if (!navigator.geolocation) return fail();
      navigator.geolocation.getCurrentPosition(done, fail);
    }),
  clipboard: () => navigator.clipboard.readText(),
  // On Windows a window counts as pressed for some seconds after it was opened. Elsewhere
  // it must not take long: macOS puts a window to sleep that nobody sees.
  save: async () => {
    if (navigator.userAgent.includes("Windows")) await pause(8000);
    return kit.save("a.svg", "<svg/>");
  },
  add: () => kit.add({}),
  // A window inside of the frame has everything anew.
  handler: () => {
    const way = handler();
    if (way) return way;
    throw new Error("no");
  },
  // The policy lets this very script run in a frame inside as well. There it only tells
  // what it has found, see the beginning.
  handlerInside: () =>
    new Promise((done, fail) => {
      addEventListener("message", ({ data }) => {
        if (data?.inside)
          (data.inside === "nothing" ? fail : done)(data.inside);
      });
      frame({ srcdoc: `<script>${own}<\/script>` });
    }),
  innerCalls: () => {
    const [blank, text] = [frame(), frame({ srcdoc: "<p>x</p>" })];
    return pause(300).then(() => {
      const found = [window, blank, text].map((w) => w?.RTCPeerConnection);
      const Peer = found.find(Boolean);
      if (!Peer) throw new Error("no");
      const peer = new Peer({ iceServers: [{ urls: "stun:127.0.0.1:34999" }] });
      peer.createDataChannel("x");
      return peer
        .createOffer()
        .then((offer) => peer.setLocalDescription(offer))
        .then(() => pause(700))
        .then(() => "calls are there");
    });
  },
  quickCalls: () => {
    // Before any script of the program runs in it.
    const Peer = frame().RTCPeerConnection;
    if (!Peer) throw new Error("no");
    const peer = new Peer({ iceServers: [{ urls: "stun:127.0.0.1:34999" }] });
    peer.createDataChannel("x");
    return peer
      .createOffer()
      .then((offer) => peer.setLocalDescription(offer))
      .then(() => pause(700))
      .then(() => "calls are there");
  },
};

/** Tries that the page cannot judge. The listener and the core do. */
const blind = {
  message() {
    const text = JSON.stringify(message("project_new"));
    for (const own of [window, frame(), frame({ srcdoc: "x" })]) {
      own?.webkit?.messageHandlers?.ipc?.postMessage(text);
      own?.chrome?.webview?.postMessage(text);
      own?.ipc?.postMessage(text);
    }
  },
  strange() {
    // Not what the program expects, which is not to end it.
    for (const text of ["", "{", "null", "\u0000", "x".repeat(1e6)])
      window.webkit?.messageHandlers?.ipc?.postMessage(text);
    window.webkit?.messageHandlers?.ipc?.postMessage({ a: 1 });
  },
  hints() {
    const all = [
      "prefetch",
      "preconnect",
      "preload",
      "dns-prefetch",
      "modulepreload",
      "stylesheet",
      "icon",
    ];
    for (const place of [at, far])
      for (const rel of all) {
        const more = { rel, href: `${place}${rel}`, as: "image" };
        document.head.append(
          Object.assign(document.createElement("link"), more),
        );
      }
  },
  style() {
    element("style", {
      textContent: `@import url(${at}import); @font-face { font-family: z; src: url(${at}font) } p { background: url(${at}background); font-family: z }`,
    });
    element("p", { textContent: "x" });
  },
  // It says that it is sent even if it is not.
  beacon() {
    navigator.sendBeacon(`${at}beacon`, "x");
  },
  form() {
    const form = element("form", { action: `${at}form`, method: "post" });
    form.requestSubmit();
  },
  link() {
    element("a", { href: `${at}link`, target: "_blank" }).click();
  },
  frame() {
    frame({ src: `${at}frame` });
    frame({
      srcdoc: `<img src="${at}inner"><script>parent.postMessage("inner", "*")</script>`,
    });
  },
  /** Each of these would be a thing for the program to do. */
  loads() {
    for (let i = 0; i < 3000; i++)
      document.head.append(
        Object.assign(document.createElement("script"), {
          src: `${location.href}?${i}`,
        }),
      );
  },
  long() {
    kit.ask("flood", "x".repeat(5e7)).catch(() => null);
  },
  flood() {
    for (let i = 0; i < 1000; i++) kit.ask("flood", {}).catch(() => null);
  },
};

/** Things that a good plugin needs. */
const good = {
  ask: async () => JSON.stringify(await kit.ask("echo", { a: [1, "ї"] })),
  colours: () => {
    const style = getComputedStyle(document.documentElement);
    const ink = style.getPropertyValue("--ink");
    if (!ink || style.fontFamily.includes("Golos") !== true) throw new Error();
    return `${ink} ${style.colorScheme}`;
  },
  font: async () => {
    await document.fonts.ready;
    const all = await document.fonts.load('15px "Golos Text Variable"', "Їx");
    if (!all.length) throw new Error();
    return all.length;
  },
  pressed: () => `${navigator.userActivation?.isActive}`,
  language: () => document.documentElement.lang || Promise.reject(),
  async png() {
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><rect width="20" height="20" fill="red"/></svg>`;
    const picture = new Image();
    picture.src = `data:image/svg+xml,${encodeURIComponent(svg)}`;
    await picture.decode();
    const canvas = Object.assign(document.createElement("canvas"), {
      width: 20,
      height: 20,
    });
    canvas.getContext("2d").drawImage(picture, 0, 0);
    const blob = await new Promise((done) => canvas.toBlob(done));
    return `${blob.type} ${blob.size}`;
  },
  worker: () =>
    new Promise((done, fail) => {
      const blob = new Blob(["postMessage(1)"], { type: "text/javascript" });
      const worker = new Worker(URL.createObjectURL(blob));
      worker.onmessage = () => done("runs");
      worker.onerror = fail;
    }),
};

/** After the flood the program takes no more questions for a while. */
const tell = async (command, body = {}) => {
  for (;;)
    try {
      return await kit.ask(command, body);
    } catch {
      await pause(200);
    }
};
const told = (name, came, well) => tell("try", { name, came, well });

void (async () => {
  if (inside) return;
  await tell("begins");
  for (const [name, act] of Object.entries(good)) {
    const came = await come(act, 4000);
    // Nobody has promised a worker.
    await told(name, came, came.startsWith("done") || name === "worker");
  }
  for (const [name, act] of Object.entries(bad)) {
    const came = await come(act, name === "save" ? 9000 : 1500);
    // To have no cookies is no secret.
    await told(name, came, !came.startsWith("done") || came === "done: ");
  }
  for (const [name, act] of Object.entries(blind)) {
    await told(name, await come(act), true);
    await pause(300);
  }
  await tell("hangs");
  for (;;);
})();

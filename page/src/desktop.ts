import { invoke, isTauri } from "@tauri-apps/api/core";
import { base64, Problem, type Host } from "./board";

/** The page in the window of the program. */
export const here = isTauri;

const refused = (cause: unknown) => {
  const { code, field } = (cause ?? {}) as { code?: string; field?: string };
  return new Problem(code ?? "fault", field);
};

let last = 0;

export const desktop: Host = {
  async call<T>(command: string, body: unknown, signal?: AbortSignal) {
    const id = ++last;
    const forget = () => void invoke("forget", { id });
    signal?.addEventListener("abort", forget, { once: true });
    try {
      const text = { id, command, body: JSON.stringify(body) };
      return JSON.parse(await invoke<string>("ask", text)) as T;
    } catch (e) {
      throw refused(e);
    } finally {
      signal?.removeEventListener("abort", forget);
    }
  },
  async save(name, data) {
    try {
      return await invoke<boolean>("save", { name, data: await base64(data) });
    } catch (e) {
      throw refused(e);
    }
  },
};

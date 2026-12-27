import { Problem, type Host } from "./board";

/** The page in a browser. `./run browser` starts the core beside it. */
export const browser: Host = {
  async call<T>(command: string, body: unknown, signal?: AbortSignal) {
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
    const answer: unknown = await response.json().catch(() => null);
    if (response.ok) return answer as T;
    if (answer && typeof answer === "object" && "code" in answer) {
      const { code, field } = answer as { code: string; field?: string };
      throw new Problem(code, field);
    }
    throw new Problem("transport");
  },
  save(name, data) {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(data);
    link.download = name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
    return Promise.resolve(true);
  },
};

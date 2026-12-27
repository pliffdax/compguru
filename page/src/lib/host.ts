/** A stable code from the core and what it is about. */
export class Problem extends Error {
  constructor(
    readonly code: string,
    readonly field = "",
  ) {
    super(code);
  }
}

/** The program around the editor. */
export interface Host {
  /** Asks the core. A refusal is a `Problem`. */
  call<T>(command: string, body: unknown, signal?: AbortSignal): Promise<T>;
  /** False means that the person closed the file dialog. */
  save(name: string, data: Blob): Promise<boolean>;
}

let host: Host | null = null;

/** Has to happen before the first circuit is shown. */
export function connect(to: Host) {
  host = to;
}

export function program(): Host {
  if (!host) throw new Error("connect() was not called");
  return host;
}

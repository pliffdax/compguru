import { program, type Board, type Language, type Words } from "../board";

/** The same in both languages, as a library brings it. */
export interface Named {
  en: string;
  uk: string;
}
export const both = ({ en, uk }: Named): Words => [en, uk];

export type Value = string | number | boolean;
export interface Field {
  id: string;
  name: Named;
  hint?: Named;
  is:
    | { text: { value: string; long: boolean } }
    | { number: { value: number; min: number; max: number } }
    | { choice: { value: string; options: { value: string; name: Named }[] } }
    | { switch: { value: boolean } };
}
export interface Tool {
  id: string;
  name: Named;
  about: Named;
  fields: Field[];
  /** It has a page of its own. Another page has another mark. */
  page: string | null;
}
export interface Library {
  id: string;
  name: Named;
  version: string;
  author: string;
  licence: string;
  /** The text of its README. */
  about: Named;
  /** Ready circuits. */
  blocks: { id: string; name: string }[];
  plugins: Tool[];
  /** The names of the libraries that lie in it. */
  inside: Named[];
}
export interface List {
  libraries: Library[];
  /** Files that could not be read. */
  broken: string[];
}
/** A file that was chosen and is not taken in yet. */
export interface Seen {
  library: Library;
  /** The version that is there now. */
  now: string | null;
  older: boolean;
  same: boolean;
}

export type Part =
  | { as: "text"; text: string }
  | { as: "lines"; lines: string[] }
  | { as: "table"; head: string[]; rows: string[][]; mark?: number }
  /** The core has tried it out: it does what the plugin says. */
  | { as: "circuit"; name: string; board: Board };
export type Reply =
  { show: Part[] } | { trouble: { text: string; field?: string } };

/** What a tool says to the page of its plugin. */
export type Word = { data: unknown } | { trouble: { text: string; field?: string } }; // prettier-ignore
export interface Made {
  name: string;
  board: Board;
}

const call = <T>(command: string, body: object = {}, signal?: AbortSignal) =>
  program().call<T>(command, body, signal);

export const plugins = {
  list: () => call<List>("plugins"),
  look: (data: string) => call<Seen>("plugins_look", { data }),
  add: (data: string) => call<null>("plugins_add", { data }),
  drop: (library: string) => call<null>("plugins_drop", { library }),
  ask: (
    library: string,
    name: string,
    language: Language,
    fields: Record<string, Value>,
    signal: AbortSignal,
  ) => call<Reply>("plugin", { library, name, language, fields }, signal),
  word: (
    library: string,
    name: string,
    language: Language,
    command: string,
    body: unknown,
    signal: AbortSignal,
  ) =>
    call<Word>(
      "plugin_ask",
      { library, name, language, command, body },
      signal,
    ),
  /** One text that the page of a plugin finds again the next time. */
  kept: (library: string, name: string) =>
    call<string | null>("plugin_kept", { library, name }),
  keep: (library: string, name: string, data: string) =>
    call<null>("plugin_keep", { library, name, data }),
  /** Draws the gates of a plugin and tries them out. */
  draw: (made: unknown, signal: AbortSignal) =>
    call<Made>("plugin_circuit", { made }, signal),
};

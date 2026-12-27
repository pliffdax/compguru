import { base64 } from "../lib/base64";
import { program } from "../lib/host";
import type { Run, TruthTable } from "./run";
import type { Board, Own, Part, Setting } from "./sheet";

/** A circuit as files for AFDK, their bytes in base64. */
export interface ForAfdk {
  project: string;
  /** Elements that AFDK does not have, unless they are split. */
  library: string | null;
  split: number[];
  kept: number[];
  /** Elements of other libraries that AFDK has to have as well. */
  foreign: string[];
}
/** What a file of AFDK has inside. */
export type FromAfdk =
  | { library: Own[] }
  | {
      board: Board;
      /** What of the project has not come. */
      lost: ("words" | "sets")[];
    };

const call = <T>(command: string, body: unknown, signal?: AbortSignal) =>
  program().call<T>(command, body, signal);

const bytes = (data: string) =>
  new Blob([Uint8Array.from(atob(data), (c) => c.charCodeAt(0))]);

/** The commands of the editor. */
export const api = {
  /** All that AFDK has. */
  library: () => call<(Part & { key: string })[]>("board_library", {}),
  parts: (keys: string[]) =>
    call<Record<string, Part | null>>("board_parts", { keys }),
  /** The same for elements that a drawing brings along. */
  own: (library: Own[]) =>
    call<Record<string, Setting>>("board_own", { board: { library } }),
  /** Runs on until all elements have reacted if it has to `settle`. */
  run: (board: Board, settle: boolean, signal?: AbortSignal) =>
    call<Run>("board", { board, settle }, signal),
  table: (board: Board, signal?: AbortSignal) =>
    call<TruthTable>("board_table", { board }, signal),
  signals: (board: Board) =>
    call<{ name: string; input: boolean; leg: boolean }[]>("board_signals", {
      board,
    }),
  element: (board: Board, key: string, name: string, legs: string[]) =>
    call<Own>("board_element", { board, key, name, legs }),
  forAfdk: (board: Board, whole: boolean) =>
    call<ForAfdk>("board_export", { board, whole }),
  read: async (file: Blob) =>
    call<FromAfdk>("board_import", {
      data: await base64(file),
    }),
  save: (title: string, kind: "afp" | "afl", data: string) =>
    program().save(fileName(title, kind), bytes(data)),
};

export const fileName = (title: string, kind: string) =>
  `${title.replace(/[\\/:*?"<>|]+/g, " ").trim()}.${kind}`;

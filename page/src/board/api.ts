import { base64 } from "../lib/base64";
import { program } from "../lib/host";
import type { Run, Tact, TruthTable } from "./run";
import type { Board, Own, Part, Press, Setting } from "./sheet";

/** A circuit as files for AFDK, their bytes in base64. */
export interface ForAfdk {
  project: string;
  /** Elements that AFDK does not have, unless they are split. */
  library: string | null;
  split: number[];
  kept: number[];
  /** Elements of other libraries that AFDK has to have as well. */
  foreign: string[];
  /** Automata that got D flip-flops in the place of RS. "" is the circuit itself. */
  turned: string[];
}
/** What a file of AFDK has inside. */
export type FromAfdk =
  | { library: Own[] }
  | {
      board: Board;
      /** What of the project has not come. */
      lost: "words"[];
      /** What the inputs are in each row that a person has written. */
      sets: Press[][];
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
  own: (project: number, library: Own[]) =>
    call<Record<string, Setting>>("board_own", {
      project,
      board: { library },
    }),
  /** Runs on until all elements have reacted if it has to `settle`. */
  run: (project: number, board: Board, settle: boolean, signal?: AbortSignal) =>
    call<Run>("board", { project, board, settle }, signal),
  /** One tact of a generator, from the moment of the board on. */
  tact: (project: number, board: Board, generator: number) =>
    call<Tact>("board_tact", { project, board, generator }),
  table: (project: number, board: Board, signal?: AbortSignal) =>
    call<TruthTable>("board_table", { project, board }, signal),
  signals: (project: number, board: Board) =>
    call<{ name: string; input: boolean; leg: boolean }[]>("board_signals", {
      project,
      board,
    }),
  forAfdk: (project: number, board: Board, whole: boolean) =>
    call<ForAfdk>("board_export", { project, board, whole }),
  read: async (file: Blob) =>
    call<FromAfdk>("board_import", {
      data: await base64(file),
    }),
  save: (title: string, kind: "afp" | "afl", data: string) =>
    program().save(fileName(title, kind), bytes(data)),
};

export const fileName = (title: string, kind: string) =>
  `${title.replace(/[\\/:*?"<>|]+/g, " ").trim()}.${kind}`;

import {
  boardOf,
  program,
  shelved,
  type Board,
  type Language,
  type Own,
  type Press,
  type Brought,
  type Shelf,
} from "../board";
import type { Functions, Graph, Machine, Paths } from "../graph";
import type { Face, Look } from "./look";

export interface Listed {
  id: string;
  name: string;
  /** What it is for as an element, and where it lies in the library. */
  note: string;
  folder: string[];
  /** An automaton, which has a graph and no elements. */
  machine: boolean;
  revision: number;
  /** The names of the circuits that have it inside. */
  users: string[];
  /** The IDs of those that it may not have inside. */
  around: string[];
}
export interface Overview {
  id: number;
  name: string;
  path: string | null;
  unsaved: boolean;
  main: string;
  circuits: Listed[];
  libraries: Shelf[];
  /** Elements that one of the circuits has from a library of AFDK. */
  afdk: Brought[];
  /** What was said of the project when it was given to others the last time. */
  given: Label | null;
}
/** What others see of a library. */
export interface Label {
  version: string;
  author: string;
  licence: string;
}
/** What another version of a library changes for an element in use. */
export interface Difference {
  name: string;
  /** The names of the circuits that have it inside. */
  users: string[];
  gone: boolean;
  /** The names of the legs that go, and of those that come. */
  lost: string[];
  come: string[];
}
/** What has become of a file that was chosen as a library. */
export type Taken =
  | { done: "added" | "same"; name: string }
  | {
      done: "updated";
      name: string;
      /** Whether a circuit uses it, where the step can be undone. */
      used: boolean;
    }
  | {
      /** The person is asked first. */
      done: "offer";
      /** The one that is there, and the one in the file. */
      names: [string, string];
      versions: [string | null, string | null];
      older: boolean;
      changes: Difference[];
      fresh: string[];
    };
/** A circuit by its ID, or one of a library by its key. */
export function circuitOf(
  { circuits, libraries }: Overview,
  id: string,
): { name: string } | undefined {
  if (!id.startsWith(shelved)) return circuits.find((c) => c.id === id);
  const all = (shelves: Shelf[]): Shelf["elements"] =>
    shelves.flatMap((l) => [...l.elements, ...all(l.libraries)]);
  return all(libraries).find((e) => e.key === id);
}
export interface InputSet {
  name: string;
  presses: Press[];
}
export interface Leg {
  id: string;
  name: string;
  look?: Look;
}
/** A circuit as the core gives it to the window that draws it. */
export interface View {
  revision: number;
  name: string;
  /** What is written on it as an element, if it is not the name. */
  title: string | null;
  legs: Leg[];
  /** Of an automaton, and what the core has found in it. */
  graph: Graph | null;
  machine: Machine | null;
  board: Board;
  /** The names of the sets of inputs, and which of them is in the board. */
  sets: string[];
  current: number;
  undo: boolean;
  redo: boolean;
  fresh: Own[];
}

const call = <T>(command: string, body: object = {}) =>
  program().call<T>(command, body);

/** Projects live in the core. A window asks for them and shows them. */
export const core = {
  projects: () => call<Overview[]>("projects"),
  project: (project: number) => call<Overview>("project", { project }),
  create: (name: string, circuit: string) =>
    call<number>("project_new", { name, names: [circuit] }),
  take: (data: string) => call<number>("project_take", { data }),
  /** Projects that come with the program. */
  /** The version of the program, and the newest of the releases if it is newer. */
  newer: (names: string[]) =>
    call<{ version: string; newer?: string }>("newer", { names }),
  examples: (language: Language) =>
    call<{ key: string; name: string }[]>("examples", { language }),
  example: (name: string, language: Language) =>
    call<number>("example", { name, language }),
  bytes: (project: number) => call<string>("project_bytes", { project }),
  renameProject: (project: number, name: string) =>
    call<null>("project_rename", { project, name }),
  close: (project: number, force: boolean) =>
    call<null>("project_close", { project, force }),
  circuit: (project: number, circuit: string) =>
    call<View>("circuit", { project, circuit }),
  change: (
    project: number,
    circuit: string,
    base: number,
    board: Board,
    /** Only the lines were laid anew, which is no step for undo. */
    laid: boolean,
  ) => call<View>("circuit_change", { project, circuit, base, board, laid }),
  /** `force` when the person has agreed to an update. */
  takeLibrary: (project: number, data: string, force = false) =>
    call<Taken>("library_take", { project, data, force }),
  /** A ready circuit out of a library of the program. */
  takeBlock: (project: number, library: string, name: string, force = false) =>
    call<Taken>("block_take", { project, library, name, force }),
  dropLibrary: (project: number, library: string) =>
    call<null>("library_drop", { project, library }),
  /** The file for others. */
  giveLibrary: (project: number, label: Label) =>
    call<string>("library_give", { project, label }),
  step: (project: number, circuit: string, undo: boolean) =>
    call<View>(undo ? "circuit_undo" : "circuit_redo", { project, circuit }),
  chooseSet: (project: number, circuit: string, index: number) =>
    call<View>("set_choose", { project, circuit, index }),
  addSet: (project: number, circuit: string) =>
    call<View>("set_add", { project, circuit }),
  renameSet: (project: number, circuit: string, index: number, name: string) =>
    call<View>("set_rename", { project, circuit, index, name }),
  removeSet: (project: number, circuit: string, index: number) =>
    call<View>("set_remove", { project, circuit, index }),
  putSets: (project: number, circuit: string, sets: InputSet[]) =>
    call<View>("sets_put", { project, circuit, sets }),
  add: (project: number, name: string, board?: Board) =>
    call<string>("circuit_add", { project, name, board }),
  /** An automaton: a copy of a graph, or a new one. The inputs, the rows and the
   * settings of a run are those of `board`. */
  addGraph: (project: number, name: string, graph?: Graph, board?: Board) =>
    call<string>("graph_add", { project, name, graph, board }),
  functions: (graph: Graph) => call<Functions>("graph_functions", { graph }),
  paths: (graph: Graph) => call<Paths>("graph_paths", { graph }),
  /** An automaton out of a library of AFDK, by the ID of its element, becomes a
   * circuit of the project. */
  takeGraph: (project: number, circuit: string, name: string) =>
    call<{ id: string; view: View }>("graph_take", { project, circuit, name }),
  draw: (project: number, circuit: string, base: number, graph: Graph) =>
    call<View>("graph_change", { project, circuit, base, graph }),
  rename: (project: number, circuit: string, name: string) =>
    call<null>("circuit_rename", { project, circuit, name }),
  remove: (project: number, circuit: string) =>
    call<null>("circuit_remove", { project, circuit }),
  look: (project: number, circuit: string, face: Face) =>
    call<View>("circuit_look", { project, circuit, face }),
  /** How it would look. Nothing is changed. */
  tryLook: (project: number, circuit: string, face: Face) =>
    call<Own>("look_try", { project, circuit, face }),
  element: (project: number, circuit: string) =>
    call<Own>("circuit_element", { project, circuit }),
  /** One of `afdk`, and after it all that it is made of. */
  fromAfdk: (project: number, circuit: string) =>
    call<Own[]>("afdk_element", { project, circuit }),
  copy: (project: number, board: Board) =>
    call<null>("clip_put", { project, board }),
  paste: async (project: number) => {
    const board = await call<Board | null>("clip_get", { project });
    return board && boardOf(board);
  },
};

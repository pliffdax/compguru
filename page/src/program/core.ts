import {
  boardOf,
  program,
  type Board,
  type Language,
  type Own,
  type Press,
} from "../board";

export interface Listed {
  id: string;
  name: string;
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
}
export interface InputSet {
  name: string;
  presses: Press[];
}
export interface Leg {
  id: string;
  name: string;
}
/** A circuit as the core gives it to the window that draws it. */
export interface View {
  revision: number;
  name: string;
  legs: Leg[];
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
  change: (project: number, circuit: string, base: number, board: Board) =>
    call<View>("circuit_change", { project, circuit, base, board }),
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
  rename: (project: number, circuit: string, name: string) =>
    call<null>("circuit_rename", { project, circuit, name }),
  remove: (project: number, circuit: string) =>
    call<null>("circuit_remove", { project, circuit }),
  legs: (project: number, circuit: string, names: string[]) =>
    call<View>("circuit_legs", { project, circuit, names }),
  element: (project: number, circuit: string) =>
    call<Own>("circuit_element", { project, circuit }),
  copy: (project: number, board: Board) =>
    call<null>("clip_put", { project, board }),
  paste: async (project: number) => {
    const board = await call<Board | null>("clip_get", { project });
    return board && boardOf(board);
  },
};

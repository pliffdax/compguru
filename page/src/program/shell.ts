import type { Host, Language, Panel } from "../board";

export interface Recent {
  name: string;
  path: string;
}

/** What the program can do besides what the editor asks for. */
export interface Shell extends Host {
  /** The number of the project, or null when the person closed the dialog. */
  open(path?: string): Promise<number | null>;
  /** False when the person closed the dialog. */
  store(
    project: number,
    name: string,
    as: boolean,
    /** Over a file that something else has changed. */
    force?: boolean,
  ): Promise<boolean>;
  recent(): Promise<Recent[]>;
  /** Shows a circuit in a window of its own. */
  window(
    project: number,
    circuit: string,
    /** Only this of it, up to a moment. */
    panel?: { is: Panel; time: number },
  ): Promise<void>;
  /** Calls back at every change in the core. Gives the way to stop it. */
  listen(news: () => void): () => void;
  /** What the menu of the system asks for: `new`, `open`, `save` … */
  menu(act: (command: string) => void): () => void;
  /** Tells what the window shows now. */
  show(
    project: number | null,
    title: string,
    language: Language,
  ): Promise<void>;
  /** Closes the window without a question. */
  leave(): Promise<void>;
  /** Shows the page with the files of every release. */
  downloads(): Promise<void>;
  /** Asks a question with two answers. */
  ask(question: string, yes: string, no: string): Promise<boolean>;
}

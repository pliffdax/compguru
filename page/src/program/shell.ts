import type { Host, Language, Panel } from "../board";
import type { Look, Made } from "../plugins";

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
  /** Opens the page of a plugin in a window of its own. */
  plugin(library: string, plugin: string, look: Look): Promise<void>;
  /** Where the frame of that window finds the page. */
  frame(library: string, plugin: string): string;
  /** From there: gives what the plugin has made to the window that it was opened from,
   * and the name of the project that has it now. Null if that window is closed. */
  give(made: Made): Promise<string | null>;
  /** Here: takes it, and gives the name of the project. Gives the way to stop it. */
  taking(take: (made: Made) => Promise<string>): () => void;
  /** Tells the windows of plugins about another look, and there calls back at it. */
  look(look: Look): void;
  looking(act: (look: Look) => void): () => void;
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

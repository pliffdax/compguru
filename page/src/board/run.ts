import { useEffect, useRef, useState } from "react";
import { join, wordOf } from "./bus";
import { nets } from "./doc";
import { id, type Board, type Point, type Press } from "./sheet";

export interface Signal {
  name: string;
  /** Nothing drives it, so a person does. */
  input: boolean;
  value: string;
  /** The value at the start, and then every change. */
  changes: [time: number, value: string][];
  /** Several signals as one number, of so many digits. */
  digits?: number;
}
export interface Trouble {
  code: string;
  element?: number;
  name: string;
  time?: number;
}
/** What the core says about a circuit at work up to a moment. */
export interface Run {
  time: number;
  signals: Signal[];
  legs: string[];
  quiet: boolean;
  problems: Trouble[];
  memories: Memory[];
  /** Which elements are automata, and their states from 0. */
  states: [element: number, state: number][];
  /** What each of them has done, clock by clock. */
  walks: Walk[];
}
export interface Walk {
  element: number;
  /** How many clocks there were before these. */
  before: number;
  tacts: Went[];
}
/** A clock that an automaton has answered. */
export type Went = [time: number, from: number, to: number];
/** A memory on the sheet at the moment that is shown. */
export interface Memory {
  element: number;
  words: number[];
  /** The address of the word at its outputs. */
  reads?: number;
  /** The signals at its legs on the right from the top. */
  names: string[];
}
/** Where one more tact has ended. */
export interface Tact {
  time: number;
  /** The circuit had no time to come to rest. */
  short: boolean;
}
/** What a signal was right before a moment, or at the start. */
export const before = ({ changes }: Signal, at: number) =>
  (changes.findLast(([t]) => t < at) ?? changes[0])?.[1] ?? "";
/** The table says it in its own place, where the rows would be. */
export const tooLarge = "too_many_inputs";
export interface TruthTable {
  inputs: string[];
  outputs: string[];
  rows: string[];
  problems: Trouble[];
}

/** The signals that the person has chosen, in their order. */
export function pick(all: Signal[], wanted: string[]): Signal[] {
  if (!wanted.length) return all;
  const byName = new Map(all.map((s) => [s.name, s]));
  return wanted.flatMap((n) => {
    const one = byName.get(n);
    if (one) return one;
    const parts = wordOf(n)?.map((p) => byName.get(p));
    return parts?.every((p) => p !== undefined) ? join(n, parts) : [];
  });
}

export const most = 1e6;
/** The core counts in parts smaller than anybody can see. */
export const neat = (time: number) => Math.round(time * 100) / 100;

/** Whether an answer about the first drawing says something of the second. */
const akin = (a: Board, b: Board) =>
  a.elements === b.elements && a.wires === b.wires && a.names === b.names;

/**
 * The answer to the latest question. One question is on its way at a time, so
 * a fast series of them asks only the first and the last. A question about a
 * drawing that is not there any more is given up.
 */
export function useLatest<A>(
  question: Board | null,
  ask: (question: Board, signal: AbortSignal) => Promise<A>,
): { of: Board; is: A } | null {
  const [answer, setAnswer] = useState<{ of: Board; is: A } | null>(null);
  const wanted = useRef<Board | null>(null);
  const busy = useRef<{ of: Board; stop: AbortController } | null>(null);
  useEffect(() => {
    wanted.current = question;
    if (busy.current) {
      if (!question || !akin(busy.current.of, question))
        busy.current.stop.abort();
      return;
    }
    if (question === null) return;
    const go = async () => {
      for (let q = wanted.current; q !== null;) {
        const stop = new AbortController();
        busy.current = { of: q, stop };
        const is = await ask(q, stop.signal).catch(() => null);
        if (is !== null) setAnswer({ of: q, is });
        q = wanted.current === q ? null : wanted.current;
      }
      busy.current = null;
    };
    void go();
    // The drawing says all that `ask` depends on.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [question]);
  return answer;
}

/** The value at any place of a drawing, taken from the legs around it. */
export function levels(board: Board, legs: Point[][], run: Run | null) {
  const { of } = nets(board, legs);
  const known = new Map<string, string>();
  if (run) {
    legs.forEach((all, i) => {
      const values = run.legs[i] ?? "";
      if (values.length !== all.length) return;
      all.forEach((p, k) => {
        if (values[k] !== " ") known.set(of(p), values[k]);
      });
    });
    for (const s of run.signals) {
      const at = board.names.find((n) => n.name === s.name);
      if (at) known.set(of(at.at), s.value);
    }
  }
  const cache = new Map<string, string | undefined>();
  return (p: Point) => {
    const key = id(p);
    if (!cache.has(key)) cache.set(key, known.get(of(p)));
    return cache.get(key);
  };
}

// Presses ---------------------------------------------------------------------

/** In their order, without those that change nothing. */
export function tidyPresses(all: Press[]): Press[] {
  const at = new Map<string, Press>();
  for (const p of all) at.set(`${p.at} ${p.signal}`, p);
  const now = new Map<string, boolean>();
  return [...at.values()]
    .sort((a, b) => a.at - b.at)
    .filter((p) => {
      // A line that nobody has touched yet is 1.
      if ((now.get(p.signal) ?? true) === p.value) return false;
      now.set(p.signal, p.value);
      return true;
    });
}

export function valueAt(presses: Press[], signal: string, time: number) {
  const before = presses.filter((p) => p.signal === signal && p.at <= time);
  return before.at(-1)?.value ?? true;
}

/** The input gets the other value from a moment on, up to its next change. */
export const press = (presses: Press[], signal: string, at: number) =>
  tidyPresses([
    ...presses,
    { at, signal, value: !valueAt(presses, signal, at) },
  ]);

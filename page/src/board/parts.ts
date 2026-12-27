import { useEffect, useMemo, useState } from "react";
import { api } from "./api";
import { clock, replace } from "./doc";
import type { Board, Own, Part, Parts, Setting, Wave } from "./sheet";

const loaded = new Map<string, Part>();
let standard: Promise<Set<string>> | undefined;

/** An element that the drawing may not have yet. */
export async function partOf(key: string): Promise<Part | undefined> {
  if (!loaded.has(key)) {
    const part = (await api.parts([key]))[key];
    if (part) loaded.set(key, part);
  }
  return loaded.get(key);
}

/** The clock of another size keeps what a person has set. */
function clocked(waves: Wave[], outputs: number): Wave[] {
  const set = String(waves) !== String(clock(waves.length));
  return clock(outputs).map((w, i) => (set ? (waves.at(i) ?? w) : w));
}

/** The same element of another size. Its shape is asked for first. */
export async function resized(
  board: Board,
  parts: Parts,
  i: number,
  key: string,
): Promise<Board> {
  const now = board.elements[i];
  const old = parts.get(now.part);
  const part = await partOf(key);
  if (!old || !part) return board;
  const [a, b] = [old.shape.left.length, part.shape.left.length];
  const last = b + part.shape.right.length;
  // The legs of the left side come first, so the others get new numbers.
  const inverted = now.inverted
    ?.map((n) => (n <= a ? (n <= b ? n : 0) : n + b - a))
    .filter((n) => n > 0 && n <= last);
  const waves = now.waves && clocked(now.waves, part.setting.waves ?? 0);
  const changed = { ...(inverted && { inverted }), ...(waves && { waves }) };
  const next = { ...now, part: key, ...changed };
  return replace(board, new Map(parts).set(key, part), i, next);
}

/** The elements that AFDK itself has, once they are known. */
export function useAfdk(): ReadonlySet<string> | null {
  const [found, setFound] = useState<ReadonlySet<string> | null>(null);
  useEffect(() => {
    let current = true;
    standard ??= api.library().then((all) => {
      for (const { key, shape, setting } of all)
        loaded.set(key, { shape, setting });
      return new Set(all.map((p) => p.key));
    });
    standard.then(
      (all) => current && setFound(all),
      () => (standard = undefined),
    );
    return () => {
      current = false;
    };
  }, []);
  return found;
}

/** Shapes come from the core, each once. Until then an element is a frame. */
export function useParts(project: number, board: Board, more: string[]): Parts {
  const [turn, setTurn] = useState(0);
  const [own, setOwn] = useState<{
    of: Own[];
    settings: Record<string, Setting>;
  } | null>(null);
  const { library } = board;
  const mine = useMemo(() => new Set(library.map((o) => o.key)), [library]);
  const wanted = [...new Set([...board.elements.map((e) => e.part), ...more])]
    .filter((k) => !mine.has(k))
    .sort()
    .join(" ");
  useEffect(() => {
    const missing = wanted.split(" ").filter((k) => k && !loaded.has(k));
    if (!missing.length) return;
    let current = true;
    void api.parts(missing).then((found) => {
      for (const [key, part] of Object.entries(found))
        if (part) loaded.set(key, part);
      if (current) setTurn((n) => n + 1);
    });
    return () => {
      current = false;
    };
  }, [wanted]);
  useEffect(() => {
    if (!library.length) return;
    let current = true;
    void api.own(project, library).then((settings) => {
      if (current) setOwn({ of: library, settings });
    });
    return () => {
      current = false;
    };
  }, [project, library]);
  return useMemo(() => {
    void turn;
    const parts = new Map<string, Part>();
    for (const key of wanted.split(" ")) {
      const part = loaded.get(key);
      if (part) parts.set(key, part);
    }
    for (const o of library)
      parts.set(o.key, {
        shape: o.shape,
        setting: own?.settings[o.key] ?? {},
      });
    return parts;
  }, [wanted, library, own, turn]);
}

import { useCallback, useEffect, useRef, useState } from "react";
import { boardOf, Problem, type Board } from "../board";
import { core, type Overview, type View } from "./core";

/** Without what the core fills in by itself. */
const whole = (view: View): View => ({ ...view, board: boardOf(view.board) });

/**
 * A circuit that this window draws. A change is seen at once and goes to the
 * core one after another; each names the revision that it was made on.
 */
export function useCircuit(
  overview: Overview,
  circuit: string,
  onFail: (cause: unknown) => void,
) {
  const project = overview.id;
  const [view, setView] = useState<View | null>(null);
  const [drawn, setDrawn] = useState<Board | null>(null);
  const latest = useRef<View | null>(null);
  const waiting = useRef<Board | null>(null);
  /** Steps back and forward that wait for the changes before them. */
  const steps = useRef<boolean[]>([]);
  const busy = useRef(false);

  const take = useCallback((next: View) => {
    latest.current = whole(next);
    setView(latest.current);
    if (!waiting.current) setDrawn(null);
  }, []);
  const send = useCallback(async () => {
    if (busy.current) return;
    busy.current = true;
    while (latest.current) {
      const board = waiting.current;
      const undo = board ? undefined : steps.current.shift();
      if (!board && undo === undefined) break;
      try {
        if (!board) {
          take(await core.step(project, circuit, undo === true));
          continue;
        }
        const next = await core.change(
          project,
          circuit,
          latest.current.revision,
          board,
        );
        if (waiting.current === board) waiting.current = null;
        take(next);
      } catch (e) {
        // Another window was first, or the change is not allowed: what the
        // core has is what counts.
        waiting.current = null;
        steps.current = [];
        await core.circuit(project, circuit).then(take, onFail);
        onFail(e);
      }
    }
    busy.current = false;
  }, [project, circuit, take, onFail]);
  const change = useCallback(
    (next: Board) => {
      waiting.current = next;
      setDrawn(next);
      void send();
    },
    [send],
  );
  const step = useCallback(
    (undo: boolean) => {
      steps.current.push(undo);
      void send();
    },
    [send],
  );

  // Another window or another circuit may have changed something of it.
  const own = overview.circuits.find((c) => c.id === circuit);
  const news = overview.circuits.map((c) => `${c.id} ${c.revision} ${c.name}`);
  const others = news.filter((n) => !n.startsWith(circuit)).join();
  const revision = own?.revision;
  const seen = useRef("");
  useEffect(() => {
    const known = latest.current?.revision;
    const same = seen.current === others && known !== undefined;
    if (same && (busy.current || (revision ?? 0) <= known)) return;
    seen.current = others;
    let current = true;
    core.circuit(project, circuit).then(
      (next) => {
        if (current && !waiting.current) take(next);
      },
      (e: unknown) => {
        // It may have been deleted, and then its tab goes.
        if (!(e instanceof Problem && e.code === "circuit_missing")) onFail(e);
      },
    );
    return () => {
      current = false;
    };
  }, [project, circuit, revision, others, take, onFail]);
  return { view, board: drawn ?? view?.board ?? null, change, step };
}

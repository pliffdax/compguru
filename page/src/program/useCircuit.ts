import { useCallback, useEffect, useRef, useState } from "react";
import { boardOf, Problem, shelved, type Board } from "../board";
import type { Graph } from "../graph";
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
  /** One of a library. What its inputs do stays in this window. */
  const closed = circuit.startsWith(shelved);
  const [view, setView] = useState<View | null>(null);
  const [drawn, setDrawn] = useState<Board | null>(null);
  const [sketch, setSketch] = useState<Graph | null>(null);
  const latest = useRef<View | null>(null);
  const waiting = useRef<Board | null>(null);
  /** The graph of an automaton that waits in the same way. */
  const drawing = useRef<Graph | null>(null);
  /** The person has done nothing in it: only the lines were laid anew. */
  const laid = useRef(false);
  /** What waits for the changes before it: steps back, other inputs. */
  const steps = useRef<(() => Promise<View>)[]>([]);
  const busy = useRef(false);

  const take = useCallback((next: View) => {
    latest.current = whole(next);
    setView(latest.current);
    if (!waiting.current) setDrawn(null);
    if (!drawing.current) setSketch(null);
  }, []);
  const send = useCallback(async () => {
    if (busy.current) return;
    busy.current = true;
    while (latest.current) {
      const graph = drawing.current;
      const board = waiting.current;
      const act = graph || board ? undefined : steps.current.shift();
      if (!graph && !board && !act) break;
      try {
        if (graph) {
          const { revision } = latest.current;
          const next = await core.draw(project, circuit, revision, graph);
          if (drawing.current === graph) drawing.current = null;
          take(next);
          continue;
        }
        if (!board) {
          if (act) take(await act());
          continue;
        }
        const next = await core.change(
          project,
          circuit,
          latest.current.revision,
          board,
          laid.current,
        );
        if (waiting.current === board) waiting.current = null;
        take(next);
      } catch (e) {
        // Another window was first, or the change is not allowed: what the
        // core has is what counts.
        waiting.current = null;
        drawing.current = null;
        steps.current = [];
        await core.circuit(project, circuit).then(take, onFail);
        onFail(e);
      }
    }
    busy.current = false;
  }, [project, circuit, take, onFail]);
  const put = useCallback(
    (next: Board, anew: boolean) => {
      setDrawn(next);
      if (closed) return;
      laid.current = anew && (laid.current || !waiting.current);
      waiting.current = next;
      void send();
    },
    [send, closed],
  );
  const change = useCallback((next: Board) => put(next, false), [put]);
  const lay = useCallback((next: Board) => put(next, true), [put]);
  const draw = useCallback(
    (next: Graph) => {
      if (closed) return;
      setSketch(next);
      drawing.current = next;
      void send();
    },
    [send, closed],
  );
  /** Something else that the core does to the circuit, in its turn. */
  const act = useCallback(
    (does: () => Promise<View>) => {
      steps.current.push(does);
      void send();
    },
    [send],
  );
  const step = useCallback(
    (undo: boolean) => act(() => core.step(project, circuit, undo)),
    [act, project, circuit],
  );

  // Another window or another circuit may have changed something of it.
  const own = overview.circuits.find((c) => c.id === circuit);
  const news = overview.circuits.map((c) => `${c.id} ${c.revision} ${c.name}`);
  const others = closed
    ? JSON.stringify(overview.libraries)
    : news.filter((n) => !n.startsWith(circuit)).join();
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
        if (current && !waiting.current && !drawing.current) take(next);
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
  return {
    view,
    board: drawn ?? view?.board ?? null,
    graph: sketch ?? view?.graph ?? null,
    change,
    draw,
    lay,
    step,
    act,
  };
}

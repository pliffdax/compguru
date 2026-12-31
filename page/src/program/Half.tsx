import { useCallback, useState } from "react";
import { api, boardOf, BoardPage, Icon, Item, lowered, useSpeech, shelved, type Board, type Own, type Panel, type Press, type Shelf, type Views, type Words } from "../board"; // prettier-ignore
import type { Graph } from "../graph";
import { written } from "../lib/folders";
import { circuitOf, core, type InputSet, type Overview } from "./core";
import { NameDialog } from "./Dialog";
import type { Face, Row } from "./look";
import { LookDialog } from "./LookDialog";
import { useCircuit } from "./useCircuit";
import { texts } from "./words";

export interface Tabs {
  tabs: string[];
  open: string | null;
}

/** The values of a drawing and the rows that came with it. */
const allOf = (board: Board, sets: Press[][]): InputSet[] =>
  [board.presses, ...sets].map((presses) => ({ name: "", presses }));

/** What a half asks the window to do. */
export interface Ways {
  /** `from` is the circuit that the person looks into it from. */
  open: (circuit: string, half?: number, from?: string) => void;
  close: (circuit: string) => void;
  beside: (circuit: string) => void;
  window: (circuit: string) => void;
  /** Shows only the diagram or the table in a window. */
  apart: (circuit: string, panel: Panel, time: number) => void;
  add: (board?: Board, name?: string, said?: Words, sets?: InputSet[]) => void;
  /** An automaton: a copy with its name, or a new one. */
  machine: (graph?: Graph, name?: string, like?: Board) => void;
  /** A circuit that the core is making opens when it is there. */
  come: (circuit: Promise<string>, said: Words) => void;
  remove: (circuit: string) => void;
  dropLibrary: (library: Shelf) => void;
  /** The elements of AFDK have come to their circuit. */
  brought: () => void;
  /** A circuit is in the hand, as the person asked. */
  taken: () => void;
  fail: (cause: unknown) => void;
}

/** Tabs and the circuit of one of them. A window has one or two of these. */
export function Half({
  overview,
  tabs: { tabs, open },
  from,
  active,
  said,
  asked,
  brought,
  plus,
  side,
  views,
  onViews,
  onFocus,
  onShut,
  ways,
}: {
  overview: Overview;
  tabs: Tabs;
  from?: Record<string, string>;
  active: boolean;
  said?: Words | string;
  asked?: { id: string; byKeys: boolean };
  /** Elements of AFDK for the circuit that is worked with. */
  brought?: Own[];
  /** The list of circuits, which has the same button, is hidden. */
  plus: boolean;
  /** The place of the elements beside all halves. */
  side: HTMLElement | null;
  views: Views;
  onViews: (views: Views) => void;
  onFocus: () => void;
  /** The other half gets the whole window. */
  onShut?: () => void;
  ways: Ways;
}) {
  const { t } = useSpeech();
  const [bar, setBar] = useState<HTMLElement | null>(null);
  const named = tabs.flatMap((id) => {
    const circuit = circuitOf(overview, id);
    return circuit ? [{ id, name: circuit.name }] : [];
  });
  return (
    <section
      className="half"
      data-active={active || undefined}
      onPointerDownCapture={onFocus}
      onFocusCapture={onFocus}
    >
      <nav className="tabs" aria-label={t(texts.circuits)}>
        {named.map((c) => (
          <span key={c.id} data-open={c.id === open || undefined}>
            <button
              type="button"
              aria-current={c.id === open ? "page" : undefined}
              onClick={() => ways.open(c.id, undefined, from?.[c.id])}
              onAuxClick={(e) => e.button === 1 && ways.close(c.id)}
            >
              {c.name}
            </button>
            <button
              type="button"
              className="close"
              aria-label={`${c.name}: ${t(texts.closeTab).toLowerCase()}`}
              title={t(texts.closeTab)}
              onClick={() => ways.close(c.id)}
            >
              ×
            </button>
          </span>
        ))}
        {plus && (
          <button
            type="button"
            className="add"
            aria-label={t(texts.add)}
            title={t(texts.add)}
            onClick={() => ways.add()}
          >
            +
          </button>
        )}
        <div ref={setBar} className="bar" />
        {onShut && (
          <button
            type="button"
            className="icon"
            aria-label={t(texts.closeHalf)}
            title={t(texts.closeHalf)}
            onClick={onShut}
          >
            <Icon is="close" />
          </button>
        )}
      </nav>
      {open && named.some((c) => c.id === open) ? (
        <Shown
          key={open}
          {...{
            overview,
            from,
            active,
            said,
            asked,
            brought,
            side,
            bar,
            views,
            onViews,
            ways,
          }}
          circuit={open}
        />
      ) : (
        <p className="nothing hint">{t(texts.pick)}</p>
      )}
    </section>
  );
}

export function Shown({
  overview,
  circuit,
  from,
  active,
  said,
  asked,
  brought,
  panel,
  side,
  bar,
  views,
  onViews,
  ways,
}: {
  overview: Overview;
  circuit: string;
  from?: Record<string, string>;
  active: boolean;
  said?: Words | string;
  asked?: { id: string; byKeys: boolean };
  brought?: Own[];
  /** The only thing of the circuit that is shown. */
  panel?: { is: Panel; time: number };
  side: HTMLElement | null;
  bar: HTMLElement | null;
  views: Views;
  onViews: (views: Views) => void;
  ways: Ways;
}) {
  const { t } = useSpeech();
  const project = overview.id;
  const { view, board, graph, change, draw, lay, step, act } = useCircuit(overview, circuit, ways.fail); // prettier-ignore
  const [asking, setAsking] = useState<"name" | "set" | Row[] | null>(null);
  const element = useCallback(
    (id: string) => core.element(project, id),
    [project],
  );
  const fromAfdk = useCallback(
    (key: string) => core.fromAfdk(project, key),
    [project],
  );
  const tryLook = useCallback(
    (face: Face) =>
      core.tryLook(project, circuit, face).then((own) => own.shape),
    [project, circuit],
  );
  const name = circuitOf(overview, circuit)?.name;
  const closed = circuit.startsWith(shelved);
  if (!view || !board || name === undefined) return null;
  const own = overview.circuits.find((c) => c.id === circuit);
  /** From the circuit that the person began with to this one. */
  const path = [{ name } as { name: string; onGo?: () => void }];
  const seen = new Set([circuit]);
  for (let id = from?.[circuit]; id && !seen.has(id); id = from?.[id]) {
    const outer = id;
    const called = circuitOf(overview, outer)?.name;
    if (called === undefined) break;
    seen.add(outer);
    path.unshift({
      name: called,
      onGo: () => ways.open(outer, undefined, from?.[outer]),
    });
  }
  /**
   * It waits for the changes before it. By then the element may be a circuit
   * already, if the person has asked twice.
   */
  const takeGraph = (element: number) => {
    const key = board.elements.at(element)?.part;
    const made = new Promise<string>((done) => {
      act(async () => {
        const now = await core.circuit(project, circuit);
        const { part, id: chosen } =
          boardOf(now.board).elements.at(element) ?? {};
        if (part !== key || !chosen) return now;
        const { id, view } = await core.takeGraph(project, circuit, chosen);
        done(id);
        return view;
      });
    });
    ways.come(made, texts.graphTaken);
  };
  /** Those that are legs already come first and in their order. */
  const askLegs = () => {
    api.signals(project, board).then((all) => {
      const place = (name: string) =>
        view.legs.findIndex((l) => l.name === name);
      const rows = all.map((s): Row => {
        const look = view.legs.at(place(s.name))?.look ?? {};
        return view.legs.length
          ? place(s.name) < 0
            ? { ...s, leg: false, look: {} }
            : { ...s, leg: true, look }
          : { ...s, look: {} };
      });
      const last = (r: Row) => (r.leg ? place(r.name) : 1e3);
      setAsking(
        view.legs.length ? rows.sort((a, b) => last(a) - last(b)) : rows,
      );
    }, ways.fail);
  };
  return (
    <>
      <BoardPage
        project={project}
        circuit={circuit}
        drawing={board}
        closed={closed}
        fresh={view.fresh}
        libraries={overview.libraries}
        afdk={overview.afdk}
        onAfdk={fromAfdk}
        brought={active ? brought : undefined}
        onBrought={ways.brought}
        onDropLibrary={ways.dropLibrary}
        name={lowered(name)}
        active={active}
        first={active ? said : undefined}
        put={active ? asked : undefined}
        onPut={ways.taken}
        side={active ? side : null}
        bar={bar}
        views={views}
        undo={view.undo}
        redo={view.redo}
        onViews={onViews}
        onChange={change}
        onLay={lay}
        onStep={step}
        onCircuit={element}
        onInside={(id) => ways.open(id, undefined, circuit)}
        path={path}
        onGraph={takeGraph}
        onAdd={(board, first, sets) =>
          ways.add(board, undefined, first, sets && allOf(board, sets))
        }
        sets={{
          names: view.sets,
          current: view.current,
          choose: (i) => act(() => core.chooseSet(project, circuit, i)),
          add: () => act(() => core.addSet(project, circuit)),
          rename: () => setAsking("set"),
          remove: () =>
            act(() => core.removeSet(project, circuit, view.current)),
          put: (board, sets) =>
            act(() => core.putSets(project, circuit, allOf(board, sets))),
        }}
        onCopy={(piece) => void core.copy(project, piece).catch(ways.fail)}
        onPaste={() => core.paste(project)}
        onApart={
          panel ? undefined : (is, time) => ways.apart(circuit, is, time)
        }
        only={panel?.is}
        start={panel?.time}
        machine={
          graph && view.machine
            ? {
                graph,
                is: view.machine,
                onChange: draw,
                onFunctions: core.functions,
                onPaths: core.paths,
              }
            : undefined
        }
      >
        <ul hidden={closed}>
          <Item onClick={() => setAsking("name")}>{t(texts.rename)}</Item>
          <Item hint={t(texts.legsFor)} onClick={askLegs}>
            {t(texts.legs)}
          </Item>
          <Item
            onClick={() => {
              const copy = `${name} (${t(texts.copyOf)})`;
              if (graph) ways.machine(graph, copy, board);
              else ways.add(board, copy);
            }}
          >
            {t(texts.duplicate)}
          </Item>
        </ul>
        <ul>
          <Item onClick={() => ways.beside(circuit)}>{t(texts.beside)}</Item>
          <Item onClick={() => ways.window(circuit)}>{t(texts.window)}</Item>
        </ul>
        <ul hidden={closed}>
          <Item onClick={() => ways.remove(circuit)}>{t(texts.remove)}</Item>
        </ul>
      </BoardPage>
      {asking === "name" && (
        <NameDialog
          name={name}
          onName={(next) => core.rename(project, circuit, next).catch(ways.fail)} // prettier-ignore
          onClose={() => setAsking(null)}
        />
      )}
      {asking === "set" && (
        <NameDialog
          name={view.sets[view.current]}
          onName={(next) =>
            act(() => core.renameSet(project, circuit, view.current, next))
          }
          onClose={() => setAsking(null)}
        />
      )}
      {Array.isArray(asking) && (
        <LookDialog
          name={name}
          title={view.title ?? ""}
          note={own?.note ?? ""}
          folder={own?.folder ?? []}
          folders={[
            ...new Set(overview.circuits.map((c) => written(c.folder))),
          ].filter(Boolean)}
          rows={asking}
          onTry={tryLook}
          onLook={(face) =>
            core.look(project, circuit, face).then(
              () => true,
              (e: unknown) => {
                ways.fail(e);
                return false;
              },
            )
          }
          onClose={() => setAsking(null)}
        />
      )}
    </>
  );
}

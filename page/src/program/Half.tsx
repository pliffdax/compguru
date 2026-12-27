import { useCallback, useState } from "react";
import { api, BoardPage, Icon, Item, lowered, useSpeech, type Board, type Panel, type Press, type Views, type Words } from "../board"; // prettier-ignore
import { core, type InputSet, type Overview } from "./core";
import { LegsDialog, NameDialog, type Signal } from "./Dialog";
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
  open: (circuit: string, half?: number) => void;
  close: (circuit: string) => void;
  beside: (circuit: string) => void;
  window: (circuit: string) => void;
  /** Shows only the diagram or the table in a window. */
  apart: (circuit: string, panel: Panel, time: number) => void;
  add: (board?: Board, name?: string, said?: Words, sets?: InputSet[]) => void;
  remove: (circuit: string) => void;
  fail: (cause: unknown) => void;
}

/** Tabs and the circuit of one of them. A window has one or two of these. */
export function Half({
  overview,
  tabs: { tabs, open },
  active,
  said,
  asked,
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
  active: boolean;
  said?: Words | string;
  asked?: { id: string; byKeys: boolean };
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
  const named = tabs.flatMap(
    (id) => overview.circuits.find((c) => c.id === id) ?? [],
  );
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
              onClick={() => ways.open(c.id)}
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
            active,
            said,
            asked,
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
  active,
  said,
  asked,
  panel,
  side,
  bar,
  views,
  onViews,
  ways,
}: {
  overview: Overview;
  circuit: string;
  active: boolean;
  said?: Words | string;
  asked?: { id: string; byKeys: boolean };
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
  const { view, board, change, step, act } = useCircuit(overview, circuit, ways.fail); // prettier-ignore
  const [asking, setAsking] = useState<"name" | "set" | Signal[] | null>(null);
  const element = useCallback(
    (id: string) => core.element(project, id),
    [project],
  );
  const name = overview.circuits.find((c) => c.id === circuit)?.name;
  if (!view || !board || name === undefined) return null;
  /** Those that are legs already come first and in their order. */
  const askLegs = () => {
    api.signals(project, board).then((all) => {
      const place = (s: Signal) => view.legs.findIndex((l) => l.name === s.name); // prettier-ignore
      const now = view.legs.length
        ? all
            .map((s) => ({ ...s, leg: place(s) >= 0 }))
            .sort((a, b) => (a.leg ? place(a) : 1e3) - (b.leg ? place(b) : 1e3))
        : [...all].sort((a, b) => Number(b.input) - Number(a.input));
      setAsking(now);
    }, ways.fail);
  };
  return (
    <>
      <BoardPage
        project={project}
        circuit={circuit}
        drawing={board}
        fresh={view.fresh}
        name={lowered(name)}
        active={active}
        first={active ? said : undefined}
        put={active ? asked : undefined}
        side={active ? side : null}
        bar={bar}
        views={views}
        undo={view.undo}
        redo={view.redo}
        onViews={onViews}
        onChange={change}
        onStep={step}
        onCircuit={element}
        onInside={(id) => ways.open(id)}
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
      >
        <ul>
          <Item onClick={() => setAsking("name")}>{t(texts.rename)}</Item>
          <Item hint={t(texts.legsFor)} onClick={askLegs}>
            {t(texts.legs)}
          </Item>
          <Item onClick={() => ways.add(board, `${name} (${t(texts.copyOf)})`)}>
            {t(texts.duplicate)}
          </Item>
        </ul>
        <ul>
          <Item onClick={() => ways.beside(circuit)}>{t(texts.beside)}</Item>
          <Item onClick={() => ways.window(circuit)}>{t(texts.window)}</Item>
        </ul>
        <ul>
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
        <LegsDialog
          signals={asking}
          onLegs={(names) => core.legs(project, circuit, names).catch(ways.fail)} // prettier-ignore
          onClose={() => setAsking(null)}
        />
      )}
    </>
  );
}

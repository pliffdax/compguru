import {
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
} from "react";
import { Problem } from "../lib/host";
import { Icon } from "../lib/Icon";
import { useNow } from "../lib/now";
import { useSpeech } from "../lib/language";
import { explain, ui, type Words } from "../lib/words";
import { AfdkDialog, forAfdk } from "./Afdk";
import { api } from "./api";
import {
  add,
  adopt,
  again,
  below,
  fresh,
  move,
  put,
  remove,
  renamed,
  roomFor,
  take,
} from "./doc";
import { cardRoom, hasCard, Inspector } from "./Inspector";
import { Library } from "./Library";
import { ModelDialog } from "./ModelDialog";
import { titleOf } from "./families";
import { cell } from "./Figure";
import { partOf, useAfdk, useParts } from "./parts";
import { usePicture } from "./picture";
import { next, Placing } from "./Placing";
import {
  most,
  neat,
  pick,
  press,
  runOf,
  tableOf,
  tidyPresses,
  tooLarge,
  useLatest,
  valueAt,
} from "./run";
import { barRoom, Desk, type Tool } from "./Desk";
import {
  arrows,
  boardOf,
  choice,
  count,
  nothing,
  type Board,
  type Choice,
  type Circuit,
  type Own,
  type Point,
} from "./sheet";
import { SignalsDialog } from "./SignalsDialog";
import { Timing } from "./Timing";
import { Truth } from "./Truth";
import { texts, troubleOf } from "./words";

/** What was copied. It goes from one drawing to another. */
let clipboard: Board | null = null;

/** What the drawing needs to know of a key. */
type Pressed = Pick<
  globalThis.KeyboardEvent,
  "target" | "key" | "ctrlKey" | "metaKey" | "shiftKey" | "preventDefault"
>;

/** Time between two steps while the circuit runs. */
const tick = 90;

/** What stands around the sheet. */
export interface Views {
  diagram: boolean;
  table: boolean;
  /** Pulses that come only from the delays are drawn as well. */
  pulses: boolean;
}

export function BoardPage({
  board,
  others,
  name: title,
  active,
  first,
  views,
  onViews: setViews,
  onChange: store,
  onAdd,
  onDelete,
}: {
  board: Board;
  /** The circuits that can become an element of this one. */
  others: Circuit[];
  name: string;
  /** Keys that are pressed nowhere in particular are for this circuit. */
  active: boolean;
  /** What is said when it opens. */
  first?: Words;
  views: Views;
  onViews: (views: Views) => void;
  onChange: (next: Board) => void;
  /** With what the person has to know of it. */
  onAdd: (board: Board, first?: Words) => void;
  onDelete: () => void;
}) {
  const { t } = useSpeech();
  const menu = useId();
  const [past, setPast] = useState<Board[]>([]);
  const [future, setFuture] = useState<Board[]>([]);
  const [chosen, choose] = useState<Choice>(nothing);
  const [tool, setTool] = useState<Tool | null>(null);
  /** The person goes over the sheet with the keyboard and not with a mouse. */
  const [keyed, setKeyed] = useState(false);
  const [settle, setSettle] = useState(true);
  /** The moment while the circuit runs. The task gets it at the end. */
  const [running, setRunning] = useState<number | null>(null);
  /** The latest moment that was shown. */
  const [far, setFar] = useState(0);
  const [asking, setAsking] = useState<
    "table" | "diagram" | "afdk" | "model" | null
  >(null);
  const [said, setSaid] = useState<Words | string | null>(first ?? null);
  const svg = useRef<SVGSVGElement>(null);
  const waves = useRef<SVGSVGElement>(null);
  const standard = useAfdk();
  const parts = useParts(board, tool?.as === "part" ? [tool.key] : []);

  // Signals ----------------------------------------------------------------
  const time = running ?? board.time;
  const end = Math.max(far, time, ...board.presses.map((p) => p.at));
  const now = useMemo(() => ({ ...board, time }), [board, time]);
  const whole = useMemo(
    () => (end > time ? { ...board, time: end } : null),
    [board, end, time],
  );
  const shown = useLatest(now, runOf);
  const known = useLatest(whole, runOf);
  const run = shown?.is ?? null;
  const later = whole && known ? known.is : run;
  const all = useMemo(
    () => pick(later?.signals ?? [], board.diagram),
    [later, board.diagram],
  );
  const signals = useMemo(
    () =>
      views.pulses
        ? all
        : all.map((s) => ({ ...s, changes: s.settled ?? s.changes })),
    [all, views.pulses],
  );
  const asked = useMemo(
    () => (views.table ? { ...board, presses: [], time: 0 } : null),
    // Neither the time nor what was pressed changes the table.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [views.table, board.elements, board.wires, board.names, board.library, board.table], // prettier-ignore
  );
  const table = useLatest(asked, tableOf);
  const rows = table?.is ?? null;

  // Changes ----------------------------------------------------------------
  const toSheet = () => svg.current?.focus({ preventScroll: true });
  /** To the bar of what is chosen. */
  const toBar = () => {
    const first = svg.current
      ?.closest(".desk")
      ?.querySelector<HTMLElement>(
        '.placing :is(input, button):not([tabindex="-1"])',
      );
    first?.focus();
    if (first instanceof HTMLInputElement) first.select();
  };
  /** Back to what it speaks of, or to the sheet if that is not there yet. */
  const fromBar = () =>
    (
      svg.current?.querySelector<SVGElement>(
        ".part[data-chosen], .signal[data-chosen] .tag",
      ) ?? svg.current
    )?.focus({ preventScroll: true });
  const say = useCallback((words: Words | string) => setSaid(words), []);
  useEffect(() => {
    if (!said) return;
    const timer = setTimeout(() => setSaid(null), 9000);
    return () => clearTimeout(timer);
  }, [said]);
  const fail = useCallback(
    (e: unknown) => {
      const { code, field } = e instanceof Problem ? e : new Problem("fault"); // prettier-ignore
      if (code !== "stopped") setSaid(explain(code, field, t));
    },
    [t],
  );
  const change = (next: Board, now?: Choice) => {
    if (now) choose(now);
    if (next === board) return;
    setPast((all) => [...all.slice(-199), board]);
    setFuture([]);
    store(next);
  };
  const step = (undo: boolean) => {
    const [from, to] = undo ? [past, setFuture] : [future, setPast];
    const then = from.at(-1);
    if (!then) return;
    (undo ? setPast : setFuture)(from.slice(0, -1));
    to((all) => [...all, board]);
    choose(nothing);
    toSheet();
    // Time is not a part of the drawing.
    const presses = renamed(board, then, board.presses);
    store({ ...then, time: board.time, presses });
  };
  const own = (more: Own[]): string[] => {
    const { library, keys } = adopt(board.library, more);
    if (library.length > board.library.length) change({ ...board, library });
    say(more.length === 1 ? texts.addedOne : texts.added);
    return keys;
  };

  // Time -------------------------------------------------------------------
  const goTo = (at: number) => {
    const next = neat(Math.min(most, Math.max(0, at)));
    if (running !== null) setRunning(next);
    else if (next !== board.time) store({ ...board, time: next });
    setFar((f) => Math.max(f, next));
  };
  const latest = useRef(board);
  useEffect(() => {
    latest.current = board;
  }, [board]);
  const pushed = (presses: Board["presses"], at: number) => {
    const next = { ...board, presses, time };
    setFar((f) => Math.max(f, at));
    if (running !== null) {
      store({ ...board, presses });
      return;
    }
    store(next);
    // Later presses would be waited for as well.
    if (!settle || at <= 0 || at < end) return;
    api.run(next, true).then(
      (r) => {
        // One more step shows the last front as a front.
        const rest = Math.max(at, Math.ceil(r.time)) + 1;
        // The person may have gone on in the meantime.
        if (latest.current.presses !== presses) return;
        setFar((f) => Math.max(f, rest));
        store({ ...latest.current, time: rest });
      },
      () => null,
    );
  };
  const toggle = (signal: string, at = time) =>
    pushed(press(board.presses, signal, at), at);
  /** All inputs get their values at the same moment. */
  const feed = (row: string) => {
    const presses = (rows?.inputs ?? []).reduce(
      (all, name, i) =>
        valueAt(all, name, time) === (row[i] === "1")
          ? all
          : press(all, name, time),
      board.presses,
    );
    if (presses !== board.presses) pushed(presses, time);
  };
  const inputs = (rows?.inputs ?? [])
    .map((name) => (valueAt(board.presses, name, time) ? "1" : "0"))
    .join("");
  /** What the drawing shows at the outputs of the table when nothing moves. */
  const outputs =
    shown?.of === now && table?.of === asked && run?.quiet && rows
      ? rows.outputs
          .map((name) => run.signals.find((s) => s.name === name)?.value ?? "")
          .join("")
      : null;
  const live = useRef<(by: number) => void>(() => undefined);
  useEffect(() => {
    live.current = (by) => goTo(time + by);
  });
  const goes = running !== null;
  useEffect(() => {
    if (!goes) return;
    const timer = setInterval(() => live.current(1), tick);
    return () => clearInterval(timer);
  }, [goes]);
  const play = () => {
    if (running === null) setRunning(board.time);
    else {
      setRunning(null);
      store({ ...board, time: running });
    }
  };

  // Tools ------------------------------------------------------------------
  const newest = useNow({ board, parts, change });
  /** How many elements the keyboard has asked for. */
  const wanted = useRef(0);
  /** Without a mouse an element comes to a free place in sight. */
  const bring = async (key: string) => {
    const turn = ++wanted.current;
    const part = newest.current.parts.get(key) ?? (await partOf(key));
    const box = svg.current?.getBoundingClientRect();
    const view = svg.current
      ?.querySelector<SVGGElement>("[data-view]")
      ?.getScreenCTM();
    if (!part || !box || !view) return;
    const { size } = part.shape;
    // Its bar opens over the lower edge, in two rows if the sheet is narrow,
    // and its card at the right.
    const right = box.right - (hasCard(part.setting) ? cardRoom : 0);
    const low = box.bottom - barRoom * (box.width < 800 ? 1.7 : 1);
    const cellAt = (x: number, y: number): Point => [
      (x - view.e) / view.a / cell,
      (y - view.f) / view.d / cell,
    ];
    const [from, to] = [cellAt(box.x, box.y), cellAt(right, low)];
    const seen = (at: Point) =>
      at.every((n, k) => n > from[k] + 1 && n + size[k] < to[k] - 1);
    const now = newest.current;
    const all = new Map(now.parts).set(key, part);
    const near = cellAt((box.x + right) / 2, (box.y + low) / 2);
    const at = roomFor(now.board, all, size, near, seen);
    const next = add(now.board, all, key, at);
    // Its shape may come after that of an element asked for later.
    now.change(next.board, turn === wanted.current ? next.chosen : undefined);
  };
  const hold = (next: Tool | null, byKeys = false) => {
    if (byKeys) {
      setKeyed(true);
      toSheet();
    }
    if (byKeys && next?.as === "part") {
      setTool(null);
      bring(next.key).catch(fail);
      return;
    }
    setTool(next);
    // One bar speaks of what is in the hand or of what is chosen.
    if (next && !(next.as === "name" && next.more)) choose(nothing);
  };
  const held = tool?.as === "part" ? tool.key : null;

  // Keys -------------------------------------------------------------------
  const paste = () => {
    if (!clipboard) return;
    const piece = fresh(board, clipboard);
    const next = put(board, piece, below(board, parts, piece));
    change(next.board, next.chosen);
  };
  const copy = () => {
    clipboard = take(board, parts, chosen);
  };
  const keys = (e: Pressed) => {
    const at = e.target as HTMLElement;
    // An open menu closes by itself, and nothing else changes.
    if (e.key === "Escape" && document.querySelector(":popover-open")) return;
    if (e.key === "Escape" && at.closest(".placing, .about")) {
      setTool(null);
      fromBar();
      return;
    }
    if (at.closest("input, select, textarea, dialog")) return;
    const by = arrows[e.key];
    const key = e.key.toLowerCase();
    const command = e.ctrlKey || e.metaKey;
    const act: (() => void) | undefined = command
      ? {
          z: () => step(!e.shiftKey),
          y: () => step(false),
          a: () =>
            choose(
              choice({
                elements: board.elements.keys(),
                wires: board.wires.keys(),
                names: board.names.keys(),
              }),
            ),
          v: paste,
          ...(count(chosen) > 0 && {
            c: copy,
            x: () => {
              copy();
              erase();
            },
            d: () => {
              copy();
              paste();
            },
          }),
        }[key]
      : key === "escape"
        ? () => {
            setTool(null);
            choose(nothing);
          }
        : held && ["+", "=", "-"].includes(key)
          ? () => setTool({ as: "part", key: next(held, key !== "-") })
          : at.closest("button")
            ? undefined
            : count(chosen) > 0
              ? by
                ? () => shift(e.shiftKey ? [by[0] * 5, by[1] * 5] : by)
                : { delete: erase, backspace: erase, enter: toBar }[key]
              : held && key === "enter"
                ? () => hold({ as: "part", key: held }, true)
                : undefined;
    if (!act) return;
    e.preventDefault();
    act();
  };
  const erase = () => {
    change(remove(board, parts, chosen), nothing);
    toSheet();
  };
  const shift = (by: Point) => {
    setKeyed(true);
    const next = move(board, parts, chosen, by);
    change(next, again(board, next, chosen, by));
  };
  // WebKit gives the focus to nothing when a button is clicked. The keys are
  // for the drawing then as well.
  const heard = useNow(keys);
  useEffect(() => {
    if (!active) return;
    const listen = (e: Pressed) => {
      if (e.target === document.body && !document.querySelector("dialog[open]"))
        heard.current(e);
    };
    document.addEventListener("keydown", listen);
    return () => document.removeEventListener("keydown", listen);
  }, [heard, active]);

  // AFDK -------------------------------------------------------------------
  const drawing = usePicture(svg, title, say);
  const diagram = usePicture(
    waves,
    `${title}, ${t(texts.diagram).toLowerCase()}`,
    say,
  );
  const save = () => {
    api
      .forAfdk(board, false)
      .then(async (files) => {
        if (files.split.length || files.kept.length) setAsking("afdk");
        else {
          const done = await forAfdk(title, files);
          if (done) say(done);
        }
      }, fail)
      .catch(fail);
  };
  const open = (from: File) => {
    api.read(from).then((found) => {
      if ("library" in found) {
        own(found.library);
        return;
      }
      const [words, sets] = [found.lost.includes("words"), found.lost.includes("sets")]; // prettier-ignore
      const lost = words
        ? sets
          ? texts.lostBoth
          : texts.lostWords
        : sets
          ? texts.lostSets
          : undefined;
      if (board.elements.length || board.wires.length)
        onAdd(boardOf(found.board), lost);
      else {
        change(boardOf(found.board), nothing);
        if (lost) say(lost);
      }
    }, fail);
  };

  const problems = [
    ...(run?.problems ?? []),
    ...(views.table && rows
      ? rows.problems.filter((p) => p.code !== tooLarge)
      : []),
  ].filter(
    (p, i, all) => all.findIndex((q) => q.code === p.code && q.name === p.name) === i, // prettier-ignore
  );
  const show = (which: keyof Views, on = !views[which]) =>
    setViews({ ...views, [which]: on });
  const clean =
    !board.elements.length && !board.wires.length && !board.names.length;
  return (
    <div className="board-page" onKeyDown={keys}>
      <header className="board-head">
        <h1>{title}</h1>
        <button
          type="button"
          disabled={!past.length}
          title={t(texts.undo)}
          aria-label={t(texts.undo)}
          onClick={() => step(true)}
        >
          <Icon is="undo" />
        </button>
        <button
          type="button"
          disabled={!future.length}
          title={t(texts.redo)}
          aria-label={t(texts.redo)}
          onClick={() => step(false)}
        >
          <Icon is="redo" />
        </button>
        <span role="status">{said && t(said)}</span>
        <div className="board-views" role="group" aria-label={t(texts.views)}>
          {(["table", "diagram"] as const).map((id) => (
            <button
              key={id}
              type="button"
              aria-expanded={views[id]}
              onClick={() => show(id)}
            >
              {t(texts[id])}
            </button>
          ))}
        </div>
        <button
          type="button"
          popoverTarget={menu}
          title={t(texts.actions)}
          aria-label={t(texts.actions)}
        >
          <Icon is="more" />
        </button>
        <div id={menu} popover="auto" className="menu board-menu">
          <ul>
            <li>
              <label>
                {t(texts.openAfdk)}
                <input
                  type="file"
                  className="unseen"
                  accept=".afp,.afl,.AFP,.AFL"
                  onChange={(e) => {
                    const from = e.target.files?.[0];
                    e.target.value = "";
                    e.target.closest<HTMLElement>("[popover]")?.hidePopover();
                    if (from) open(from);
                  }}
                />
              </label>
            </li>
            <Item disabled={!board.elements.length} onClick={save}>
              {t(texts.saveAfdk)}
            </Item>
          </ul>
          <ul>
            <Item onClick={() => void drawing.copy()}>
              {t(texts.copyDrawing)}
            </Item>
            <Item onClick={() => void drawing.save("png")}>
              {t(ui.savePng)}
            </Item>
            <Item onClick={() => void drawing.save("svg")}>
              {t(ui.saveSvg)}
            </Item>
            {views.diagram && signals.length > 0 && (
              <>
                <Item onClick={() => void diagram.copy()}>
                  {t(texts.copyDiagram)}
                </Item>
                <Item onClick={() => void diagram.save("png")}>
                  {t(texts.saveDiagram)}
                </Item>
              </>
            )}
          </ul>
          <ul>
            <Item onClick={() => setAsking("model")}>{t(texts.modelling)}</Item>
          </ul>
          <ul>
            <Item onClick={() => onAdd(board)}>{t(texts.duplicate)}</Item>
            <Item onClick={onDelete}>{t(texts.removeCircuit)}</Item>
          </ul>
        </div>
      </header>
      <Library
        board={board}
        others={others}
        tool={tool}
        onTool={hold}
        onOwn={own}
        onFail={fail}
      />
      <div className="desk">
        <Desk
          svg={svg}
          board={board}
          parts={parts}
          run={run}
          titleOf={(key) => titleOf(key, board.library, t)}
          tool={tool}
          onTool={hold}
          chosen={chosen}
          onChoose={choose}
          keyed={keyed}
          onKeyed={setKeyed}
          onChange={change}
          onPress={toggle}
          onRename={() => requestAnimationFrame(toBar)}
        >
          {held ? (
            <Placing
              part={held}
              library={board.library}
              standard={standard}
              onPart={(key) => setTool({ as: "part", key })}
            />
          ) : (
            <Inspector
              board={board}
              parts={parts}
              chosen={chosen}
              run={run}
              naming={tool?.as === "name"}
              onChange={change}
              onRemove={erase}
              onDone={(stop) => {
                if (stop) setTool(null);
                if (keyed && !tool) {
                  fromBar();
                  return;
                }
                choose(nothing);
                toSheet();
              }}
            />
          )}
        </Desk>
        {clean && !tool && (
          <div className="start">
            <p>{t(texts.empty)}</p>
          </div>
        )}
        {problems.length > 0 && (
          <ul className="troubles" role="alert">
            {problems.slice(0, 3).map((p, i) => (
              <li key={i}>
                {t(troubleOf(p))}
                {p.element !== undefined && (
                  <button
                    type="button"
                    className="link"
                    onClick={() => choose(choice({ elements: [p.element ?? 0] }))} // prettier-ignore
                  >
                    {t(texts.show)}
                  </button>
                )}
              </li>
            ))}
          </ul>
        )}
      </div>
      <section className="below" aria-label={t(texts.time)}>
        <div className="below-bar">
          <div className="clock" role="group" aria-label={t(texts.time)}>
            <button
              type="button"
              disabled={time === 0}
              aria-label={t(texts.toStart)}
              title={t(texts.toStart)}
              onClick={() => goTo(0)}
            >
              <Icon is="start" />
            </button>
            <button
              type="button"
              className="run"
              aria-pressed={goes}
              onClick={play}
            >
              <Icon is={goes ? "pause" : "play"} />
              {t(goes ? texts.pause : texts.play)}
            </button>
            {[1, 10].map((n) => (
              <button
                key={n}
                type="button"
                aria-label={`${t(texts.step)} +${n}`}
                title={`${t(texts.step)} +${n}`}
                onClick={() => goTo(Math.floor(time) + n)}
              >
                +{n}
              </button>
            ))}
            <Moment time={time} onTime={goTo} />
            {board.spread > 0 && (
              <button
                type="button"
                title={t(texts.spread)}
                onClick={() => setAsking("model")}
              >
                ±{board.spread} %
              </button>
            )}
          </div>
          {views.diagram && (
            <div className="below-tools">
              {all.some((s) => s.settled) && (
                <button
                  type="button"
                  aria-pressed={views.pulses}
                  title={t(texts.pulsesHint)}
                  onClick={() => show("pulses")}
                >
                  {t(texts.pulses)}
                </button>
              )}
              <button type="button" onClick={() => setAsking("diagram")}>
                {t(texts.signals)}
              </button>
              <button
                type="button"
                disabled={!board.presses.length && !end}
                onClick={() => {
                  setRunning(null);
                  setFar(0);
                  store({ ...board, presses: [], time: 0 });
                }}
              >
                {t(texts.clear)}
              </button>
            </div>
          )}
        </div>
        {views.diagram &&
          (signals.length ? (
            <div className="below-body">
              <Timing
                svg={waves}
                signals={signals}
                presses={board.presses}
                time={time}
                end={end}
                onTime={goTo}
                onPress={toggle}
                onPresses={(all) => pushed(tidyPresses(all), 0)}
              />
            </div>
          ) : (
            <p className="hint below-body">{t(texts.noSignals)}</p>
          ))}
      </section>
      {views.table && (
        <Truth
          table={rows}
          now={inputs}
          drawn={outputs}
          onRow={feed}
          onSignals={() => setAsking("table")}
          onClose={() => {
            show("table", false);
            toSheet();
          }}
        />
      )}
      {(asking === "table" || asking === "diagram") && (
        <SignalsDialog
          all={(run?.signals ?? []).map((s) => s.name)}
          shown={board[asking]}
          title={t(asking === "table" ? texts.inTable : texts.onDiagram)}
          onClose={() => setAsking(null)}
          onChange={(names) => change({ ...board, [asking]: names })}
        />
      )}
      {asking === "model" && (
        <ModelDialog
          board={board}
          settle={settle}
          onSettle={setSettle}
          onChange={change}
          onClose={() => setAsking(null)}
        />
      )}
      {asking === "afdk" && (
        <AfdkDialog
          board={board}
          standard={standard}
          title={title}
          onClose={() => setAsking(null)}
          onSaid={say}
          onFail={fail}
        />
      )}
    </div>
  );
}

/** The moment that is shown. A typed one is gone to. */
function Moment({
  time,
  onTime,
}: {
  time: number;
  onTime: (time: number) => void;
}) {
  const { t } = useSpeech();
  const [typed, setTyped] = useState<string | null>(null);
  const go = () => {
    const at = Number(typed?.replace(",", "."));
    if (typed?.trim() && at >= 0) onTime(at);
    setTyped(null);
  };
  return (
    <label className="moment">
      <span aria-hidden>t =</span>
      <input
        inputMode="decimal"
        aria-label={t(texts.moment)}
        value={typed ?? time}
        onFocus={(e) => e.target.select()}
        onChange={(e) => setTyped(e.target.value)}
        onBlur={go}
        onKeyDown={(e) => {
          if (e.key === "Enter") go();
          if (e.key === "Escape") setTyped(null);
        }}
      />
    </label>
  );
}

/** An item of the menu, which closes before the item acts. */
function Item({
  disabled,
  onClick,
  children,
}: {
  disabled?: boolean;
  onClick: () => void;
  children: string;
}) {
  return (
    <li>
      <button
        type="button"
        disabled={disabled}
        onClick={(e) => {
          e.currentTarget.closest<HTMLElement>("[popover]")?.hidePopover();
          onClick();
        }}
      >
        {children}
      </button>
    </li>
  );
}

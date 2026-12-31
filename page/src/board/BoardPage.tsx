import {
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { Problem } from "../lib/host";
import {
  GraphDesk,
  GraphChoice,
  GraphInputs,
  GraphSide,
  faultOf,
  stepOf,
  graphTexts,
  Steps,
  type Functions,
  type Graph,
  type Kind,
  type Lit,
  type Machine,
  type Paths,
  type Picked,
} from "../graph";
import { Icon } from "../lib/Icon";
import { useNow } from "../lib/now";
import { useSpeech } from "../lib/language";
import { explain, ui, type Words } from "../lib/words";
import { AfdkDialog, forAfdk } from "./Afdk";
import { api } from "./api";
import { wordOf } from "./bus";
import {
  add,
  adopt,
  again,
  below,
  fresh,
  move,
  nets,
  put,
  refreshed,
  remove,
  roomFor,
  take,
} from "./doc";
import { cardRoom, hasCard, Inspector } from "./Inspector";
import { Library } from "./Library";
import { ModelDialog } from "./ModelDialog";
import { titleOf } from "./families";
import { cell } from "./Figure";
import { Splitter } from "./Splitter";
import { Tacts, type Clock } from "./Tacts";
import { partOf, useAfdk, useParts } from "./parts";
import { usePicture } from "./picture";
import { next, Placing } from "./Placing";
import {
  most,
  neat,
  pick,
  press,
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
  circuitBehind,
  folded,
  keyOfCircuit,
  legsOf,
  linked,
  type Board,
  type Choice,
  type Own,
  type Point,
  type Press,
  type Brought,
  type Shelf,
} from "./sheet";
import { SetsMenu } from "./SetsMenu";
import { SignalsDialog } from "./SignalsDialog";
import { Timing, type Take } from "./Timing";
import { Truth } from "./Truth";
import { texts, troubleOf } from "./words";

/** What the drawing needs to know of a key. */
type Pressed = Pick<
  globalThis.KeyboardEvent,
  "target" | "key" | "ctrlKey" | "metaKey" | "shiftKey" | "preventDefault"
>;

/** Time between two steps while the circuit runs. */
const tick = 90;
/** Steps from one edge of C to the next one while an automaton runs. */
const half = 5;

/** What a circuit does, beside its drawing. */
export type Panel = "diagram" | "table";

/** The sets of inputs of a circuit and what can be done with them. */
export interface Sets {
  names: string[];
  current: number;
  choose: (index: number) => void;
  add: () => void;
  rename: () => void;
  remove: () => void;
  /** Those of a drawing that has just come into this circuit. */
  put: (board: Board, sets: Press[][]) => void;
}

/** What stands around the sheet. */
export interface Views {
  diagram: boolean;
  table: boolean;
  /** In the place of the table. */
  tacts?: boolean;
  /** The graph of an automaton is tried and not drawn. */
  tries?: boolean;
  /** What the person has pulled them to, in pixels. */
  low?: number;
  wide?: number;
}

/** What a change of the inputs or of the time leaves as it is. */
const drawnAs = ({ elements, wires, names }: Board) =>
  JSON.stringify([
    elements.map((e) => ({ ...e, id: undefined })),
    wires,
    names,
  ]);

const pulled = (low?: number) =>
  low ? { blockSize: low, maxBlockSize: "calc(100dvh - 260px)" } : undefined;

export function BoardPage({
  project,
  circuit: shownCircuit,
  drawing,
  closed = false,
  fresh: looks,
  libraries,
  name: title,
  active,
  first,
  views: given,
  undo,
  redo,
  onViews: setViews,
  onChange,
  onLay,
  onStep,
  onCircuit,
  onDropLibrary,
  afdk = [],
  onAfdk,
  brought,
  onBrought,
  onInside,
  path,
  onGraph,
  onAdd,
  sets,
  onCopy,
  onPaste,
  put: taking,
  onPut,
  side,
  bar,
  only,
  start = 0,
  onApart,
  machine,
  children,
}: {
  /** The number of the project that the core knows it by. */
  project: number;
  circuit: string;
  /** The circuit as the core has it. A new object asks for a new run. */
  drawing: Board;
  /** One of a library: its inputs move, and the drawing stays as it is. */
  closed?: boolean;
  /** Circuits in it that look another way now. */
  fresh: Own[];
  libraries: Shelf[];
  name: string;
  /** Keys that are pressed nowhere in particular are for this circuit. */
  active: boolean;
  /** What is said now by the program around it. */
  first?: Words | string;
  views: Views;
  /** Whether there is a step to go back, and one to go forward again. */
  undo: boolean;
  redo: boolean;
  onViews: (views: Views) => void;
  onChange: (next: Board) => void;
  /** The same drawing, its lines laid anew. */
  onLay: (next: Board) => void;
  onStep: (undo: boolean) => void;
  /** Another circuit as an element, by its ID or by the key in a library. */
  onCircuit: (circuit: string) => Promise<Own>;
  onDropLibrary: (library: Shelf) => void;
  /** Elements out of AFDK's libraries that some circuit of the project has. */
  afdk?: Brought[];
  onAfdk: (key: string) => Promise<Own[]>;
  /** Elements out of a library of AFDK for this circuit. */
  brought?: Own[];
  /** They are there, and no other circuit gets them. */
  onBrought: () => void;
  /** The person wants to see the circuit behind an element. */
  onInside: (id: string) => void;
  /** The way into this circuit from the one that the person began with. */
  path?: { name: string; onGo?: () => void }[];
  /** An automaton of AFDK, by its key, is to become a circuit. */
  onGraph: (element: number) => void;
  /** With what the person has to know of it. */
  onAdd: (board: Board, first?: Words, sets?: Press[][]) => void;
  /** What the inputs do, in several ways. One of them is in the drawing. */
  sets: Sets;
  onCopy: (piece: Board) => void;
  onPaste: () => Promise<Board | null>;
  /** Another circuit that the person wants to put here. */
  put?: { id: string; byKeys: boolean };
  /** It is taken, and the next circuit does not get it once more. */
  onPut: () => void;
  /** Where the elements to choose from stand, if they are for this circuit. */
  side: HTMLElement | null;
  /** Where the menu of the circuit stands. */
  bar: HTMLElement | null;
  /** Shows one panel and nothing else, for a window of its own. */
  only?: Panel;
  /** The moment to begin with. */
  start?: number;
  /** Shows a panel in a window of its own, up to a moment. */
  onApart?: (panel: Panel, until: number) => void;
  /** The circuit is an automaton: its graph stands in the place of the drawing,
   * which is made of it. */
  machine?: {
    graph: Graph;
    is: Machine;
    onChange: (graph: Graph) => void;
    onFunctions: (graph: Graph) => Promise<Functions>;
    onPaths: (graph: Graph) => Promise<Paths>;
  };
  /** Entries of the program in the menu. */
  children?: ReactNode;
}) {
  const { t } = useSpeech();
  const menu = useId();
  /** The moment is not a part of the drawing. */
  const [moment, setMoment] = useState(start);
  const views = only
    ? {
        ...given,
        diagram: only === "diagram",
        table: only === "table",
        tacts: false,
      }
    : given;
  /** An automaton is drawn, or it is tried. */
  const tries = Boolean(machine) && !only && (closed || given.tries === true);
  const draws = Boolean(machine) && !only && !tries;
  /** Circuits that are taken into the hand and not on the sheet yet. */
  const [taken, setTaken] = useState<Own[]>([]);
  /** What C has done by itself while an automaton ran. It belongs to the
   * project only once the person has done something with the inputs. */
  const [beats, setBeats] = useState<Press[]>([]);
  const board = useMemo(() => {
    const known = new Set(drawing.library.map((o) => o.key));
    const more = taken.filter((o) => !known.has(o.key));
    return {
      ...drawing,
      presses: beats.length
        ? tidyPresses([...drawing.presses, ...beats])
        : drawing.presses,
      time: moment,
      library: more.length ? [...drawing.library, ...more] : drawing.library,
    };
  }, [drawing, moment, taken, beats]);
  const store = (next: Board) => {
    setMoment(next.time);
    const same = (Object.keys(next) as (keyof Board)[]).every(
      (k) => k === "time" || board[k] === next[k],
    );
    if (same) return;
    setBeats([]);
    const own = { ...drawing, presses: next.presses, time: next.time };
    const plain =
      JSON.stringify(next.presses) === JSON.stringify(drawing.presses) &&
      (Object.keys(next) as (keyof Board)[]).every(
        (k) => k === "presses" || own[k] === next[k],
      );
    if (!plain) onChange(next);
  };
  const [chosen, choose] = useState<Choice>(nothing);
  const [picked, setPicked] = useState<Picked | null>(null);
  const [bringing, setBringing] = useState<Kind | null>(null);
  const [writing, setWriting] = useState<string | null>(null);
  /** What is seen on the graph in copper, as long as the graph is the same. */
  const [way, setWay] = useState<(Lit & { of: string }) | null>(null);
  const graph = machine?.graph;
  const sketched = useMemo(() => JSON.stringify(graph ?? null), [graph]);
  if (way && (way.of !== sketched || !tries)) setWay(null);
  /** One thing is marked at a time. */
  const point = (next: Picked | null) => {
    setPicked(next);
    if (next) setWay(null);
  };
  const [tool, setTool] = useState<Tool | null>(null);
  /** The person goes over the sheet with the keyboard and not with a mouse. */
  const [keyed, setKeyed] = useState(false);
  const [settle, setSettle] = useState(true);
  /** The moment while the circuit runs. The task gets it at the end. */
  const [running, setRunning] = useState<number | null>(null);
  // A graph that is drawn does not run, however the person has come to it.
  if (draws && running !== null) {
    setMoment(running);
    setRunning(null);
  }
  /** The latest moment that was shown. */
  const [far, setFar] = useState(0);
  const [asking, setAsking] = useState<
    "table" | "diagram" | "afdk" | "model" | null
  >(null);
  const [said, setSaid] = useState<Words | string | null>(first ?? null);
  const [told, setTold] = useState(first);
  if (told !== first) {
    setTold(first);
    setSaid(first ?? null);
  }
  const svg = useRef<SVGSVGElement>(null);
  const waves = useRef<Take>(null);
  const standard = useAfdk();
  const parts = useParts(project, board, tool?.as === "part" ? [tool.key] : []);

  // Signals ----------------------------------------------------------------
  const time = running ?? board.time;
  const end = Math.max(far, time, ...board.presses.map((p) => p.at));
  const now = useMemo(() => ({ ...board, time }), [board, time]);
  const whole = useMemo(
    () => (end > time ? { ...board, time: end } : null),
    [board, end, time],
  );
  const ask = (b: Board, signal: AbortSignal) =>
    api.run(project, b, false, signal);
  const shown = useLatest(now, ask);
  const known = useLatest(whole, ask);
  const run = shown?.is ?? null;
  const later = whole && known ? known.is : run;
  /** The state of the automaton. */
  const state = run?.states.at(0)?.[1] ?? 0;
  const went = run?.walks.at(0);
  /** The lines that it has just gone along. */
  const trail = useMemo(() => {
    const last = went?.tacts.findLast(([at]) => at <= time);
    if (!machine || !last) return undefined;
    const { is } = machine;
    const [at, from, to] = last;
    const on = (i: number) => (valueAt(board.presses, is.inputs[i], at) ? "1" : "0"); // prettier-ignore
    return stepOf(is, from, to, on)?.way;
  }, [went, machine, time, board.presses]);
  const signals = useMemo(
    () => pick(later?.signals ?? [], board.diagram),
    [later, board.diagram],
  );
  const asked = useMemo(
    () => (views.table && !machine ? { ...board, presses: [], time: 0 } : null),
    // Neither the time nor what was pressed changes the table.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [views.table, board.elements, board.wires, board.names, board.library, board.table], // prettier-ignore
  );
  const table = useLatest(asked, (b, signal) => api.table(project, b, signal));
  const rows = table?.is ?? null;
  const named = board.names.length > 0;

  // Tacts ------------------------------------------------------------------
  /** What can be the clock, and the signals that say nothing else. */
  const [clocks, ticks] = useMemo(() => {
    const legs = legsOf(board, parts);
    const { of } = nets(board, legs);
    const driven = new Set<string>();
    const all = board.elements.flatMap(({ part }, i): Clock[] => {
      if (!/^generator\d*$/.test(part)) return [];
      const own = new Set(legs[i].map(of));
      const names = board.names.filter((n) => own.has(of(n.at)));
      names.forEach((n) => driven.add(n.name));
      return [{ element: i, name: names[0]?.name ?? `G${i + 1}` }];
    });
    return [all, driven];
  }, [board, parts]);
  const [ticking, setTicking] = useState<number | null>(null);
  const clock = clocks.find((c) => c.element === ticking) ?? clocks.at(0);
  const tacts = Boolean(views.tacts && clock);
  /** The drawing itself. The core gives it anew after every change. */
  const drawn = useMemo(() => drawnAs(board), [board]);
  /** The ends of the tacts that the person has gone through. */
  const [walk, setWalk] = useState<{ of: string; ends: number[] } | null>(null);
  const gone = walk?.of === drawn ? walk.ends.filter((e) => e <= time) : []; // prettier-ignore
  const ends = gone.length ? gone : [time];
  const walked = useMemo(() => {
    const own = later?.signals ?? [];
    // Inputs are set one by one, so only the others may be a word.
    const free = new Set(own.filter((s) => s.input).map((s) => s.name));
    const names = board.table.flatMap((n) => {
      const parts = own.some((s) => s.name === n) ? null : wordOf(n);
      return parts?.some((p) => free.has(p)) ? parts : [n];
    });
    const place = new Map(names.map((n, i) => [n, i]));
    return pick(own, names)
      .filter((s) => !ticks.has(s.name) && (!place.size || place.has(s.name)))
      .sort((a, b) => (place.get(a.name) ?? 0) - (place.get(b.name) ?? 0))
      .map((s) =>
        s.input
          ? { ...s, value: valueAt(board.presses, s.name, time) ? "1" : "0" }
          : s,
      );
  }, [later, ticks, board.table, board.presses, time]);
  const busy = useRef(false);
  const tact = () => {
    if (!clock || busy.current) return;
    busy.current = true;
    const of = { ...board, time };
    if (running !== null) {
      setRunning(null);
      store(of);
    }
    api
      .tact(project, of, clock.element)
      .then((r) => {
        const now = latest.current;
        const same = JSON.stringify(now.presses) === JSON.stringify(of.presses);
        if (!same || drawnAs(now) !== drawn) return;
        setWalk({ of: drawn, ends: [...ends, r.time] });
        setFar((f) => Math.max(f, r.time));
        setViews({ ...given, tacts: true, table: false });
        store({ ...now, time: r.time });
        if (r.short) say(texts.tactShort);
      }, fail)
      .finally(() => (busy.current = false));
  };
  const body = useRef<HTMLDivElement>(null);

  // Changes ----------------------------------------------------------------
  const toSheet = () => svg.current?.focus({ preventScroll: true });
  /** To the bar of what is chosen. */
  const toBar = () => {
    const first = svg.current
      ?.closest(".desk")
      ?.querySelector<HTMLElement>(
        '.placing :is(input, button):not([tabindex="-1"])',
      );
    first?.focus({ preventScroll: true });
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
    const drawn = (b: Board) => drawnAs(b) + b.library.length;
    if ((closed || machine) && drawn(next) !== drawn(board)) {
      say(machine ? texts.onGraph : texts.closed);
      return;
    }
    if (now) choose(now);
    if (next === board) return;
    store(next);
  };
  const step = (undo: boolean) => {
    if (closed) return;
    choose(nothing);
    toSheet();
    onStep(undo);
  };
  // Lines are laid anew to the legs of a circuit that has changed.
  const old =
    looks.length > 0 && board.elements.every((e) => parts.has(e.part));
  useEffect(() => {
    if (old) onLay(refreshed(board, parts, looks));
    // Once for each set of looks: the answer to it has none.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [old, looks]);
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
    // In a tact the inputs change together, so nothing goes on by itself.
    if (!settle || tacts || at <= 0 || at < end) return;
    api.run(project, next, true).then(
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
    shown?.of === now &&
    table?.of === asked &&
    run?.quiet &&
    rows &&
    // An input that is not in the table may be anything there.
    run.signals.every((s) => !s.input || rows.inputs.includes(s.name))
      ? rows.outputs
          .map((name) => run.signals.find((s) => s.name === name)?.value ?? "")
          .join("")
      : null;
  /** From the beginning again: C has done nothing yet. */
  const anew = () => {
    setBeats([]);
    setFar(0);
    setWay(null);
    if (running !== null) setRunning(0);
    const presses = board.presses.filter((p) => p.signal !== "C");
    store({ ...board, presses, time: 0 });
  };
  /** To the drawing of the graph, and there to one of its blocks. */
  const toBlock = (block: string) => {
    setViews({ ...given, tries: false });
    point({ block });
  };
  /** A graph with a fault goes nowhere, and the person has to know why. */
  const stuck = () => {
    if (!machine || machine.is.states.length) return false;
    const fault = machine.is.faults.find((f) => !f.mild);
    const block = machine.graph.blocks.find((b) => b.id === fault?.block);
    if (fault) {
      const name = block ? block.text || t(graphTexts[block.is]) : "";
      const [en, uk] = faultOf(fault, name);
      const [first, own] = texts.stuck;
      say([`${first} ${en}`, `${own} ${uk}`]);
    }
    return true;
  };
  /** C of an automaton goes to 0 and then to 1, and the outputs answer. What C
   * would have done later belongs to another run. */
  const pulse = () => {
    if (stuck()) return;
    const at = neat(time + 10);
    const before = board.presses.filter((p) => p.signal !== "C" || p.at < time);
    const presses = tidyPresses([
      ...before,
      { at: time, signal: "C", value: false },
      { at, signal: "C", value: true },
    ]);
    if (running !== null) {
      store({ ...board, presses });
      return;
    }
    const answer = machine?.graph.delays?.[1] ?? 1;
    const then = Math.min(most, Math.ceil(at + answer) + 1);
    setFar((f) => Math.max(f, then));
    store({ ...board, presses, time: then });
  };
  /** While an automaton runs, C goes up and down by itself. What the person
   * has drawn for later comes first. */
  const beat = () => {
    if (!machine?.is.states.length) return;
    const last = board.presses.findLast((p) => p.signal === "C");
    const low = last?.value === false;
    const answer = Math.ceil(machine.graph.delays?.[1] ?? 1) + 1;
    if (last && time < last.at + (low ? half : Math.max(half, answer))) return;
    setBeats((all) => [...all, { at: neat(time), signal: "C", value: low }]);
  };
  const live = useRef<(by: number) => void>(() => undefined);
  useEffect(() => {
    live.current = (by) => {
      beat();
      goTo(time + by);
    };
  });
  const goes = running !== null;
  useEffect(() => {
    if (!goes) return;
    const timer = setInterval(() => live.current(1), tick);
    return () => clearInterval(timer);
  }, [goes]);
  const play = () => {
    if (running === null && stuck()) return;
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
  const bring = async (key: string, more: Own[] = []) => {
    const turn = ++wanted.current;
    const part = more.length
      ? { shape: more[0].shape, setting: {} }
      : (newest.current.parts.get(key) ?? (await partOf(key)));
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
    const { library } = now.board;
    const own = more.filter((m) => library.every((o) => o.key !== m.key));
    const board = own.length ? { ...now.board, library: [...library, ...own] } : now.board; // prettier-ignore
    const next = add(board, all, key, at);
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
    if (next && !next.more) choose(nothing);
  };
  const held = tool?.as === "part" ? tool.key : null;
  /** The hand goes on with the same element. */
  const putting = tool?.as === "part" && tool.more === true;

  // Keys -------------------------------------------------------------------
  const paste = () => {
    onPaste().then((clip) => {
      if (!clip) return;
      const { board, parts, change } = newest.current;
      const piece = fresh(board, clip);
      const next = put(board, piece, below(board, parts, piece));
      change(next.board, next.chosen);
    }, fail);
  };
  const copy = () => onCopy(take(board, parts, chosen));
  const circuit = (id: string, byKeys: boolean) => {
    // The same one again: the hand is free.
    if (!byKeys && held === keyOfCircuit(id)) {
      setTool(null);
      return;
    }
    onCircuit(id).then((own) => come([own], byKeys), fail);
  };
  /** The first of them goes to the hand. The others are inside of it. */
  const come = (all: Own[], byKeys: boolean) => {
    const keys = new Set(all.map((o) => o.key));
    setTaken((before) => [...before.filter((o) => !keys.has(o.key)), ...all]);
    if (!byKeys) hold({ as: "part", key: all[0].key });
    else {
      setKeyed(true);
      toSheet();
      setTool(null);
      bring(all[0].key, all).catch(fail);
    }
  };
  const wish = useNow((id: string, byKeys: boolean) => {
    circuit(id, byKeys);
    onPut();
  });
  useEffect(() => {
    if (taking) wish.current(taking.id, taking.byKeys);
  }, [taking, wish]);
  const accept = useNow((more: Own[]) => {
    own(more);
    onBrought();
  });
  useEffect(() => {
    if (brought) accept.current(brought);
  }, [brought, accept]);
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
    // The words of a memory are copied there, and only the steps are shared.
    if (at.closest(".contents") && !(command && /^[zy]$/.test(key))) return;
    if (way && e.key === "Escape") {
      e.preventDefault();
      setWay(null);
      return;
    }
    // What stands on the graph has its own keys, and the space bar is a tact.
    if (tries && key !== " ") return;
    if (draws && key === " ") return;
    if (machine && !(command && /^[zy]$/.test(key)) && key !== " ") return;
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
              const piece = fresh(board, take(board, parts, chosen));
              const next = put(board, piece, below(board, parts, piece));
              change(next.board, next.chosen);
            },
          }),
        }[key]
      : key === "escape"
        ? () => {
            setTool(null);
            // The last one that was put stays chosen, with its settings.
            if (!putting) choose(nothing);
          }
        : key === " " &&
            (clock || machine) &&
            !at.closest("button, [role]:not(svg)")
          ? machine
            ? pulse
            : tact
          : putting && key === "enter"
            ? () => setTool(null)
            : held && ["+", "=", "-"].includes(key)
              ? () =>
                  setTool({
                    as: "part",
                    key: next(held, key !== "-"),
                    more: putting,
                  })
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
  // for the drawing then as well. Chromium leaves it on the button, and one of
  // the list of circuits is not a part of this page.
  const heard = useNow(keys);
  useEffect(() => {
    if (!active) return;
    const listen = (e: Pressed) => {
      const at = e.target as HTMLElement;
      const ours = at === document.body || (e.key === "Escape" && at.closest(".circuits")); // prettier-ignore
      if (ours && !document.querySelector("dialog[open]")) heard.current(e);
    };
    document.addEventListener("keydown", listen);
    return () => document.removeEventListener("keydown", listen);
  }, [heard, active]);

  // AFDK -------------------------------------------------------------------
  const picture = usePicture(() => svg.current, title, say);
  const diagram = usePicture(
    () => waves.current?.() ?? null,
    `${title}, ${t(texts.diagram).toLowerCase()}`,
    say,
  );
  const save = () => {
    api
      .forAfdk(project, board, false)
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
      const lost = found.lost.length ? texts.lostWords : undefined;
      const drawn = boardOf(found.board);
      const more = found.sets.length ? found.sets : undefined;
      if (board.elements.length || board.wires.length) onAdd(drawn, lost, more);
      else {
        change(drawn, nothing);
        if (more) sets.put(drawn, more);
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
  const show = (which: "diagram" | "table" | "tacts", on = !views[which]) =>
    setViews({
      ...given,
      // The table and the tacts stand in one place.
      ...(on && which !== "diagram" && { table: false, tacts: false }),
      [which]: on,
    });
  const clean =
    !board.elements.length && !board.wires.length && !board.names.length;
  return (
    <div
      className="board-page"
      data-only={only}
      data-tries={tries || undefined}
      onKeyDown={keys}
    >
      <h1 className="unseen">{title}</h1>
      {bar &&
        createPortal(
          <>
            {machine && !closed && (
              <GraphChoice
                name={t(graphTexts.mode)}
                all={[
                  ["draws", t(graphTexts.draws)],
                  ["tries", t(graphTexts.tries)],
                ]}
                now={tries ? "tries" : "draws"}
                onChoose={(mode) => {
                  setPicked(null);
                  setWriting(null);
                  setViews({ ...given, tries: mode === "tries" });
                }}
              />
            )}
            <button
              type="button"
              className="icon"
              popoverTarget={menu}
              title={t(texts.actions)}
              aria-label={t(texts.actions)}
            >
              <Icon is="more" />
            </button>
            <div id={menu} popover="auto" className="menu board-menu">
              <ul>
                <li hidden={closed || Boolean(machine)}>
                  <label>
                    {t(texts.openAfdk)}
                    <input
                      type="file"
                      className="unseen"
                      accept=".afp,.afl,.AFP,.AFL"
                      onChange={(e) => {
                        const from = e.target.files?.[0];
                        e.target.value = "";
                        e.target
                          .closest<HTMLElement>("[popover]")
                          ?.hidePopover();
                        if (from) open(from);
                      }}
                    />
                  </label>
                </li>
                <Item
                  disabled={!board.elements.length}
                  hint={t(texts.saveAfdkFor)}
                  onClick={save}
                >
                  {t(texts.saveAfdk)}
                </Item>
              </ul>
              <ul>
                <Item onClick={() => void picture.copy()}>
                  {t(texts.copyDrawing)}
                </Item>
                <Item onClick={() => void picture.save("png")}>
                  {t(ui.savePng)}
                </Item>
                <Item onClick={() => void picture.save("svg")}>
                  {t(ui.saveSvg)}
                </Item>
                {views.diagram && signals.length > 0 && (
                  <>
                    <Item
                      hint={t(texts.copyDiagramFor)}
                      onClick={() => void diagram.copy()}
                    >
                      {t(texts.copyDiagram)}
                    </Item>
                    <Item onClick={() => void diagram.save("png")}>
                      {t(texts.saveDiagram)}
                    </Item>
                  </>
                )}
              </ul>
              <ul>
                {!closed && (
                  <Item hint={t(texts.addSetFor)} onClick={sets.add}>
                    {t(texts.addSet)}
                  </Item>
                )}
                <Item
                  hint={t(texts.modellingFor)}
                  onClick={() => setAsking("model")}
                >
                  {t(texts.modelling)}
                </Item>
              </ul>
              {children}
            </div>
          </>,
          bar,
        )}
      {side &&
        createPortal(
          tries ? (
            <>
              {closed && (
                <p className="hint aside">
                  {t(
                    path && path.length > 1 ? texts.closedInside : texts.closed,
                  ).replace("%", () => path?.at(-2)?.name ?? "")}
                </p>
              )}
              <GraphInputs
                inputs={(run?.signals ?? []).filter(
                  (s) => s.input && s.name !== "C",
                )}
                reset="R"
                onPress={(name) => toggle(name)}
              />
            </>
          ) : closed ? (
            <p className="hint aside">
              {path && path.length > 1
                ? t(texts.closedInside).replace(
                    "%",
                    () => path[path.length - 2].name,
                  )
                : t(texts.closed)}
            </p>
          ) : machine ? (
            <GraphSide
              graph={machine.graph}
              picked={picked}
              onPick={point}
              onBring={setBringing}
              onWrite={setWriting}
              onChange={machine.onChange}
            />
          ) : (
            <Library
              board={board}
              libraries={libraries}
              tool={tool}
              onTool={hold}
              onCircuit={circuit}
              afdk={afdk}
              onAfdk={(key, byKeys) =>
                onAfdk(key).then((all) => come(all, byKeys), fail)
              }
              onDrop={onDropLibrary}
            />
          ),
          side,
        )}
      {!only && (
        <div className="desk">
          {machine && (
            <GraphDesk
              svg={svg}
              circuit={shownCircuit}
              graph={machine.graph}
              machine={machine.is}
              state={tries ? machine.is.states.at(state) : undefined}
              way={way?.way}
              trail={tries ? trail : undefined}
              closed={closed}
              tried={
                tries
                  ? {
                      values: new Map((run?.signals ?? []).map((s) => [s.name, s.value])), // prettier-ignore
                      onPress: (name) => toggle(name),
                      onEdit: (block) => {
                        toBlock(block);
                        const { is } = machine.graph.blocks.find((b) => b.id === block) ?? {}; // prettier-ignore
                        if (is === "operation" || is === "condition") setWriting(block); // prettier-ignore
                      },
                    }
                  : undefined
              }
              picked={picked}
              bringing={bringing}
              writing={writing}
              onWrite={setWriting}
              onPick={point}
              onBrought={() => setBringing(null)}
              onChange={machine.onChange}
            />
          )}
          {!machine && (
            <Desk
              svg={svg}
              circuit={shownCircuit}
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
              onInside={(i) => {
                const { part } = board.elements[i];
                if (linked(part)) onInside(circuitBehind(part));
                else if (!closed && folded(board, part)) onGraph(i);
              }}
            >
              {(place) =>
                held ? (
                  <Placing
                    part={held}
                    library={board.library}
                    standard={standard}
                    onPart={(key) =>
                      setTool({ as: "part", key, more: putting })
                    }
                  />
                ) : (
                  <Inspector
                    board={board}
                    parts={parts}
                    chosen={chosen}
                    run={run}
                    place={place}
                    onChange={change}
                    onRemove={erase}
                    onGraph={closed ? undefined : onGraph}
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
                )
              }
            </Desk>
          )}
          <div className="top">
            {!closed && !tries && (
              <div className="steps" role="group" aria-label={t(texts.steps)}>
                <button
                  type="button"
                  disabled={!undo}
                  title={t(texts.undo)}
                  aria-label={t(texts.undo)}
                  onClick={() => step(true)}
                >
                  <Icon is="undo" />
                </button>
                <button
                  type="button"
                  disabled={!redo}
                  title={t(texts.redo)}
                  aria-label={t(texts.redo)}
                  onClick={() => step(false)}
                >
                  <Icon is="redo" />
                </button>
              </div>
            )}
            {path && path.length > 1 && (
              <nav className="path" aria-label={t(texts.path)}>
                {path.map(({ name, onGo }, i) =>
                  onGo ? (
                    <button key={i} type="button" onClick={onGo}>
                      {name}
                    </button>
                  ) : (
                    <span key={i} aria-current="true">
                      {name}
                    </span>
                  ),
                )}
              </nav>
            )}
          </div>
          <p className="said" role="status">
            {said && t(said)}
          </p>
          {clean && !tool && !machine && (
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
      )}
      {only !== "table" && !draws && (
        <section className="below" aria-label={t(texts.time)}>
          {!only && views.diagram && signals.length > 0 && (
            <Splitter
              of={body}
              side="top"
              name={t(texts.pullDiagram)}
              least={56}
              spare={220}
              onSize={(low) => setViews({ ...given, low })}
            />
          )}
          <div className="below-bar">
            <div className="clock" role="group" aria-label={t(texts.time)}>
              {!tries && (
                <button
                  type="button"
                  disabled={time === 0}
                  aria-label={t(texts.toStart)}
                  title={t(texts.toStart)}
                  onClick={() => goTo(0)}
                >
                  <Icon is="start" />
                </button>
              )}
              <button
                type="button"
                className="run"
                aria-pressed={goes}
                onClick={play}
              >
                <Icon is={goes ? "pause" : "play"} />
                {t(goes ? texts.pause : texts.play)}
              </button>
              {!tries &&
                [1, 10, 100].map((n) => (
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
              {tries && (
                <>
                  <button
                    type="button"
                    title={t(graphTexts.tact)}
                    onClick={pulse}
                  >
                    {t(texts.tact)}
                  </button>
                  <button type="button" disabled={time === 0} onClick={anew}>
                    {t(graphTexts.restart)}
                  </button>
                </>
              )}
              {clock && !only && (
                <button type="button" title={t(texts.tactKey)} onClick={tact}>
                  {t(texts.tact)}
                </button>
              )}
              {!tries && <Moment time={time} onTime={goTo} />}
              {(board.instant || board.spread > 0) && (
                <button
                  type="button"
                  title={t(board.instant ? texts.instantHint : texts.spread)}
                  onClick={() => setAsking("model")}
                >
                  {board.instant ? t(texts.instantNow) : `±${board.spread} %`}
                </button>
              )}
            </div>
            {views.diagram && named && (
              <div className="below-tools">
                {sets.names.length > 1 && (
                  <SetsMenu
                    {...sets}
                    onChoose={(i) => {
                      sets.choose(i);
                      setBeats([]);
                      setRunning(null);
                      setFar(0);
                      setMoment(0);
                      setWalk(null);
                    }}
                  />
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
                {only && (
                  <button type="button" onClick={() => void diagram.copy()}>
                    {t(texts.copyPicture)}
                  </button>
                )}
                {onApart && (
                  <button
                    type="button"
                    aria-label={`${t(texts.diagram)}: ${t(texts.apart).toLowerCase()}`}
                    title={t(texts.apart)}
                    onClick={() => onApart("diagram", end)}
                  >
                    <Icon is="apart" />
                  </button>
                )}
              </div>
            )}
            {!only && (
              <div
                className="board-views"
                role="group"
                aria-label={t(texts.views)}
              >
                {(
                  [
                    "diagram",
                    ...(tries ? [] : (["table"] as const)),
                    ...(clock ? (["tacts"] as const) : []),
                  ] as const
                ).map((id) =>
                  // prettier-ignore
                  <button
                    key={id}
                    type="button"
                    aria-expanded={views[id] === true}
                    // Without names there is nothing to draw.
                    disabled={id === "diagram" && !named}
                    title={named ? undefined : t(texts.noSignals)}
                    onClick={() => show(id)}
                  >
                    {t(texts[id])}
                  </button>,
                )}
              </div>
            )}
          </div>
          {views.diagram &&
            (signals.length ? (
              <div
                ref={body}
                className="below-body"
                style={only ? undefined : pulled(views.low)}
              >
                <Timing
                  picture={waves}
                  signals={signals}
                  presses={board.presses}
                  time={time}
                  end={end}
                  tall={only || !views.low ? undefined : views.low - 17}
                  onTime={goTo}
                  onPress={toggle}
                  onPresses={(all) => pushed(tidyPresses(all), 0)}
                />
              </div>
            ) : (
              only && <p className="hint below-body">{t(texts.noSignals)}</p>
            ))}
        </section>
      )}
      {tries && machine && (
        <Steps
          graph={machine.graph}
          machine={machine.is}
          state={state}
          walk={went}
          signals={run?.signals ?? []}
          time={time}
          lit={way?.row}
          onLit={(next) => setWay(next ? { ...next, of: sketched } : null)}
          onPress={(name) => toggle(name)}
          onTrigger={
            closed
              ? undefined
              : (trigger) => machine.onChange({ ...machine.graph, trigger })
          }
          onFunctions={machine.onFunctions}
          onPaths={machine.onPaths}
          onFail={fail}
          onShow={toBlock}
          wide={views.wide}
          onWide={(wide) => setViews({ ...given, wide })}
        />
      )}
      {views.table && !machine && (
        <Truth
          table={rows}
          now={inputs}
          drawn={outputs}
          shown={board.table}
          onRow={feed}
          wide={only ? undefined : views.wide}
          onWide={only ? undefined : (wide) => setViews({ ...given, wide })}
          onSignals={() => setAsking("table")}
          onApart={onApart && (() => onApart("table", 0))}
          onClose={
            only
              ? undefined
              : () => {
                  show("table", false);
                  toSheet();
                }
          }
        />
      )}
      {tacts && clock && (
        <Tacts
          signals={walked}
          ends={ends}
          clocks={clocks}
          clock={clock.element}
          onClock={(element) => {
            setTicking(element);
            setWalk(null);
          }}
          onPress={(signal) => toggle(signal)}
          onTact={tact}
          onSignals={() => setAsking("table")}
          onClose={() => {
            show("tacts", false);
            toSheet();
          }}
          wide={views.wide}
          onWide={(wide) => setViews({ ...given, wide })}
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
          delays={
            closed ? undefined : (machine?.graph.delays ?? (machine && [1, 1]))
          }
          onDelays={(delays) =>
            machine?.onChange({
              ...machine.graph,
              delays: delays.every((d) => d === 1) ? undefined : delays,
            })
          }
          onChange={change}
          onClose={() => setAsking(null)}
        />
      )}
      {asking === "afdk" && (
        <AfdkDialog
          project={project}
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
export function Item({
  disabled,
  hint,
  current,
  onClick,
  children,
}: {
  disabled?: boolean;
  /** What it is for, if its name alone does not say it. */
  hint?: string;
  /** The one of its list that is in use. */
  current?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <li>
      <button
        type="button"
        disabled={disabled}
        aria-current={current || undefined}
        onClick={(e) => {
          e.currentTarget.closest<HTMLElement>("[popover]")?.hidePopover();
          onClick();
        }}
      >
        {children}
        {hint && <small>{hint}</small>}
      </button>
    </li>
  );
}

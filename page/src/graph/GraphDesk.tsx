import {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type RefObject,
} from "react";
import { cell } from "../board/Figure";
import { left, type View } from "../board/sight";
import { same, type Point } from "../board/sheet";
import { Icon } from "../lib/Icon";
import { useSpeech } from "../lib/language";
import { useNow } from "../lib/now";
import { wheeled } from "../lib/wheel";
import {
  aimAfter,
  aimBeside,
  added,
  begun,
  blockAt,
  blockUnder,
  changed,
  corner,
  cornerAt,
  cornerOf,
  door,
  dropped,
  droppedOn,
  exitsOf,
  firstAim,
  freshBlock,
  hasText,
  isLoose,
  lineUnder,
  middle,
  placed,
  placesUnder,
  removed,
  rowsOf,
  settled,
  size,
  wayOut,
  type Block,
  type Exit,
  type Graph,
  type Kind,
  type Line,
  type Machine,
  type Picked,
  type Step,
} from "./graph";
import { routes } from "./route";
import { faultOf, texts } from "./words";
import { Written } from "./Written";

const least = 0.3;
const greatest = 3;
/** The line of words at the lower edge. */
const wordsRoom = 34;
const path = (points: Point[]) =>
  points.map(([x, y], i) => `${i ? "L" : "M"}${x * cell} ${y * cell}`).join("");

type Drag =
  | { as: "pan"; from: Point; view: View }
  | { as: "block"; id: string; from: Point; at: Point; now: Point }
  /** A block that comes from the list. */
  | { as: "new"; block: Block }
  /** With `aim` it is the keyboard that looks for the end of the line. With
   * `tail` a line is held by its arrow, since that point of the sheet. */
  | { as: "line"; block: string; exit: Exit; to: Point; aim?: string; tail?: Point; moved?: boolean }; // prettier-ignore

/** The outline of a block. */
function Body({ is, transform }: { is: Kind; transform?: string }) {
  const [w, h] = size.map((n) => n * cell);
  return is === "condition" ? (
    <path
      className="body"
      transform={transform}
      d={`M${w / 2} 0L${w} ${h / 2}L${w / 2} ${h}L0 ${h / 2}Z`}
    />
  ) : (
    <rect
      className="body"
      transform={transform}
      width={w}
      height={h}
      rx={is === "operation" ? 2 : h / 2}
    />
  );
}

/** The flowchart. The lines find their ways by themselves. */
export function GraphDesk({
  svg,
  circuit,
  graph,
  machine,
  state,
  way,
  trail,
  closed: kept,
  tried,
  picked,
  bringing,
  writing,
  onWrite: setWriting,
  onPick,
  onBrought,
  onChange,
}: {
  svg: RefObject<SVGSVGElement | null>;
  circuit: string;
  graph: Graph;
  machine: Machine;
  /** The block where the automaton is now. */
  state?: string;
  /** The lines of the transition that is looked at. */
  way?: Step["way"];
  /** Those that the automaton has just gone along. */
  trail?: Step["way"];
  /** It is looked at and not changed. */
  closed: boolean;
  /** It is tried: nothing is drawn, and the inputs stand in the conditions. */
  tried?: {
    values: Map<string, string>;
    onPress: (input: string) => void;
    /** The person wants to change a block all the same. */
    onEdit: (block: string) => void;
  };
  picked: Picked | null;
  /** The kind of block that has been taken from the list. */
  bringing: Kind | null;
  /** The block whose text is being written, in its place on the sheet. */
  writing: string | null;
  onWrite: (block: string | null) => void;
  onPick: (picked: Picked | null) => void;
  onBrought: () => void;
  onChange: (graph: Graph) => void;
}) {
  const { t } = useSpeech();
  const closed = kept || tried !== undefined;
  const cells = useId();
  const arrow = useId();
  const lit = useId();
  const box = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState<Point>([0, 0]);
  const [view, setView] = useState<View>(
    () => left.get(circuit) ?? { x: 0, y: 0, zoom: 1 },
  );
  const [own, setOwn] = useState(() => left.has(circuit));
  const [drag, setDrag] = useState<Drag | null>(null);

  // View --------------------------------------------------------------------
  useLayoutEffect(() => {
    const node = box.current;
    if (!node) return;
    const watch = new ResizeObserver(([e]) =>
      setRoom([e.contentRect.width, e.contentRect.height]),
    );
    watch.observe(node);
    return () => watch.disconnect();
  }, []);
  useEffect(() => {
    if (own) left.set(circuit, view);
    else left.delete(circuit);
  }, [circuit, own, view]);
  const count = graph.blocks.length;
  const [fitted, setFitted] = useState("");
  // It opens as a whole and stays so until the person moves it.
  const wanted = `${room} ${count}`;
  if (!own && room[0] > 0 && fitted !== wanted) {
    setFitted(wanted);
    const xs = graph.blocks.map((b) => b.at[0]);
    const ys = graph.blocks.map((b) => b.at[1]);
    const from = [Math.min(...xs) - 4, Math.min(...ys) - 1];
    const to = [Math.max(...xs) + size[0] + 4, Math.max(...ys) + size[1] + 1];
    const [w, h] = [to[0] - from[0], to[1] - from[1]].map((n) => n * cell);
    const high = room[1] - wordsRoom - 48;
    const zoom = Math.max(least, Math.min(1.4, (room[0] - 32) / w, high / h));
    setView({
      x: (room[0] - w * zoom) / 2 - from[0] * cell * zoom,
      y: 44 + Math.max(0, (high - h * zoom) / 2) - from[1] * cell * zoom,
      zoom,
    });
  }
  const zoomAt = useCallback((by: number, x: number, y: number) => {
    setOwn(true);
    setView((v) => {
      const zoom = Math.min(greatest, Math.max(least, v.zoom * by));
      const k = zoom / v.zoom;
      return { x: x - (x - v.x) * k, y: y - (y - v.y) * k, zoom };
    });
  }, []);
  const pan = useCallback((dx: number, dy: number) => {
    setOwn(true);
    setView((v) => ({ ...v, x: v.x - dx, y: v.y - dy }));
  }, []);
  useEffect(() => wheeled(box.current, zoomAt, pan), [zoomAt, pan]);
  // A new block may come under the edge of a sheet that the person has moved.
  const last = useRef(count);
  const intoSight = (block?: Block) => {
    if (!block || !own) return;
    const at = (n: number, k: 0 | 1) => (k ? view.y : view.x) + n * cell * view.zoom; // prettier-ignore
    /** How far it has to go to be between two edges. */
    const by = (k: 0 | 1, from: number, to: number) => {
      const [start, end] = [at(block.at[k], k), at(block.at[k] + size[k], k)];
      return start < from ? from - start : Math.min(0, to - end);
    };
    const [x, y] = [
      by(0, 12, room[0] - 12),
      by(1, 48, room[1] - wordsRoom - 12),
    ];
    if (x || y) setView({ ...view, x: view.x + x, y: view.y + y });
  };
  const shows = useNow(() =>
    intoSight(graph.blocks.find((b) => b.id === picked?.block)),
  );
  useEffect(() => {
    if (count > last.current) shows.current();
    last.current = count;
  }, [count, shows]);
  // The sheet goes along with the automaton.
  const follows = useNow(() =>
    intoSight(graph.blocks.find((b) => b.id === state)),
  );
  useEffect(() => follows.current(), [state, follows]);

  // What is drawn -------------------------------------------------------------
  const moving = drag?.as === "block" ? drag : null;
  const brought = drag?.as === "new" ? drag.block : null;
  const drawn = useMemo(
    () =>
      moving
        ? changed(graph, moving.id, { at: moving.now })
        : brought
          ? { ...graph, blocks: [...graph.blocks, brought] }
          : graph,
    [graph, moving, brought],
  );
  const held = drawn.blocks.find((b) => b.id === (moving?.id ?? brought?.id));
  /** A block that has its place leaves the other lines where they were. */
  const led = moving && held && !isLoose(graph, held) ? held.id : null;
  const lines = useMemo(() => {
    const all = routes(drawn, held?.id);
    if (!led) return all;
    const were = new Map(routes(graph).map((l) => [`${l.block} ${l.exit}`, l]));
    const isOwn = (l: Line) =>
      l.block === led ||
      graph.blocks.find((b) => b.id === l.block)?.[l.exit] === led;
    return all.map((l) => (isOwn(l) ? l : (were.get(`${l.block} ${l.exit}`) ?? l))); // prettier-ignore
  }, [drawn, graph, held?.id, led]);
  /** Where the block goes when it is let go: to a place of a condition, into a
   * line, or after a block. */
  const gone = held && !(moving && same(moving.now, moving.at));
  const places = gone ? placesUnder(drawn, held, moving?.at) : undefined;
  const over = gone && !places?.sure ? lineUnder(drawn, lines, held) : undefined; // prettier-ignore
  const under = gone && !places?.sure && !over ? blockUnder(drawn, held) : undefined; // prettier-ignore
  const place = over || under ? undefined : places?.to;
  const onWay = new Set(way?.map(([block, exit]) => `${block} ${exit}`));
  const wasOn = new Set(trail?.map(([block, exit]) => `${block} ${exit}`));
  const wasPassed = new Set(trail?.map(([block]) => block));
  const passed = new Set(way?.map(([block]) => block));
  // Lines may share a part, and there the one of the way lies on top, and the
  // one that is picked on top of it.
  const rank = (l: Line) =>
    picked?.block === l.block && picked.exit === l.exit
      ? 2
      : Number(onWay.has(`${l.block} ${l.exit}`));
  const inTurn = [...lines].sort((a, b) => rank(a) - rank(b));
  // A line that is held by its arrow stays until the hand has moved.
  const pulled =
    drag?.as === "line" && (!drag.tail || drag.moved) ? drag : null;
  const source = drawn.blocks.find((b) => b.id === pulled?.block);
  /** The corner where the line will begin when it is let go. */
  const start =
    pulled && source && !pulled.aim && !pulled.tail
      ? cornerAt(source, pulled.to)
      : undefined;
  const target =
    pulled &&
    (pulled.aim
      ? drawn.blocks.find((b) => b.id === pulled.aim)
      : blockAt(drawn, pulled.to));
  // A line comes back to its own block only through the door.
  const inside =
    pulled &&
    !pulled.aim &&
    target?.id === pulled.block &&
    pulled.to[1] > target.at[1] + 0.8;
  const aim =
    target && target.is !== "begin" && !start && !inside ? target : null;
  const faulty = new Set(machine.faults.map((f) => f.block));
  const nameOf = (b?: Block) => (b ? b.text || t(texts[b.is]) : "");
  const lineName = (from: Block, exit: Exit, to?: Block) => {
    const at = from.is === "condition" && t(exit === "next" ? texts.atOne : texts.atZero); // prettier-ignore
    const line = [t(texts.line), at].filter(Boolean).join(" ");
    return to ? `${line}: ${nameOf(to)}` : line;
  };
  const marks = new Map<string, string>();
  if (closed)
    machine.states.forEach((id, i) => {
      const block = drawn.blocks.find((b) => b.id === id);
      if (block) marks.set(id, `S${i}`);
    });
  const fault = machine.faults.at(0);
  const about = graph.blocks.find((b) => b.id === fault?.block);

  // Hands ---------------------------------------------------------------------
  const at = (e: { clientX: number; clientY: number }): Point => {
    const own = box.current?.getBoundingClientRect();
    return [
      (e.clientX - (own?.x ?? 0) - view.x) / view.zoom / cell,
      (e.clientY - (own?.y ?? 0) - view.y) / view.zoom / cell,
    ];
  };
  const down = (e: React.PointerEvent<SVGSVGElement>) => {
    if (e.button > 1) return;
    // What is being typed counts before its field goes.
    if (document.activeElement instanceof HTMLInputElement)
      document.activeElement.blur();
    const on = e.target as Element;
    if (tried) {
      const input = on.closest<SVGElement>("[data-press]")?.dataset.press;
      if (input && e.button === 0) {
        tried.onPress(input);
        return;
      }
      e.currentTarget.setPointerCapture(e.pointerId);
      setDrag({ as: "pan", from: [e.clientX, e.clientY], view });
      return;
    }
    const block = on.closest<SVGElement>("[data-block]")?.dataset.block;
    const exit = on.closest<SVGElement>("[data-exit]")?.dataset.exit as Exit | undefined; // prettier-ignore
    const line = on.closest<SVGElement>("[data-line]")?.dataset.line;
    e.currentTarget.setPointerCapture(e.pointerId);
    if (e.button === 0 && block && exit && !closed) {
      onPick({ block, exit });
      setDrag({ as: "line", block, exit, to: at(e) });
    } else if (e.button === 0 && block) {
      onPick({ block });
      const now = graph.blocks.find((b) => b.id === block)?.at;
      if (now && !closed)
        setDrag({ as: "block", id: block, from: at(e), at: now, now });
    } else if (e.button === 0 && line) {
      const [of, exit] = line.split(" ") as [string, Exit];
      onPick({ block: of, exit });
      if (on.closest("[data-tail]"))
        setDrag({ as: "line", block: of, exit, to: at(e), tail: at(e) });
    } else {
      onPick(null);
      setDrag({ as: "pan", from: [e.clientX, e.clientY], view });
    }
  };
  const move = (e: React.PointerEvent) => {
    if (!drag || drag.as === "new" || pulled?.aim) return;
    if (drag.as === "pan") {
      const [dx, dy] = [e.clientX - drag.from[0], e.clientY - drag.from[1]];
      if (!own && Math.hypot(dx, dy) < 4) return;
      setOwn(true);
      setView({ ...drag.view, x: drag.view.x + dx, y: drag.view.y + dy });
    } else if (drag.as === "line") {
      const to = at(e);
      const [x, y] = drag.tail ?? to;
      const moved = drag.moved || Math.hypot(to[0] - x, to[1] - y) > 0.5;
      setDrag({ ...drag, to, moved });
    } else {
      const [x, y] = at(e);
      const now: Point = [
        drag.at[0] + Math.round(x - drag.from[0]),
        drag.at[1] + Math.round(y - drag.from[1]),
      ];
      if (!same(now, drag.now)) setDrag({ ...drag, now });
    }
  };
  const up = (e: React.PointerEvent) => {
    if (drag?.as === "new" || pulled?.aim) return;
    setDrag(null);
    if (gone)
      onChange(
        over
          ? dropped(graph, held, over)
          : under
            ? droppedOn(graph, held, under)
            : place
              ? placed(graph, held, place)
              : settled(drawn, held),
      );
    // An empty block that is pressed and not moved wants its text.
    else if (moving && held && hasText(held) && !held.text) setWriting(held.id);
    if (!pulled || !source) return;
    const next = start
      ? begun(graph, source, pulled.exit, start)
      : aim
        ? source[pulled.exit] === aim.id
          ? graph
          : changed(graph, pulled.block, { [pulled.exit]: aim.id })
        : pulled.tail && !target && isOver(e)
          ? removed(graph, pulled)
          : graph;
    if (next === graph) return;
    onChange(next);
    // It has come to its place, and the next block does not go into it.
    onPick(null);
  };
  /** Two presses on a block: its text. */
  const twice = (e: React.MouseEvent) => {
    // Two presses on a digit are two presses.
    if ((e.target as Element).closest("[data-press]")) return;
    const block = blockAt(graph, at(e));
    if (!block || kept) return;
    if (tried) tried.onEdit(block.id);
    else if (hasText(block)) setWriting(block.id);
  };
  const isOver = (e: { clientX: number; clientY: number }) =>
    Boolean(box.current?.contains(document.elementFromPoint(e.clientX, e.clientY))); // prettier-ignore
  /** Where a new block lies under the pointer. */
  const bring = (block: Block, e: PointerEvent) => {
    const [x, y] = at(e);
    const spot: Point = [Math.round(x - size[0] / 2), Math.round(y - size[1] / 2)]; // prettier-ignore
    return { ...block, at: spot };
  };
  const onEnd = useNow(onBrought);
  const hands = useNow({
    carry: (block: Block, e: PointerEvent) => {
      const next = isOver(e) ? bring(block, e) : null;
      if (next && brought && same(next.at, brought.at)) return;
      setDrag(next && { as: "new", block: next });
    },
    put: (from: Block, e: PointerEvent) => {
      if (!isOver(e)) return;
      const block = bring(from, e);
      const all = { ...graph, blocks: [...graph.blocks, block] };
      const { to, sure } = placesUnder(all, block);
      const line = sure ? undefined : lineUnder(all, routes(all, block.id), block); // prettier-ignore
      const on = sure ? undefined : blockAt(graph, middle(block));
      onChange(
        line
          ? dropped(graph, block, line)
          : on
            ? added(graph, block.is, { block: on.id }, block.id).graph
            : to
              ? placed(all, block, to)
              : settled(all, block),
      );
      if (hasText(block)) setWriting(block.id);
      onPick({ block: block.id });
    },
  });
  // The hand comes from the list, so the window follows it and not the sheet.
  useEffect(() => {
    if (!bringing) return;
    const block = freshBlock(bringing);
    const over = (e?: PointerEvent) => {
      setDrag(null);
      onEnd.current();
      if (e) hands.current.put(block, e);
    };
    const follow = (e: PointerEvent) => hands.current.carry(block, e);
    const put = (e: PointerEvent) => over(e);
    const leave = () => over();
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      over();
    };
    window.addEventListener("pointermove", follow);
    window.addEventListener("pointerup", put);
    window.addEventListener("pointercancel", leave);
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("pointermove", follow);
      window.removeEventListener("pointerup", put);
      window.removeEventListener("pointercancel", leave);
      window.removeEventListener("keydown", key, true);
    };
  }, [bringing, hands, onEnd]);
  /** The keyboard points at the block where a line shall lead. */
  const point = (from: { block: string; exit: Exit }, to?: Block) => {
    if (!to) return;
    setDrag({ ...from, as: "line", to: to.at, aim: to.id });
    intoSight(to);
  };
  const keys = (e: React.KeyboardEvent) => {
    if (closed || e.ctrlKey || e.metaKey) return;
    if (e.target instanceof HTMLInputElement) return;
    // What the hand holds goes back to where it was.
    if (e.key === "Escape" && drag && !pulled?.aim) {
      setDrag(null);
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    const by = ({ ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0] } as Record<string, Point>)[e.key] as Point | undefined; // prettier-ignore
    const press = e.key === "Enter" || e.key === " ";
    // What has the focus counts, also when nothing is picked any more.
    const on = (e.target as Element).closest<SVGElement>("[data-exit]");
    const exit = on?.dataset.exit as Exit | undefined;
    const here = on?.closest<SVGElement>("[data-block]")?.dataset.block;
    const spot = exit && here ? { block: here, exit } : picked;
    const block = graph.blocks.find((b) => b.id === spot?.block);
    if (pulled?.aim && aim) {
      if (press)
        onChange(changed(graph, pulled.block, { [pulled.exit]: aim.id }));
      if (press || e.key === "Escape") setDrag(null);
      else if (e.key === "Tab")
        point(pulled, aimAfter(graph, aim, e.shiftKey ? -1 : 1)); // prettier-ignore
      else if (by) point(pulled, aimBeside(graph, aim, by));
      // No other key does anything until the line is somewhere.
    } else if (!spot || !block) return;
    else if (exit && press) {
      onPick(spot);
      point({ block: block.id, exit }, firstAim(graph, block, exit));
    } else if (e.key === "Delete" || e.key === "Backspace") {
      onChange(removed(graph, spot));
      onPick(exit ? spot : null);
    } else if (e.key === "Escape") onPick(null);
    else if (e.key === "Enter") {
      if (hasText(block)) setWriting(block.id);
    } else if (by && exit && block.is === "condition") {
      const at = by[1] > 0 ? "down" : by[0] > 0 ? "right" : by[0] < 0 && "left";
      if (at) onChange(begun(graph, block, exit, at));
    } else if (by && !spot.exit)
      onChange(
        changed(graph, block.id, {
          at: [block.at[0] + by[0], block.at[1] + by[1]],
        }),
      );
    else return;
    e.preventDefault();
    e.stopPropagation();
  };

  const step = cell * view.zoom * (view.zoom < 0.6 ? 2 : 1);
  const written = graph.blocks.find((b) => b.id === writing);
  const onSheet = ([x, y]: Point) => ({
    left: view.x + x * cell * view.zoom,
    top: view.y + y * cell * view.zoom,
  });
  /** Where what is picked can be taken away: beside a block, or by the longest
   * part of a line, where nothing else is. */
  const bin = (): Point | null => {
    const block = graph.blocks.find((b) => b.id === picked?.block);
    if (closed || drag || !picked || !block) return null;
    // An empty block asks for its text, and may have come by mistake.
    if (writing && (writing !== picked.block || block.text)) return null;
    /** The button is as large at any zoom. */
    const away = Math.max(1.5, 20 / cell / view.zoom);
    const room = Math.max(1.1, 15 / cell / view.zoom);
    const free = ([x, y]: Point) => {
      const near = (n: number, a: number, b: number) => n > Math.min(a, b) - room && n < Math.max(a, b) + room; // prettier-ignore
      const on = lines.some(
        ({ points }) =>
        points.slice(1).some(([bx, by], i) => near(x, points[i][0], bx) && near(y, points[i][1], by)), // prettier-ignore
      );
      return !on && !graph.blocks.some(({ at: [bx, by] }) => near(x, bx, bx + size[0]) && near(y, by, by + size[1])); // prettier-ignore
    };
    const first = (all: Point[]) => all.find(free) ?? all[0];
    if (!picked.exit) {
      if (block.is === "begin") return null;
      const [x, y] = block.at;
      const [right, left] = [x + size[0] + away, x - away];
      return first([[right, y], [left, y], [right, y + size[1]], [left, y + size[1]], [left, y - 1], [right, y - 1]]); // prettier-ignore
    }
    const line = lines.find((l) => rank(l) === 2)?.points;
    if (!line) return null;
    const parts = line.slice(1).map((b, i) => [line[i], b] as const);
    const long = ([a, b]: readonly [Point, Point]) => Math.hypot(a[0] - b[0], a[1] - b[1]); // prettier-ignore
    return first(
      parts
        .sort((a, b) => long(b) - long(a))
        .flatMap(([a, b]): Point[] => {
          const [x, y] = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
          return a[0] === b[0]
            ? [[x + away, y], [x - away, y]] // prettier-ignore
            : [[x, y - away], [x, y + away]]; // prettier-ignore
        }),
    );
  };
  const binAt = bin();
  return (
    <div ref={box} className="sheet" onKeyDown={keys}>
      <svg
        ref={svg}
        className="drawn graph"
        role="application"
        aria-label={t(texts.sheet)}
        tabIndex={0}
        data-drag={drag?.as === "pan" || held ? "move" : undefined}
        onPointerDown={down}
        onPointerMove={move}
        onPointerUp={up}
        onPointerCancel={() => setDrag(null)}
        onDoubleClick={twice}
      >
        <defs data-screen>
          <pattern
            id={cells}
            x={view.x}
            y={view.y}
            width={step}
            height={step}
            patternUnits="userSpaceOnUse"
          >
            <path d={`M${step} 0H0V${step}`} />
          </pattern>
        </defs>
        <defs>
          {[arrow, lit].map((id) => (
            <marker
              key={id}
              id={id}
              viewBox="0 0 8 8"
              refX={7}
              refY={4}
              markerUnits="userSpaceOnUse"
              markerWidth={9}
              markerHeight={9}
              orient="auto"
            >
              <path
                className="tip"
                data-way={id === lit || undefined}
                d="M1 1L7 4L1 7"
              />
            </marker>
          ))}
        </defs>
        <rect data-screen width="100%" height="100%" fill={`url(#${cells})`} />
        <g
          data-view
          transform={`translate(${view.x} ${view.y}) scale(${view.zoom})`}
        >
          {inTurn.map(({ block, exit, points }) => {
            const chosen = picked?.block === block && picked.exit === exit;
            const hand =
              pulled?.block === block &&
              pulled.exit === exit &&
              (aim || pulled.tail);
            const [ex, ey] = points[points.length - 1];
            const on = onWay.has(`${block} ${exit}`);
            return hand ? null : (
              <g
                key={`${block} ${exit}`}
                data-line={`${block} ${exit}`}
                data-chosen={chosen || undefined}
                data-way={on || undefined}
                data-trail={wasOn.has(`${block} ${exit}`) || undefined}
                data-aim={(over?.block === block && over.exit === exit) || undefined} // prettier-ignore
              >
                <path data-screen className="reach" d={path(points)} />
                <path
                  className="line"
                  d={path(points)}
                  markerEnd={`url(#${on ? lit : arrow})`}
                />
                {!closed && (
                  <g data-screen data-tail>
                    <circle
                      className="grip"
                      cx={ex * cell}
                      cy={ey * cell - 6}
                      r={9}
                    />
                    <circle
                      className="tail"
                      cx={ex * cell}
                      cy={ey * cell - 6}
                      r={5}
                    />
                  </g>
                )}
              </g>
            );
          })}
          {places?.all.map((p) => {
            const from = drawn.blocks.find((b) => b.id === p.block);
            if (!from || !held) return null;
            const [x, y] = p.at.map((n) => n * cell);
            const [[ox, oy]] = corner(from, p.side);
            const [ix, iy] = door(p);
            return (
              <g
                key={p.side}
                data-screen
                className="place"
                data-side={p.side}
                data-aim={p === place || undefined}
              >
                {
                  p === place &&
                  <path className="line" d={path([[ox, oy], [ix, oy], [ix, iy]])} /> // prettier-ignore
                }
                <Body is={held.is} transform={`translate(${x} ${y})`} />
                <text
                  x={x + (size[0] * cell) / 2}
                  y={y + (size[1] * cell) / 2 + 4}
                >
                  {p.exit === "next" ? 1 : 0}
                </text>
              </g>
            );
          })}
          {drawn.blocks.map((block) => {
            const [x, y] = block.at.map((n) => n * cell);
            const [w, h] = size.map((n) => n * cell);
            const rows = block.text ? rowsOf(block.text) : [];
            const plain = block.is === "begin" || block.is === "end";
            const input = block.is === "condition" ? (block.text ?? "") : "";
            const value = input.length <= 7 ? tried?.values.get(input) : undefined; // prettier-ignore
            /** The name and the digit stand in the middle together. */
            const long = input.length * 6.8 + 17;
            return (
              <g
                key={block.id}
                data-block={block.id}
                transform={`translate(${x} ${y})`}
              >
                <g
                  className="block"
                  data-is={block.is}
                  data-chosen={(picked?.block === block.id && !picked.exit) || undefined} // prettier-ignore
                  data-aim={(aim ?? under)?.id === block.id || undefined}
                  data-held={held?.id === block.id || undefined}
                  data-way={passed.has(block.id) || undefined}
                  data-trail={wasPassed.has(block.id) || undefined}
                  data-now={state === block.id || undefined}
                  data-faulty={faulty.has(block.id) || undefined}
                  role={tried ? "img" : "button"}
                  tabIndex={tried ? undefined : 0}
                  aria-label={nameOf(block)}
                  aria-pressed={tried ? undefined : picked?.block === block.id && !picked.exit} // prettier-ignore
                  onFocus={(e) => {
                    if (e.currentTarget.matches(":focus-visible"))
                      onPick({ block: block.id });
                  }}
                >
                  <Body is={block.is} />
                  {(plain
                    ? [t(texts[block.is])]
                    : writing === block.id
                      ? []
                      : rows
                  ).map((row, i, all) => (
                    <text
                      key={i}
                      data-alone={value === undefined ? undefined : w / 2}
                      x={value === undefined ? w / 2 : w / 2 - 8.5}
                      y={h / 2 + 4 + (i - (all.length - 1) / 2) * 13}
                    >
                      {row}
                    </text>
                  ))}
                  {value !== undefined && (
                    <g
                      data-screen
                      className="digit live"
                      data-press={input}
                      // The space bar is a tact again after a click.
                      onClick={(e) => e.currentTarget.blur()}
                      tabIndex={0}
                      role="switch"
                      aria-checked={value === "1"}
                      aria-label={input}
                      onKeyDown={(e) => {
                        if (e.key !== "Enter" && e.key !== " ") return;
                        e.preventDefault();
                        e.stopPropagation();
                        tried?.onPress(input);
                      }}
                    >
                      <rect
                        x={w / 2 + long / 2 - 13}
                        y={h / 2 - 6.5}
                        width={13}
                        height={13}
                        rx={2}
                      />
                      <text x={w / 2 + long / 2 - 6.5} y={h / 2 + 4.2}>
                        {value}
                      </text>
                    </g>
                  )}
                  {block.text && rows.join(" ") !== block.text && (
                    <title>{block.text}</title>
                  )}
                  {marks.has(block.id) && (
                    <text
                      className="mark"
                      x={block.is === "condition" ? 4 : -5}
                      y={11}
                    >
                      {marks.get(block.id)}
                    </text>
                  )}
                  {block.is === "condition" &&
                    exitsOf(block).map((exit) => {
                      const [x, y] = {
                        right: [w + 6, h / 2 - 5],
                        left: [-6, h / 2 - 5],
                        down: [w / 2 - 8, h + 11],
                      }[cornerOf(block, exit)];
                      return (
                        <text key={exit} className="digit-of" x={x} y={y}>
                          {exit === "next" ? 1 : 0}
                        </text>
                      );
                    })}
                </g>
                {!closed &&
                  exitsOf(block).map((exit) => {
                    const [[ox, oy]] = wayOut({ ...block, at: [0, 0] }, exit);
                    const to = graph.blocks.find((b) => b.id === block[exit]);
                    return (
                      <g
                        key={exit}
                        data-screen
                        data-exit={exit}
                        role="button"
                        // Only those of the block that one has come to.
                        tabIndex={picked?.block === block.id ? 0 : -1}
                        aria-label={lineName(block, exit, to)}
                        onFocus={(e) => {
                          e.stopPropagation();
                          if (e.currentTarget.matches(":focus-visible"))
                            onPick({ block: block.id, exit });
                        }}
                        onBlur={() => {
                          if (pulled?.aim) setDrag(null);
                        }}
                      >
                        <circle
                          className="grip"
                          cx={ox * cell}
                          cy={oy * cell}
                          r={11}
                        />
                        <circle
                          className="exit"
                          data-open={!block[exit] || undefined}
                          cx={ox * cell}
                          cy={oy * cell}
                          r={3.5}
                        />
                      </g>
                    );
                  })}
              </g>
            );
          })}
          {pulled && source && (
            <>
              {!pulled.aim &&
                !pulled.tail &&
                source.is === "condition" &&
                (["right", "left", "down"] as const).map((at) => {
                  const [[x, y]] = corner(source, at);
                  return (
                    <circle
                      key={at}
                      className="exit"
                      data-open
                      data-aim={start === at || undefined}
                      cx={x * cell}
                      cy={y * cell}
                      r={start === at ? 6 : 3.5}
                    />
                  );
                })}
              {!start && (
                <path
                  className="line pulled"
                  d={path([
                    wayOut(source, pulled.exit)[0],
                    aim ? door(aim) : pulled.to,
                  ])}
                />
              )}
            </>
          )}
        </g>
      </svg>
      {written && (
        <Written
          key={written.id}
          name={`${t(texts[written.is])}: ${t(written.is === "condition" ? texts.input : texts.signals).toLowerCase()}`}
          value={written.text ?? ""}
          at={onSheet(middle(written))}
          wide={size[0] * cell * view.zoom * 0.8}
          zoom={view.zoom}
          onChange={(text) => onChange(changed(graph, written.id, { text }))}
          onDone={(byKeys) => {
            setWriting(null);
            if (byKeys) svg.current?.focus({ preventScroll: true });
          }}
        />
      )}
      {binAt && picked && (
        <button
          type="button"
          className="icon take-away"
          style={onSheet(binAt)}
          aria-label={t(texts.remove)}
          title={t(texts.remove)}
          onKeyDown={(e) => {
            // Enter presses the button, and does not open the block.
            if (e.key === "Enter") e.stopPropagation();
          }}
          onClick={() => {
            onChange(removed(graph, picked));
            onPick(null);
            svg.current?.focus({ preventScroll: true });
          }}
        >
          <Icon is="bin" />
        </button>
      )}
      <p className="hint" role="status">
        {pulled?.aim && aim
          ? t(texts.leads).replace("%", () => nameOf(aim))
          : // The panel beside it says the same while the graph is tried.
            !tried && fault && t(faultOf(fault, nameOf(about)))}
      </p>
      <div className="zoom">
        <button
          type="button"
          aria-label={t(texts.zoomOut)}
          title={t(texts.zoomOut)}
          onClick={() => zoomAt(1 / 1.25, room[0] / 2, room[1] / 2)}
        >
          <Icon is="minus" />
        </button>
        <button
          type="button"
          aria-label={t(texts.zoomIn)}
          title={t(texts.zoomIn)}
          onClick={() => zoomAt(1.25, room[0] / 2, room[1] / 2)}
        >
          <Icon is="plus" />
        </button>
        <button
          type="button"
          aria-label={t(texts.fit)}
          title={t(texts.fit)}
          onClick={() => {
            setOwn(false);
            setFitted("");
          }}
        >
          <Icon is="fit" />
        </button>
      </div>
    </div>
  );
}
